"""Compare Tab bars in fresh processes with independent timing and heap builds."""

import argparse
import csv
import json
import statistics
import subprocess
import time
from pathlib import Path

from run import HERE, ROOT, TARGET, rounds


def build(heap):
    features = "tabs,memory" if heap else "tabs"
    # Build together so both executables get exactly the same GPUI features.
    metadata = subprocess.check_output([
        "cargo", "build", "--locked", "--release", "--manifest-path", HERE / "Cargo.toml",
        "--target-dir", TARGET, "--workspace", "--bench", "tabs", "--features", features,
        "--message-format=json-render-diagnostics",
    ], cwd=ROOT, text=True)
    binaries = {}
    for item in map(json.loads, metadata.splitlines()):
        if item.get("executable") and item["target"]["name"] == "tabs":
            name = Path(item["target"]["src_path"]).parent.parent.name
            binaries[name] = item["executable"]
    if set(binaries) != {"treen", "kit"}:
        raise RuntimeError("expected both Tab benchmarks")
    return binaries


def measure(binary, scene, mode):
    run = subprocess.run([binary, scene, mode], cwd=ROOT, capture_output=True, text=True, timeout=30)
    if run.returncode:
        raise RuntimeError(f"{binary} {scene} {mode} failed\n{run.stderr}")
    row = json.loads(run.stdout.strip().splitlines()[-1])
    if mode != "native" and row["aligned"] != (mode == "aligned"):
        raise ValueError("wrong font preparation mode")
    if row.get("startup_ns") is not None:
        if row["startup_ns"] != row["setup_ns"] + row["prepare_ns"] + row["first_ns"]:
            raise ValueError("startup CPU must include setup, font preparation and the first mount")
    return row


def compare(kind, cases, reps, out):
    programs = build(kind == "heap")
    catalog = subprocess.check_output([programs["treen"], "--list"], cwd=ROOT, text=True).splitlines()
    if not set(cases) <= set(catalog):
        raise ValueError(f"available cases: {catalog}")
    scenes = {case: {"libs": ["treen", "kit"]} for case in cases or catalog}
    mode = "aligned" if kind in ("cpu", "heap") else kind
    rows = []
    layouts = {}
    with (out / f"{kind}.csv").open("x", newline="") as stream:
        for rep, scene, lib in rounds(scenes, reps):
            row = measure(programs[lib], scene, mode)
            if row["library"] != lib or row["glyphs"] <= 0:
                raise ValueError(f"incomplete run for {scene} {lib}")
            layout = row["glyphs"], row.get("scale")
            if layouts.setdefault(scene, layout) != layout:
                raise ValueError(f"different glyph counts or scales for {scene} in round {rep + 1}")
            if not rows:
                writer = csv.DictWriter(stream, fieldnames=["round", "scene", *row])
                writer.writeheader()
            writer.writerow(dict(row, scene=scene, round=rep + 1))
            stream.flush()
            rows.append(dict(row, scene=scene))
            if len(rows) % (2 * len(scenes)) == 0:
                print(f"{kind} round {rep + 1}/{reps}", flush=True)
    with (out / f"{kind}-medians.csv").open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0].keys())
        writer.writeheader()
        for scene in scenes:
            for lib in ("treen", "kit"):
                group = [r for r in rows if r["scene"] == scene and r["library"] == lib]
                writer.writerow({
                    k: statistics.median(r[k] for r in group) if type(v) in (float, int) else v
                    for k, v in group[0].items()
                })


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cases", nargs="*", help="default to all cases")
    parser.add_argument("--kind", choices=["cpu", "heap", "cold", "native"], default="cpu")
    parser.add_argument("--reps", type=int, default=7)
    parser.add_argument("--out", type=Path, default=HERE / "results" / time.strftime("tabs-%Y%m%d-%H%M%S"))
    args = parser.parse_args()
    if args.reps < 1:
        parser.error("--reps must be positive")
    args.out.mkdir(exist_ok=True, parents=True)
    print(f"Saving results to {args.out}", flush=True)
    compare(args.kind, args.cases, args.reps, args.out)
