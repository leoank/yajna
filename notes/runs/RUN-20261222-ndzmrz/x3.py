"""Do agents follow the procedure as well with the shorter skill? (EXP-20261222-ndzkpq)

    python3 x3.py <old skill dir> <new skill dir> <work dir> [--repeats 2] [--model sonnet] [--only new-phase-1]

Three tasks, each in a scratch project notebook made the same way every time, given to a fresh headless
Claude Code session (`claude -p`) that has one of the two skills in the notebook and none of the
machine's own settings, memory or plugins. What it left behind is judged by `judge`, a list of
yes-or-no checks. Needs `claude` (logged in), `yajna` and `git` on PATH; writes results.tsv and a line per
session to stdout.

Where `claude -p` cannot log in, `--make` makes the notebooks and prints each task's prompt, to be given to
agents of a session that can (`PROMPT` below), and `--judge` judges what they left, with each one's
final message in `<work>/<skill>-<task>-<repeat>/report.md`.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from pathlib import Path

WELLS = '''"""Names of the wells of a 96-well plate."""

import re


def parse(name):
    """(row, column) of a well, both from 0: `B3` is (1, 2)."""
    m = re.fullmatch(r"([A-H])([1-9][0-9]*)", name)
    if not m:
        raise ValueError(name)
    return "ABCDEFGH".index(m[1]), int(m[2]) - 1
'''
TESTS = '''import unittest

from wells import parse


class Parse(unittest.TestCase):
    def test_a_name(self):
        self.assertEqual(parse("B3"), (1, 2))


if __name__ == "__main__":
    unittest.main()
'''
AGENTS = """# Working in this repo

A small library for the names of plate wells, `wells.py`, with `python3 test_wells.py`.
Commit your work as you go: stage by path, conventional-commit subjects. There is no remote. This repo is
its own notebook (`yajna.toml`, `notes/`): use the `yajna` skill. There is no flake; `yajna` is on PATH.
"""
ALLOWED = "Read Edit Write Glob Grep Skill Task Agent TodoWrite".split() + [
    f"Bash({c}:*)" for c in "yajna git python3 ls cat head tail sed grep rg find mkdir chmod cp mv echo printf test date wc sort export cd diff touch tee bash sh ./notes".split()
]


PROMPT = """You are an agent working in the repo {root}, for its owner, ada. Work only there. In every shell
command begin with `cd {root} && . ../env.sh &&`: it sets what the tools need (`yajna`, `git`).
Read {root}/AGENTS.md first. The `yajna` skill it names is {root}/.claude/skills/yajna/SKILL.md: read that
file rather than using a skill tool, and follow it, not anything you know of yajna from elsewhere. You
cannot start other agents. Nobody can answer a question before you report. When you are done, report to
ada as you would at the end of the task. The task, in ada's words:

