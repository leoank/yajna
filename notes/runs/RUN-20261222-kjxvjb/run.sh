#!/usr/bin/env bash
# Who reads yajna's stdout (EXP on D7, docs/cleanup-plan.md X1): every place in the notebooks this
# machine knows, and in neusis, where its output is captured or piped. Prints file kinds and the
# command read, not the lines, since some of these repos are private.
set -euo pipefail
out=${YAJNA_RUN_DIR:-$(dirname "$0")}
python3 - > "$out/consumers.tsv" <<'PY'
import re, subprocess
from collections import Counter
repos = [l.split() for l in subprocess.run(["yajna", "repos"], capture_output=True, text=True).stdout.splitlines()]
# `$(yajna …)`, backticks, `yajna … | x`, `yajna … > file`, and a program that spawns the binary
SHELL = [("captured", r"\$\(\s*(?:[A-Z_]+=\S+ )*yajna\s+([^)|]*)(\|[^)]*)?\)"), ("piped", r"(?:^|[;&]\s*|\$ )yajna\s+([^|`\n]*)\|\s*(tail|head|grep|awk|sed|cut|jq|wc|xargs|tee|sort|python3?|while)\b")]
SPAWN = r"""(?:Command::new\(|vim\.system\(|spawn\(|run\(\[|execFile\w*\()\s*["'{\[]*\s*["']?yajna["']"""
seen = Counter()
for r in repos:
    if r[1] == "missing":
        continue
    files = subprocess.run(["git", "-C", r[2], "ls-files", "-z"], capture_output=True, text=True).stdout.split("\0")
    for f in files:
        if not re.search(r"\.(md|sh|py|lua|nix|rs|ts|tsx|js|toml|yml|yaml)$|justfile$|Makefile$", f) or "/dist/" in f or f.startswith("tools/yajna/"):
            continue
        try:
            text = open(f"{r[2]}/{f}").read()
        except (OSError, UnicodeDecodeError):
            continue
        kind = ("skill" if "skills/" in f else "run script" if re.search(r"runs/.*\.(sh|py)$", f) else
                "page" if f.startswith("notes/") else "docs" if f.endswith(".md") else "code")
        for how, rx in SHELL:
            for m in re.finditer(rx, text, re.M):
                cmd = " ".join(w for w in re.sub(r"--root \S+", "", m[1]).split()[:2] if re.match(r"[a-z]", w))
                seen[(r[0], kind, how, cmd, (m[2] or "").strip()[:20])] += 1
        for m in re.finditer(SPAWN, text):
            seen[(r[0], kind, "spawned", "", "")] += 1
print("notebook", "where", "how", "command", "then", "times", sep="\t")
for k, n in sorted(seen.items()):
    print(*k, n, sep="\t")
PY
column -t -s $'\t' "$out/consumers.tsv"
