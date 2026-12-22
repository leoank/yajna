"""Prose drift: what the repo's prose says the binary has, against what it has.

    python3 drift.py <yajna binary> <repo root> <out dir>

Writes tree.json, hits.tsv, coverage.tsv and help.tsv into <out dir> and prints one
===RESULT=== line of counts. Reads tracked files only (git ls-files); calls the binary only
with --help. EXP-20261222-fdfkad.
"""

import csv
import json
import re
import subprocess
import sys
from pathlib import Path

import os

binary, root, out = sys.argv[1], Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve()
# DRIFT_RULES=1: the rules as predicted (RUN-20261222-fdqk04). DRIFT_RULES=2 adds the three
# rules the first run's false alarms asked for (the second run): `yajna` after `/` is a path;
# only shell-like fenced blocks hold commands, up to a comment; clap's two-line option help.
RULES = int(os.environ.get("DRIFT_RULES", "1"))

# --- the command tree, from --help ----------------------------------------------------


def help_of(path):
    return subprocess.run([binary, *path, "--help"], check=True, capture_output=True, text=True).stdout


def section(text, title):
    """The lines under `Title:` in clap's help, up to the next blank line."""
    lines, inside = [], False
    for line in text.splitlines():
        if line.startswith(title):
            inside = True
        elif inside and not line.strip():
            break
        elif inside:
            lines.append(line)
    return lines


def node(path):
    text = help_of(path)
    usage = next((l for l in text.splitlines() if l.startswith("Usage:")), "")
    # positionals: what the usage line shows besides the command path, [OPTIONS] and COMMAND
    words = usage.replace("Usage:", "").split()[1 + len(path):]
    positionals = [w for w in words if w not in ("[OPTIONS]", "<COMMAND>", "[COMMAND]") and not w.startswith("-")]
    # a required option shows as `--flag <VALUE>`: its value is not a positional
    required_values = set()
    for i, w in enumerate(words):
        if w.startswith("--") and i + 1 < len(words):
            required_values.add(words[i + 1])
    positionals = [w for w in positionals if w not in required_values]
    flags, undocumented = {}, []
    long_form = RULES >= 2 and bool(re.search(r"^          \S", text, re.M))  # help on the next line
    for title, pattern in (("Options:", r"\s+(?:-(\w), )?--([a-z][a-z0-9-]*)(?: [<\[][^ ]+)?\s*(.*)"), ("Arguments:", r"\s+()([<\[][^ ]+)\s*(.*)")):
        lines = text.splitlines() if long_form else section(text, title)
        if long_form:  # sections are separated by blank lines inside too: take the whole text
            start = next((i for i, l in enumerate(lines) if l.startswith(title)), None)
            if start is None:
                continue
            end = next((i for i in range(start + 1, len(lines)) if lines[i] and not lines[i].startswith(" ")), len(lines))
            lines = lines[start + 1:end]
        for i, line in enumerate(lines):
            m = re.match(pattern, line)
            if not m or (long_form and not re.match(r"\s{2,6}[-<\[]", line)):
                continue
            desc = m.group(3).strip()
            if long_form and not desc and i + 1 < len(lines):
                desc = lines[i + 1].strip()
            name = m.group(2)
            if title == "Options:":
                flags[name] = desc
            if not desc:
                undocumented.append(("--" if title == "Options:" else "") + name)
    subs = {}
    for line in section(text, "Commands:"):
        parts = line.split(None, 1)
        if parts and parts[0] != "help":
            subs[parts[0]] = parts[1].strip() if len(parts) > 1 else ""
    return {
        "path": path,
        "about": text.splitlines()[0].strip() if text.strip() else "",
        "positionals": positionals,
        "flags": flags,
        "undocumented": undocumented,
        "subs": {name: dict(node(path + [name]), listed=about) for name, about in subs.items()},
    }


tree = node([])
(out / "tree.json").write_text(json.dumps(tree, indent=1))


def walk(n):
    yield n
    for s in n["subs"].values():
        yield from walk(s)


def find(path):
    n = tree
    for name in path:
        n = n["subs"].get(name)
        if n is None:
            return None
    return n


# `yajna new <type>`: the types the help names
new_types = set(re.findall(r"[a-z_]+", help_of(["new"]).split("[TYPE]", 2)[-1].split("\n")[0].split(";")[0]))
GLOBAL_FLAGS = {"root", "help", "version"}

# --- the prose ------------------------------------------------------------------------

tracked = subprocess.run(["git", "-C", str(root), "ls-files"], check=True, capture_output=True, text=True).stdout.split("\n")