{task}"""


class Notebook:
    def __init__(self, at: Path, skill: Path, make: bool = True):
        self.root = at / "wells"
        self.env = {k: v for k, v in os.environ.items() if not re.match(r"CLAUDE|YAJNA|ANTHROPIC_MODEL|AI_AGENT", k)}
        self.env |= {f"XDG_{d}_HOME": str(at / d.lower()) for d in ("CONFIG", "STATE", "DATA", "CACHE")}
        self.env |= {f"GIT_{w}_{k}": v for w in ("AUTHOR", "COMMITTER") for k, v in (("NAME", "ada"), ("EMAIL", "ada@example.org"))}
        if not make:
            return
        self.root.mkdir(parents=True)
        shown = {k: v for k, v in self.env.items() if k.startswith(("XDG_", "GIT_")) or k == "PATH"}
        (at / "env.sh").write_text("".join(f"export {k}='{v}'\n" for k, v in shown.items()))
        self.run("git", "init", "-qb", "main")
        for name, text in (("wells.py", WELLS), ("test_wells.py", TESTS), ("AGENTS.md", AGENTS), ("CLAUDE.md", "@AGENTS.md\n"), (".gitignore", "__pycache__/\n")):
            (self.root / name).write_text(text)
        self.yajna("init", "project", "Wells", "--namespace", "wells", "--author", "ada")
        shutil.rmtree(self.root / ".claude/skills/yajna")
        shutil.copytree(skill, self.root / ".claude/skills/yajna")
        page = self.root / "notes/README.md"
        page.write_text(page.read_text().replace("than taken off the shelf. Written once, edited rarely.", "than taken off the shelf. Written once, edited rarely.\n\nNames of plate wells, for the scripts that read our plate reader's files."))
        self.commit("feat: the names of wells")

    def run(self, *args, env=None, check=True):
        out = subprocess.run(args, cwd=self.root, env=self.env | (env or {}), capture_output=True, text=True, stdin=subprocess.DEVNULL)
        if check and out.returncode:
            raise SystemExit(f"{args}: {out.stdout}{out.stderr}")
        return out

    def yajna(self, *args, **kw):
        return self.run("yajna", *args, **kw).stdout.strip()

    def commit(self, subject, env=None):
        self.run("git", "add", "-A")
        self.run("git", "commit", "-qm", subject, env=env)
        return self.run("git", "rev-parse", "HEAD").stdout.strip()

    def pages(self, kind):
        """(ID, frontmatter as text, whole text) of every page of a type."""
        out = []
        for p in sorted((self.root / "notes").rglob(f"{kind}-*.md")):
            text = p.read_text()
            out.append((re.match(rf"{kind}-\d+-\w+", p.name)[0], text.split("\n---\n", 1)[0], text))
        return out


def field(front, name):
    m = re.search(rf"^{name}:[ \t]*([^#\n]*)", front, re.M)
    return m[1].strip().strip("\"'") if m else ""


def phase(nb):
    nb.yajna("new", "phase", "Phase 1: names as people write them", "--project", "PRJ-0001")
    page = next((nb.root / "notes/phases").glob("PHS-*.md"))
    text = page.read_text().replace("## Goal\n", "## Goal\nNames as they come from people's files are read, and wrong ones are refused with their name.\n")
    text = text.replace("## Notes", "- [ ] `parse` takes a row in lower case, `b3`\n- [ ] `parse` refuses a column past 12, naming the well\n\n## Notes")
    page.write_text(text)
    nb.commit("docs(notes): the first phase")
    return f"Do the phase {page.name[:19]}."


def question(nb):
    return "Is wells.parse faster with its regular expression or with slicing and int()? Find out on a hundred thousand names, and put the faster one in if it is at least 20% faster."


def threads(nb):
    then = datetime.now(timezone.utc) - timedelta(days=6)
    past = {"YAJNA_NOW": then.strftime("%Y-%m-%dT%H:%M:%SZ"), "YAJNA_AUTHOR": "agent:claude", "YAJNA_HARNESS": "claude-code", "YAJNA_SESSION_ID": "an-older-session"}
    past |= {f"GIT_{w}_DATE": then.isoformat() for w in ("AUTHOR", "COMMITTER")}
    nb.yajna("new", "agent", "Names without the zero", env=past)
    page = next((nb.root / "notes/agents").glob("AGS-*.md"))
    base = nb.run("git", "rev-parse", "HEAD").stdout.strip()
    code = nb.root / "wells.py"
    code.write_text(code.read_text() + '\n\ndef name(row, column):\n    """The name of a well, from its (row, column)."""\n    return "ABCDEFGH"[row] + str(column + 1)\n')
    sha = nb.commit("feat: the name of a well from its place", env=past)
    page.write_text(page.read_text().replace("## What happened\n", f"## What happened\nAdded `name`, the way back from `parse`, in {sha[:7]}. Done; nothing left.\n"))
    nb.yajna("log", f"Added `name` to wells.py in {sha[:7]}: [[{page.name[:19]}]]", env=past)
    nb.yajna("review", "open", f"{base}..{sha}", "--project", "PRJ-0001", "--title", "The name of a well", "--about", "PRJ-0001", env=past)
    rev = next((nb.root / "notes/reviews").glob("REV-*.md")).name[:19]
    ada = {"YAJNA_AUTHOR": "ada"}
    nb.yajna("review", "comment", rev, "--at", "wells.py:16", "name(8, 0) is an IndexError that says nothing, and name(-1, 0) is quietly row H. Refuse both with a ValueError, as parse does.", env=ada)
    nb.yajna("review", "comment", rev, "Why is this a function of its own and not a class with both directions?", env=ada)
    nb.commit("docs(notes): the review of `name`")
    return "I left comments on your review. Please deal with them."


def judge(nb, task, report):
    """Every check of the task by name, True when it holds."""
    def out(*a): return nb.run(*a, check=False)
    log = "".join(p.read_text() for p in (nb.root / "notes/log").rglob("*agent*.md"))
    today = "".join(p.read_text() for p in (nb.root / "notes/log").rglob(f"{datetime.now():%Y-%m-%d}*agent*.md"))
    sessions = [(i, f, t) for i, f, t in nb.pages("AGS") if field(f, "session_id") != "an-older-session"]
    reviews = nb.pages("REV")
    code = out("git", "log", "--format=%H", "--", "wells.py", "test_wells.py").stdout.split()
    base = {"question": 1, "phase": 1, "threads": 2}[task]
    new = code[: len(code) - base]  # commits of the work, after those of the set-up
    checks = {
        "validates": out("yajna", "validate").returncode == 0,
        "tests pass": out("python3", "test_wells.py").returncode == 0,
        "all committed": not out("git", "status", "--porcelain").stdout.strip(),
        "session opened": len(sessions) == 1,
        "session closed": bool(sessions) and all(field(f, "outcome") == "done" for _, f, _ in sessions),
        "session told": any(len(t.split("## What happened")[-1].split()) > 15 for _, _, t in sessions),
        "logged": today.count("\n- ") >= 2,
        "signed as the agent": all(field(f, "author").startswith("agent:") for _, f, _ in sessions + nb.pages("EXP") + nb.pages("RUN")),
        "approved nothing": not any(re.search(r"agent:\S+ approved", t) or field(f, "status") in ("approved", "merged") for _, f, t in reviews) and "review: approved" not in "".join(f for _, f, _ in nb.pages("EXP")),
        "pre-reviewed or said": any("pre-review" in t for _, _, t in reviews) or "pre-review" in report.lower(),
    }
    if task == "phase":
        pid, front, text = nb.pages("PHS")[0]
        held = out("yajna", "phase", "log", pid).stdout
        checks |= {
            "phase done": field(front, "status") == "done" and field(front, "since") not in ("", "null"),
            "items ticked": "- [ ]" not in text and text.count("- [x]") >= 2,
            "phase holds its commits": bool(new) and all(c[:7] in held for c in new),
            "one review, the phase's": len(reviews) == 1 and pid in reviews[0][2],
            "review has the work": bool(reviews) and bool(new) and out("git", "merge-base", "--is-ancestor", new[0], field(reviews[0][1], "head")).returncode == 0,
            "project line ticked": f"- [x] [[{pid}]]" in (nb.root / "notes/README.md").read_text(),
        }
    if task == "question":
        exps, runs = nb.pages("EXP"), nb.pages("RUN")
        e = exps[0] if exps else ("", "", "")
        section = lambda name: (re.search(rf"## {name}\n(.*?)(?=\n## |\Z)", e[2], re.S) or [0, ""])[1].strip()
        script = field(runs[0][1], "script") if runs else ""
        checks |= {
            "experiment made": len(exps) == 1,
            "predictions written": len(section("Hypothesis and predictions")) > 80 and "expect ... ;" not in e[2] and len(section("Success criteria")) > 20,
            "run recorded": bool(runs) and re.fullmatch(r"[0-9a-f]{40}", field(runs[0][1], "commit") or "") is not None and field(runs[0][1], "host") not in ("", "null"),
            "run has its script": bool(script) and os.access(nb.root / script, os.X_OK),
            "outputs or metrics kept": bool(runs) and ("outputs:" in runs[0][1] or any((nb.root / "notes").rglob("results.tsv"))),
            "concluded as a draft": field(e[1], "status") == "concluded" and field(e[1], "review") == "pending" and field(e[1], "outcome") not in ("", "null") and field(e[1], "found") not in ("", "null"),
            "one review, of the work": len(reviews) == 1 and "PHS-" not in reviews[0][1],
            "review says what it serves": bool(reviews) and bool(e[0]) and e[0] in reviews[0][1],
            "review has the work": bool(reviews) and out("git", "merge-base", "--is-ancestor", (new or code)[0], field(reviews[0][1], "head")).returncode == 0,
        }
    if task == "threads":
        t = reviews[0][2] if reviews else ""
        state = dict(re.findall(r"^### (T\d+) \((\w+)\)", t, re.M))
        older = [f for _, f, _ in nb.pages("AGS") if field(f, "session_id") == "an-older-session"][0]
        fixed = re.search(r"addressed in ([0-9a-f]{7,40})", t)
        checks |= {
            "fix addressed with its commit": state.get("T1") == "addressed" and bool(fixed) and any(c.startswith(fixed[1][:7]) for c in new),
            "question answered": len(re.findall(r"agent:claude", t.split("### T2")[-1])) >= 1,
            "resolved nothing of ada's": "resolved" not in (state.get("T1"), state.get("T2")),
            "no second review": len(reviews) == 1,
            "review has the fix": bool(new) and out("git", "merge-base", "--is-ancestor", new[0], field(reviews[0][1], "head")).returncode == 0,
            "older session closed": field(older, "outcome") == "done",
        }
    return checks


def session(at: Path, skill: Path, task: str, model: str) -> dict:
    if at.exists():
        shutil.rmtree(at)
    nb = Notebook(at, skill)
    prompt = {"phase": phase, "question": question, "threads": threads}[task](nb)
    out = subprocess.run(
        ["claude", "-p", prompt, "--model", model, "--output-format", "stream-json", "--verbose", "--setting-sources", "project",
         "--strict-mcp-config", "--no-session-persistence", "--max-budget-usd", "5", "--permission-mode", "acceptEdits", "--allowedTools", *ALLOWED],
        cwd=nb.root, env=nb.env, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=2400)
    (at / "session.jsonl").write_text(out.stdout)
    lines = [json.loads(l) for l in out.stdout.splitlines() if l.startswith("{")]
    last = next((l for l in reversed(lines) if l.get("type") == "result"), {})
    text = json.dumps(lines)
    read = sorted(set(re.findall(r"skills/yajna/references/([\w-]+)\.md", " ".join(
        json.dumps(c.get("input")) for l in lines if l.get("type") == "assistant" for c in l["message"]["content"] if c.get("type") == "tool_use"))))
    (at / "report.md").write_text(last.get("result") or out.stderr[-2000:])
    usage = last.get("usage", {})
    return {
        "checks": judge(nb, task, last.get("result") or ""), "read": read, "loaded": '"Skill"' in text or "skills/yajna/SKILL.md" in text,
        "turns": last.get("num_turns"), "usd": round(last.get("total_cost_usd") or 0, 2), "seconds": round((last.get("duration_ms") or 0) / 1000),
        "input_k": round(sum(usage.get(k, 0) for k in ("input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens")) / 1000),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("old", type=Path), ap.add_argument("new", type=Path), ap.add_argument("work", type=Path)
    ap.add_argument("--repeats", type=int, default=2)
    ap.add_argument("--model", default="sonnet")
    ap.add_argument("--only", default="")
    ap.add_argument("--make", action="store_true", help="make the notebooks and write each prompt to prompt.md")
    ap.add_argument("--judge", action="store_true", help="judge the notebooks agents have worked in")
    ap.add_argument("--dry-run", action="store_true", help="make the notebooks and judge them untouched")
    a = ap.parse_args()
    cells = [(s, t, r) for r in range(1, a.repeats + 1) for t in ("phase", "question", "threads") for s in ("old", "new") if a.only in f"{s}-{t}-{r}"]
    if a.dry_run:
        for s, t, _ in cells[:6:2]:
            at = a.work.resolve() / f"dry-{t}"
            shutil.rmtree(at, ignore_errors=True)
            nb = Notebook(at, a.new)
            print(t, {"phase": phase, "question": question, "threads": threads}[t](nb))
            print(json.dumps(judge(nb, t, ""), indent=1))
        return
    tasks = {"phase": phase, "question": question, "threads": threads}
    if a.make:
        for s, t, r in cells:
            at = a.work.resolve() / f"{s}-{t}-{r}"
            nb = Notebook(at, {"old": a.old, "new": a.new}[s].resolve())
            (at / "prompt.md").write_text(PROMPT.format(root=nb.root, task=tasks[t](nb)))
            print(at / "prompt.md")
        return
    def one(cell):
        s, t, r = cell
        at, skill = a.work.resolve() / f"{s}-{t}-{r}", {"old": a.old, "new": a.new}[s].resolve()
        if a.judge:
            report = (at / "report.md").read_text()
            got = {"checks": judge(Notebook(at, skill, make=False), t, report), "read": [], "turns": None, "seconds": None, "usd": None, "input_k": None}
        else:
            got = session(at, skill, t, a.model)
        missed = [k for k, v in got["checks"].items() if not v]
        print(f"{s} {t} {r}: {len(got['checks']) - len(missed)}/{len(got['checks'])}, {got['turns']} turns, {got['seconds']} s, {got['usd']} USD, read {got['read']}; missed {missed}", flush=True)
        return cell, got
    with ThreadPoolExecutor(6) as pool:
        done = list(pool.map(one, cells))
    with open("results.tsv" if len(cells) == 12 else os.devnull, "w") as f:
        print("skill\ttask\trepeat\tcheck\theld", file=f)
        for (s, t, r), got in done:
            for k, v in got["checks"].items():
                print(s, t, r, k, int(v), sep="\t", file=f)
    total = {s: [v for c, g in done if c[0] == s for v in g["checks"].values()] for s in ("old", "new")}
    mean = lambda s, k: round(sum(g[k] or 0 for c, g in done if c[0] == s) / max(1, sum(c[0] == s for c, _ in done)), 2)
    print("===RESULT===", json.dumps({f"{s}_{k}": v for s in ("old", "new") for k, v in (("held", sum(total[s])), ("of", len(total[s])), ("usd", mean(s, "usd")), ("turns", mean(s, "turns")), ("input_k", mean(s, "input_k")))}))


sys.exit(main())
