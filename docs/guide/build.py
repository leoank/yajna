"""Assemble and build the yajna book (the GitHub Pages site).

    python3 docs/guide/build.py <repo root> <out dir>

Copies docs/guide/ to a temporary directory, adds what is generated so it cannot drift from
the code (the CLI reference from `yajna --help` over `yajna __tree`, the page-type reference from schema/, the
design documents from docs/ by the status each opens with, and the decision records), checks every relative link
and its anchor, and runs `mdbook build` into <out dir>. Needs `yajna` and `mdbook` on PATH; `nix build
.#docs` provides both.
"""

import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

root, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
work = Path(tempfile.mkdtemp(prefix="yajna-book-"))
shutil.copytree(root / "docs/guide", work, dirs_exist_ok=True, ignore=shutil.ignore_patterns("build.py"))
for p in [work, *work.rglob("*")]:  # sources from the Nix store are read-only
    p.chmod(p.stat().st_mode | 0o200)
src = work / "src"
# the app's colours, sizes and corners, which the theme is made of
shutil.copyfile(root / "tools/yajna-serve/web/src/tokens.css", work / "theme/tokens.css")


def yajna(*args):
    return subprocess.run(["yajna", *args], check=True, capture_output=True, text=True).stdout


# --- CLI reference -------------------------------------------------------------------
cli = [
    "# Command line\n",
    "Generated from `yajna --help` at build time, so it always matches the binary the site was",
    "built with. Every command also takes `--root <path>` to work on a notebook other than the",
    "one around the current directory. Run a command without its arguments to be asked for",
    "them, with completion.\n",
]


def reference(node):
    """A command's help under its heading, then its subcommands', to any depth."""
    path = node["path"]
    cli.append(f"{'#' * min(len(path) + 2, 5)} yajna {' '.join(path)}\n")
    cli.extend(["```text", yajna(*path, "--help").rstrip(), "```\n"])
    for sub in node["commands"]:
        reference(sub)


# by group, in the order `yajna --help` lists them
top = json.loads(yajna("__tree"))["commands"]
cli.extend(["```text", yajna("--help").rstrip(), "```\n"])
listed = {c["path"][0]: c for c in top["commands"]}
for group, names in top["groups"]:
    cli.append(f"## {group}\n")
    for name in names:
        reference(listed[name])
(src / "reference/cli.md").write_text("\n".join(cli))

# --- page types from schema/ -----------------------------------------------------------
def describe(spec):
    if "const" in spec:
        return f"`{json.dumps(spec['const'])}`"
    if "enum" in spec:
        return " · ".join("`null`" if v is None else f"`{v}`" for v in spec["enum"])
    kind = spec.get("type", "")
    if kind == "array":
        item = spec.get("items", {})
        inner = describe(item) if item else ""
        return f"list of {inner}" if inner else "list"
    if kind == "object":
        props = spec.get("properties", {})
        return "object: " + ", ".join(f"`{k}`" for k in props) if props else "object"
    if "pattern" in spec:
        return f"{kind}, matching `{spec['pattern']}`".replace("|", "\\|")
    return kind if isinstance(kind, str) else " or ".join(kind)


types = [
    "# Page types\n",
    "Generated from the JSON Schemas in `schema/` that `yajna validate` checks every page's",
    "frontmatter against. Required fields are marked; every schema also accepts fields it",
    "does not know, so a page can carry extra metadata.\n",
]
for path in sorted((root / "schema").glob("*.json")):
    s = json.loads(path.read_text())
    required = set(s.get("required", []))
    types.append(f"## {s.get('title', path.stem)}\n")
    if s.get("description"):
        types.append(s["description"] + "\n")
    types += ["| Field | Required | Values |", "|---|---|---|"]
    for name, spec in s.get("properties", {}).items():
        note = describe(spec)
        if spec.get("description"):
            note += " — " + spec["description"].replace("<", "\\<")
        types.append(f"| `{name}` | {'yes' if name in required else ''} | {note} |")
    types.append("")
(src / "reference/page-types.md").write_text("\n".join(types))

