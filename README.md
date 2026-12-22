# yajna

yajna is a notebook for work done with coding agents. Agents write at a speed no one can
read, so yajna gives the person in charge the places to stay in charge: every task is a
session with a record, every piece of work goes under a review that does not stop the
next one, a plan is a phase made of its commits, a decision or a conclusion is a draft
until a human approves it, and all of it is there on a phone. Underneath is a lab
notebook in plain markdown and git (projects, experiments, runs that can be re-created,
a daily log), because what an agent did has to be recorded somewhere a human can read,
diff and query. It began as a notebook for bench and dry-lab work, and still is one.

**The guide: <https://leoank.github.io/yajna/>** has install, quickstart, concepts, a page for each kind of
work, and the reference.

## Quickstart

```sh
nix profile install github:leoank/yajna       # or a binary from the releases, see Install in the guide
yajna init lab mylab && cd mylab && git init  # a notebook
yajna new project "Vesicle imaging"           # PRJ-0001, a page in it
yajna log "Set up the notebook."              # a line in today's log
yajna serve --open                            # all of it in the browser
```

[Install](https://leoank.github.io/yajna/install.html) has the binaries for Linux, macOS and Windows, and
[Quickstart](https://leoank.github.io/yajna/quickstart.html) goes on to an experiment, a run and an agent.

For Claude Code this repo is a plugin marketplace. The plugin teaches an agent the notebook's rules, and its
`/yajna:project` commands start a project by interviewing you:

```
/plugin marketplace add leoank/yajna
/plugin install yajna@yajna
```

## Layout

| Path | What |
|------|------|
| `tools/yajna/` | The CLI: one static Rust binary with the schemas, the templates and the skill inside it |
| `tools/yajna-serve/` | The server behind `yajna serve`, the node and the hub, and in `web/` the app it serves |
| `tools/yajna-xet/` | The Xet format behind the data stores |
| `tools/yajna-protocol/` | Protocols as code: a Python package |
| `tools/yajna.nvim/` | The Neovim plugin: follow links and citations, find pages, read and write reviews |
| `tools/zotero/` | Export a lab's `references/library.bib` from Zotero, and reorganise the library from a plan |
| `tools/corpus/` | Fetch published protocols into a lab's `corpus/`, as fixtures for the protocol work |
| `schema/` | A JSON Schema for every page type's frontmatter, and for a protocol's steps |
| `templates/` | What `yajna new`, `yajna init` and `yajna new project --code` fill in |
| `plugins/yajna/` | The Claude Code plugin: the skill, the `/yajna:project` commands, the pre-reviewer |
| `.claude-plugin/` | Makes this repo that plugin's marketplace |
| `nix/` | home-manager modules for the node and the hub |
| `docs/` | The architecture, the conventions, the design documents and the decision records |
| `docs/guide/` | The guide published to GitHub Pages: an mdBook, built by `nix build .#docs` |
| `notes/` | This repo's own notebook, and `yajna.toml` that makes it one |

## Developing

```sh
nix develop            # cargo, clippy, rustfmt, Neovim; `yajna` runs the checked-out source
cargo test --workspace --manifest-path tools/Cargo.toml
nix flake check        # everything CI runs: tests, clippy, the app in a browser, the prose, the guide
```

`AGENTS.md` has the rules a change here follows, for people and agents alike.

## Documents

- [`docs/architecture.md`](docs/architecture.md): the system as it is built, and why markdown is the record.
- [`docs/conventions.md`](docs/conventions.md): the cheat sheet for writing a page.
- [`docs/decisions/`](docs/decisions/README.md): what was decided, and what was not chosen.
- [`notes/README.md`](notes/README.md): the project page, with what is done and what is next.

The earlier contents of this repo (a uv workspace with the `sspoc` package) are on the `v1` branch.
