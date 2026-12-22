# ADR-0058: One contract for the command line: help, output, exit codes and shared flags follow `docs/style.md`

Status: accepted
Date: 2026-12-22
Rests on: EXP-20261222-fdfkad, `docs/reports/2026-12-22-cleanup-audit.md` section B
Decided by ank on 2026-12-22: the four rules under *Decision* 1 to 4 (the cleanup plan's D5 to D8)

## Context
Each round wrote its commands' help, messages and exit codes afresh. The audit at 0.65.0 found 41 of
88 one-line descriptions over 100 characters, 43 arguments with no help, and 18 commands citing records a
user of the installed binary cannot open. Hints and notes were on stdout or stderr as it happened, and
"the last line is the path" held for three commands. A usage error exited 1 when yajna found it and 2 when
the parser did. `--author` was declared 20 times and missing where it was wanted. "Approve", "sign" and
"sign off" named one act.

People, agents and scripts read this surface on every command, so a change to it has to be one change, with
something that keeps it.

## Decision
1. **Exit codes**: 0 done; 1 failed, or found problems; 2 the command line was wrong, whoever noticed.
   What tells "found problems" from "could not run" is `--json`, not a fourth code.
2. **Shared flags**: `--author` is one option of `yajna` itself. `--json` is on every command that lists or
   shows. `--dry-run` is on every command that renames, moves or deletes. `--at`, `--to` and `--from` keep
   their names, which agents and the skill know, and their help says what each takes.
3. **stdout is the result and nothing else.** Notes, hints, warnings and progress go to stderr, each
   beginning `note:`, `next:`, `warning:` or `error:`. For a command that makes a page the result is the
   page's path, on the last line.
4. **"Approve" is the word** for what a human does to a review, a page or a decision. The `[review] sign`
   key keeps its name.
5. **`docs/style.md` holds the rest**: the words, the shape of a help line, an error, an empty list. Help is
   grouped by what a command is for, has examples, and points at the guide, never at this repo's files.
6. **Tests hold what tests can**: the length and form of every description, help on every argument, the words,
   the groups, and that every example parses (`tools/yajna/src/cli.rs`).

Not chosen: more exit codes (scripts here test for zero, and `--json` says more); renaming the flags with
several meanings (it breaks what agents have learned for a gain only a reader of all the help would see); and
an error type in place of `Result<_, String>` (317 signatures, for what a prefix and a path in each message
give).

## Consequences
- A script that read a hint from stdout, or tested for exit 1 on a usage error, has to change.
- `yajna … | tail -1` gives the page's path from every command that makes one.
- The menu and the guide's reference use the same groups.
- A new command without a group, an example or help on an argument fails the tests.
