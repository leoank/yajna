# yajna

Tooling for a markdown-first lab notebook: a vault of plain markdown pages with typed
frontmatter (projects, experiments, runs, protocols, materials, equipment, builds, agent
sessions, a daily log, reading notes), the schemas and templates that define them, a CLI
that creates and checks pages, and a Neovim plugin that follows the links. The notebook
itself is a separate, private repo of the `lab` shape (ADR-0018); mine is
[leoank/manthan](https://github.com/leoank/manthan). The earlier contents of this repo
(a uv workspace with the `sspoc` package) are preserved on the `v1` branch.

**User guide: <https://leoank.github.io/yajna/>** — install, quickstart, concepts, guides
for each kind of work, and the reference.

## Quickstart

Install the binary. With Nix:

```sh
nix profile install github:leoank/yajna      # or: nix run github:leoank/yajna -- --version
```

On Linux or macOS without Nix, take the archive for your machine from the
[latest release](https://github.com/leoank/yajna/releases/latest)
(`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `aarch64-apple-darwin`,
`x86_64-apple-darwin`):

```sh
tag=v0.19.0 target=aarch64-apple-darwin
curl -LO https://github.com/leoank/yajna/releases/download/$tag/yajna-$tag-$target.tar.gz
tar xzf yajna-$tag-$target.tar.gz && install yajna ~/.local/bin/
```

On Windows (x86-64 or ARM64), in PowerShell, with [Git for Windows](https://git-scm.com/download/win)
installed:

```powershell
$tag = "v0.19.0"; $target = "x86_64-pc-windows-msvc"   # or aarch64-pc-windows-msvc
Invoke-WebRequest "https://github.com/leoank/yajna/releases/download/$tag/yajna-$tag-$target.zip" -OutFile yajna.zip
Expand-Archive yajna.zip -DestinationPath "$env:LOCALAPPDATA\yajna"   # then add that folder to PATH
```

Checksums and the other ways to install are in the guide's
[Install](https://leoank.github.io/yajna/install.html) page. Then start a notebook:

```sh
yajna init lab mylab && cd mylab && git init
yajna new project "Vesicle imaging"                         # PRJ-0001
yajna new experiment "Does fixation change counts?" --project PRJ-0001
yajna log "Set up the notebook."
yajna validate                                              # schemas, IDs, links, citations
yajna serve --open                                          # browse it
```

## Layout

| Path | What |
|------|------|
| `schema/` | JSON Schema for every page type's frontmatter and for protocol steps |
| `templates/` | Page templates filled by `yajna new`, plus the scaffolds for `init` and `new project --code` |
| `tools/yajna/` | The `yajna` CLI and interactive TUI: one static binary (Rust) with the schemas and templates embedded (ADR-0017) |
| `plugins/yajna/` | The Claude Code plugin: the `yajna` skill (how to use yajna and its conventions, also embedded in the binary for `yajna skill`) and the `/yajna:project` family of commands that bootstrap a project through an interview |
| `tools/yajna.nvim/` | Neovim plugin: follow `[[ID]]` links and `@citekey` citations, find entities, backlinks |
| `tools/zotero/` | Export a lab's `references/library.bib` from Zotero and reorganise the library from a plan |
| `tools/corpus/` | Fetch published protocols into a lab's `corpus/` as fixtures for the protocol work |
| `docs/` | Architecture, conventions, decision records, the original brief |
| `docs/guide/` | The user guide published to GitHub Pages: an mdBook built by `nix build .#docs` |
| `notes/` | This repo's own notebook: the project page (`notes/README.md`), the daily log, tasks |
| `yajna.toml` | Makes this repo a `project`-shaped yajna repo, namespace `yajna` |

## Using it

A lab repo (`yajna init lab`) holds `notes/` with projects, shared protocols, materials,
equipment, builds, agent sessions, the log and reading notes, plus `code/` for
dry-lab code, `references/library.bib` and `yajna.toml`. A project repo
(`yajna init project "<title>"` at the root of a code repo) holds one project's notebook
under `notes/` inside the source tree and links to a lab's shared pages by namespace.

```
yajna                  # a menu: any command, asking for what you leave out
yajna new experiment "ESCRT timing" --project PRJ-0001
yajna log "Started the first growth curve."
yajna result --experiment EXP-20261021-0k3m9x train.log  # ===RESULT=== line → RUN page + results.tsv
yajna ref shih2015cloning --note
yajna validate         # schema, IDs, links, citations
yajna timeline MAT-0210                          # everything recorded about a material
yajna tree PRJ-0001                              # experiments by theme, outcome, runs, influence
yajna runs EXP-20261021-0k3m9x --by loss                 # an experiment's runs ordered by a metric
yajna serve --open                               # the site in a browser, refreshed as pages change
yajna import benchling exports/ --project PRJ-0004 # GenBank files and entries, one-off
yajna new doc "Committee meeting" --kind meeting  # meeting notes, proposals, admin; asks where
yajna sync                                       # publish marked pages to Google Docs, pull comments back
yajna export                                     # read-only bundle of what changed, for an institutional ELN
yajna worktree PRJ-0003 aero-map                 # a branch and worktree with its own agent author
yajna validate --against main                    # curated IDs allocated on both branches?
yajna renumber PRJ-0004                          # resolve one: new ID, every reference rewritten
yajna graduate PRJ-0002 --to github:leoank/rc2s2  # a project moves to its own repo
```

Get the binary from this flake: `packages.yajna` (and `packages.yajna-nvim` for the
plugin) as an input of a lab repo's flake or of a machine config, or
`nix run github:leoank/yajna -- validate`. Machines without Nix take a binary from the
GitHub releases (`x86_64-linux` musl, `aarch64-linux`, `aarch64-darwin`,
`x86_64-darwin`, `x86_64-windows`, `aarch64-windows`). `docs/conventions.md` is the cheat sheet for writing an entry.

For Claude Code this repo is a plugin marketplace:

```
/plugin marketplace add leoank/yajna
/plugin install yajna@yajna
```

gives the `yajna` skill and `/yajna:project`, `/yajna:code-project`, `/yajna:bio-project`,
`/yajna:ml-project` and `/yajna:hardware-project`, which bootstrap a project from a brief
through an interview with the author. Without the plugin, `yajna skill` writes the skill
alone into a repo as `.claude/skills/yajna/SKILL.md`.

## Developing

```
nix develop            # cargo, clippy, rustfmt; `yajna` runs from tools/yajna via cargo run
cargo test --workspace --manifest-path tools/Cargo.toml
nix flake check        # the CLI's tests in the sandbox, the plugin's headless tests, the guide
nix build .#docs       # the user guide into result/; CI publishes it on every push to main
```

## Documents

- `docs/architecture.md`: the system design and why markdown is the write model.
- `docs/decisions/`: ADRs 0001–0021, indexed in `docs/decisions/README.md`.
- `docs/protocol-framework.md`, `docs/protocol-corpus.md`, `docs/microfluidic-compiler.md`:
  protocols as code, the published-protocol corpus, and a chip backend for them.
- `docs/context.md`: the original brief.
- `notes/`: this repo's own yajna notebook (it is a `project`-shaped repo): the project
  page with its *Progress* checklist, and the dated log of what landed when.

## Status

Phase 0 built the conventions, schemas, templates and CLI; phase 0b made the CLI a
portable Rust binary with `init`, namespaced links and `graduate`; phase 0c added the
Neovim plugin. The lab moved to its own repo on 2026-10-17. Phase 1 added the SQLite
index, the query commands and the static site. Next phases are laid out in
`docs/architecture.md`.
