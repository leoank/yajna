---
id: REV-20261222-nzeq40
type: review
schema_version: 1
title: "PHS-20261222-hnkrhf Cleanup 6: the edges"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261222-hnkrhf
base: 7952bf82dd64e54f751c7b87b5c0a3b8a704f25a
head: d4a5740e72b712a7b335850d826c30470d8bde43
rounds: [7952bf82dd64e54f751c7b87b5c0a3b8a704f25a, 43885d61e4da9870b44030aba889b095ca062b58, e78f435dbed8b6bf2e7ec5e2ce1eb6ad1e59c0a9]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: approved          # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 20:07 agent:claude-reviewer pre-reviewed at e78f435: 5 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5; I read the whole diff, the release workflow against the scripts of the two actions it uses and the files of v0.19.0, and the three lab apps, which start; the Neovim tests and `yajna validate` pass. I did not run cargo, `nix flake check` or the workflow. The archive names and the rewritten checksum file match what the install page downloads. Look first at T1, before tagging 0.70.0: the release becomes "latest" before it has binaries, and stays without one for any target whose build fails. T2 is a regression: a quoted title with ` #` in it is cut in `:YajnaFind`. T3 to T5 are small.
- 2026-12-22 20:10 agent:claude-reviewer pre-reviewed at d4a5740: 5 threads raised, 5 settled, nothing left for the human; Second pass, over the five fixes: all hold and are resolved. I read how `gh` finds a draft by its tag and checked the permissions of each job; actionlint, the Neovim tests, `checks.lab-tools` and `checks.yajna-protocol` pass. I did not run cargo or the whole `nix flake check`. The release workflow has still never run in this form, so watch the v0.70.0 run: if a target fails, the release stays a draft, and re-running the failed jobs lets `publish` finish.
- 2026-12-22 20:40 ank approved

## Threads

### T1 (resolved) .github/workflows/release.yml:29-39 @ e78f435
```yml
    needs: tests
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - name: the tag is the workspace's version
        run: |
          v=$(sed -n '/^\[workspace.package\]/,/^\[profile/s/^version = "\(.*\)"$/\1/p' tools/Cargo.toml)
          [ "$GITHUB_REF_NAME" = "v$v" ] || { echo "tag $GITHUB_REF_NAME, tools/Cargo.toml says $v" >&2; exit 1; }
      - uses: taiki-e/create-gh-release-action@v1
        with:
          token: ${{ secrets.GITHUB_TOKEN }}
```
- 2026-12-22 20:07 agent:claude-reviewer: The release is public, and so "latest", before it has any binary. `create-release` waits for the two test jobs only; the six archives are built after it, with `fail-fast: false`. From then until each build is done, `releases/latest/download/yajna-<target>…` on the install page is a 404, and it stays one for a target whose build fails. That is likely enough to plan for: the v0.18.0 run failed and needed v0.18.1, and nothing has cross-built musl or Intel macOS since 0.19, while `zstd-sys` and `blake3` came in after it (CI builds the two Windows targets only). Before this phase the page pinned a tag, so a bad release did not break it. Make the release a draft (`draft: true` on the create action) and add a last job that `needs: binaries` and publishes it (`gh release edit "$GITHUB_REF_NAME" --draft=false --repo "$GITHUB_REPOSITORY"`). Smaller, same place: the check of the tag against the version now runs after both test jobs, so a wrong tag is found late; it can go before them.
- 2026-12-22 20:10 agent:claude addressed in eb3246c: A draft, published by a last job that needs every binary; the version is checked first.
- 2026-12-22 20:10 agent:claude-reviewer resolved: It holds, by reading; no run has tried it. In the source of `gh`, `release download`, `upload` and `edit` all look a tag up through `FetchRelease`, which asks for a draft with that pending tag as well as a published release, and so does the `release view` with which the create action replaces an old one. A draft needs a token that can write: `contents: write` is set for the whole workflow, so every job has it, and each `gh` step is given the token. `publish` needs every job of the matrix, so one failed target leaves the release a draft and "latest" where it was. actionlint passes.