def group(path):
    if path.startswith(("docs/decisions/", "docs/reports/")) or path == "docs/context.md":
        return "history"
    if path == "docs/cleanup.md" or path.startswith(("notes/", ".claude/", "tools/yajna-serve/web/dist/")):
        return None  # the brief; the notebook (a record); the skill's copy; the built bundle
    if path.startswith("docs/guide/src/"):
        return "guide"
    if path == "docs/conventions.md":
        return "conventions"
    if path.startswith("plugins/"):
        return "skill"
    if path.startswith("docs/") and path.endswith(".md"):
        return "design"
    if path.endswith(".md") and not path.startswith("tools/yajna-protocol/examples/"):
        return "readme"  # README.md, AGENTS.md, tools/*/README.md, schema/README.md, templates/**
    if path.startswith("templates/"):
        return "readme"
    if path.endswith((".rs", ".lua", ".tsx", ".ts", ".nix", ".py", ".sh", ".yml", ".toml")) and "/tests/" not in path:
        return "source"
    return None


MENTION = re.compile((r"(?<![/\w.-])" if RULES >= 2 else r"\b") + r"yajna((?: [a-z][a-z0-9-]*){1,3})")
SHELL = {"", "sh", "bash", "zsh", "console", "text", "shell", "powershell"}
SPAN = re.compile(r"`([^`]+)`")
FLAG = re.compile(r"(?<![\w-])--([a-z][a-z0-9-]*)")
ADR = re.compile(r"ADR-(\d{4})")
TAG = re.compile(r"\bv(\d+\.\d+\.\d+)\b")
adrs = {p.name[4:8] for p in (root / "docs/decisions").glob("ADR-*.md")}
version = re.search(r'^version = "([^"]+)"', (root / "tools/Cargo.toml").read_text(), re.M).group(1)
RETIRED = ["git-annex", "qmd", "dockview", "CodeMirror", "panzoom", "sspoc", "`lab/`", "site --serve", "yajna.py"]

hits = []  # kind, group, file, line, text, reason
mentions = {}  # command path (tuple) -> {file}


def check(span, in_code, grp, path, lineno):
    """One code span or one line: the yajna commands it names, and the flags given to them."""
    for m in MENTION.finditer(span):
        words = m.group(1).split()
        a = words[0]
        top = tree["subs"].get(a)
        if top is None:
            if in_code:  # in running prose "yajna is", "yajna needs" are not commands
                hits.append(("command", grp, path, lineno, m.group(0), f"no command `{a}`"))
            continue
        deepest, depth = top, 1
        if a == "new":
            if len(words) > 1 and words[1] not in new_types and in_code:
                hits.append(("command", grp, path, lineno, m.group(0), f"`new` names no type `{words[1]}` in its help"))
        else:
            # follow subcommands; an unknown word is drift only where the command takes no positional
            for w in words[1:]:
                if not deepest["subs"]:
                    break
                if w in deepest["subs"]:
                    deepest, depth = deepest["subs"][w], depth + 1
                    continue
                if not deepest["positionals"] and in_code:
                    hits.append(("command", grp, path, lineno, m.group(0), f"`{' '.join(deepest['path'])}` has no subcommand `{w}`"))
                break
        mentions.setdefault(tuple(deepest["path"]), set()).add(path)
        # flags up to the next `|` (alternatives), `;`, `&&`, or comment: they belong to this command
        tail = re.split(r"\||;|&&| # |\$\(|\)", span[m.end():])[0]
        allowed = set(GLOBAL_FLAGS)
        n = tree
        for name in deepest["path"]:
            n = n["subs"][name]
            allowed |= set(n["flags"])
        # a parent that takes subcommands also shows their flags in shorthand (`yajna review show REV --diff`)
        for f in FLAG.findall(tail):
            if f not in allowed:
                where = " ".join(deepest["path"])
                hits.append(("flag", grp, path, lineno, (m.group(0) + tail).strip()[:160], f"`{where}` takes no `--{f}`"))


for path in tracked:
    grp = group(path)
    if not grp or not (root / path).is_file():
        continue
    try:
        text = (root / path).read_text()
    except UnicodeDecodeError:
        continue
    fenced, lang = False, ""
    for lineno, line in enumerate(text.splitlines(), 1):
        if grp != "source":
            if line.lstrip().startswith("```"):
                fenced = not fenced
                lang = line.strip().strip("`").strip().lower() if fenced else ""
                continue
            if fenced and RULES >= 2:
                # a command line, not a comment in it; a toml or mermaid block holds no commands
                if lang in SHELL:
                    check(re.split(r"(?:^|\s)#\s", line)[0], True, grp, path, lineno)
            elif fenced:
                check(line, True, grp, path, lineno)
            else:
                for span in SPAN.findall(line):
                    check(span, True, grp, path, lineno)
                check(SPAN.sub(" ", line), False, grp, path, lineno)
        else:
            for span in SPAN.findall(line):
                check(span, True, grp, path, lineno)
            check(SPAN.sub(" ", line), False, grp, path, lineno)
        for num in ADR.findall(line):
            if num not in adrs:
                hits.append(("decision", grp, path, lineno, f"ADR-{num}", "no such record"))
        if grp in ("guide", "readme") and ("releases/download" in line or re.search(r"\btag ?= ?\"?v\d", line)):
            for v in TAG.findall(line):
                if v != version:
                    hits.append(("version", grp, path, lineno, line.strip()[:120], f"pinned v{v}, the workspace is {version}"))
        for term in RETIRED:
            if term in line and grp != "history":
                hits.append(("retired", grp, path, lineno, line.strip()[:120], term))

