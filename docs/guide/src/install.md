# Install

yajna is one static binary with its schemas and templates built in. Pick whichever way of
getting it suits the machine.

## With Nix

The repository is a flake. Try it without installing:

```sh
nix run github:leoank/yajna -- --version
```

Install it into your profile:

```sh
nix profile install github:leoank/yajna
```

Or add it as an input to a flake you already have, such as a notebook repository's own
flake or a NixOS, nix-darwin or home-manager configuration:

```nix
{
  inputs.yajna.url = "github:leoank/yajna";

  outputs = { self, nixpkgs, yajna, ... }: {
    # in a dev shell
    devShells.aarch64-darwin.default = nixpkgs.legacyPackages.aarch64-darwin.mkShell {
      packages = [ yajna.packages.aarch64-darwin.yajna ];
    };
    # or in home-manager: home.packages = [ yajna.packages.${pkgs.system}.yajna ];
  };
}
```

The flake builds for `x86_64-linux`, `aarch64-linux` and `aarch64-darwin`; nixpkgs no longer has
Intel macOS, which takes a binary from a release. It also provides `packages.yajna-nvim`, the [Neovim plugin](guides/neovim.md).

A notebook repository usually pins yajna in its own `flake.nix`, so `nix develop` in the
notebook gives everyone the same version. Update it with `nix flake update yajna`.

## Without Nix

Every [release](https://github.com/leoank/yajna/releases/latest) carries a binary for each of these machines, with its
SHA-256 checksum beside it. Download the archive for yours, check it, unpack it and put `yajna` on your `PATH`:

| Machine | `target` |
|---------|---------|
| Linux, x86-64 (static) | `x86_64-unknown-linux-musl` |
| Linux, ARM64 (static) | `aarch64-unknown-linux-musl` |
| macOS, Apple silicon | `aarch64-apple-darwin` |
| macOS, Intel | `x86_64-apple-darwin` |
| Windows, x86-64 | `x86_64-pc-windows-msvc` |
| Windows, ARM64 | `aarch64-pc-windows-msvc` |

```sh
target=aarch64-apple-darwin
base=https://github.com/leoank/yajna/releases/latest/download
curl -fLO $base/yajna-$target.tar.gz
curl -fLO $base/yajna-$target.sha256
shasum -a 256 -c yajna-$target.sha256
tar xzf yajna-$target.tar.gz
install yajna ~/.local/bin/
yajna --version
```

On Windows, in PowerShell:

```powershell
$target = "x86_64-pc-windows-msvc"   # aarch64-pc-windows-msvc on ARM
$base = "https://github.com/leoank/yajna/releases/latest/download"
Invoke-WebRequest "$base/yajna-$target.zip" -OutFile yajna.zip
(Get-FileHash yajna.zip -Algorithm SHA256).Hash   # compare with yajna-$target.sha256
Expand-Archive yajna.zip -DestinationPath "$env:LOCALAPPDATA\yajna"
& "$env:LOCALAPPDATA\yajna\yajna.exe" --version
```

A release's files are there under its tag too, `yajna-<tag>-<target>`, for a version you want to keep to.

Add that folder to your `PATH` to run `yajna` anywhere. yajna calls `git`, so Git for
Windows must be installed. The test suite runs on Linux and macOS only.

On macOS, a binary downloaded with a browser is quarantined; `curl` downloads are not. If
macOS refuses to run it, clear the flag with `xattr -d com.apple.quarantine yajna`.

The Nix flake builds the same code; a release is only a tagged commit.

## From source

```sh
git clone https://github.com/leoank/yajna
cd yajna
nix develop            # or any Rust toolchain
cargo build --release --manifest-path tools/Cargo.toml   # the binary is tools/target/release/yajna
```

## Check it works

```sh
yajna --version
yajna --help
```

Run `yajna` inside a notebook with no arguments for an interactive menu. Outside one it
says it cannot find `yajna.toml`; the [Quickstart](quickstart.md) makes one.

## Shell completion

yajna completes its subcommands and flags, and the IDs an argument takes from the notebook
you are in, each with its title or what its experiment says about it. A command offers only
what it can act on: `yajna run shell RUN-<Tab>` the runs with a commit, `run reproduce` those
with outputs or metrics to compare, `run record` those not done, `run clean` those with a
worktree, the second run of `run diff` those of the first one's experiment, a review's
thread commands the open reviews. `--project`, `--experiment` and `yajna show` complete
theirs.

Completion matches the start of an ID. To find one by what it is, leave it out: on a
terminal, `yajna run shell`, `run reproduce`, `run record`, `run diff`, `show` and `timeline`
open a picker over every ID of the kind, narrowed as you type words of its title. Load it at shell startup, so it always matches the yajna on your PATH:

```sh
# zsh, in ~/.zshrc (with compinit loaded)
source <(COMPLETE=zsh yajna)
# bash, in ~/.bashrc
source <(COMPLETE=bash yajna)
# fish, in ~/.config/fish/config.fish
COMPLETE=fish yajna | source
```

## Optional companions

- **git** is how the notebook keeps its history; yajna assumes the notebook is a git
  repository.
- **[Claude Code plugin](guides/claude-code.md)** for agents that work in the notebook.
- **[Neovim plugin](guides/neovim.md)** to follow `[[links]]` from the editor.
- **Zotero** with Better BibTeX if you cite papers ([References](guides/references.md)).
- **[pandoc](https://pandoc.org)** to [sync](guides/docs-and-sync.md) pages that cite
  papers: it renders their citations and reference list. Nothing else needs it.
