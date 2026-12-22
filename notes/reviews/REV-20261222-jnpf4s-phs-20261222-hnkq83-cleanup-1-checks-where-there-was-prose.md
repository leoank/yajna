---
id: REV-20261222-jnpf4s
type: review
schema_version: 1
title: "PHS-20261222-hnkq83 Cleanup 1: checks where there was prose"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261222-hnkq83
base: 4ba8d98679073fa06607a032e03d2dfa5492f24f
head: d2334e96c4bd1a09d2e4d3934712a4be7f1be8b3
rounds: [4ba8d98679073fa06607a032e03d2dfa5492f24f, bd401f8fe6bb73cc600bf1bb7e9ec5fb5e465156, fdfe3d3f81a479fecbe0ee2608785778266040e4]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 17:23 agent:claude-reviewer pre-reviewed at fdfe3d3: 7 thread(s) raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7; Read the registry, the decision-index check, the notes, the prose check, the release workflow, AGENTS.md and the experiment with its run, on a build of bd401f8; the full tests and nix flake check were not run here. cargo fmt on the parent of 4846e85 gives exactly its tree, and the build validates all eight notebooks of the run. Seven threads. Look at T1 first: the new date rule never fires, because validate does not check formats for any page type, so the experiment has no evidence for it (T2). T3 is the other one in behaviour: the decision-index check fails valid rows written in another style. T4 to T7 are docs that lag and gaps in what the prose check sees. The release workflow reads right against the names and checksum files of v0.19.0, but its new step has never run.

## Threads

### T1 (open) schema/reference.json:61 @ d2334e9
```json
      "format": "date",
```
- 2026-12-22 17:23 agent:claude-reviewer: This rule does nothing. `format` is only an annotation in draft 2020-12, and `validators()` (`tools/yajna/src/validate.rs:54`) uses `jsonschema::validator_for`, which does not check formats unless `should_validate_formats(true)` is set. With a build of bd401f8, a reference page with `created: 2026-13-45` gives `ok: 4 page(s) valid`; a phase and a doc page with the same date pass too, so the `format: date` in the other schemas is inert as well. b27a76a says validate "now also asks ... a reference's created to be a real date", and no test covers it. Turning formats on reaches every page type, so it needs a test with an impossible date and a new count over the notebooks (EXP-20261222-jthe4q), not only the reference one.

### T2 (outdated) notes/experiments/EXP-20261222-jthe4q-how-many-new-failures-and-notes-do-the-tightened-validate-ru.md:59-62 @ fdfe3d3
```md
Draft (agent:claude, 2026-12-22): H1 holds for the rules. In [[RUN-20261222-jvq8yr]] none of them gives a new
failure on the eight notebooks of rogue, so they apply from the start, with no date to begin on. Only the
notebooks of one person on one machine were tried; another lab's may have records that disagree with their
index, which is what the rule is for.
```
- 2026-12-22 17:23 agent:claude-reviewer: The conclusion covers all four rules, but the run could not test one of them. The `reference date` column is 0 because that check never fires (see the thread on `schema/reference.json`), not because the notebooks are clean. "None of them gives a new failure ..., so they apply from the start" holds for phase placement and the decision index: I re-ran the bd401f8 build on the same eight notebooks and all pass. For the date rule there is no evidence yet. Say so here, or measure again once the rule works.

### T3 (outdated) tools/yajna/src/adr.rs:113-122 @ fdfe3d3
```rs
        let rows: Vec<(&str, &str)> = index
            .lines()
            .filter(|l| l.starts_with('|'))
            .filter_map(|l| {
                let (_, link) = l.split_once("](")?;
                let (name, _) = link.split_once(')')?;
                let status = l.trim_end().strip_suffix('|')?.rsplit('|').next()?;
                name.starts_with("ADR-").then_some((name, status.trim()))
            })
            .collect();
```
- 2026-12-22 17:23 agent:claude-reviewer: The parser accepts one exact row shape and reports other valid ones as disagreements. In a scratch notebook that 0.65.0 passes, bd401f8 fails for an accepted record whose row links `./ADR-0001-x.md` ("no row", though there is one), whose table has a column after Status (it compares the date with the status), or whose status is written `**accepted**`. A record with `**Status:** accepted` fails as "no `Status:` line", a failure the commit message, the experiment's question and the tests do not mention. The eight notebooks do not show this because one person wrote them in one style. Either find the Status column by its header and normalise the link and the emphasis, or state the required form in the message and the docs.

