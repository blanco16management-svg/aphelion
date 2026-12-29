#!/usr/bin/env python3
"""Writes App/Resources/libraries.txt: every library inside the Tor part, its authors' notice and its license text. Run it after tor/Cargo.lock changes.
Where a library lets you choose, MIT is used if it is one of the choices."""
import json, pathlib, re, subprocess, sys
ios = pathlib.Path(__file__).resolve().parent.parent
m = json.loads(subprocess.run(["cargo", "metadata", "--offline", "--locked", "--format-version", "1", "--filter-platform", "aarch64-apple-ios"], cwd=ios / "tor", capture_output=True, check=True, text=True).stdout)
nodes = {n["id"]: n for n in m["resolve"]["nodes"]}; root = m["resolve"]["root"]
# Only what ends up in the app: not what builds or tests it.
seen, todo = set(), [root]
while todo:
    i = todo.pop()
    if i in seen: continue
    seen.add(i); todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
names, texts, missing = [], {}, []
for p in sorted((p for p in m["packages"] if p["id"] in seen and p["source"]), key=lambda p: (p["name"], p["version"])):
    folder = pathlib.Path(p["manifest_path"]).parent; label = f"{p['name']} {p['version']}"; lic = (p["license"] or "see below").replace("/", " OR ") if p["license"] else "see below"
    names.append(f"{label} ({re.sub(' +', ' ', lic)})" + (f"\n    {p['repository']}" if "MPL" in lic else ""))
    files = [f for f in sorted(folder.iterdir()) if f.is_file() and re.match(r"(?i)(un)?(licen[cs]e|copying|notice|copyright)", f.name)]
    if re.search(r"\bMIT\b", lic) and " AND " not in lic:
        mit = [f for f in files if "mit" in f.name.lower()] or [f for f in files if "apache" not in f.name.lower() and "Permission is hereby granted" in f.read_text(errors="replace")]
        files = mit + [f for f in files if re.match(r"(?i)notice|copyright", f.name)] if mit else files
    if not files: missing.append((label, lic, ", ".join(p["authors"]))); continue
    for f in files:
        t = "\n".join(l.rstrip() for l in f.read_text(errors="replace").replace("\r", "").strip().split("\n")); key = re.sub(r"\s+", " ", t); texts.setdefault(key, (t, []))[1].append(label)
out = ["Aphelion uses Arti, Tor written in Rust, for private tabs. Arti and the libraries it needs are the work of many people. Thank you.", "", *names, ""]
if missing: out += ["These come without a license file of their own. They are used under the license they name, and the text of each of those is further down.", "", *[f"{a} ({b}){': ' + c if c else ''}" for a, b, c in missing], ""]
for t, who in sorted(texts.values(), key=lambda x: x[1][0]): out += ["", "For " + ", ".join(dict.fromkeys(who)) + ":", "", t, ""]
f = ios / "App/Resources/libraries.txt"; f.write_text("\n".join(out)); print(len(names), "libraries,", len(texts), "texts,", len(missing), "without a file,", f.stat().st_size // 1024, "KB"); print([x[:2] for x in missing])
print({w: sum(w in t for t, _ in texts.values()) for w in ["Mozilla Public License", "Apache License", "Permission is hereby granted", "Redistribution and use", "UNICODE LICENSE", "CC0", "GNU GENERAL"]})
