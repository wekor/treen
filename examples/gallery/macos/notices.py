"""Print the notices for the Gallery's normal dependencies on both Mac architectures."""

import json
import re
import subprocess
from pathlib import Path


TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin")
SUPPLEMENTS = Path(__file__).parent / "licenses"
LICENSE_NAME = re.compile(r"license|copying|notice|unlicense|copyright", re.IGNORECASE)


def dependencies():
    # Cargo tree selects the Gallery's runtime features. Metadata locates the exact
    # downloaded sources, even when two versions of a crate occur in the tree.
    tree_args = ["cargo", "tree", "--locked", "-p", "treen-gallery", "--edges", "normal", "--prefix", "none"]
    tree_args.extend(f"--target={target}" for target in TARGETS)
    tree = subprocess.check_output(tree_args, text=True)
    metadata_args = ["cargo", "metadata", "--locked", "--format-version=1"]
    metadata_args.extend(f"--filter-platform={target}" for target in TARGETS)
    metadata = json.loads(subprocess.check_output(metadata_args))
    packages = {(p["name"], "v" + p["version"]): p for p in metadata["packages"]}
    selected = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    return [packages[key] for key in sorted(selected) if packages[key]["source"]]


def license_files(package, workspace_licenses):
    name = package["name"]
    root = Path(package["manifest_path"]).parent
    files = sorted(p for p in root.iterdir() if p.is_file() and LICENSE_NAME.match(p.name))
    if files:
        return files

    # Some published crates omit the license at their workspace root.
    key = package["repository"], package["license"]
    if key in workspace_licenses:
        return [workspace_licenses[key]]
    if name == "taffy":
        return [SUPPLEMENTS / "taffy.txt"]
    if "Apache-2.0" in re.split(r" OR |/", package["license"] or ""):
        return [Path("LICENSE-APACHE")]
    if name == "seahash":
        return [SUPPLEMENTS / "MIT.txt"]
    if name.startswith("objc2") or name in ("objc-sys", "block2"):
        return [SUPPLEMENTS / "objc2.txt", SUPPLEMENTS / "MIT.txt"]
    raise ValueError(f"Missing license text for {name} {package['version']}")


def main():
    packages = dependencies()
    workspace_licenses = {
        (p["repository"], p["license"]): Path(p["manifest_path"]).with_name("LICENSE")
        for p in packages if p["name"] in ("rust-i18n", "pulp")
    }
    texts = {}
    print("Treen Gallery\nThird-party Rust packages and notices\n")
    print("See LICENSE-LUCIDE.txt for Lucide and Feather icon notices.\n")
    for package in packages:
        name, version = package["name"], package["version"]
        numbers = []
        for path in license_files(package, workspace_licenses):
            text = path.read_text(encoding="utf-8").strip()
            numbers.append(str(texts.setdefault(text, len(texts) + 1)))
        print(f"{name} v{version}  •  {package['license']}")
        print(f"https://crates.io/crates/{name}/{version}")
        print(f"Source code  https://static.crates.io/crates/{name}/{name}-{version}.crate")
        if package["authors"]:
            print("Authors ", ", ".join(a.split("<")[0].strip() for a in package["authors"]))
        print("Texts ", ", ".join(numbers))
        print()
    for text, number in texts.items():
        print("=" * 70, f"Text {number}\n", text, "", sep="\n")


if __name__ == "__main__":
    main()
