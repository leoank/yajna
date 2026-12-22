# References

Papers are cited by citation key, the way pandoc and LaTeX do it. The bibliography is a
BibTeX file, `references/library.bib` in a lab (`notes/references/library.bib` in a
project repository); `bibliography` in `yajna.toml` says where.

## Citing

Anywhere in a page or a log line:

```markdown
Builds on the cloning chip of [@shih2015cloning] and the valve design in @gong2016valves.
```

A page can bring its own bibliography as well, the way pandoc takes it, with a path (or a
list of paths) relative to the page:

```yaml
bibliography: g2a-proposal.bib
```

Its keys count for that page on top of the notebook's. `yajna validate` fails on a key
that is in neither, and on a `bibliography` file that does not exist.

When a page that cites papers is [synced to Google Docs](docs-and-sync.md), pandoc renders
the citations as author-year text and adds a *References* section.

## Looking a paper up

```console
$ yajna ref shih2015cloning
key      shih2015cloning
type     article
title    A versatile microfluidic device
author   Shih, Steve and others
year     2015
journal  ACS Synth Biol
note     notes/references/shih2015cloning.md (none; --note creates it)
```

It also lists every page that cites the paper.

## Checking that references are real

`yajna validate` checks that every key a page cites is in a bibliography; `yajna checkrefs`
checks that the entry is the paper it claims to be. An entry with a DOI is resolved at
doi.org and its title compared with the DOI's; one without is searched for on Crossref by
its title, so an invented or garbled reference shows up as a low match instead of passing.
It needs the network, and exits 1 when anything fails, so it can gate a commit.

```console
$ yajna checkrefs                              # every key the notebook's pages cite
$ yajna checkrefs notes/docs/DOC-20261124-x.md # the keys one page cites
$ yajna checkrefs references/library.bib       # every entry of a bibliography
ok   shih2015cloning
       doi=10.1021/acs.analchem.5b01905 Analytical Chemistry (2015) match=1.0
FAIL madeup2024
       no DOI, no Crossref match (doi=none)
skip repo2023
       no DOI, no Crossref match (doi=none)

1/2 references check out, 1 skipped (cited by URL, no DOI)
```

A title below `--threshold` (0.75) fails, and a year that differs from the DOI's is noted.
A web page or repository cited by URL (`@misc` with a `url`) that Crossref has never heard
of is skipped, not failed. With a `.bib` as the target, `--update` rewrites each entry that
checks out from its DOI's bibtex, keeping its key, so citations still resolve; `--json`
gives the report as JSON. Requests carry a generic user agent; `--mailto` adds an address
for Crossref's polite pool, which it asks frequent users for.

## Reading notes

```sh
yajna ref shih2015cloning --note
```

creates `notes/references/shih2015cloning.md`, the place for what the paper means for your
work, as opposed to what it says:

- *What it says*, briefly,
- *What it means for this work*, with links to the projects and experiments it informs,
- *Doubts and follow-ups*.

Its frontmatter tracks `status` (`to-read`, `skimmed`, `read`) and `role` (`method`,
`background`, `key-result`, `tool`).

## Zotero

yajna does not manage the library; Zotero does. With the Better BibTeX plugin, keep the
citation keys stable and export the library to the bibliography file. From a lab's root, while Zotero
is open:

```sh
nix run github:leoank/yajna#zotero-export
```

writes the whole library to `references/library.bib` through Better BibTeX's local endpoint. Commit the
file with the pages that cite from it. Without Nix, it is `tools/zotero/export.sh` in the yajna repository,
which needs curl and Python.

A useful habit: file each paper in a Zotero collection per project
(`Projects/PRJ-0001 <slug>`) and one per topic, and tag it by reading status.
