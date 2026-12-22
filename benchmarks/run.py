"""Build independent GPUI apps and compare matching scenes on the primary display."""

import argparse
import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
TARGET = ROOT / "target"
ZED_REV = "ea378e1a69fad0984c8507b5dfa1f3e126348d6c"
# Git tree after applying zed/gpui.patch to ZED_REV.
ZED_TREE = "ff257640606eccacab43626578e6daedb5078fd0"
ZED_URL = "https://github.com/zed-industries/zed.git"
ATTEMPTS = 3
TOLERANCE = 0.05
LOAD_SHARE = 0.6


def prepare_zed():
    """Patch a private, pinned checkout. Never change the source repository."""
    dest = TARGET / f"zed-{ZED_REV[:7]}"
    patch = HERE / "zed/gpui.patch"
    if not dest.exists():
        TARGET.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
            repo = Path(tmp) / "zed"
            subprocess.run(["git", "init", "-q", repo], check=True)
            source = os.environ.get("ZED_SOURCE", ZED_URL)
            if Path(source).is_dir():
                source = str(Path(source).resolve())
            git = ["git", "-C", repo]
            subprocess.run([*git, "fetch", "--depth=1", "--no-tags", source, ZED_REV], check=True)
            subprocess.run([*git, "checkout", "--quiet", "--detach", ZED_REV], check=True)
            subprocess.run([*git, "apply", "--index", patch], check=True)
            repo.rename(dest)

    git = ["git", "-C", dest]
    tree = subprocess.check_output([*git, "write-tree"], text=True).strip()
    if tree != ZED_TREE or subprocess.run([*git, "diff", "--quiet"]).returncode:
        sys.exit(f"Unexpected Zed sources in {dest}. Move the directory aside and retry.")


def build(lib):
    manifest = HERE / "Cargo.toml"
    flags = []
    if lib == "zed":
        prepare_zed()
        manifest = HERE / "zed/Cargo.toml"
    elif lib == "treen":
        flags = ["--features", "window"]
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--manifest-path", manifest,
         "--target-dir", TARGET, "-p", f"{lib}-bench", *flags],
        cwd=ROOT, check=True,
    )
    ext = ".exe" if os.name == "nt" else ""
    return TARGET / "release" / f"bench-{lib}{ext}"


def catalog(binary):
    lines = subprocess.check_output([binary, "--list"], text=True, cwd=ROOT).splitlines()
    return dict(line.split() for line in lines)


def measure(binary, scene, startup=False):
    args = [binary, scene]
    if startup:
        args.append("startup")
    try:
        stdout = subprocess.check_output(args, cwd=ROOT, timeout=90, text=True)
        record = json.loads(stdout.strip().splitlines()[-1])
    except subprocess.TimeoutExpired:
        sys.exit(f"{binary.name} {scene} timed out. Unlock the display and keep the window visible.")
    except (ValueError, IndexError):
        sys.exit(f"{binary.name} {scene} produced no usable measurement.")
    if record["scene"] != scene:
        sys.exit(f"{binary} reported the wrong scene for {scene}")
    if not startup and (record["frames"] != 600 or record["draws"] < 600 or record["draw_p50_us"] <= 0):
        sys.exit(f"Incomplete measurement from {binary} for {scene}: {record}")
    return record


def calibrate(binaries):
    for _ in range(ATTEMPTS):
        periods = []
        for binary in binaries:
            print(f"Calibrating {binary.name}", flush=True)
            periods.append(measure(binary, "minimal")["interval_p50_us"])
        period = statistics.median(periods)
        if period > 0 and all(abs(p - period) <= period * TOLERANCE for p in periods):
            return round(period)
        print(f"Unstable frame intervals {periods}, recalibrating", file=sys.stderr)
        time.sleep(3)
    sys.exit("Keep the primary display unobstructed and its refresh rate stable, then retry.")


def valid(record, period):
    interval = record["interval_p50_us"]
    if interval < period * (1 - TOLERANCE):
        return False
    # A heavy scene can miss a refresh period on its own. Keep those slow frames.
    return interval <= period * (1 + TOLERANCE) or record["draw_p50_us"] >= period * LOAD_SHARE


