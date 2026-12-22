"""Refresh only the Lucide SVGs and license from a verified release archive."""

import argparse
import hashlib
import io
from pathlib import Path
import re
import tarfile


VERSION = "1.73.0"
SHA256 = "bb6e2f0e016b28cdf5e6eb486ee13e7c833896838f5a48323b0df03e76756b5c"
ICONS = Path(__file__).resolve().parent / "icons"
COMPONENT_ICONS = {
    ICONS / "sort-ascending.svg",
    ICONS / "sort-descending.svg",
    ICONS / "window-close.svg",
    ICONS / "window-maximize.svg",
    ICONS / "window-minimize.svg",
    ICONS / "window-restore.svg",
}


def normalize(svg):
    header, body = svg.split(b">", 1)
    if not header.startswith(b"<svg") or header.count(b'stroke-width="2"') != 1:
        raise ValueError("Unexpected Lucide SVG header")
    header = b" ".join(header.split()).replace(b'stroke-width="2"', b'stroke-width="1.6"')
    return header + b">" + body


def read_release(archive):
    data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != SHA256:
        raise SystemExit(f"Expected the Lucide {VERSION} archive, SHA-256 {SHA256}")
    root = f"lucide-{VERSION}/"
    files = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as release:
        for entry in release:
            if not entry.isfile() or not entry.name.startswith(root):
                continue
            name = entry.name[len(root):]
            if name == "LICENSE":
                files[ICONS / "LICENSE-LUCIDE"] = release.extractfile(entry).read()
            elif name.startswith("icons/") and name.endswith(".svg"):
                if not re.fullmatch(r"icons/[a-z][a-z0-9-]*\.svg", name):
                    raise ValueError(f"Unexpected SVG path: {name}")
                files[ICONS / Path(name).name] = normalize(release.extractfile(entry).read())
    if ICONS / "LICENSE-LUCIDE" not in files or len(files) < 2:
        raise ValueError("Missing Lucide license or icons")
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--check", action="store_true", help="Report differences without writing")
    args = parser.parse_args()
    files = read_release(args.archive)
    existing = set(ICONS.glob("*.svg"))
    for reason, paths in (
        ("Lucide conflicts with component icons", COMPONENT_ICONS & files.keys()),
        ("Missing component icons", COMPONENT_ICONS - existing),
    ):
        if paths:
            raise SystemExit(f"{reason}:\n" + "\n".join(sorted(p.name for p in paths)))

    # Local additions and files retired by Lucide are outside the archive's write set.
    local = existing - files.keys() - COMPONENT_ICONS
    if local:
        print("Leaving local SVGs untouched:", ", ".join(sorted(p.name for p in local)))

    changed = [p for p, data in files.items() if not p.exists() or p.read_bytes() != data]
    if args.check:
        if changed:
            raise SystemExit("Lucide files out of sync:\n" + "\n".join(sorted(p.name for p in changed)))
    else:
        for path in changed:
            path.write_bytes(files[path])
    print(f"Lucide {VERSION}: {len(files) - 1} SVGs and LICENSE-LUCIDE")


if __name__ == "__main__":
    main()
