"""The slowest units of a cargo --timings page, and the yajna crates' own.

usage: python3 -I units.py <cargo-timing.html>
"""
import json, re, sys

html = open(sys.argv[1]).read()
data = json.loads(re.search(r"const UNIT_DATA = (\[.*?\]);", html, re.S).group(1))
units = sorted(data, key=lambda u: -u["duration"])
for u in units[:12]:
    print(f"unit\t{u['name']} {u.get('target', '').strip()}\t{u['duration']:.1f}")
for u in data:
    if u["name"].startswith("yajna"):
        print(f"ours\t{u['name']} {u.get('target', '').strip()}\t{u['duration']:.1f}")
