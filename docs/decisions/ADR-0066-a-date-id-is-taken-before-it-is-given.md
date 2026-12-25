# ADR-0066: A date ID is taken before it is given

Status: proposed
Date: 2026-12-25
Source: a lesson's teacher, who started 16 `yajna new doc` at once, twelve times over, and found one pair of 192 pages with one ID
(RUN-20261223-21xy9x); ank asked for it to be mended
Amends: ADR-0022

## Context
A date ID is the day, the tenth of a second and two random characters: 1024 of them. Nothing asked whether an ID had been
given, so two pages made in one tenth of a second had one chance in 1024 of the same, and 16 made in one some 1 in 9. With one
title the second page was written over the first without a word. Agents start commands in parallel, so this happens.

## Decision
1. **Whoever draws a date ID takes it first**: an empty file of its name, made only if there is none, in `yajna-ids/` of the repository's own
   git directory. If it is there, another is drawn. All worktrees of a repository share the directory, and nothing in it
   can be committed. A notebook outside git uses `.yajna/ids/`, which ignores itself.
2. **A name is taken out after a day**: its tenth of a second does not come again.
3. **Where nothing can be written there, the ID is given all the same**, as before.
4. **A new page is never written over one that is there.**

## Alternatives considered
- **More random characters.** Every new ID would be longer to read and to type, for a chance that is smaller and not none.
- **A lock on the notebook while a page is made.** It has to be held from the draw to the write and serialises agents; taking a
  name is one system call.
- **Looking for a page with that ID.** The other page may not be written yet.
- **A file in the user's cache.** The CLI and a service may not share it (ADR-0044).

## Consequences
- Clones on two machines can still draw the same ID in the same tenth of a second. `yajna validate` reports it after the merge, as it
  did.
- Git's directory holds a small directory that is not git's. Git ignores what it does not know there.
