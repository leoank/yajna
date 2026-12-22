# ADR-0052: The index is kept by content, updated per file, and indexes invalid pages

Status: accepted (ank, 2026-12-22)
Date: 2026-12-16
Supersedes: ADR-0019 in part (the index rebuilt when stale; an invalid vault has no index)
Amends: ADR-0043 (each project worktree's index opened per request)
Rests on: EXP-20261216-fbm01a (RUN-20261216-fbt1h7, RUN-20261216-ffbyrd),
EXP-20261216-fjqymm (RUN-20261216-fjqy7t), EXP-20261216-c00qxp
Decided by ank in: `docs/reports/2026-12-16-scaling-handoff.md`, D1 and D4, and on 2026-12-16
the key and which commands refuse; D2 and D3
recommended there
Design: `docs/index-by-content.md`

## Context
The index is fresh or rebuilt. Every command that opens it walks the vault for the newest
mtime, one changed page rebuilds every table behind a full validation, and a vault with
one bad page has no index, so `show`, the site, `serve` and the node fail with it. Each
worktree has its own file, built apart; the app's *All projects* opens one per project
worktree per request. At 100 k pages a rebuild is tens of seconds
(EXP-20261216-c00qxp), paid after any edit.

## Decision
1. **One file per notebook in a repository**, in yajna's cache directory, named after the
   git common directory and the notebook's path inside the repository, so every worktree
   shares it, and after the binary's version, so a parser change never reads rows an
   older parser wrote. WAL; no owner.
2. **Parsed content keyed by git's blob ID of a file's bytes**, computed in-process (the
   `sha1` crate; git is not asked): frontmatter, body, links,
   tasks, log lines, results, bibliography keys and per-page problems, each a pure
   function of the bytes; written once, collected when no manifest points at it.
3. **A manifest per worktree**, path → (hash, size, mtime, when it was seen), plus the
   facts a file's meaning takes from its path. Readers see the old tables as views of one
   worktree's manifest joined with the parsed content.
4. **Whoever opens the index brings it up to date**: a `stat` walk compared with the
   manifest; only the files that differ are read; one short `BEGIN IMMEDIATE`
   transaction, with stat, read, stat, a third stat inside the transaction, entries
   within 1 s of their mtime treated as racy and rehashed, and an unchanged hash not
   rewritten. A full rebuild is the same walk over an empty manifest, and must equal any
   incremental history (a property test).
5. **Validation is a query.** Per-page problems are stored with the parse, path problems
   with the manifest row, cross-page checks are queries, checks against the world stay in
   `validate`. `yajna validate`'s output and exit code are unchanged, pinned against the
   old validator before it is removed.
6. **An invalid vault is indexed.** Readers answer; the app shows a page's problems on
   the page. `export` keeps refusing an invalid vault and is the only command that does
   (ank); `site` prints the problems and renders.

## Consequences
- A command costs one `stat` walk plus its changes; an edit costs that file. With
  nothing changed the index is not written.
- Seven worktrees of manthan share their parsed pages; a branch switch costs its diff
  where the other side is parsed in some worktree.
- An upgrade builds each notebook's index once. Old versions' files are removed after a
  day unused.
- The overview's counts, scope membership and ranked search over a whole worktree are
  over budget as plain joins (EXP-20261216-fbm01a); stage 4 adds counts kept per worktree
  and FTS5 with the project as a column, as that experiment measured.
- The node pays the walk per request until stage 5 gives it a watcher.

## Alternatives considered
- **Per-worktree indexes, updated per file.** Simpler keys, but seven copies of every
  parse and seven updates of every shared page, and *All projects* stays N opens.
- **SHA-256 of the bytes as the key.** No new dependency (`sha2` is already used), and
  nothing in this stage reads git's index. ank chose git's blob ID instead: a committed
  file's key is then the one `git ls-files -s` prints, so the first walk of a new
  worktree can later take keys from git without changing them.
- **A version constant bumped by hand** (`SCHEMA` today). Forgetting it serves stale
  parses; the binary's version cannot be forgotten.
- **Keeping the gate.** One bad page takes every reader down; the reason for D4.
