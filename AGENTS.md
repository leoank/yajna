# Working in this repo

This repo is the tooling for a markdown-first lab notebook: the `yajna` CLI, its schemas
and templates, the Neovim plugin, and the design documents. The notebook itself lives in
a separate lab-shaped repo (`ank`'s is `leoank/manthan`); nothing here is a lab page.
Read `README.md` for the layout and `docs/architecture.md` and `docs/decisions/` for the
reasoning; check the ADRs before changing anything they cover.

## Tooling

Everything runs through the flake. Enter with `nix develop` at the root; `yajna` on PATH
then runs the checked-out source through `cargo run`, so edits take effect immediately.

- `tools/` is a Cargo workspace (`tools/Cargo.toml`, one `Cargo.lock`) with three crates.
  `tools/yajna/` is the CLI, which embeds `schema/` and `templates/` (ADR-0017);
  `tools/yajna-serve/` is the library behind `yajna serve`, axum on tokio, which knows HTTP
  and files but not the notebook (ADR-0027, `docs/files-viewer.md`); `tools/yajna-xet/` is
  the Xet format behind the data stores, which knows bytes but not stores or notebooks
  (ADR-0035, `docs/data.md`), byte-exact with xet-core: its `tests/reference.rs` checks it
  against Hugging Face's reference files, and a change to it reruns EXP-20261106-3t3nn2's
  comparison (`notes/runs/RUN-20261106-4a78zt/run.sh`). `cargo test
  --workspace` and `cargo clippy --workspace --all-targets` in `tools/` must pass,
  and `nix flake check` runs the same tests in the sandbox (`checks.yajna`; the
  `yajna` package is built with crane and without its tests). The integration tests in
  `tools/yajna/tests/cli.rs` drive the binary against scratch vaults; add one for every
  behaviour change.
- `schema/` and `templates/` are the contract for every page. A schema change needs the
  template, `docs/conventions.md` and a test updated in the same change. Pages written
  by the CLI go through templates and text substitution so key order and comments
  survive; do not switch that to serialising a parsed tree.
- `plugins/yajna/` is the Claude Code plugin, and `.claude-plugin/marketplace.json` makes
  this repo its marketplace. `skills/yajna/SKILL.md` in it is the agent skill for notebook
  repos, also embedded in the binary and written by `yajna skill` and `yajna init`; it
  restates `docs/conventions.md` for an agent, so change both together. This repo keeps
  its own copy in `.claude/skills/yajna/` (written by `yajna skill`); run `yajna skill`
  after changing the skill, or `checks.skill-current` fails. `commands/` are
  the `/yajna:project` family. `claude plugin validate --strict plugins/yajna` and
  `claude plugin validate .` must pass. Everything here has one version,
  bumped every round: `[workspace.package] version` in `tools/Cargo.toml` (the crates
  inherit it, the flake reads it for every package), `version` in `plugin.json` (so the
  plugin says which CLI its skill describes) and in `tools/yajna-protocol/pyproject.toml`;
  `Cargo.lock` follows on the next build, and a test fails when they differ.
- `tools/yajna.nvim/` is the Neovim plugin (plain Lua, no binary). Its headless tests run
  with `nvim --headless -u NONE --cmd "set rtp^=tools/yajna.nvim" -l tools/yajna.nvim/tests/run.lua`
  and as `checks.yajna-nvim`.
- The index (`tools/yajna/src/index.rs`) is a cache outside the repo (ADR-0019); every
  query command and the site read it and rebuild it when stale. A new table or column
  bumps `SCHEMA` there.
- Integration tests set `YAJNA_FIXED_TIME`, which makes new date IDs that time plus a
  sequence (`EXP-20261021-000001`); leave it unset everywhere else.
- `tools/zotero/` and `tools/corpus/` are run from a lab root, never from here.
- Releases for machines without Nix: tag `vX.Y.Z` matching `tools/yajna/Cargo.toml` and
  `.github/workflows/release.yml` attaches the six binaries to the GitHub release.
- Never install tools ad hoc; add them to `flake.nix`.

## Trying changes against a real notebook

Run the dev-shell `yajna` with `--root <path to a lab checkout>` or from inside one, and
finish with `yajna validate` there. Do not commit in the lab repo from here.

## Documents

- Decisions that change the architecture get an ADR in `docs/decisions/` and a row in its
  README.
- `docs/conventions.md` is the writer's cheat sheet and must stay in step with the
  schemas and templates.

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
- `yajna validate` (or `nix flake check`, which runs it as `checks.notes`) must pass.

## Git

- Commit only when asked, with conventional-commit subjects (`feat(yajna): ...`,
  `docs(architecture): ...`); stage by path, never `git add -A`. One concern per commit.
- `flake.lock` changes only through `nix flake update` or `nix flake lock`.
- Do not push, force-push or touch branches on GitHub unasked. The `v1` branch holds the
  repo's earlier contents and stays as it is.
