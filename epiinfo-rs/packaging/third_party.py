#!/usr/bin/env python3
"""Write THIRD-PARTY-LICENSES.txt: every outside Rust library the programs are
built from, with its licence, and the licence texts the libraries ship
(identical texts printed once). Run from epiinfo-rs/:
    python3 packaging/third_party.py > THIRD-PARTY-LICENSES.txt
Uses `cargo metadata` (set CARGO to a different cargo if needed)."""
import collections, hashlib, json, os, subprocess, sys

cargo = os.environ.get("CARGO", "cargo")
meta = json.loads(subprocess.check_output([cargo, "metadata", "--format-version", "1", "--locked"]))
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
pkgs = {p["id"]: p for p in meta["packages"]}

# everything reachable from our own crates (normal and build dependencies)
seen, todo = set(), [i for i in meta["workspace_members"]]
while todo:
    i = todo.pop()
    if i in seen:
        continue
    seen.add(i)
    for d in nodes[i]["deps"]:
        kinds = [k["kind"] for k in d["dep_kinds"]]
        if any(k in (None, "build") for k in kinds):
            todo.append(d["pkg"])

texts = collections.OrderedDict()  # hash -> (text, [package names])
rows = []
for i in sorted(seen, key=lambda x: (pkgs[x]["name"], pkgs[x]["version"])):
    p = pkgs[i]
    if p["source"] is None:
        continue  # our own crates
    lic = p.get("license") or ("see " + p["license_file"] if p.get("license_file") else "unknown")
    rows.append(f'{p["name"]} {p["version"]} — {lic}' + (f' — {p["repository"]}' if p.get("repository") else ""))
    d = os.path.dirname(p["manifest_path"])
    for f in sorted(os.listdir(d)):
        u = f.upper()
        if u.startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")) and os.path.isfile(os.path.join(d, f)):
            t = open(os.path.join(d, f), encoding="utf-8", errors="replace").read().strip()
            h = hashlib.sha1(" ".join(t.split()).encode()).hexdigest()
            texts.setdefault(h, (t, []))[1].append(f'{p["name"]} {p["version"]} ({f})')

# UTF-8 whatever the system's default (Windows' is not), for authors' names
sys.stdout.reconfigure(encoding="utf-8")
out = sys.stdout
out.write("THIRD-PARTY LICENCES\n====================\n\n")
out.write("Epi Info Community Edition — Rust Rebuild is built from these open-source\n")
out.write("Rust libraries. Their licences and notices follow.\n\n")
out.write(f"Libraries ({len(rows)})\n" + "-" * 20 + "\n")
out.write("\n".join(rows) + "\n\n")
out.write("Licence texts\n" + "-" * 20 + "\n")
for t, who in texts.values():
    out.write("\n" + "=" * 72 + "\nUsed by: " + ", ".join(who) + "\n" + "=" * 72 + "\n\n" + t + "\n")
