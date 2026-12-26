#!/usr/bin/env python3
"""Writes the licences of the libraries that are built into write-app, for the packages.

usage: licences.py <file to write>

Every library is named with its version, its authors and its licence. A text that several of them share is written once.
"""
import json
import pathlib
import subprocess
import sys

NAMES = ("license", "licence", "copying", "copyright", "notice", "unlicense")
# What is in here is not built into the program.
APART = {"tests", "test", "examples", "benches", "fuzz", "target"}
# Most libraries say "MIT OR Apache-2.0" and leave the files in the folder above, which is not part of what is
# published. These are the texts to go by then, from `anyhow`, which does come with them.
COMMON = {"MIT": "LICENSE-MIT", "Apache-2.0": "LICENSE-APACHE"}
# For the others that come without one: `<name of the library>.txt`, copied from where the library is made.
COPIED = pathlib.Path(__file__).parent / "licences"


def cargo(*args):
    return subprocess.run(["cargo", *args, "--locked"], check=True, capture_output=True, text=True).stdout


def texts(folder):
    found = []
    for file in sorted(folder.rglob("*")):
        inside = [part.lower() for part in file.relative_to(folder).parts]
        named = inside[-1].startswith(NAMES) or any(part in ("licenses", "licences", "license") for part in inside[:-1])
        if named and file.is_file() and file.suffix not in (".rs", ".html", ".py") and not APART & set(inside[:-1]):
            found.append(file.read_text("utf-8", "replace").replace("\r\n", "\n").strip())
    return found


def main():
    about = subprocess.run(["rustc", "-vV"], check=True, capture_output=True, text=True).stdout
    target = next(line.split()[1] for line in about.splitlines() if line.startswith("host:"))
    tree = cargo("tree", "-p", "write-app", "-e", "normal", "--prefix", "none", "--target", target, "-f", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    meta = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", target))
    all_of = {(p["name"], "v" + p["version"]): p for p in meta["packages"]}
    found = [all_of[k] for k in sorted(used) if all_of[k]["source"]]
    folder = {(p["name"], p["version"]): pathlib.Path(p["manifest_path"]).parent for p in found}
    anyhow = next(f for (name, _), f in folder.items() if name == "anyhow")
    common = {licence: (anyhow / file).read_text().strip() for licence, file in COMMON.items()}
    # Two libraries that are made in one place have the licence of that place.
    beside = {}
    for p in found:
        if p["repository"]:
            beside.setdefault(p["repository"], []).extend(texts(folder[p["name"], p["version"]]))
    shared, bare = {}, []
    for p in found:
        name = f"{p['name']} {p['version']}"
        own = texts(folder[p["name"], p["version"]])
        if not own:
            copied = COPIED / f"{p['name']}.txt"
            own = [text for k, text in common.items() if k in (p["license"] or "")][:1]
            own = own or beside.get(p["repository"], [])[:1]
            own = own or ([copied.read_text("utf-8").strip()] if copied.is_file() else [])
            if not own:
                bare.append(name)
        for text in own:
            shared.setdefault(text, []).append(name)
    if bare:
        sys.exit("no licence text for: " + ", ".join(bare))
    line = "=" * 100
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        print(f"Write is built from {len(found)} libraries. Their authors and licences:\n", file=out)
        for p in found:
            by = ", ".join(a.split(" <")[0] for a in p["authors"])
            print(f"{p['name']} {p['version']}: {p['license'] or 'see below'}" + (f", by {by}" if by else ""), file=out)
        print("\nIt also has the standard library of Rust in it: MIT OR Apache-2.0, by the Rust Project Developers.", file=out)
        for text, names in shared.items():
            print(f"\n{line}\n{', '.join(names)}\n{line}\n\n{text}", file=out)


if __name__ == "__main__":
    main()
