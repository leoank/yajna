# Handoff: going on with yajna on another machine

Status: historical
As of: 0.76.2

Date: 2027-01-01 · for the agent that goes on with yajna · written by agent:claude

Read `AGENTS.md` first, then the yajna skill (`.claude/skills/yajna/SKILL.md`), then `notes/README.md`. This page says only what those do not.

## 1. Where things stand

- **0.76.2 is released** (2026-12-27, tag on `8502795`), and its `ci`, the guide's pages and the release are green. What came after the tag is
  notes and this page. No code is half done, no thread waits for an agent (`yajna review todo`), no session is stale.
- **0.76.1 and 0.76.2 mended the app**: the way to all notebooks, the worktree picker, decisions opened from the reviews page, large reviews,
  an open review sent again only when it changed. Their reviews, [[REV-20261227-55hag9]] and [[REV-20261227-a42mzj]], say what and why.
- **`yajna learn` has phases 0 to 3** of `docs/learn-plan.md`, tangents ([[PHS-20261225-rn5am7]]) and a driver on saarthi 0.30
  ([[PHS-20261225-rpecqm]]). ank said to stop after phase 3. Phases 4 to 7 (a lesson on a change, the map, practice, the prose) are not
  begun. The boxes in the plan itself are not ticked; the `PHS` pages are the record.

## 2. What git does not carry

A clone has all code and notes. `nvim-review` and `saarthi-0.30` are merged into `main`, `v1` stays as it is, and
`yajna/protocol-framework` has one commit that `main` has not, on GitHub too. These are on the old machine only, and ank has to copy those
they want to keep:

| What | Where | Without it |
|---|---|---|
| ank's open lesson, `LSN-20261223-ervyrg` | `notes/lessons/` (the page, and its folder with `blocks.jsonl`), ignored since this repository is public | the lesson is gone |
| ank's `docs/cleanup.md`, `docs/learn-harness.md`, `notes/scratch.md` | untracked, left so on purpose | gone; never commit them unasked |
| the pictures of [[ART-20261222-mjzjm6]], 11 MB, the only copy | the store, `~/.local/share/yajna/store` | its page names files nobody has |
| two handoffs from other agents, both dealt with | `../scratch/`, beside the checkout | little |
| yajna's settings and tokens | `~/.config/yajna/` | `yajna learn` starts no teacher. Tokens are ank's to place, and are never printed |

- `node` in `learn.toml` is the name of the machine it is on, so a copy of it has to be changed. `yajna learn doctor` says what is missing.
- The lesson's teacher is a Claude session of the old machine. I expect that it cannot be woken from another one, and that *Start one* gives the lesson
  a new teacher; that was not tried.
- The list of notebooks is made again as they are opened. Where a notebook has several checkouts, ank chooses with `yajna repos use <path>`.
- `[repos]` in `yajna.toml` has saarthi at a path relative to this checkout. Look whether it holds there.

## 3. On the new machine, first

1. `export YAJNA_AUTHOR=agent:claude` (or your harness), and a session page for the task.
2. `nix develop -c yajna validate`, which should say that all pages are valid. On a Mac, `nix flake check` runs the Mac's checks only; the Linux tests are
   `nix build .#checks.x86_64-linux.yajna`, on a machine or a builder that is Linux. Windows is built by `ci` alone.
3. Before a release, *Releasing* in `AGENTS.md` holds as it is, and so do its lines marked **by hand**.

## 4. What waits for ank

An agent does none of these for them.

- **Approve**, in `yajna review inbox`: ready are REV-20261223-117nhq, REV-20261223-1j3awd, REV-20261225-rnchr0, REV-20261225-rncm8v,
  REV-20261226-6371f5, REV-20261227-55hag9 and REV-20261227-a42mzj. REV-20261223-1y99vg (T2), REV-20261223-2fcgc3 (T2, T5, T11, T12) and
  REV-20261225-ryenhe (T5, T8) have threads that are answered and not settled.
- **Accept or reject** ADR-0062 to ADR-0067, all built, and the drafts of the experiments' conclusions that the reviews list.
- **Verify by hand**, the last open item of five phases: [[PHS-20261223-10r81m]], [[PHS-20261223-10rpek]], [[PHS-20261225-rn5am7]],
  [[PHS-20261225-rn6dvd]] and [[PHS-20261225-rpecqm]]. Each page says what. When ank says that one is, tick it and close the phase.
- **Decide**: whether a teacher is held to bounds (no `Edit`, no `Write`), which saarthi 0.30 can do; whether the checkout `g2a-main` counts as
  `manthan`.
- **Deploy** 0.76.2 to the hub and every node, through neusis. The old machine has it; I have not looked at the others, and have not seen the
  fixes in the live app.

## 5. What could be done next

Nothing here is asked for yet: ask ank which.

- `notes/tasks.md`: `review update` run twice on a finished phase's review leaves an empty diff; a commit claimed late, after the approval, is
  shown to nobody (two entries, the same fault); the app offers a read-only client of a hub the controls to write, and the write answers 403.
  The second matters most: it is work that nobody reviews.
- An open review is still worked out on the server every 4 s, 0.3 s for one of 787 commits. Only sending it was saved.
- [[PHS-20261222-hppv8z]], what scaling left open, and phase 4 of the learn plan.
- saarthi has released 0.33 since; yajna is pinned to the commit of 0.30.0, and whether it works with a later hub is not tried. A change of the
  pin needs the two runs that `AGENTS.md` names.

## 6. What cost time, so that it does not again

- **Never run `claude -p` inside a session that saarthi runs**: it cannot sign in. Start another session with `saarthi ctl spawn`, label it, and kill it
  when done.
- **The browser checks made by hand** (`find_the_way`, `write_over_a_poll` and the others) run with `nix run .#screens` whole or with
  `--only keyboard`, and are skipped by any other `--only`. See a new one fail without its fix before you trust it.
- **A debug build embeds `web/dist` when it is built**: after `nix run .#web`, touch `tools/yajna-serve/src/assets.rs` and build again. New files in
  `dist` need `git add -N`, or nix does not see them.
- **`git diff-tree -m` lists a merge once for each parent**, `--first-parent` or not; `--diff-merges=first-parent` is what is meant.
- **A release can wait long for GitHub's macOS machines.** "The job was not acquired by Runner" is theirs: wait a quarter of an hour, then
  `gh run rerun --failed <id>`. The release stays a draft until then.
- **ank's shell is zsh**: `$VAR` is not split into words, `"$SHA:tools/…"` needs `${SHA}`, and globs for other programs need quotes.
- Commits are ank's: no trailers, one concern each, by path, and only when asked; pushing and tagging are asked for separately.
