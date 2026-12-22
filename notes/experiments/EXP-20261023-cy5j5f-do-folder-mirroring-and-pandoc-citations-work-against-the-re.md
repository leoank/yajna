---
id: EXP-20261023-cy5j5f
type: experiment
schema_version: 1
title: Do folder mirroring and pandoc citations work against the real Google Drive?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261021-as4202]
created: 2026-10-23
author: agent:claude
protocols: []
materials: []
tags: [sync]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-hnwd1j}
asks: do folder mirroring and pandoc citations work against the real Drive
found: yes, folders found again from a second clone and a moved doc kept its ID and comment; reference lists needed a fix (0bc0c54) and cannot have a hanging indent
---

## Question
Do the Drive calls behind folder mirroring (ADR-0024) behave on the real API as on the
fake, and does a citing page come out of pandoc readable in Google Docs?

## Hypothesis and predictions
`yajna sync` was tested against a fake Drive. It assumes:

1. Under `drive.file`, a folder created with `appProperties` is found again by
   `files.list` with `appProperties has {key=... and value=...}`, from another clone.
2. A doc created with `parents` lands in that folder, and `files.update` with
   `addParents`/`removeParents` moves an existing doc while keeping its ID, URL and
   comments.
3. pandoc's HTML (author-year citations, the reference list in `div.csl-entry`) imports
   into a readable Google Doc.

If 1 fails, every sync creates new folders (duplicates); if 2 fails, moves leave docs in
two folders or none; if 3 fails, the reference list arrives unformatted.

## Plan
1. In a scratch lab with a namespace of its own, mark a project page, an experiment and a
   doc in a `[docs]` directory, the doc citing a key from its own `.bib`; `yajna sync`.
2. Check the root folder and the tree in Drive, and the citations and *References* in the
   doc.
3. Sync again from a second clone: no new folders. `git mv` the doc to another docs
   directory; sync: it moves, keeps its URL and its comments.
4. Adopt a file and sync it; check it lands beside the other docs of its directory.
5. Record each step as a run with its script; trash the scratch folder afterwards.

## Success criteria
- One root and one folder per directory across syncs and clones; docs where their pages
  are, moved without new URLs.
- The citing doc reads like the PDF a pandoc build would give: author-year citations, a
  formatted reference list.
- Any mismatch becomes a fix in `sync.rs` and a case in the fake Drive.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

  comment: one root and seven folders found again, the doc moved with its URL and comment,
  citations and reference list readable; every check passed on the first run.
  CSS classes and negative indents, so entries now carry spacing and size inline and
  Zotero's italics become case-protected LaTeX; reads cleanly, no hanging indent.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22): yes, after one fix. In [[RUN-20261023-d7vw53]], against the real
Drive, the root and its seven folders were found again by `appProperties` from a second clone, which
created and published nothing. A `git mv` moved the doc with the same ID, and the comment left before
the move survived and came back into the page.

Citations and a short reference list imported readably there, but a real bibliography did not. In
[[RUN-20261023-dk2evd]] Docs dropped pandoc's CSS classes, so entries ran together, and Zotero's
`<i>` marks printed as text. 0bc0c54 writes the spacing and size inline and turns those marks into
LaTeX, and the list then read cleanly. A hanging indent cannot be had through HTML import. ADR-0024
stands with that fix. Both runs used one account and a few pages.
