# Working in this repo

This repo is yajna, a notebook for work done with coding agents, in plain markdown and git: the `yajna` CLI, its schemas
and templates, the Neovim plugin, and the design documents. The notebook itself lives in
a separate lab-shaped repo (`ank`'s is `leoank/manthan`); nothing here is a lab page.
Read `README.md` for the layout and `docs/architecture.md` and `docs/decisions/` for the
reasoning; check the ADRs before changing anything they cover.

## Tooling

Everything runs through the flake. Enter with `nix develop` at the root; `yajna` on PATH
then runs the checked-out source through `cargo run`, so edits take effect immediately.

`nix flake check` holds the rules below that name a check, and a change that breaks one
fails there. **By hand** marks what a change here must do and no check will miss for you.

- `tools/` is a Cargo workspace (`tools/Cargo.toml`, one `Cargo.lock`) with three crates.
  `tools/yajna/` is the CLI, which embeds `schema/` and `templates/` (ADR-0017);
  `tools/yajna-serve/` is the library behind `yajna serve`, axum on tokio, which knows HTTP
  and files but not the notebook (ADR-0027, `docs/files-viewer.md`); `tools/yajna-xet/` is
  the Xet format behind the data stores, which knows bytes but not stores or notebooks
  (ADR-0035, `docs/data.md`).
- Tests, clippy without a warning, and `cargo fmt` at `tools/rustfmt.toml`'s width:
  `checks.yajna`, `checks.clippy`, `checks.fmt`. The integration tests in
  `tools/yajna/tests/cli/`, one file per feature on the harness in `common.rs`, drive the
  binary against scratch notebooks; add one for every
  behaviour change (**by hand**). A test there sees only `tools/`, `schema/`, `templates/`
  and `plugins/`: a check that reads `docs/` or `notes/` is a flake check over the whole
  source, as `checks.docs` is.
- `tools/yajna-xet` is byte-exact with xet-core. `tests/reference.rs` checks it against
  Hugging Face's reference files, and a change to it reruns EXP-20261106-3t3nn2's comparison,
  `notes/runs/RUN-20261106-4a78zt/run.sh` (**by hand**: it fetches xet-core).
- `schema/` and `templates/` are the contract for every page. The registry of page types is
  `ENTITIES` in `tools/yajna/src/vault.rs`; tests hold the schemas' IDs, the templates and
  the values their comments list to it and to each other, and `checks.prose-current` the
  pages that list every type. A schema change also says what it means in
  `docs/rules/` (**by hand**). Pages written by the CLI go through templates and text
  substitution so key order and comments survive; do not switch that to serialising a
  parsed tree.
- The rules a notebook is written by are in `docs/rules/`, a file per topic, each written once.
  `docs/conventions.md` and the skill in `plugins/yajna/skills/yajna/` (a core and its `references/`) are
  assembled from them: edit the rule, run `python3 docs/rules/assemble.py`, then `yajna skill`, and commit all of
  it together: `checks.rules-current`, `checks.skill-current`. The guide explains a rule and links to it.
- The prose, the guide and the help name only commands, flags, decision records and
  variables that exist: `checks.prose-current` (`docs/guide/prose.py`, over `yajna __tree`).
  The guide builds and its links reach a page and a heading: `checks.docs`.
  The quickstart's commands are `docs/guide/quickstart.sh`, which runs: `checks.quickstart`.
- The web app is `tools/yajna-serve/web/src`, bundled into the committed `web/dist`, which
  the crate embeds. A change to it rebuilds the bundle in the same commit, `nix run .#web`:
  `checks.web-bundle`. Every screen of it is opened in a browser, on a phone and a desktop, light
  and dark, by `tools/yajna-serve/web/check/`: `checks.screens`. `nix run .#screens -- --shots <dir>`
  keeps the pictures.
- `plugins/yajna/` is the Claude Code plugin, and `.claude-plugin/marketplace.json` makes
  this repo its marketplace. `skills/yajna/` in it is the agent skill for notebook
  repos, also embedded in the binary and written by `yajna skill` and `yajna init`; this
  repo's own copy is `.claude/skills/yajna/`. `skills/learn/` is a teacher's skill, and its `method/` how a
  lesson is taught, which `yajna learn brief` prints from the binary (ADR-0062). `commands/` are the `/yajna:project` family. `claude plugin
  validate --strict plugins/yajna` and `claude plugin validate .` must pass (**by hand**:
  `claude` is not in the sandbox).
- Everything here has one version, bumped every round (the bump **by hand**): `[workspace.package] version` in
  `tools/Cargo.toml` (the crates inherit it, the flake reads it for every package),
  `version` in `plugin.json` (so the plugin says which CLI its skill describes) and in
  `tools/yajna-protocol/pyproject.toml`; `Cargo.lock` follows on the next build. A test
  fails when they differ.
- `tools/yajna.nvim/` is the Neovim plugin (plain Lua, no binary). Its headless tests are
  `checks.yajna-nvim`; in the dev shell, `nvim --headless -u NONE --cmd "set
  rtp^=tools/yajna.nvim" -l tools/yajna.nvim/tests/run.lua`.
- `tools/yajna-protocol/` is protocols as code, a standard-library Python package with its
  own schema and an example lab (ADR-0037): `checks.yajna-protocol`, `checks.notes`.
- `nix/` holds the home-manager modules of the node and the hub: `checks.node-module`.
- The index (`tools/yajna/src/index/`) is a cache outside the repo (ADR-0052). A new table
  or column, or a change to what the kept checks of a page say, bumps `SCHEMA` there (**by hand**; the file's name also carries the version, so
  a release never reads another's).
- Integration tests set `YAJNA_FIXED_TIME`, which makes new date IDs that time plus a
  sequence (`EXP-20261021-000001`); leave it unset everywhere else.
- `saarthi-client`, a git dependency of `tools/yajna` behind the feature `teacher`, starts a lesson's teacher (ADR-0063). It is
  pinned to the hub's commit. No hub runs in the checks: a change of the commit, or of `learn/driver/saarthi.rs`, runs
  `notes/runs/RUN-20261225-rphfcf/run.sh`, with a hub and a node of its own and no model (**by hand**). The one with the real claude,
  `notes/runs/RUN-20261223-21xy9x/run.sh`, speaks the protocol of saarthi 0.29 and is to be ported (PHS-20261225-rpecqm); until then a
  lesson is taught once by hand.
- `tools/zotero/` and `tools/corpus/` are run from a lab root, never from here, as the flake's apps
  `zotero-export`, `zotero-organize` and `corpus`: `checks.lab-tools` builds them and starts each.
- A commit that only moves or reformats lines goes in `.git-blame-ignore-revs` (**by hand**).
- Never install tools ad hoc; add them to `flake.nix`.

## Releasing

A machine without Nix has only what was released, so release often: **every round that bumped the version and changed what
a user runs ends in a release**. When a round is done, say it is ready to release; push and tag only when ank says so.

1. **The version is new**: the three files of *Everything here has one version* agree, and no tag `v<version>` exists.
2. **The checks pass** on the commit to be tagged: `nix flake check`, and `nix build .#checks.x86_64-linux.yajna` where a Linux
   builder is configured.
3. **Push `main` and wait for CI**: `git push origin main`, then `gh run watch --exit-status <id>` for `ci` (`gh run list --commit
   $(git rev-parse HEAD)`). It builds what nothing here can: Windows. Never tag a commit whose `ci` is not green.
4. **Tag that commit**: `git tag -a v<version> -m "yajna <version>"`, `git push origin v<version>`. `release.yml` checks the tag
   against the version, runs the tests on Linux and macOS, makes a draft, builds the six binaries into it and publishes it
   when all are there.
5. **Watch it to the end**, the same way. A job that failed by chance is run again (`gh run rerun --failed <id>`); the release
   stays a draft until then, and the latest release stays what it was. When the code is at fault, delete the draft, fix
   it, bump the patch version and start again: a pushed tag is never moved.
6. **Say what is new**: `gh release edit v<version> --notes-file <file>`, a few lines for someone who uses yajna, what changes for them
   first. Not a list of commits.
7. **Try it as a user would**: the commands of the guide's *Install* page, without Nix, up to `yajna --version`.
8. **Log it**, and write a handoff in `docs/reports/` when a route, a response's shape or the crate's surface changed since the
   release saarthi is on.

## Trying changes against a real notebook

Run the dev-shell `yajna` with `--root <path to a lab checkout>` or from inside one, and
finish with `yajna validate` there. Do not commit in the lab repo from here.

## Documents

- Decisions that change the architecture get an ADR in `docs/decisions/` and a row in its
  README; `yajna validate` fails when the two disagree on its status.
- `docs/rules/` must stay in step with the schemas and templates (**by hand**).
- A design document (`docs/*.md`) opens with `Status: current | proposal | historical` and `As of: <version>`, which
  `checks.docs` asks for; a change to what one describes changes it and its version.

## This repo's own notebook

This repo is a `project`-shaped yajna repo (`yajna.toml`, namespace `yajna`), so its own
work is recorded the way it records everyone else's; load the `yajna` skill.

- `notes/README.md` is the project page. Its *Progress* lists the phases, `PHS` pages in
  `notes/phases/` (ADR-0034): tick a phase's own items as work lands, add items when the
  plan grows, `yajna phase start` and `phase done` it, and keep *Open questions* and
  *Lessons* current.
- What landed and when goes in the log: `yajna log --author agent:<name> "..."`, one line
  per change, with real times. This replaces the old `docs/progress.md`.
- Spikes and benchmarks the design rests on are experiments with reproducible runs.
- Decisions stay ADRs in `docs/decisions/` with a row in its README; the architecture is
  `docs/architecture.md`.
- A session started as the teacher of a lesson is the exception: the lesson is its record, and it opens no session
  page and writes no log line.
- `yajna validate` (or `nix flake check`, which runs it as `checks.notes`) must pass.

## Git

- Commit only when asked, with conventional-commit subjects (`feat(yajna): ...`,
  `docs(architecture): ...`); stage by path, never `git add -A`. One concern per commit.
- `flake.lock` changes only through `nix flake update` or `nix flake lock`.
- Do not push, tag, force-push or touch branches on GitHub unasked. The `v1` branch holds the
  repo's earlier contents and stays as it is.
