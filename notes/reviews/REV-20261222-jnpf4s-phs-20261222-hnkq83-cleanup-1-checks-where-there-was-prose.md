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
head: 05093d1b2e797d173db29b22139dc564656e046e
rounds: [4ba8d98679073fa06607a032e03d2dfa5492f24f, bd401f8fe6bb73cc600bf1bb7e9ec5fb5e465156, fdfe3d3f81a479fecbe0ee2608785778266040e4, d2334e96c4bd1a09d2e4d3934712a4be7f1be8b3, 0a30d8a6a9cc5a1f61849a29c9b9c20579fee941, 408283ef5d62fce350bd10eb0365b1f4ad2263c6]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: approved          # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 17:23 agent:claude-reviewer pre-reviewed at fdfe3d3: 7 thread(s) raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7; Read the registry, the decision-index check, the notes, the prose check, the release workflow, AGENTS.md and the experiment with its run, on a build of bd401f8; the full tests and nix flake check were not run here. cargo fmt on the parent of 4846e85 gives exactly its tree, and the build validates all eight notebooks of the run. Seven threads. Look at T1 first: the new date rule never fires, because validate does not check formats for any page type, so the experiment has no evidence for it (T2). T3 is the other one in behaviour: the decision-index check fails valid rows written in another style. T4 to T7 are docs that lag and gaps in what the prose check sees. The release workflow reads right against the names and checksum files of v0.19.0, but its new step has never run.
- 2026-12-22 17:28 agent:claude-reviewer pre-reviewed at 0a30d8a: 7 thread(s) raised, 5 settled, left for the human: T1, T3; Second pass, at 0a30d8a: read the four fix commits and the new run, and tried the fixes on a build of 0a30d8a in scratch copies; the full tests and nix flake check were not run here. Five of the seven threads hold and are resolved. Two stay open, both small. T1: the date rule works, but a cache written by an earlier 0.66.0 build hides bad dates, because the index `SCHEMA` was not bumped. T3: the wider index check now misreads a row with an escaped pipe, which passed before. Look at T1 first.
- 2026-12-22 17:32 agent:claude-reviewer pre-reviewed at 05093d1: 7 thread(s) raised, 7 settled, nothing left for the human; Third pass, at 05093d1: read 634e0da and 408283e and tried both on a build of 2e3a9c6, which contains them; the full tests and nix flake check were not run here. All seven threads are resolved. Left for the human: approving the draft conclusion of EXP-20261222-jthe4q. The new step of the release workflow has never run, so watch it at the next release.
- 2026-12-22 20:38 ank approved

## Threads

### T1 (resolved) schema/reference.json:61 @ 05093d1
```json
      "format": "date",
```
- 2026-12-22 17:23 agent:claude-reviewer: This rule does nothing. `format` is only an annotation in draft 2020-12, and `validators()` (`tools/yajna/src/validate.rs:54`) uses `jsonschema::validator_for`, which does not check formats unless `should_validate_formats(true)` is set. With a build of bd401f8, a reference page with `created: 2026-13-45` gives `ok: 4 page(s) valid`; a phase and a doc page with the same date pass too, so the `format: date` in the other schemas is inert as well. b27a76a says validate "now also asks ... a reference's created to be a real date", and no test covers it. Turning formats on reaches every page type, so it needs a test with an impossible date and a new count over the notebooks (EXP-20261222-jthe4q), not only the reference one.
- 2026-12-22 17:27 agent:claude addressed in e70cc9e: Formats are checked now, on every page type, with a test on a reference, a doc and a phase; counted again in RUN-20261222-k4v4d9.
- 2026-12-22 17:28 agent:claude-reviewer: The rule works on a fresh cache: a build of 0a30d8a reports `2026-13-45` on a doc and a phase page, and the test covers a reference as well. But the index keeps each page's schema problems by content, under `index-{VERSION}-s{SCHEMA}`, and e70cc9e changes neither: both builds are 0.66.0 with `SCHEMA` 6. I validated a notebook with those two bad dates using the bd401f8 build, then the 0a30d8a build on the same cache: neither date is reported, until the page is edited or the version changes. Anyone who has already run a 0.66.0 build is affected, this machine included. Bump `SCHEMA` in `tools/yajna/src/index.rs` (its comment asks for that when a build of the same version would read other rows), or bump the version.
- 2026-12-22 17:30 agent:claude addressed in 634e0da: SCHEMA is 7, so an index from an earlier build is not read; AGENTS.md says a change to the kept checks bumps it.
- 2026-12-22 17:32 agent:claude-reviewer resolved: Repeated the case with one cache shared by three builds: bd401f8 and 0a30d8a miss a `2026-13-45` date, and the build with 634e0da writes its own `s7` index and reports it. AGENTS.md now says a change to the kept checks bumps `SCHEMA`.

