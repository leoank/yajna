"""Write the conventions and the agent skill from the rules in this directory.

    python3 docs/rules/assemble.py [--check] [<repo root>]

A rule is written once, in the file of its topic here. `docs/conventions.md` is all of them; the skill
is a short core and each topic as a file of `references/`, committed where the binary embeds it. With
`--check` nothing is written, and what is out of date is named (`checks.rules-current`).
"""

import re
import sys
from pathlib import Path

args = [a for a in sys.argv[1:] if a != "--check"]
root = Path(args[0]) if args else Path(__file__).resolve().parents[2]
rules, skill = root / "docs/rules", root / "plugins/yajna/skills/yajna"
IN_CORE = {"sessions.md", "phases.md"}
# how `yajna skill` knows a file it wrote from one that is the notebook's own
MARK = "<!-- part of the yajna skill, written by `yajna skill` -->\n\n"


def demoted(text: str) -> str:
    """The text with its headings one level down, but for the `#` lines of its code."""
    out, code = [], False
    for line in text.splitlines():
        code ^= line.lstrip().startswith("```")
        out.append("#" + line if re.match(r"#+ ", line) and not code else line)
    return "\n".join(out)


def filled(name: str) -> str:
    """`name` with each `<!-- include <topic>.md -->` as that topic's section."""
    include = re.compile(r"<!-- include (\S+) -->")
    text = include.sub(lambda m: demoted((rules / m[1]).read_text()).strip() + "\n", (rules / name).read_text())
    return re.sub(r"\n{3,}", "\n\n", text).strip() + "\n"


made = {root / "docs/conventions.md": filled("_conventions.md"), skill / "SKILL.md": filled("_skill.md")}
for topic in sorted(rules.glob("[a-z]*.md")):
    if topic.name not in IN_CORE:
        made[skill / "references" / topic.name] = MARK + topic.read_text()
stale = [p for p, text in made.items() if not p.exists() or p.read_text() != text]
gone = [p for p in (skill / "references").glob("*") if p not in made]
if "--check" in sys.argv:
    for p in stale + gone:
        print(f"{p.relative_to(root)} is not what docs/rules/ says: run python3 docs/rules/assemble.py")
    sys.exit(1 if stale + gone else 0)
for p in stale:
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(made[p])
    print(p.relative_to(root))
for p in gone:
    p.unlink()
    print(f"{p.relative_to(root)} removed")
