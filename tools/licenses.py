#!/usr/bin/env python3
"""Writes the licences of all libraries that are in the program for this computer. The packages contain it."""
import collections, json, pathlib, re, subprocess, sys

def cargo(*args):
    return subprocess.run(["cargo", *args], check=True, capture_output=True, encoding="utf-8").stdout

host = re.search(r"^host: (.*)$", subprocess.run(["rustc", "-vV"], check=True, capture_output=True, encoding="utf-8").stdout, re.M)[1]
data = json.loads(cargo("metadata", "--format-version", "1", "--locked", "--filter-platform", host))
packages = {p["id"]: p for p in data["packages"]}
nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
# What the program itself needs, without the tools that only build it.
used, todo = set(), [data["resolve"]["root"]]
while todo:
    i = todo.pop()
    if i not in used:
        used.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
used.remove(data["resolve"]["root"])

wanted = re.compile(r"^(LICEN[SC]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)", re.I)
texts, listed = collections.defaultdict(list), []
for p in sorted((packages[i] for i in used), key=lambda p: (p["name"], p["version"])):
    name = f'{p["name"]} {p["version"]}'
    slint = "Slint-Royalty-free" in (p["license"] or "")
    listed.append(f'{name}: {"Slint Royalty-free 2.0" if slint else p["license"] or "see below"}, {p["repository"] or ""}')
    folder = pathlib.Path(p["manifest_path"]).parent
    # Also of the C++ code that some of them bring along.
    for f in sorted(f for f in folder.rglob("*") if f.is_file() and wanted.match(f.name)):
        # Slint can be used under one of three.
        if slint and "Royalty-free" not in f.name:
            continue
        text = f.read_text(encoding="utf-8", errors="replace").strip()
        inside = f.relative_to(folder).parent.as_posix()
        who = name if inside in (".", "LICENSES") else f"{name}, {inside}"
        if text and who not in texts[text]:
            texts[text].append(who)
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("Jimaku contains these libraries. Where there is a choice of licences, it uses the ones that allow this.\n")
print("\n".join(listed))
for text, who in texts.items():
    print(f'\n{"=" * 100}\n{"; ".join(who)}\n{"=" * 100}\n\n{text}')
