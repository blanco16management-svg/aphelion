#!/usr/bin/env python3
"""pack.py <folder with ads.json, trackers.json, hide.json, hosts.txt> <out folder> [YYYY-MM-DD]
Packs new block lists for the website. The iPhone app reads version.json, and takes the files it names if that day is later than its own.
The day is part of every file's name, so a new version.json never points to old files."""
import datetime, hashlib, json, pathlib, sys, zlib

src, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
day = sys.argv[3] if len(sys.argv) > 3 else datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%d')
datetime.date.fromisoformat(day)
out.mkdir(parents=True, exist_ok=True)
files = {}
for name in ['ads.json', 'trackers.json', 'hide.json', 'hosts.txt']:
    raw = (src / name).read_bytes()
    if name.endswith('.json'):
        assert len(json.loads(raw)) > 1000, f'{name} is too short'
    z = zlib.compressobj(9, zlib.DEFLATED, -15)
    packed = z.compress(raw) + z.flush()
    file = f'{name.split(".")[0]}-{day}.z'
    (out / file).write_bytes(packed)
    files[name] = {'file': file, 'sha256': hashlib.sha256(packed).hexdigest(), 'size': len(raw)}
    print(f'{file}: {len(packed) // 1024} KB')
(out / 'version.json').write_text(json.dumps({'version': day, 'files': files}, indent=1))
