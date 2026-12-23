"""Check that the prose names only what is there (`checks.prose-current`).

    python3 docs/guide/prose.py <repo root>

Fails, naming each file and line, on: a `yajna` command, subcommand or type of page the
binary does not have, or a flag the command does not take, in a code span or a shell block;
an ADR-NNNN with no record here (another repo's is written with its name before it,
`saarthi's ADR-0082`); a page type missing from a page that lists them all; and a `YAJNA_*`
variable the source reads that `reference/environment.md` does not name. And, in what is published
or installed, on a name that is ours: the example lab there is ada's, mylab, with bench1 and gpu1. What the binary
has comes from `yajna __tree`. The rules were measured in EXP-20261222-fdfkad: a command
named in running prose is not checked, so a sentence about a command that does not exist
keeps it out of a code span.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

# the prose that describes yajna as it is: not the ADRs, reports and proposals, which keep
# the names of their day
PROSE = [
    "README.md", "AGENTS.md", "schema/README.md", "tools/*/README.md", "docs/guide/src/**/*.md",
    "docs/conventions.md", "docs/files-viewer.md", "docs/review.md", "docs/reproduce.md",
    "docs/from-anywhere.md", "docs/data.md", "docs/architecture.md", "plugins/**/*.md", "templates/**/*",
]
# pages that list every page type, by its ID's prefix
TYPE_LISTS = ["docs/conventions.md", "docs/guide/src/concepts/notebook.md"]
# pages that say which types have counter IDs, each as its prefix in brackets
COUNTED = ["docs/conventions.md", "docs/guide/src/concepts/ids-and-links.md", "plugins/yajna/skills/yajna/references/ids-and-links.md"]
# text that leaves this repo: published, or written into someone's notebook or machine
PUBLISHED = ["docs/guide/src/**/*.md", "docs/*.md", "plugins/**/*.md", "templates/**/*", "nix/*.nix"]
# in docs/ and not in the guide: how this repo is worked on
OURS_TO_READ = {"style.md", "cleanup.md", "cleanup-plan.md", "learn-plan.md"}
# our network, our programs (but saarthi, which a teacher is started through) and our notebooks; our machines are those this repo's runs name
OURS_ALONE = r"[\w-]+\.ts\.net|\bsandhi\b|\bmanthan\b|\bneusis\b|\bghost\d+\b|\bl?g?spark\d+\b|\boppy\b"
SHELL = {"", "sh", "bash", "zsh", "console", "text", "shell", "powershell"}
SPAN = re.compile(r"(?<!`)`((?:[^`\n]|\n(?!\s*\n))+)`(?!`)")  # not across an empty line
# `yajna` as a word of its own: not a path (`…/yajna`), a flag or `yajna-serve`
COMMAND = re.compile(r"(?<![/\w.-])yajna((?: [a-z][a-z0-9-]*)+)")
FLAG = re.compile(r"(?<![\w-])--([a-z][a-z0-9-]*)")
OURS = re.compile(r"(?<!'s )(?<!’s )ADR-(\d{4})")


def wrong_commands(code, tree):
    """What a piece of code says the binary has and it has not."""
    for m in COMMAND.finditer(code):
        node, flags = tree["commands"], {"help", "version"}
        words = m.group(1).split()
        for i, word in enumerate(words):
            flags |= {f["name"] for f in node["flags"]}
            sub = next((c for c in node["commands"] if c["path"][-1] == word), None)
            if sub is None:
                if not node["path"] or (node["commands"] and not node["positionals"]):
                    yield f"no command `yajna {' '.join(words[: i + 1])}`"
                elif node["path"] == ["new"] and i == 1 and word not in tree["new_types"]:
                    yield f"`yajna new` makes no `{word}`"
                break
            node = sub
        flags |= {f["name"] for f in node["flags"]}
        # the flags up to the end of this command: a pipe, `;`, `&&`, a substitution's end
        rest = re.split(r"\||;|&&|\$\(|\)", code[m.end():])[0]
        for flag in FLAG.findall(rest):
            if node["path"] and flag not in flags:
                yield f"`yajna {' '.join(node['path'])}` takes no `--{flag}`"


def code_of(text):
    """(line number, code) for every code span, which may run on to the next line, and every
    command of a shell block, with the lines a backslash continues it on."""
    lang = None  # the language of the block we are in
    prose, command, first = [], "", 0
    for n, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("```"):
            lang = line.strip().strip("`").strip().lower() if lang is None else None
            prose.append("")
        elif lang is None:
            prose.append(line)
        else:
            prose.append("")
            if lang in SHELL:
                first = first if command else n
                command += re.split(r"(?:^|\s)#\s", line)[0]
                if command.endswith("\\"):
                    command = command[:-1] + " "
                    continue
                yield first, command
                command = ""
    flat = "\n".join(prose)
    for m in SPAN.finditer(flat):
        yield flat.count("\n", 0, m.start()) + 1, re.sub(r"\s+", " ", m.group(1))


def helps(node):
    """(command, text) for each piece of help the binary prints."""
    name = " ".join(["yajna", *node["path"]])
    for said in ("about", "long", "after"):
        yield name, node[said] or ""
    for a in node["positionals"] + node["flags"]:
        yield name, a["help"] or ""
    for sub in node["commands"]:
        yield from helps(sub)


def check(root, tree):
    hosts = {m for p in root.glob("notes/runs/RUN-*.md") for m in re.findall(r"^host: (\S+)", p.read_text(), re.M)}
    author = re.search(r'^author = "(\w+)"', (root / "yajna.toml").read_text(), re.M).group(1)
    named = "|".join(map(re.escape, sorted(hosts)))
    # a machine may have the name of a common word: only where a machine is named
    ours = re.compile(rf"{OURS_ALONE}|/data/{author}\b|\b{author}\b|(?<=host )(?:{named})\b|(?<=--on )(?:{named})\b")
    published = {p for g in PUBLISHED for p in root.glob(g) if p.is_file() and p.name not in OURS_TO_READ}
    records = {p.name[4:8] for p in (root / "docs/decisions").glob("ADR-*.md")}
    files = sorted({p for g in PROSE for p in root.glob(g) if p.is_file()} | published)
    for path in files:
        name, text = path.relative_to(root), path.read_text()
        for n, code in code_of(text):
            for wrong in wrong_commands(code, tree):
                yield f"{name}:{n}: {wrong}"
        flat = re.sub(r"\s", " ", text)  # a name and its record may be on two lines
        for m in OURS.finditer(flat):
            if m.group(1) not in records:
                yield f"{name}:{text.count(chr(10), 0, m.start()) + 1}: ADR-{m.group(1)} is not in docs/decisions/"
        if path in published:
            for n, line in enumerate(text.splitlines(), 1):
                for name_ in ours.findall(line):
                    yield f"{name}:{n}: {name_} is a name of ours; the example lab is ada's mylab, on bench1 and gpu1"
    for command, text in helps(tree["commands"]):
        for name_ in ours.findall(text):
            yield f"{command} --help: {name_} is a name of ours"
        for span in SPAN.findall(text):
            for wrong in wrong_commands(span, tree):
                yield f"{command} --help: {wrong}"
        for page in re.findall(r"https://leoank\.github\.io/yajna/([\w/-]+)\.html", text):
            if not (root / "docs/guide/src" / f"{page}.md").is_file():
                yield f"{command} --help: the guide has no page {page}"
        for number in OURS.findall(text):
            if number not in records:
                yield f"{command} --help: ADR-{number} is not in docs/decisions/"
    for name in TYPE_LISTS:
        text = (root / name).read_text()
        for t in tree["types"]:
            if not re.search(rf"`{t['prefix']}\b", text):
                yield f"{name}: no `{t['prefix']}`, a {t['name']}, in its list of page types"
    counted = [t["prefix"] for t in tree["types"] if t["counted"]]
    for name in COUNTED:
        said = re.findall(r"\(`([A-Z]{3})`\)", (root / name).read_text())
        if said != counted:
            yield f"{name}: says {said} have counter IDs, the registry {counted}"
    known = (root / "docs/guide/src/reference/environment.md").read_text()
    sources = [p for p in root.glob("tools/*/src/**/*") if p.suffix in (".rs", ".py")]
    for var in sorted({v for p in sources for v in re.findall(r"\bYAJNA_[A-Z_]+\b", p.read_text())}):
        if f"`{var}`" not in known:
            yield f"docs/guide/src/reference/environment.md: does not name {var}, which the source reads"


if __name__ == "__main__":
    out = subprocess.run(["yajna", "__tree"], check=True, capture_output=True, text=True).stdout
    wrong = list(check(Path(sys.argv[1]).resolve(), json.loads(out)))
    if wrong:
        sys.exit("the prose names what is not there:\n  " + "\n  ".join(wrong))