# --- design documents ------------------------------------------------------------------
# Each says what it is at its top. A current one is published under Design and a proposal under
# Proposals, with a banner made from its status; a historical one stays in the repo.
design = src / "design"
(design / "decisions").mkdir(parents=True, exist_ok=True)
NOT_DESIGN = {"conventions.md", "style.md", "cleanup.md", "cleanup-plan.md", "learn-harness.md", "learn-plan.md"}
BANNER = {
    "current": "> **As built**, yajna {as_of}.",
    "proposal": "> **A proposal**, as of yajna {as_of}: not how yajna works today, except for what the first paragraph says is built.",
}
published, unsaid = {"current": [], "proposal": []}, []
documents = [p for p in sorted((root / "docs").glob("*.md")) if p.name not in NOT_DESIGN]
for path in documents + sorted((root / "docs/history").glob("*.md")) + sorted((root / "docs/reports").glob("*.md")):
    text = path.read_text()
    said = re.match(r"# (.+)\n\nStatus: (current|proposal|historical)\nAs of: (.+)\n", text)
    if not said:
        unsaid.append(str(path.relative_to(root)))
        continue
    title, status, as_of = said.groups()
    if status == "historical":
        continue
    (design / path.name).write_text(f"# {title}\n\n{BANNER[status].format(as_of=as_of)}\n{text[said.end():]}")
    published[status].append((path.name, title))
if unsaid:
    sys.exit("a design document opens with its title, then `Status: current | proposal | historical` and "
             "`As of: <version>`:\n  " + "\n  ".join(unsaid))
shutil.copyfile(root / "docs/conventions.md", design / "conventions.md")
published["current"].sort(key=lambda d: d[0] != "architecture.md")  # the architecture first
adrs = []
for path in sorted((root / "docs/decisions").glob("*.md")):
    shutil.copyfile(path, design / "decisions" / path.name)
    if path.name.startswith("ADR-"):
        title = path.read_text().splitlines()[0].lstrip("# ").strip()
        adrs.append(f"  - [{title}](design/decisions/{path.name})")
summary = src / "SUMMARY.md"
contents = summary.read_text().replace("<!-- ADRS -->", "\n".join(adrs))
for mark, status in (("<!-- DESIGN -->", "current"), ("<!-- PROPOSALS -->", "proposal")):
    contents = contents.replace(mark, "\n".join(f"- [{t.partition(': ')[0]}](design/{n})" for n, t in published[status]))
summary.write_text(contents)

# --- every relative link resolves, to a page and to a heading in it ----------------------
LINK = re.compile(r"\]\(([^)\s]+)\)")


def unfenced(text):
    """The text without its fenced code, a fence closed by one at least as long."""
    kept, fence = [], ""
    for line in text.splitlines():
        mark = re.match(r"\s*(`{3,}|~{3,})", line)
        if fence:
            if mark and mark[1].startswith(fence) and line.strip() == mark[1]:
                fence = ""
        elif mark:
            fence = mark[1]
        else:
            kept.append(line)
    return "\n".join(kept)


def anchors(page):
    """The ids mdBook gives a page's headings."""
    ids, seen = set(), {}
    for heading in re.findall(r"^#{1,6}\s+(.+?)\s*#*$", unfenced(page.read_text()), re.M):
        text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)  # a link in it counts as its text
        kept = "".join(c for c in text.lower() if c.isalnum() or c in "_- ")
        base = re.sub(r"\s", "-", kept)
        n = seen.get(base, 0)
        seen[base] = n + 1
        ids.add(f"{base}-{n}" if n else base)
    return ids


broken = []
for page in src.rglob("*.md"):
    for target in LINK.findall(unfenced(page.read_text())):
        if re.match(r"[a-z]+:", target):
            continue
        name, _, anchor = target.partition("#")
        to = page.parent / name if name else page
        if not to.exists() or (anchor and to.suffix == ".md" and anchor not in anchors(to)):
            broken.append(f"{page.relative_to(src)}: {target}")
if broken:
    sys.exit("broken links:\n  " + "\n  ".join(broken))

subprocess.run(["mdbook", "build", str(work), "--dest-dir", str(out)], check=True)
shutil.rmtree(work)
