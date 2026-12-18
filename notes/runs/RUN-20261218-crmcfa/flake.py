"""EXP-20261218-crmb4p: write a scratch flake building yajna under three release profiles,
each as the repo's package does (buildRustPackage) and with crane (dependencies, yajna on
them, yajna after a one-line change). Sources: <dir>/<profile>/ and <dir>/<profile>-touched/.

usage: python3 -I flake.py <dir> <system> <nixpkgs rev> <profile>...
"""
import sys

d, system, rev, profiles = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
body = []
for p in profiles:
    body.append(f'''
        "{p}" = rust ./{p};
        "{p}-crane-deps" = deps ./{p};
        "{p}-crane" = craneLib.buildPackage (craneArgs ./{p} // {{ cargoArtifacts = deps ./{p}; }});
        "{p}-crane-touched" = craneLib.buildPackage (craneArgs ./{p}-touched // {{ cargoArtifacts = deps ./{p}; }});''')
open(f"{d}/flake.nix", "w").write(f'''{{
  # EXP-20261218-crmb4p: yajna under three release profiles. Written by flake.py.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/{rev}";
  inputs.crane.url = "github:ipetkov/crane";
  outputs = {{ nixpkgs, crane, ... }}:
    let
      pkgs = nixpkgs.legacyPackages.{system};
      craneLib = crane.mkLib pkgs;
      common = {{
        pname = "yajna"; version = "0.0.0";
        nativeBuildInputs = [ pkgs.pkg-config ];
        buildInputs = [ pkgs.sqlite pkgs.zstd ];
        doCheck = false;
      }};
      named = src: builtins.path {{ path = src; name = "source"; }};
      rust = src: pkgs.rustPlatform.buildRustPackage (common // {{
        src = named src;
        sourceRoot = "source/tools";
        cargoLock.lockFile = src + "/tools/Cargo.lock";
      }});
      craneArgs = src: common // {{
        inherit src;
        postUnpack = "sourceRoot=$sourceRoot/tools";
        cargoLock = src + "/tools/Cargo.lock";
        cargoToml = src + "/tools/Cargo.toml";
        cargoExtraArgs = "-p yajna";
      }};
      deps = src: craneLib.buildDepsOnly (craneArgs src);
    in {{
      packages.{system} = {{{"".join(body)}
      }};
    }};
}}
''')