# the help text names commands and decisions too
for n in walk(tree):
    name = "yajna " + " ".join(n["path"]) if n["path"] else "yajna"
    text = help_of(n["path"])
    for lineno, line in enumerate(text.splitlines(), 1):
        if line.startswith("Usage:"):
            continue
        for span in SPAN.findall(line):
            check(span, True, "help", f"help: {name}", lineno)
        for num in ADR.findall(line):
            if num not in adrs:
                hits.append(("decision", "help", f"help: {name}", lineno, f"ADR-{num}", "no such record"))

with open(out / "hits.tsv", "w", newline="") as f:
    w = csv.writer(f, delimiter="\t", lineterminator="\n")
    w.writerow(["kind", "group", "file", "line", "text", "reason"])
    seen = set()
    for h in hits:
        if h not in seen:
            seen.add(h)
            w.writerow(h)
hits = list(dict.fromkeys(hits))

# --- coverage: which hand-written pages name each command -----------------------------

rows = []
for n in walk(tree):
    if not n["path"]:
        continue
    files = mentions.get(tuple(n["path"]), set())
    # a parent is named when a child is
    for other, fs in mentions.items():
        if other[: len(n["path"])] == tuple(n["path"]):
            files = files | fs
    by = {g: sorted(p for p in files if group(p) == g) for g in ("guide", "skill", "conventions", "readme", "design")}
    rows.append((" ".join(n["path"]), len(by["guide"]), len(by["skill"]), len(by["conventions"]), len(by["readme"]), len(by["design"]),
                 " ".join(p.replace("docs/guide/src/", "") for p in by["guide"])))
with open(out / "coverage.tsv", "w", newline="") as f:
    w = csv.writer(f, delimiter="\t", lineterminator="\n")
    w.writerow(["command", "guide_pages", "skill", "conventions", "readme", "design", "guide_files"])
    w.writerows(rows)

# --- the help text itself -------------------------------------------------------------

help_rows = []
for n in walk(tree):
    if not n["path"]:
        continue
    about = n.get("listed") or n["about"]
    cites = sorted(set(re.findall(r"ADR-\d{4}|docs/[a-z-]+\.md", help_of(n["path"]))))
    help_rows.append((" ".join(n["path"]), len(about), len(n["flags"]), " ".join(n["undocumented"]), " ".join(cites), about[:100]))
with open(out / "help.tsv", "w", newline="") as f:
    w = csv.writer(f, delimiter="\t", lineterminator="\n")
    w.writerow(["command", "about_chars", "flags", "undocumented", "cites", "about"])
    w.writerows(help_rows)

# --- the counts -----------------------------------------------------------------------

commands = [r[0] for r in rows]
count = lambda kind, hist: sum(1 for h in hits if h[0] == kind and (h[1] == "history") == hist)
flag_names = {}
for n in walk(tree):
    for f in n["flags"]:
        flag_names.setdefault(f, []).append(" ".join(n["path"]))
result = {
    "commands": len(commands),
    "top_level": len(tree["subs"]),
    "flags_distinct": len(flag_names),
    "command_hits": count("command", False),
    "flag_hits": count("flag", False),
    "decision_hits": count("decision", False),
    "version_hits": count("version", False),
    "retired_hits": count("retired", False),
    "history_command_flag_hits": count("command", True) + count("flag", True),
    "no_guide_page": sum(1 for r in rows if r[1] == 0),
    "no_guide_or_skill": sum(1 for r in rows if r[1] == 0 and r[2] == 0),
    "named_nowhere": sum(1 for r in rows if not any(r[1:6])),
    "about_over_100": sum(1 for r in help_rows if r[1] > 100),
    "about_longest": max(r[1] for r in help_rows),
    "help_citing": sum(1 for r in help_rows if r[4]),
    "undocumented_args": sum(len(r[3].split()) for r in help_rows),
    "version": version,
}
print("===RESULT=== " + json.dumps(result))