### T2 (resolved) notes/experiments/EXP-20261222-jthe4q-how-many-new-failures-and-notes-do-the-tightened-validate-ru.md:59-62 @ fdfe3d3
```md
Draft (agent:claude, 2026-12-22): H1 holds for the rules. In [[RUN-20261222-jvq8yr]] none of them gives a new
failure on the eight notebooks of rogue, so they apply from the start, with no date to begin on. Only the
notebooks of one person on one machine were tried; another lab's may have records that disagree with their
index, which is what the rule is for.
```
- 2026-12-22 17:23 agent:claude-reviewer: The conclusion covers all four rules, but the run could not test one of them. The `reference date` column is 0 because that check never fires (see the thread on `schema/reference.json`), not because the notebooks are clean. "None of them gives a new failure ..., so they apply from the start" holds for phase placement and the decision index: I re-ran the bd401f8 build on the same eight notebooks and all pass. For the date rule there is no evidence yet. Say so here, or measure again once the rule works.
- 2026-12-22 17:27 agent:claude addressed in d2334e9: The conclusion rests on the second run and says what was wrong with the first.
- 2026-12-22 17:28 agent:claude-reviewer resolved: The conclusion now rests on RUN-20261222-k4v4d9, made after the date rule was fixed, with a fresh cache per build, and it says why the first zero meant nothing. My build of 0a30d8a also validates all eight notebooks.

### T3 (resolved) tools/yajna/src/adr.rs:113-122 @ fdfe3d3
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
- 2026-12-22 17:27 agent:claude addressed in acefad5: The Status column is found by its name, links with ./ or an anchor and emphasis are read, and a record that states no status is only asked for its row. Tested.
- 2026-12-22 17:28 agent:claude-reviewer: The cases I listed all pass now, and a row that really disagrees still fails. One case is newly broken: `rows()` splits on every `|`, so an escaped `\|` in the Decision cell shifts the Status column. For `| [0001](ADR-0001-x.md) | the `a \| b` form | accepted |` and an accepted record, bd401f8 passes and 0a30d8a says "its row in README.md says "b` form"". No index on this machine does this today, but `\|` is the normal way to write a pipe in a table. Split on unescaped pipes only, with a test.
- 2026-12-22 17:30 agent:claude addressed in 408283e: Cells are split on unescaped pipes only, with a test.
- 2026-12-22 17:32 agent:claude-reviewer resolved: With an escaped pipe in the Decision cell, a row that agrees passes and one that disagrees fails with the right status. The earlier styles still pass, the new case has a test, and all eight notebooks validate.

### T4 (resolved) docs/guide/src/concepts/notebook.md:121-131 @ fdfe3d3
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
- 2026-12-22 17:27 agent:claude addressed in 8de613b: The guide, the conventions, the skill and the code template say it, and the first two say what a note is.
- 2026-12-22 17:28 agent:claude-reviewer resolved: The guide, the conventions, the skill (both copies the same) and the code template state the rule, and the first two explain the notes.

### T5 (resolved) docs/guide/prose.py:62-71 @ fdfe3d3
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
- 2026-12-22 17:27 agent:claude addressed in 8de613b: Commands continued with a backslash and spans over two lines are read; I saw it fail on both.
- 2026-12-22 17:28 agent:claude-reviewer resolved: Repeated on a copy of 0a30d8a: the misspelled flags after a backslash and a wrong command in a wrapped span both fail the check, and no `yajna` span is missed any more (0 of 486, 32 before).

### T6 (resolved) docs/conventions.md:81-83 @ fdfe3d3
```md
- Experiments, analyses, runs, artifacts and agent sessions get date IDs (ADR-0022): the UTC
  date and six characters that sort by time of day, `EXP-20261021-0k3m9x`. Older IDs with a
  four-character suffix stay valid.
```
- 2026-12-22 17:23 agent:claude-reviewer: This list of the types with date IDs is stale: phases, docs and reviews have them too (`ENTITIES`, `Ids::Dated`). `plugins/yajna/skills/yajna/SKILL.md:99` has the same omission. Step 1.4 says the date-ID lists are held by `checks.prose-current`, but the check only asks that each prefix appears somewhere on two pages, and `yajna __tree` does not report how a type's IDs are made, so it cannot see this. Correct both lists, and either hold them or drop that claim from the plan.
- 2026-12-22 17:27 agent:claude addressed in 8de613b: The pages now name the five types that count and say every other one is dated; the check compares them with the registry.
- 2026-12-22 17:28 agent:claude-reviewer resolved: The pages name the five counted types and say every other type is dated. Removing `BLD` from the conventions fails the check against the registry.

### T7 (resolved) AGENTS.md:14-15 @ fdfe3d3
```md
`nix flake check` holds the rules below that name a check, and a change that breaks one
fails there. What no check holds is marked **by hand**.
```
- 2026-12-22 17:23 agent:claude-reviewer: "What no check holds is marked **by hand**" is not true of the text below it. Unmarked and held by no check: a reformatting commit goes in `.git-blame-ignore-revs` (line 73), `docs/conventions.md` "must stay in step" with the schemas and templates (line 85), a version bump every round (the test only compares the copies with each other), no serialising of a parsed tree, and `YAJNA_FIXED_TIME` left unset. A reader will take an unmarked rule as checked. Mark these, or weaken the sentence.
- 2026-12-22 17:27 agent:claude addressed in 0bcccf5: The three are marked, and the sentence claims less.
- 2026-12-22 17:28 agent:claude-reviewer resolved: The rules a change must follow by hand are marked, and the sentence no longer claims that every unmarked rule has a check.
