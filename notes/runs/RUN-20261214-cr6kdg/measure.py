"""Measure since..until ranges, the page rule and per-file interleaving against labels."""
import argparse, json, re, subprocess

def git(*a):
    return subprocess.run(["git", *a], check=True, capture_output=True, text=True).stdout

ap = argparse.ArgumentParser()
ap.add_argument("--labels"); ap.add_argument("--end"); ap.add_argument("--since")
o = ap.parse_args()

full = lambda s: git("rev-parse", s).strip()
labels = {}
for line in open(o.labels):
    if line.startswith("#") or not line.strip():
        continue
    sha, ph = line.split()
    labels[full(sha)] = set() if ph == "-" else set(ph.split(","))

# window commits, oldest first, with their files
order = git("log", "--reverse", "--no-merges", f"--since={o.since}", "--format=%H", o.end).split()
assert set(order) == set(labels), "labels and window differ"
pos = {c: i for i, c in enumerate(order)}
files = {c: set(git("show", "--format=", "--name-only", c).split()) for c in order}

pages = [p for p in git("ls-tree", "-r", "--name-only", o.end, "notes/phases/").split() if p.endswith(".md")]
def page_of(short):
    [p] = [p for p in pages if re.search(rf"PHS-\d+-\w*{short}-", p)]
    return p
def field(text, k):
    m = re.search(rf"^{k}:\s*(\S+)", text, re.M)
    return None if not m or m.group(1) in ("null", "~") else m.group(1)

phases = sorted({p for s in labels.values() for p in s})
any_page = lambda c: any(f.startswith("notes/phases/") for f in files[c])

def pr(got, want):
    hit = len(got & want)
    return (round(hit / len(got), 2) if got else None, round(hit / len(want), 2) if want else None)

rows, res = [], {"phases": {}}
for p in phases:
    page = page_of(p)
    text = git("show", f"{o.end}:{page}")
    want = {c for c, s in labels.items() if p in s}
    r = {"page": page.split("/")[-1][:40], "labelled": len(want)}
    since, until = field(text, "since"), field(text, "until")
    if since and until and since in pos.keys() | {full(since)} and full(since) in pos:
        rng = set(git("rev-list", "--no-merges", f"{since}..{until}").split()) & set(order)
        r["range"] = dict(zip(("precision", "recall"), pr(rng, want)), size=len(rng),
                          others=len(rng - want), missed=len(want - rng))
    touch = {c for c in order if page in files[c]}
    r["touch"] = dict(zip(("precision", "recall"), pr(touch, want)))
    # rule B: a commit changing the page, and the commits just before it back to the
    # previous commit that changed any phase page
    b = set()
    for c in touch:
        b.add(c)
        i = pos[c] - 1
        while i >= 0 and not any_page(order[i]):
            b.add(order[i]); i -= 1
    r["touch_and_before"] = dict(zip(("precision", "recall"), pr(b, want)))
    # interleaving per file
    clean = inter = clean_code = inter_code = 0
    for f in set().union(*(files[c] for c in want)):
        mine = sorted(pos[c] for c in want if f in files[c])
        between = [order[i] for i in range(mine[0] + 1, mine[-1]) if f in files[order[i]] and order[i] not in want]
        code = not f.startswith("notes/")
        if between:
            inter += 1; inter_code += code
        else:
            clean += 1; clean_code += code
    r["files"] = dict(clean=clean, interleaved=inter, clean_code=clean_code, interleaved_code=inter_code)
    res["phases"][p] = r

none = sum(1 for s in labels.values() if not s)
tot = lambda k: sum(r["files"][k] for r in res["phases"].values())
touch_hit = sum(round(r["touch"]["recall"] * r["labelled"]) for r in res["phases"].values())
lab = sum(r["labelled"] for r in res["phases"].values())
b_hit = sum(round((r["touch_and_before"]["recall"] or 0) * r["labelled"]) for r in res["phases"].values())
summary = {
    "commits": len(order), "no_phase": none, "no_phase_share": round(none / len(order), 2),
    "phase_commit_pairs": lab,
    "touch_recall": round(touch_hit / lab, 2), "touch_and_before_recall": round(b_hit / lab, 2),
    "files_clean_share": round(tot("clean") / (tot("clean") + tot("interleaved")), 2),
    "code_files_clean_share": round(tot("clean_code") / max(1, tot("clean_code") + tot("interleaved_code")), 2),
    "ranges": {p: r["range"] for p, r in res["phases"].items() if "range" in r},
}
for p, r in res["phases"].items():
    print(p, json.dumps(r))
print("===RESULT===", json.dumps(summary))
