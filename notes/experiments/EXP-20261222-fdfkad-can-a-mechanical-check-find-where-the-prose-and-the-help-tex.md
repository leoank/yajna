---
id: EXP-20261222-fdfkad
type: experiment
schema_version: 1
title: Can a mechanical check find where the prose and the help text name commands, flags, decisions and versions the binary no longer has, with few enough false alarms to run in nix flake check?
asks: whether a script can find the prose and help text that name commands, flags, decisions and versions the binary no longer has, precisely enough to be a flake check
found: yes, with three rules it is 87% precise in 2 s, and the two false alarms left are fixed by rewording; the drift in commands is small (five causes, the largest the help of `new` omitting `phase`), the gaps are whole guide chapters and help text nobody rereads; it cannot see a rule that changed while its commands stayed
project: PRJ-0001
status: concluded          # planned | active | paused | concluded | abandoned
outcome: positive           # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-22
author: agent:claude
protocols: []
materials: []
tags: [docs, cleanup]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-fdcsgm}
---

## Question
yajna's prose has many hand-written copies of what the binary does: the README, the user
guide, `docs/conventions.md`, the agent skill, the design documents, the plugin's commands,
the Neovim README, and the help text itself. The guide's command reference and page-type
tables are already generated (`docs/guide/build.py`) and its links are checked, but a command
named in a sentence is checked by nobody. After 65 versions, how much of that prose names
something the binary no longer has, and can a script find it reliably enough to fail a build?

This decides one recommendation of the cleanup document ([[AGS-20261222-fak2q1]]): whether
"prose that names the binary is checked against the binary" can be a `nix flake check` like
`skill-current`, or only a report someone reads now and then.

## Hypothesis and predictions
The script takes the command tree from `yajna --help` recursively (commands, subcommands,
long flags), then reads the hand-written prose and reports, per file and line:
- **commands**: `yajna <a> [<b>]` in a code span or code block where `<a>` or `<a> <b>` is
  not in the tree;
- **flags**: `--flag` on the same line as a recognised `yajna <a> [<b>]`, not accepted by it
  or by its parent;
- **decisions**: `ADR-NNNN` with no file in `docs/decisions/`;
- **versions**: a release tag `vX.Y.Z` other than the workspace version in an install snippet;
- **coverage**, the other way round: commands and subcommands that no hand-written guide
  page names.
It also measures the help text: the length of each command's one-line description, and how
many cite an ADR or a path under `docs/`.

- **H1: the drift is real but small in commands, larger in coverage.** Agents update the
  skill and the guide in the round that adds a command, so fewer than 10 command mentions
  name something that no longer exists; but at least a quarter of the commands and
  subcommands are named by no hand-written guide page. If false, either renamed commands
  linger in many places (more than 10 true hits), or the guide is more complete than it looks.
- **H2: a simple rule set is precise.** At least 80% of the command and flag hits are true
  drift when each is read by hand; the rest are prose such as "yajna itself" or commands of
  other tools. If false, the false alarms come from design documents and ADRs describing
  commands that were planned or renamed, and those files need to be out of scope.
- **H3: the help text is written as prose, not as a one-line summary.** More than half of
  the commands' descriptions are longer than 100 characters, and at least 10 cite an ADR or a
  `docs/` path that a user of the installed binary cannot open.

## Plan
1. `run.sh` builds nothing; it calls the dev shell's `yajna` for help only and runs
   `drift.py` over the tracked prose: `README.md`, `AGENTS.md`, `docs/*.md`,
   `docs/guide/src/**`, `plugins/yajna/**/*.md`, `tools/yajna.nvim/README.md`,
   `schema/README.md`, `templates/**`. ADR files and `docs/reports/` are read as a separate
   group (history: they may name what was true when written).
2. It writes `tree.json` (the command tree), `hits.tsv` (kind, group, file, line, text,
   reason), `coverage.tsv` (command, named in which guide pages) and `help.tsv` (command,
   description length, cites), and prints one `===RESULT===` line of counts.
3. Every command and flag hit outside the history group is read by hand and marked true
   drift or false alarm in `hits-classified.tsv`.

## Success criteria
The check is fit for `nix flake check` if it runs in under 30 s, and at least 80% of its
command and flag hits outside the history group are true drift, with the false alarms
removable by a rule rather than a list of exceptions. Between 50% and 80% it is a report
(`nix run .#prose-drift`) to read before a release. Under 50%, hand review is the only way
and the cleanup document says so.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

Two runs on rogue at one commit: [[RUN-20261222-fdqk04]] with the rules as predicted, and
[[RUN-20261222-ffcmc8]] with three rules added for the false alarms of the first. Each hit
of kind `command` or `flag` outside the history group was read by hand
(`hits-classified.tsv` beside each run).

## Conclusion
*Draft (agent:claude), for review.*

- **H1 half holds.** The prose names few commands that do not exist: 13 hits from five
  causes, and the largest (8 hits) is the binary's own help, which leaves `phase` out of the
  types `yajna new` takes. Agents do carry a renamed command through the skill and the
  guide. The second half is false: 16 of 88 commands (18%, predicted at least 25%) are named
  by no hand-written guide page, but they come in whole features, not at random: every
  `data` subcommand, `agent`, `adr`, `hub run`. The guide is missing chapters, not sentences.
- **H2 is false as predicted, true after three rules.** With the rules written before the
  run 65% of the hits were true drift ([[RUN-20261222-fdqk04]]); with three more (a path is
  not a command, only shell-like fenced blocks hold commands, clap's two-line help) 87%
  ([[RUN-20261222-ffcmc8]]). The false alarms were not where predicted: design documents
  and ADRs gave few; comments in toml blocks and a mermaid label gave most. The two that
  remain are sentences that say a command does not exist, which a rule cannot tell from a
  stale mention.
- **H3 holds.** 41 of 88 one-line descriptions are longer than 100 characters, the longest
  313, and 18 commands cite an ADR or a `docs/` path. Not predicted: 43 arguments and options
  have no help text at all, 31 of them under `review`, because `--author` and `<REVIEW>` are
  declared again on each subcommand.
- Also found: install snippets pinned to `v0.19.0` in four places (the workspace is
  0.65.0), and three ADR numbers that are saarthi's, written as this repo's.

**What it means for the cleanup.** The check meets the criteria (2 s, 87%, false alarms
removed by rules) once the two sentences left are reworded so the command that does not
exist is not in a code span; a marker for exceptions is the fallback, not needed yet. So
`docs/cleanup-plan.md` proposes it as `checks.prose-current`, beside `skill-current`, with
the ADR numbers in the same check; the arguments without help as a unit test over the clap
tree; and the missing guide chapters as writing work that no check replaces. Two things in
this script must change before it is a flake check, found when the plan was read against
the code: it must take the command tree from the binary as data, since it parses `--help`
under a `Commands:` line and the plan regroups that help; and it must walk the source it
is given, since the sandbox has no git for `git ls-files`.

**What the check does not see.** It compares names, not meaning. The prose audit of the
same day found the larger drift there: seven guide pages, two places in
`docs/conventions.md`, one line of the skill and one plugin command still tell the reader
to keep each experiment's line by hand on the project page (ADR-0056 moved it into
`asks:` and `found:`), and two guide pages still say only a human writes a conclusion
(ADR-0042). Every command in those passages exists, so this script passes them. A rule
that changed is caught only where the rule is written once, so the document also proposes
one set of rule fragments behind `docs/conventions.md`, the skill and the guide.

It also changes one
recommendation: the drift in commands is small enough that the guide does not need to be
generated from the binary any further than it is; the larger risk is the help text, which
is the one place nobody reads after writing it.
