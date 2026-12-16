"""A synthetic project notebook of about N pages, seeded: experiments of four runs each,
filled so `yajna validate` passes, a log line per run spread over days, one commit.

usage: python3 -I gen.py <dir> <pages> [seed]   (<dir> made by `yajna init project`)
"""
import os, random, subprocess, sys
from datetime import date, timedelta

root, n = sys.argv[1], int(sys.argv[2])
rng = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 7)
notes = os.path.join(root, "notes")
B36 = "0123456789abcdefghijklmnopqrstuvwxyz"
WORDS = ("cell sample buffer assay gradient column protocol kinase lysate signal noise batch "
         "plate primer yield sweep model loss epoch seed kernel cache index page commit").split()

def sentence(k=14):
    return " ".join(rng.choice(WORDS) for _ in range(k)).capitalize() + "."

def para(s=4):
    return " ".join(sentence() for _ in range(s))

seen = set()
def ident(prefix, d):
    while True:
        s = "".join(rng.choice(B36) for _ in range(6))
        if s not in seen:
            seen.add(s)
            return f"{prefix}-{d:%Y%m%d}-{s}"

start = date(2020, 1, 1)
exps = max(1, n // 5)
log = {}
listed = []
os.makedirs(f"{notes}/experiments", exist_ok=True)
os.makedirs(f"{notes}/runs", exist_ok=True)
prev = None
for i in range(exps):
    d = start + timedelta(days=i // 4)
    eid = ident("EXP", d)
    link = f"\n\nFollows [[{prev}]]." if prev else ""
    runs = [ident("RUN", d) for _ in range(4)]
    run_lines = "\n".join(f"- [[{r}]] {sentence(8)}" for r in runs)
    open(f"{notes}/experiments/{eid}-e{i}.md", "w").write(f"""---
id: {eid}
type: experiment
schema_version: 1
title: Experiment {i} {sentence(6)}
project: PRJ-0001
status: concluded
outcome: positive
influenced_by: []
created: {d}
author: ank
protocols: []
materials: []
tags: [t{i % 50}]
---

## Question
{para()}{link}

## Hypothesis and predictions
{para()}

## Plan
1. {sentence()}
2. {sentence()}

## Success criteria
{sentence()}

## Runs
{run_lines}

## Conclusion
{para(2)}
""")
    for r in runs:
        open(f"{notes}/runs/{r}.md", "w").write(f"""---
id: {r}
type: run
schema_version: 1
kind: bench
project: PRJ-0001
experiment: {eid}
protocols: []
status: done
created: {d}
author: ank
---

## Notes
{para(3)}

## Checklist
- [x] {sentence(5)}
- [ ] {sentence(5)}
""")
        log.setdefault(d, []).append(f"- {10 + len(log.get(d, [])) % 12:02d}:{rng.randrange(60):02d} ran [[{r}]] for [[{eid}]]: {sentence(10)}")
    prev = eid
    listed.append(f"- [[{eid}]] experiment {i}")
listed.append(None)
readme = f"{notes}/README.md"
open(readme, "a").write("\n" + "\n".join(listed[:-1]) + "\n")
for d, lines in log.items():
    os.makedirs(f"{notes}/log/{d.year}", exist_ok=True)
    open(f"{notes}/log/{d.year}/{d}.ank.md", "a").write("\n".join(sorted(lines)) + "\n")
subprocess.run(["git", "-C", root, "add", "-A"], check=True)
subprocess.run(["git", "-C", root, "-c", "user.name=bench", "-c", "user.email=bench@example.invalid",
                "commit", "-qm", f"{n} pages"], check=True)
print(f"{exps} experiments, {exps * 4} runs, {len(log)} log files")
