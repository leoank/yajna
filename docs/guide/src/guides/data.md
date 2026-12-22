# Data

Large files do not go into git. They go into a *store*, and a page in git says what each one is and names it by its
hash, so a result still points at its data years later, on another machine.

```console
$ yajna data add scan.tif --project PRJ-0001
note: added /scan.tif to .gitignore
note: ART-20261022-cx9k4w: scan.tif stored in local (6.0 MB, 0 B of it already there)
notes/projects/PRJ-0001-yeast-heat-shock/artifacts/ART-20261022-cx9k4w-scan-tif.md
```

The file stays where it is. Its page, an `ART`, is for you to fill: what it is and how it was made. A folder, such as an
imaging session, becomes one page: `yajna data add <folder>`.

A file is cut into chunks by its content, so versions of a dataset or a checkpoint share what did not change.

```console
$ yajna data status
ART-20261022-cx9k4w  scan.tif  6.0 MB  here  local: whole  (1 copy)
```

## Copies

`local` is on this machine. Other stores are named in `~/.config/yajna/config.toml`:

```toml
[stores]
lab  = "/mnt/lab-storage/yajna-store"                 # a mounted disk
gpu1 = { ssh = "gpu1", path = "/data/yajna-store" }   # needs only ssh, sh and tar there
```

```sh
yajna data push --to lab                # copy there what it does not have
yajna data get ART-20261022-cx9k4w      # write the file out where its page says, checked
yajna data get ART-20261022-cx9k4w --only '*.tif'   # part of a folder
yajna data pull --from lab              # into local, without writing files out
```

`git clone` and `checkout` fetch no data: you get what you ask for.

## A run's outputs

Outputs of 1 MB or more are stored when they are [recorded on a run](runs.md#reproducible-compute-runs), and `yajna data get
RUN-…` brings them back.

## Before a commit

```console
$ yajna data check --staged
nothing staged is over 5.0 MB
```

It lists what is too large for git with the command that stores each instead, and exits 1, so it works as a pre-commit
hook.

## Freeing space

```sh
yajna data free ART-20261022-cx9k4w                # delete the written-out copy, when a store holds it
yajna data drop ART-20261022-cx9k4w --from local   # remove it from a store, when another holds it whole
```

`drop` refuses unless `[data] copies` other stores hold every file whole. Nothing else ever removes data, and an agent
does neither unless you ask.

## Next

- [`[data]` in yajna.toml](../reference/config.md#data) has the limits, the compression and where `push` goes.
- [Data stores](../design/data.md) has the format, which is Hugging Face's Xet, byte for byte.
