"""A git fast-import stream of N commits on main, each changing one of 2000 files under src/,
a commit a minute from 2010 on: a long code history for a project notebook to sit on.

usage: python3 -I history.py <commits> | git fast-import --quiet
"""
import sys

n = int(sys.argv[1])
w = sys.stdout.write
t0 = 1262304000
for k in range(1, n + 1):
    data = f"change {k}\n"
    msg = f"commit {k}\n"
    w(f"commit refs/heads/main\nmark :{k}\ncommitter bench <bench@example.invalid> {t0 + 60 * k} +0000\n")
    w(f"data {len(msg)}\n{msg}")
    if k > 1:
        w(f"from :{k - 1}\n")
    w(f"M 100644 inline src/f{k % 2000}.c\ndata {len(data)}\n{data}\n")
