"""D5 prototyped: a phase review's git facts from batched calls bounded by the phase's span,
remembered by object ID. Times and counts its git processes cold, from the cache, and after
one more claimed commit, and checks its answers against yajna's.

usage: python3 -I batched.py <notebook dir> <label>
Expects the notebook of RUN-20261216-c0e34y's run.sh: one phase page with `since` and
`commits`, and `yajna` on PATH. Prints a table and one ===RESULT=== line.
"""
import json, os, re, statistics, subprocess, sys, time

root, label = sys.argv[1], sys.argv[2]
page = "notes/phases/" + os.listdir(f"{root}/notes/phases")[0]
pid = os.path.basename(page)[:19]
cache_path = os.path.join(root, "..", f"batched-cache-{label}.json")
# the yajna binaries timed as the baseline, each by path: inside `nix develop`, `yajna` on
# PATH is a wrapper that runs `cargo run` (about 1.2 s a call), so it is not timed
BINS = os.environ.get("YAJNA_BINS", "yajna").split()
env = dict(os.environ, YAJNA_AUTHOR="ank")
calls = []


def git(*args, stdin=None):
    calls.append(args[0])
    r = subprocess.run(["git", "-C", root, *args], input=stdin, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(f"git {' '.join(args)}: {r.stderr}")
    return r.stdout


def frontmatter():
    text = open(os.path.join(root, page)).read()
    since = re.search(r"^since: *(\S+)", text, re.M).group(1)
    claims = re.search(r"^commits: *\[(.*)\]", text, re.M).group(1)
    return since, [c.strip() for c in claims.split(",") if c.strip()]


def diff(commits):
    """One diff-tree over the commits: the files each changed (raw) and the patch."""
    if not commits:
        return {}, {}
    out = git("diff-tree", "--stdin", "-r", "--root", "--no-renames", "--raw", "-p", "--no-abbrev",
              stdin="".join(c + "\n" for c in commits))
    files, patch, cur = {}, {}, None
    for line in out.splitlines(keepends=True):
        if re.fullmatch(r"[0-9a-f]{40}\n", line):
            cur = line.strip()
            files[cur], patch[cur] = [], []
        elif line.startswith(":") and cur:
            files[cur].append(line.rstrip("\n").split("\t", 1)[1])
        elif cur:
            patch[cur].append(line)
    return files, {c: "".join(p) for c, p in patch.items()}


def facts(cache):
    """The phase's commits newest first, the notes pages they changed, and their patch."""
    head = git("rev-parse", "HEAD").strip()
    since, claims = frontmatter()
    key = [since, claims]
    if cache and cache["key"] == key and cache["head"] == head:
        return cache, "warm"
    how = None
    if cache and cache["key"][0] == since and set(cache["key"][1]) <= set(claims):
        # HEAD moved: walk only what is new, and prove the old HEAD is still below it
        out = git("rev-list", "--topo-order", "--boundary", head, f"^{cache['head']}").split()
        new = [c for c in out if not c.startswith("-")]
        if f"-{cache['head']}" in out:
            window = new + cache["window"]
            files, patch = diff(new)
            page_commits = [c for c in new if page in files.get(c, [])] + cache["page_commits"]
            files.update(cache["files"])
            patch.update(cache["patch"])
            how = "incremental"
    if how is None:
        resolved = git("cat-file", "--batch-check", stdin="".join(f"{c}^{{commit}}\n" for c in [since, *claims]))
        full = [l.split()[0] for l in resolved.splitlines()]
        since_full, claims = full[0], full[1:]
        window = git("rev-list", "--topo-order", head, f"^{since_full}").split()
        page_commits = git("log", "--no-merges", "--format=%H", f"{since_full}..{head}", "--", page).split()
        files, patch = {}, {}
        how = "cold"
    inwin = set(window)
    claims_full = [c for c in claims if c in inwin]
    outside = [c for c in claims if c not in inwin and len(c) == 40]
    for c in outside:  # older than `since`: none in this fixture
        if subprocess.run(["git", "-C", root, "merge-base", "--is-ancestor", c, head]).returncode == 0:
            claims_full.append(c)
        calls.append("merge-base")
    want = set(claims_full) | set(page_commits)
    ordered = [c for c in window if c in want]
    missing = [c for c in ordered if c not in files]
    f2, p2 = diff(missing)
    files.update(f2)
    patch.update(p2)
    changed = sorted({f for c in ordered for f in files[c] if f.startswith("notes/")})
    return {"key": key, "head": head, "window": window, "page_commits": page_commits,
            "files": files, "patch": patch, "ordered": ordered, "changed": changed}, how


def run(cache):
    calls.clear()
    t = time.perf_counter()
    got, how = facts(cache)
    return got, how, (time.perf_counter() - t) * 1000, list(calls)


def load():
    try:
        return json.load(open(cache_path))
    except FileNotFoundError:
        return None


def save(c):
    json.dump(c, open(cache_path, "w"))


def yajna_order():
    out = subprocess.run([BINS[-1], "phase", "log", pid], cwd=root, env=env, capture_output=True, text=True).stdout
    return [l.split()[0] for l in out.splitlines() if l.strip()]


def truth_changed(ordered):
    pages = set()
    for c in ordered:
        out = subprocess.run(["git", "-C", root, "diff-tree", "--no-commit-id", "-r", "--root", "--name-only", c],
                             capture_output=True, text=True).stdout
        pages |= {f for f in out.split() if f.startswith("notes/")}
    return sorted(pages)


def baseline(binary):
    """0.54.1's inbox: median of five after a warm-up, and its git processes through a shim."""
    def once():
        t = time.perf_counter()
        subprocess.run([binary, "review", "inbox"], cwd=root, env=env, capture_output=True)
        return (time.perf_counter() - t) * 1000
    once()
    ms = statistics.median(once() for _ in range(5))
    shim = os.path.join(root, "..", f"shim-{label}")
    os.makedirs(shim, exist_ok=True)
    real = subprocess.run(["sh", "-c", "command -v git"], capture_output=True, text=True).stdout.strip()
    log = os.path.join(shim, "calls")
    open(os.path.join(shim, "git"), "w").write(f'#!/bin/sh\necho "$3" >> {log}\nexec {real} "$@"\n')
    os.chmod(os.path.join(shim, "git"), 0o755)
    subprocess.run([binary, "review", "inbox"], cwd=root, env=dict(env, PATH=shim + ":" + env["PATH"]), capture_output=True)
    kinds = {}
    for l in open(log):
        kinds[l.strip()] = kinds.get(l.strip(), 0) + 1
    os.remove(log)
    return ms, sum(kinds.values()), kinds


def row(name, ms, procs, extra=""):
    print(f"{label}\t{name}\t{ms:.1f} ms\t{procs} processes\t{extra}", flush=True)


res = {}


def measure(tag):
    for binary in BINS:
        version = subprocess.run([binary, "--version"], capture_output=True, text=True).stdout.split()[-1]
        b_ms, b_n, kinds = baseline(binary)
        row(f"{version} inbox{tag}", b_ms, b_n, " ".join(f"{k} {v}" for k, v in sorted(kinds.items(), key=lambda x: -x[1])))
        res.update({f"inbox_{version}_ms{tag}": round(b_ms, 1), f"inbox_{version}_processes{tag}": b_n})
    colds = []
    for _ in range(6):
        if os.path.exists(cache_path):
            os.remove(cache_path)
        got, how, ms, cs = run(None)
        assert how == "cold", how
        colds.append(ms)
    save(got)
    row(f"cold{tag}", statistics.median(colds[1:]), len(cs), " ".join(cs))
    warms = []
    for _ in range(5):
        _, how, ms, wc = run(load())
        assert how == "warm", how
        warms.append(ms)
    row(f"warm{tag}", statistics.median(warms), len(wc), " ".join(wc))
    order_ok = [c[:7] for c in got["ordered"]] == [c[:7] for c in yajna_order()]
    changed_ok = got["changed"] == truth_changed(got["ordered"])
    row(f"answers equal yajna's{tag}", 0, 0, f"order {order_ok}, changed pages {changed_ok}, {len(got['ordered'])} commits, {len(got['changed'])} pages")
    res.update({f"cold_ms{tag}": round(statistics.median(colds[1:]), 1), f"cold_processes{tag}": len(cs),
                f"warm_ms{tag}": round(statistics.median(warms), 2), f"warm_processes{tag}": len(wc),
                f"equal{tag}": order_ok and changed_ok})


measure("")
# one more claimed commit and its notes commit, as run.sh's steps make them
sh = lambda cmd: subprocess.run(cmd, shell=True, cwd=root, env=env, check=True, capture_output=True)
sh("echo more >> src/f7.c && git commit -qam 'code 21'")
sh(f"yajna phase claim {pid} && git add -A && git commit -qm 'notes 21'")
got, how, ms, cs = run(load())
assert how == "incremental", how
save(got)
order_ok = [c[:7] for c in got["ordered"]] == [c[:7] for c in yajna_order()]
changed_ok = got["changed"] == truth_changed(got["ordered"])
row("after one claimed commit", ms, len(cs), f"{' '.join(cs)}; order {order_ok}, changed pages {changed_ok}")
res.update({"incremental_ms": round(ms, 1), "incremental_processes": len(cs), "incremental_equal": order_ok and changed_ok})
t = time.perf_counter()
subprocess.run(["git", "-C", root, "commit-graph", "write", "--reachable", "--changed-paths"], check=True, capture_output=True)
row("commit-graph write", (time.perf_counter() - t) * 1000, 1)
measure(" (commit-graph)")
print("===RESULT===", json.dumps({"label": label, **res}))
