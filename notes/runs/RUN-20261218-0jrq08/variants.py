"""EXP-20261218-0jm6ws: write three Cargo projects with yajna's dependencies and an empty
main: full (as tools/yajna/Cargo.toml lists them), cli (without yajna-serve and notify),
cli-nodata (without yajna-xet too); the workspace's release profile and lock file.

usage: python3 -I variants.py <repo> <dir>
"""
import os, re, shutil, sys

repo, out = sys.argv[1], sys.argv[2]
toml = open(f"{repo}/tools/yajna/Cargo.toml").read()
deps = re.search(r"^\[dependencies\]\n(.*?)\n\n", toml, re.S | re.M).group(1).splitlines()
deps = [d.replace('path = "../', f'path = "{repo}/tools/') for d in deps if d.strip()]
drop = {"full": set(), "cli": {"yajna-serve", "notify"}, "cli-nodata": {"yajna-serve", "notify", "yajna-xet"}}
profile = re.search(r"^\[profile\.release\]\n(.*?)\n\n", open(f"{repo}/tools/Cargo.toml").read(), re.S | re.M).group(1)
for name, gone in drop.items():
    d = os.path.join(out, name)
    os.makedirs(f"{d}/src", exist_ok=True)
    kept = [l for l in deps if l.split("=")[0].strip() not in gone]
    with open(f"{d}/Cargo.toml", "w") as f:
        f.write(f'[package]\nname = "v-{name}"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\n'
                + "\n".join(kept) + f"\n\n[profile.release]\n{profile}\n\n[workspace]\n")
    with open(f"{d}/src/main.rs", "w") as f:
        f.write("fn main() {}\n")
    shutil.copy(f"{repo}/tools/Cargo.lock", f"{d}/Cargo.lock")
    print(name, len(kept), "dependencies")