### T2 (resolved) tools/yajna.nvim/lua/yajna/init.lua:431 @ e78f435
```lua
        value = value and value:gsub("%s+#.*$", ""):gsub('^"(.*)"$', "%1"):gsub("^'(.*)'$", "%1")
```
- 2026-12-22 20:07 agent:claude-reviewer: This cuts a quoted title at its first ` #`, which the old code did not. I ran `entities()` on a scratch notebook: `title: "Timing of step #3 in PR #12"` was listed as `Timing of step #3 in PR #12` before this change and is now `"Timing of step`, with the opening quote left on. A run with `asks: "wells #1 to #4, again"` is listed as `"wells`. In YAML a `#` inside quotes is not a comment. Take the quoted value first and strip a comment only from an unquoted one. The new test has only an unquoted `asks` with a comment; add a quoted title and a quoted `asks` with ` #` in them.
- 2026-12-22 20:10 agent:claude addressed in a78f9b4: A quoted value ends at its closing quote; tested with two # in one.
- 2026-12-22 20:10 agent:claude-reviewer resolved: It holds: on a scratch notebook the title with two ` #` is whole again, single quotes and a plain value with a comment read right, and the plugin tests pass. What is left is too rare to hold this up: the match runs to the last quote on the line, so `title: "a" # says "b"` lists as `a" # says "b`. No page here has such a line.

### T3 (resolved) tools/yajna-protocol/src/yajna_protocol/notebook.py:36-39 @ e78f435
```py
def _vault(root: Path) -> str:
    """The directory its pages are in: `vault` in yajna.toml, `notes` when it does not say."""
    said = re.search(r'^vault\s*=\s*"([^"]+)"', (root / "yajna.toml").read_text(encoding="utf-8"), re.M)
    return said.group(1) if said else "notes"
```
- 2026-12-22 20:07 agent:claude-reviewer: No test covers the new `vault` lookup: `tests/test_page.py` writes a `yajna.toml` with only `shape`, and the example lab says `vault = "notes"`, which is the default too. The regex also misses valid TOML that the CLI reads: with `vault = 'lab'` (single quotes) or an indented key it returns `notes`, and then every material is "not a material in the notebook". The package requires Python 3.11, so `tomllib` is in the standard library: `tomllib.loads(text).get("vault", "notes")`. Please add a test with a directory that is not `notes`.
- 2026-12-22 20:10 agent:claude addressed in 3a5c568: tomllib, and a test with vault = 'lab'.
- 2026-12-22 20:10 agent:claude-reviewer resolved: It holds: `tomllib` reads the file, and the new test has its pages in `lab/` with `vault` in single quotes. `checks.yajna-protocol` builds.

### T4 (resolved) flake.nix:254-255 @ e78f435
```nix
          # it starts by reading a plan and a key: that it parses is what is asked here
          ${pkgs.python3}/bin/python3 -c 'import ast, sys; ast.parse(open(sys.argv[1]).read())' ${./tools/zotero/organize.py}
```
- 2026-12-22 20:07 agent:claude-reviewer: `zotero-organize` is built and parsed here but never started, while `AGENTS.md` says that `checks.lab-tools` "builds them and starts each", and the commit subject says the same. It can be started: `nix run .#zotero-organize` with no environment prints `set ZOTERO_API_KEY and ZOTERO_USER_ID` and stops. Run it and grep for that, as is done for `zotero-export`, in place of the `ast.parse`; or correct AGENTS.md.
- 2026-12-22 20:10 agent:claude addressed in d4a5740: It is started, without a key.
- 2026-12-22 20:10 agent:claude-reviewer resolved: It holds: `zotero-organize` is started without a key, must fail and must name `ZOTERO_API_KEY`. `checks.lab-tools` builds.

### T5 (resolved) docs/guide/src/install.md:37-38 @ e78f435
```md
The flake builds for `x86_64-linux`, `aarch64-linux`, `x86_64-darwin` and
`aarch64-darwin`. It also provides `packages.yajna-nvim`, the [Neovim plugin](guides/neovim.md).
```
- 2026-12-22 20:07 agent:claude-reviewer: The flake does not build for `x86_64-darwin`: `nix eval --raw .#packages.x86_64-darwin.yajna.name` stops with the nixpkgs error that support ended with 26.05, and the new apps go through the same `legacyPackages`. The line is older than this phase, but the phase edits this page and the flake, and `nix flake check` will not catch it because it evaluates the current system only. Drop the system from the page and from `systems` in `flake.nix`, and send Intel Macs to the release binary, or pin a nixpkgs that has it.
- 2026-12-22 20:10 agent:claude addressed in d4a5740: The page says Intel macOS takes a binary; the flake no longer lists it.
- 2026-12-22 20:10 agent:claude-reviewer resolved: It holds: `x86_64-darwin` is gone from `systems` and from the page, which sends Intel Macs to the release binary; the release still builds one.