### T4 (outdated) docs/guide/src/concepts/notebook.md:121-131 @ fdfe3d3
```md
`yajna validate` reads every page and fails when:

- frontmatter does not match its type's schema (a missing field, a status that is not
  allowed, an ID in the wrong form),
- an ID is used by two pages, or a file name does not start with its page's ID,
- a `[[link]]` or an ID in a field points at nothing,
- a `@citekey` is not in the bibliography,
- a project or experiment lists a child with a bare link and no line about it,
- a run's `script` or a project's `code` directory does not exist,
- a protocol's steps are not numbered 1 to n, or their attributes do not parse,
- `counters.yaml` is behind an ID already in use.
```
- 2026-12-22 17:23 agent:claude-reviewer: This is the list of what makes `yajna validate` fail, and it does not have the new rule: decision records must agree with their index. `docs/conventions.md`, the skill and `templates/code/docs/decisions/README.md` do not say it either; only this repo's AGENTS.md does. The plan marks 1.5 and 1.7 [visible], which asks for a line in the guide (section 4, rule 1). An agent in another notebook that adds a record without a row will now fail validate with nothing in its skill about why. The closing notes on stderr are undocumented too.
- 2026-12-22 17:23 agent:claude-reviewer: Correction to my comment: the skill does ask for "a row in its README" (`SKILL.md:117-118`). What it lacks is that `validate` now fails without one, and that the row must start with the record's status.

### T5 (outdated) docs/guide/prose.py:62-71 @ fdfe3d3
```py
    """(line number, code) for every code span and every line of a shell block."""
    lang = None  # the language of the block we are in
    for n, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith("```"):
            lang = line.strip().strip("`").strip().lower() if lang is None else None
        elif lang is None:
            for span in SPAN.findall(line):
                yield n, span
        elif lang in SHELL:
            yield n, re.split(r"(?:^|\s)#\s", line)[0]
```
- 2026-12-22 17:23 agent:claude-reviewer: Commands are read one physical line at a time, so two common shapes are not checked. (1) Flags after a `\` continuation: I changed `--script` to `--scriptz` and `--outputs` to `--outputz` in the two multi-line commands of `guides/runs.md`, and the check still passed. (2) Code spans that wrap over a line: joining paragraphs finds 32 of 484 `yajna` spans that the check never sees, 8 of them in the skill. None of these is wrong today, but the check is there to stop later drift, and phase 2 changes flags. Join continuation lines, and pair backticks over a paragraph.

### T6 (outdated) docs/conventions.md:81-83 @ fdfe3d3
```md
- Experiments, analyses, runs, artifacts and agent sessions get date IDs (ADR-0022): the UTC
  date and six characters that sort by time of day, `EXP-20261021-0k3m9x`. Older IDs with a
  four-character suffix stay valid.
```
- 2026-12-22 17:23 agent:claude-reviewer: This list of the types with date IDs is stale: phases, docs and reviews have them too (`ENTITIES`, `Ids::Dated`). `plugins/yajna/skills/yajna/SKILL.md:99` has the same omission. Step 1.4 says the date-ID lists are held by `checks.prose-current`, but the check only asks that each prefix appears somewhere on two pages, and `yajna __tree` does not report how a type's IDs are made, so it cannot see this. Correct both lists, and either hold them or drop that claim from the plan.

### T7 (outdated) AGENTS.md:14-15 @ fdfe3d3
```md
`nix flake check` holds the rules below that name a check, and a change that breaks one
fails there. What no check holds is marked **by hand**.
```
- 2026-12-22 17:23 agent:claude-reviewer: "What no check holds is marked **by hand**" is not true of the text below it. Unmarked and held by no check: a reformatting commit goes in `.git-blame-ignore-revs` (line 73), `docs/conventions.md` "must stay in step" with the schemas and templates (line 85), a version bump every round (the test only compares the copies with each other), no serialising of a parsed tree, and `YAJNA_FIXED_TIME` left unset. A reader will take an unmarked rule as checked. Mark these, or weaken the sentence.
