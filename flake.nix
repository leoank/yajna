{
  description = "yajna: a notebook for work done with coding agents, in plain markdown and git";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  # builds the CLI's dependencies in a derivation of their own, so a change to yajna
  # rebuilds yajna alone (EXP-20261218-crmb4p: 28 s instead of a whole build)
  inputs.crane.url = "github:ipetkov/crane";

  outputs = { self, nixpkgs, crane, ... }:
    let
      # the one version of everything here (tools/Cargo.toml's workspace)
      version = (builtins.fromTOML (builtins.readFile ./tools/Cargo.toml)).workspace.package.version;
      systems = [ "aarch64-darwin" "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      # The yajna CLI's build with crane: what the dependencies and the CLI share, the
      # dependencies alone, and the tests over the workspace.
      cli = pkgs:
        let
          craneLib = crane.mkLib pkgs;
          common = {
            pname = "yajna";
            inherit version;
            # only what the binary is built from: a commit to the notebook, the docs or
            # anything else in the repo does not rebuild it (the tests read templates/ and
            # the plugin too)
            src = nixpkgs.lib.fileset.toSource {
              root = ./.;
              fileset = nixpkgs.lib.fileset.unions [ ./tools ./schema ./templates ./plugins ];
            };
            # the workspace is tools/: the CLI, the yajna-serve library it links (ADR-0027)
            # and yajna-xet; schema/ and templates/ beside it are embedded
            postUnpack = "sourceRoot=$sourceRoot/tools";
            cargoLock = ./tools/Cargo.lock;
            cargoToml = ./tools/Cargo.toml;
            doCheck = false;
            # saarthi's client generates its code from its protocol (ADR-0063)
            nativeBuildInputs = [ pkgs.protobuf ];
          };
          deps = craneLib.buildDepsOnly common;
        in {
          package = craneLib.buildPackage (common // {
            cargoArtifacts = deps;
            cargoExtraArgs = "--locked -p yajna";
            # lib.getExe (home-manager, nix run) warns without it
            meta.mainProgram = "yajna";
          });
          # `cargo test` over the workspace: the CLI's, the server's and the Xet format's
          # tests; the graduate test drives `git subtree`, the sync test renders citations
          # with pandoc and the hub test reaches it through netcat, as a spark through
          # `sandhi connect`
          tests = craneLib.cargoTest (common // {
            # the shared arguments keep the package's build free of tests; this one runs them
            doCheck = true;
            cargoArtifacts = deps;
            cargoTestExtraArgs = "--workspace";
            nativeBuildInputs = [ pkgs.protobuf pkgs.git pkgs.pandoc pkgs.netcat ];
          });
          # clippy over the workspace, tests included, on the same dependencies
          clippy = craneLib.cargoClippy (common // {
            cargoArtifacts = deps;
            cargoClippyExtraArgs = "--workspace --all-targets -- --deny warnings";
          });
          # `cargo fmt --check`, at the width in tools/rustfmt.toml
          fmt = craneLib.cargoFmt common;
        };
      # What a lab runs beside the CLI, from its own root: Zotero's library into its bibliography
      # and a plan applied to it, and published protocols fetched as fixtures.
      labTools = pkgs: {
        zotero-export = pkgs.writeShellApplication {
          name = "zotero-export";
          runtimeInputs = [ pkgs.curl pkgs.python3 ];
          text = builtins.readFile ./tools/zotero/export.sh;
        };
        zotero-organize = pkgs.writers.writePython3Bin "zotero-organize" { doCheck = false; } (builtins.readFile ./tools/zotero/organize.py);
        corpus = pkgs.writers.writePython3Bin "corpus" { doCheck = false; } (builtins.readFile ./tools/corpus/corpus.py);
      };
    in {
      packages = forAll (pkgs: rec {
        # The yajna CLI (ADR-0017): one static binary with schema/ and templates/ embedded,
        # built with crane; its tests run in checks.yajna (`nix flake check`, CI), not in
        # every build that installs it.
        yajna = (cli pkgs).package;
        default = yajna;
        # Protocols as code (docs/protocol-framework.md, ADR-0037): a standard-library Python
        # package; `yajna-protocol ir|render|page`. Its tests run in the check phase.
        yajna-protocol = pkgs.python3Packages.buildPythonApplication {
          pname = "yajna-protocol";
          inherit version;
          pyproject = true;
          src = ./tools/yajna-protocol;
          build-system = [ pkgs.python3Packages.setuptools ];
          nativeCheckInputs = [ pkgs.python3Packages.jsonschema ];
          checkPhase = ''
            runHook preCheck
            PYTHONPATH=src''${PYTHONPATH:+:$PYTHONPATH} python -m unittest discover -s tests -v
            runHook postCheck
          '';
          meta.mainProgram = "yajna-protocol";
        };
        # The web app (ADR-0041): React, type-checked and bundled with tsc and esbuild from
        # nixpkgs over the locked npm dependencies. `nix run .#web` copies it into
        # tools/yajna-serve/web/dist, which is committed and embedded in the binary.
        yajna-web = pkgs.stdenv.mkDerivation {
          pname = "yajna-web";
          inherit version;
          src = ./tools/yajna-serve/web;
          npmDeps = pkgs.importNpmLock { npmRoot = ./tools/yajna-serve/web; };
          npmFlags = [ "--ignore-scripts" ];
          nativeBuildInputs = [ pkgs.nodejs pkgs.importNpmLock.npmConfigHook pkgs.esbuild pkgs.typescript ];
          buildPhase = "sh build.sh";
          installPhase = "cp -r dist $out";
        };
        # The app's screens opened in a browser (tools/yajna-serve/web/check/screens.py): `nix run
        # .#screens -- --shots <dir>` with the `yajna` on PATH, `checks.screens` with this one.
        screens = pkgs.writeShellApplication {
          name = "yajna-screens";
          runtimeInputs = [ pkgs.git (pkgs.python3.withPackages (ps: [ ps.playwright ])) ];
          text = ''
            export PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS=1 PYTHONDONTWRITEBYTECODE=1
            export PLAYWRIGHT_BROWSERS_PATH=${pkgs.playwright-driver.selectBrowsers {
              withChromiumHeadlessShell = true; withChromium = false; withFirefox = false; withWebkit = false; withFfmpeg = false;
            }}
            exec python3 ${./tools/yajna-serve/web/check}/screens.py "$@"
          '';
        };
        # Neovim plugin (phase 0c): follow [[ID]] links and @citekeys, find entities, backlinks.
        yajna-nvim = pkgs.vimUtils.buildVimPlugin {
          pname = "yajna.nvim";
          inherit version;
          src = ./tools/yajna.nvim;
        };
        # The user guide for GitHub Pages: mdBook, with the CLI reference, page types and
        # design section generated by docs/guide/build.py.
        docs = pkgs.runCommand "yajna-docs" {
          nativeBuildInputs = [ yajna pkgs.mdbook pkgs.python3 ];
        } ''
          python3 ${./docs/guide/build.py} ${self} $out
        '';
      });

      # The node as a user service (ADR-0049): `imports = [ yajna.homeManagerModules.node ];`
      # then `services.yajna-node.enable = true;` in a home-manager configuration.
      homeManagerModules = rec {
        node = import ./nix/node.nix self;
        # the hub (ADR-0050): `services.yajna-hub.enable = true;` on ghost001
        hub = import ./nix/hub.nix self;
        default = node;
      };

      apps = forAll (pkgs: {
        # run from a lab's root: `nix run github:leoank/yajna#zotero-export`
        zotero-export = { type = "app"; program = nixpkgs.lib.getExe (labTools pkgs).zotero-export; };
        zotero-organize = { type = "app"; program = nixpkgs.lib.getExe (labTools pkgs).zotero-organize; };
        corpus = { type = "app"; program = nixpkgs.lib.getExe (labTools pkgs).corpus; };
        # `nix run .#web`: rebuild the web app's committed bundle.
        web = {
          type = "app";
          program = toString (pkgs.writeShellScript "yajna-web" ''
            set -eu
            dest=tools/yajna-serve/web/dist
            [ -f tools/yajna-serve/web/package.json ] || { echo "run from the yajna repo root" >&2; exit 1; }
            rm -rf "$dest"
            cp -r ${self.packages.${pkgs.system}.yajna-web} "$dest"
            chmod -R u+w "$dest"
            echo "$dest: rebuilt"
          '');
        };
      });

      devShells = forAll (pkgs:
        let
          # Runs the checked-out source, so edits under tools/yajna take effect immediately.
          yajnaDev = pkgs.writeShellScriptBin "yajna" ''
            exec cargo run --quiet --manifest-path "''${YAJNA_SRC:?run inside nix develop}/Cargo.toml" -- "$@"
          '';
          # Likewise the protocol framework, from tools/yajna-protocol/src.
          python = pkgs.python3.withPackages (ps: [ ps.jsonschema ]);
          protocolDev = pkgs.writeShellScriptBin "yajna-protocol" ''
            PYTHONPATH="''${YAJNA_PROTOCOL_SRC:?run inside nix develop}''${PYTHONPATH:+:$PYTHONPATH}" \
              exec ${python}/bin/python3 -m yajna_protocol "$@"
          '';
        in {
          default = pkgs.mkShell {
            packages = [ yajnaDev protocolDev pkgs.git pkgs.cargo pkgs.rustc pkgs.clippy pkgs.rustfmt pkgs.rust-analyzer python pkgs.mdbook pkgs.pandoc
              # the headless tests of tools/yajna.nvim
              pkgs.neovim
              # the web app (tools/yajna-serve/web, ADR-0041)
              pkgs.nodejs pkgs.esbuild pkgs.typescript
              # what the CLI's build needs beside cargo (ADR-0063)
              pkgs.protobuf ];
            shellHook = ''
              export YAJNA_SRC="$PWD/tools/yajna"
              export YAJNA_PROTOCOL_SRC="$PWD/tools/yajna-protocol/src"
            '';
          };
        });

      checks = forAll (pkgs: {
        # `cargo test` over the workspace, on the package's dependencies (crane)
        yajna = (cli pkgs).tests;
        clippy = (cli pkgs).clippy;
        fmt = (cli pkgs).fmt;
        # this repo is a project-shaped yajna repo: its own notebook must validate
        notes = pkgs.runCommand "yajna-notes" {
          nativeBuildInputs = [ self.packages.${pkgs.system}.yajna ];
        } ''
          cd ${self}
          yajna --root . validate
          # and so must the protocol framework's example lab (the guide's worked example)
          yajna --root tools/yajna-protocol/examples/lab validate
          touch $out
        '';
        # this repo's own copy of the skills (`yajna skill`) is the plugin's, which the CLI embeds
        skill-current = pkgs.runCommand "yajna-skill-current" { } ''
          # how a lesson is taught is printed by the binary, not written beside the skill
          diff -r --exclude method ${./.claude/skills} ${./plugins/yajna/skills} \
            || { echo ".claude/skills/ is stale: run yajna skill" >&2; exit 1; }
          touch $out
        '';
        # the conventions and the skill are what the rules in docs/rules/ assemble to
        rules-current = pkgs.runCommand "yajna-rules-current" { nativeBuildInputs = [ pkgs.python3 ]; } ''
          python3 ${self}/docs/rules/assemble.py --check ${self} >&2
          touch $out
        '';
        # the committed bundle of the web app is what its source builds to
        web-bundle = pkgs.runCommand "yajna-web-bundle" { } ''
          diff -r ${self.packages.${pkgs.system}.yajna-web} ${./tools/yajna-serve/web/dist} \
            || { echo "tools/yajna-serve/web/dist is stale: run nix run .#web" >&2; exit 1; }
          touch $out
        '';
        # the prose names only commands, flags, records, page types and variables that exist
        prose-current = pkgs.runCommand "yajna-prose-current" {
          nativeBuildInputs = [ self.packages.${pkgs.system}.yajna pkgs.python3 ];
        } ''
          python3 ${self}/docs/guide/prose.py ${self}
          touch $out
        '';
        # the quickstart works, and its page shows the commands that were run
        quickstart = pkgs.runCommand "yajna-quickstart" {
          nativeBuildInputs = [ self.packages.${pkgs.system}.yajna pkgs.git ];
          GIT_AUTHOR_NAME = "ada"; GIT_AUTHOR_EMAIL = "ada@example.org";
          GIT_COMMITTER_NAME = "ada"; GIT_COMMITTER_EMAIL = "ada@example.org";
        } ''
          export HOME=$TMPDIR; sed "s|/usr/bin/env bash|$SHELL|" ${./docs/guide/quickstart.sh} > run.sh
          bash run.sh
          sed -E 's/^[A-Z]+=\$\((.*) \| id\)$/\1/; s/\$(PRJ|EXP|RUN)/\1/g' run.sh > commands
          sed -n '/^```console/,/^```$/s/^\$ //p' ${./docs/guide/src/quickstart.md} | grep -v 'yajna serve' \
            | sed -E 's/(PRJ|EXP|RUN)-[0-9a-z-]+/\1/g' > shown
          if grep -vxFf commands shown; then
            echo "quickstart.md shows a command that docs/guide/quickstart.sh does not run" >&2; exit 1
          fi
          touch $out
        '';
        # what a lab runs from its root builds (shellcheck, and Python that compiles) and starts
        lab-tools = pkgs.runCommand "yajna-lab-tools" {
          nativeBuildInputs = builtins.attrValues (labTools pkgs);
        } ''
          corpus --help | grep -q search
          # without a key it says which, and touches nothing
          if zotero-organize 2>&1 | tee said; test "''${PIPESTATUS[0]}" = 0; then exit 1; fi
          grep -q ZOTERO_API_KEY said
          if zotero-export 2> said; then exit 1; fi
          grep -q "run from a lab root" said
          touch $out
        '';
        # the guide builds and every relative link in it resolves
        docs = self.packages.${pkgs.system}.docs;
        # every screen of the app, opened on a phone and a desktop, light and dark
        screens = pkgs.runCommand "yajna-screens-check" {
          nativeBuildInputs = [ self.packages.${pkgs.system}.yajna self.packages.${pkgs.system}.screens ];
          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.inter pkgs.dejavu_fonts ]; };
        } ''
          export HOME=$TMPDIR; yajna-screens
          touch $out
        '';
        # the protocol framework's tests, including the IR against its JSON schema
        yajna-protocol = self.packages.${pkgs.system}.yajna-protocol;
        # the node's module evaluates to a service that runs `yajna node run`, with home-manager's
        # options stubbed: launchd on macOS, systemd on Linux
        node-module =
          let
            lib = nixpkgs.lib;
            stubs = {
              options.launchd.agents = lib.mkOption { type = lib.types.attrsOf lib.types.anything; default = { }; };
              options.systemd.user.services = lib.mkOption { type = lib.types.attrsOf lib.types.anything; default = { }; };
              options.xdg.configFile = lib.mkOption { type = lib.types.attrsOf lib.types.anything; default = { }; };
              options.home.homeDirectory = lib.mkOption { type = lib.types.str; default = "/home/test"; };
              options.assertions = lib.mkOption { type = lib.types.listOf lib.types.anything; default = [ ]; };
            };
            eval = m: c: lib.evalModules { modules = [ m stubs c ]; specialArgs = { inherit pkgs; }; };
            command = ev: unit: if pkgs.stdenv.hostPlatform.isDarwin
              then lib.concatStringsSep " " ev.config.launchd.agents.${unit}.config.ProgramArguments
              else ev.config.systemd.user.services.${unit}.Service.ExecStart;
            # the node linked to a hub through `sandhi connect` (ADR-0050), and the hub
            node = command (eval self.homeManagerModules.node {
              services.yajna-node = { enable = true; port = 7999; hub.url = "http://h:7465"; hub.tokenFile = "/run/t"; hub.proxyCommand = "sandhi connect %h %p"; };
            }) "yajna-node";
            # what starts a lesson's teacher (ADR-0063), as the CLI reads it
            learn = (eval self.homeManagerModules.node {
              services.yajna-node = { enable = true; learn = { hub = "http://h:7700"; tokenFile = "/run/s"; node = "bench1"; }; };
            }).config.xdg.configFile."yajna/learn.toml".source;
            hub = command (eval self.homeManagerModules.hub { services.yajna-hub.enable = true; }) "yajna-hub";
          in
          pkgs.runCommand "yajna-node-module" { } ''
            echo ${lib.escapeShellArg node} | grep -Eq "bin/yajna.* node run --port 7999 --hub http://h:7465 --hub-token-file /run/t --hub-proxy-command '?sandhi connect %h %p'?$" \
              || { echo "unexpected node: ${node}" >&2; exit 1; }
            echo ${lib.escapeShellArg hub} | grep -q 'bin/yajna.* hub run --listen 127.0.0.1:7465$' \
              || { echo "unexpected hub: ${hub}" >&2; exit 1; }
            printf '%s\n' 'hub = "http://h:7700"' 'node = "bench1"' 'teacher = "saarthi"' 'token_file = "/run/s"' \
              | diff - ${learn} || { echo "unexpected learn.toml" >&2; exit 1; }
            touch $out
          '';
        # the review tests drive the CLI and git against a scratch repo
        yajna-nvim = pkgs.runCommand "yajna-nvim-tests" {
          nativeBuildInputs = [ pkgs.neovim pkgs.git self.packages.${pkgs.system}.yajna ];
        } ''
          export HOME=$TMPDIR YAJNA_BIN=yajna
          nvim --headless -u NONE --cmd "set rtp^=${self}/tools/yajna.nvim" -l ${self}/tools/yajna.nvim/tests/run.lua
          touch $out
        '';
      });
    };
}