def save(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


def rounds(scenes, count):
    """Rotate the first library between rounds and adjacent scenes."""
    for rep in range(count):
        for index, (scene, spec) in enumerate(scenes.items()):
            libs = spec["libs"]
            first = (rep + index) % len(libs)
            for lib in libs[first:] + libs[:first]:
                yield rep, scene, lib


def run(out, binaries, scenes, reps, startup):
    participants = {lib for scene in scenes.values() for lib in scene["libs"]}
    period = calibrate([binary for lib, binary in binaries.items() if lib in participants])
    print(f"Display period {period} µs, saving to {out}", flush=True)
    config = {
        "period_us": period, "libs": list(binaries), "scenes": scenes, "reps": reps, "startup": startup,
        "max_attempts": ATTEMPTS, "p50_tolerance": TOLERANCE, "load_share": LOAD_SHARE,
    }
    data = {"config": config, "runs": []}
    first_frames = {name: spec for name, spec in scenes.items() if name in ("minimal", "form")}
    for kind, selected, count in (("startup", first_frames, startup), ("frames", scenes, reps)):
        for rep, scene, lib in rounds(selected, count):
            for attempt in range(ATTEMPTS):
                result = measure(binaries[lib], scene, kind == "startup")
                ok = kind == "startup" or valid(result, period)
                result.update(lib=lib, kind=kind, rep=rep, attempt=attempt, valid=ok)
                data["runs"].append(result)
                save(out / "raw.json", data)
                if kind == "startup":
                    value = f"{result['first_frame_ms']:.2f} ms"
                else:
                    value = f"p50 {result['draw_p50_us']:.1f} µs"
                print(f"{rep + 1}/{count} {scene} {lib} {value}" + ("" if ok else " excluded"), flush=True)
                time.sleep(0.5 if ok else 3)
                if ok:
                    break
            else:
                sys.exit(f"No valid run for {scene} on {lib}. Partial data in {out}.")
    return data


def median(rows, key):
    return round(statistics.median(r[key] for r in rows), 1) if rows else None


def report(out, data):
    config, raw = data["config"], data["runs"]
    # Results from the original two-library runner only stored the scene names in the runs.
    libs = config.get("libs", ["treen", "kit"])
    scenes = config.get("scenes") or {
        r["scene"]: {"group": None, "libs": libs} for r in raw if r["kind"] == "frames"
    }
    summary = {}
    lines = [
        f"Median of valid runs, display period {config['period_us']} µs.", "",
        "| Scene | Library | Draw p50 / p95 / p99 (µs) | Interval p95 (ms) | First frame (ms) "
        "| Runs (excluded) | Treen faster (paired) |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for scene, spec in scenes.items():
        summary[scene] = entry = {"group": spec["group"]}
        baseline = {}
        for lib in libs:
            if lib not in spec["libs"]:
                lines.append(f"| {scene} | {lib} | unavailable | — | — | — | — |")
                continue
            rows = [r for r in raw if r["scene"] == scene and r["lib"] == lib]
            frames = [r for r in rows if r["kind"] == "frames"]
            good = [r for r in frames if r["valid"]]
            starts = [r for r in rows if r["kind"] == "startup"]
            timings = {r["rep"]: r["draw_p50_us"] for r in good}
            keys = ("draw_p50_us", "draw_p95_us", "draw_p99_us", "interval_p95_us")
            metrics = {key: median(good, key) for key in keys}
            metrics.update(
                runs=len(good), excluded=len(frames) - len(good), first_frame_ms=median(starts, "first_frame_ms")
            )
            entry[lib] = metrics
            wins = "—"
            if lib == "treen":
                baseline = timings
            else:
                pairs = baseline.keys() & timings.keys()
                faster = sum(baseline[i] < timings[i] for i in pairs)
                metrics["treen_faster"] = [faster, len(pairs)]
                wins = f"{faster}/{len(pairs)}" if pairs else "—"
            draw = " / ".join(str(metrics[f"draw_p{p}_us"]) for p in (50, 95, 99)) if good else "—"
            interval = f"{metrics['interval_p95_us'] / 1000:.1f}" if good else "—"
            first = metrics["first_frame_ms"] if starts else "—"
            lines.append(f"| {scene} | {lib} | {draw} | {interval} | {first} "
                         f"| {len(good)} ({metrics['excluded']}) | {wins} |")
    save(out / "summary.json", {"config": config, "scenes": summary})
    table = "\n".join(lines) + "\n"
    (out / "table.md").write_text(table, encoding="utf-8")
    print(table)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scenes", nargs="*", help="scene names, defaults to all")
    libraries = parser.add_mutually_exclusive_group()
    libraries.add_argument("--zed", action="store_true", help="include the pinned Zed UI where available")
    libraries.add_argument("--treen-only", action="store_true", help="skip all other libraries")
    parser.add_argument("--list", action="store_true", help="build and list supported scenes without opening windows")
    parser.add_argument("--reps", type=int, default=5, help="rounds per scene")
    parser.add_argument("--startup", type=int, help="first-frame runs for minimal and form (default 10 for a full run)")
    parser.add_argument("--out", type=Path, help="output directory, defaults to a new timestamped directory")
    parser.add_argument("--summarize", action="store_true", help="regenerate reports from --out DIR/raw.json only")
    opts = parser.parse_args()
    if opts.summarize:
        if not opts.out or not (opts.out / "raw.json").is_file():
            parser.error("--summarize needs --out DIR with raw.json")
        report(opts.out, json.loads((opts.out / "raw.json").read_text(encoding="utf-8")))
        return
    if opts.reps < 1 or (opts.startup is not None and opts.startup < 0):
        parser.error("--reps must be positive and --startup must be nonnegative")
    libs = ["treen"] if opts.treen_only else ["treen", "kit"]
    if opts.zed:
        libs.append("zed")
    binaries = {lib: build(lib) for lib in libs}
    catalogs = {lib: catalog(binary) for lib, binary in binaries.items()}
    names = opts.scenes or catalogs["treen"]
    unknown = set(names) - catalogs["treen"].keys()
    if unknown:
        parser.error(f"Unknown scenes {sorted(unknown)}. See --list.")
    scenes = {}
    for name in names:
        supported = [lib for lib in libs if name in catalogs[lib]]
        scenes[name] = {"group": catalogs["treen"][name], "libs": supported}
        print(f"{name:18} {' '.join(supported)}", flush=True)
    if opts.list:
        return
    out = opts.out or HERE / "results" / time.strftime("%Y%m%d-%H%M%S")
    if (out / "raw.json").exists():
        parser.error(f"Results already exist in {out}. Choose another --out directory.")
    out.mkdir(parents=True, exist_ok=True)
    startup = opts.startup if opts.startup is not None else (0 if opts.scenes else 10)
    report(out, run(out, binaries, scenes, opts.reps, startup))


if __name__ == "__main__":
    try:
        main()
    except (OSError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
