# yajna.toml

The file at the root of a notebook. Its presence is what makes a directory a notebook; every
command looks for the nearest one upwards from where it is run. `yajna init` writes it.

```toml
shape = "lab"                           # lab | project
namespace = "mylab"                     # this notebook's name in links from others
author = "ada"                          # your handle, the default author
vault = "notes"                         # the directory that holds the pages
timezone = "Europe/London"              # for log times and dates
bibliography = "references/library.bib" # the BibTeX file citations are checked against

[repos]                                 # other notebooks this one links to
growth = "github:ada/growth"
yajna = { url = "github:leoank/yajna", path = "../yajna/main" }

[docs]                                  # directories outside notes/ that hold doc pages
dirs = ["thesis"]

[sync]                                  # Google Docs
folder = "1AbCdEfGhIjKlMnOpQrStUvWxYz"  # the root folder in Drive (default: one yajna makes)
site_url = "https://you.github.io/notebook"

[files]                                 # what `yajna serve` shows of the disk
exclude = ["node_modules"]              # in every root, on top of .git

[[files.roots]]
name = "scratch"
path = "/scratch/$USER/runs"            # in or out of the repo; ~ and $VARS expanded
```

## Top level

`yajna init` writes every key of this table. *If missing* is what the CLI assumes when a key is left out.

| Key | `init` writes | If missing | Meaning |
|-----|---------------|------------|---------|
| `shape` | `lab` or `project` | `lab` | `lab` for a whole notebook with many projects; `project` for one project's notebook inside its code repository. See [The notebook](../concepts/notebook.md). |
| `namespace` | the directory name, or `--namespace` | none | How other notebooks refer to this one: `[[mylab/PRO-0012]]`. Needed by `graduate` and `worktree` in a project repository. |
| `author` | `$USER`, or `--author` | `unknown` | Your handle: lowercase letters, digits, `-`, `_`. The author of everything you create, unless `YAJNA_AUTHOR`, `.yajna/author` or `--author` says otherwise. Your log file for a day is `<date>.md`; other authors get `<date>.<author>.md`. |
| `vault` | `notes` | `notes` | The directory, relative to this file, that holds the pages. |
| `timezone` | the system's | `UTC` | An IANA time zone. Log lines, `created` dates and run times are written in it; IDs use UTC. |
| `bibliography` | `references/library.bib` (lab), `notes/references/library.bib` (project) | the same | The BibTeX file `@citekey` citations must resolve in. |

## `[repos]`

One entry per notebook this one links to, by namespace. The value is where it lives, or a
table with where it lives and where it is checked out:

```toml
[repos]
growth = "github:ada/growth"
yajna = { url = "github:leoank/yajna", path = "../yajna/main" }
```

A link `[[ns/ID]]` fails validation when `ns` is not listed. The target ID is checked, and
the Neovim plugin can follow it, only when `path` is given and exists on disk.

## `[docs]`

| Key | Meaning |
|-----|---------|
| `dirs` | Top-level directories outside `notes/` whose doc pages belong to the notebook. `yajna new doc --dir` adds to it. Only files with a yajna `id` and `type` there are pages. |

## `[sync]`

| Key | Meaning |
|-----|---------|
| `folder` | The ID of the Google Drive folder that is the root of the synced docs, which mirror the notebook's folders below it. Without it, yajna creates a folder named after the `namespace` in My Drive on the first sync and finds it again from then on. |
| `site_url` | The base URL of a published [static site](../guides/site.md). Links in a Google Doc to pages that are not synced point there; without it they are plain text. |

See [Docs and Google Docs](../guides/docs-and-sync.md).

## `[files]`

The directories *Files* in [the app](../guides/web-app.md#files) shows, live, from the disk of the machine
it runs on. Without the table they are `notes` and `code/`; in a project notebook the second is the
repository itself, named after the namespace, with the notebook left out.

| Key | Meaning |
|-----|---------|
| `exclude` | Names or globs hidden in every root, on top of `.git`, which always is. A pattern without `/` matches a file or directory name anywhere (`*.ckpt`); one with `/` matches the path below the root (`data/raw`), and a leading `/` anchors it (`/notes`). Nothing reads `.gitignore`. |
| `[[files.roots]]` | One table per root, replacing the default ones. |
| `name` | The first part of every path there (`scratch/run-17/train.log`): letters, digits, `.`, `_` and `-`. |
| `path` | Relative to the repository or absolute; `~` and `$VARS` are expanded, and a root whose variable is unset or whose directory is missing shows as missing rather than as an error, so one `yajna.toml` serves machines with different mounts. |
| `exclude` | More patterns for this root only. |
| `watch` | `auto` (the default), `poll` or `off`: how changes reach the app. |

Symlinks are followed, out of a root too; a link back to a directory above it is shown as
a loop and not entered. `yajna validate` checks names, patterns and `watch`; paths are not
checked, because they differ per machine.

## `[serve]`

| Key | Meaning |
|-----|---------|
| `worktrees` | `"all"` (the default): `yajna serve` serves every git worktree of the notebook, each under `/w/<branch>/`; `"this"`: only the checkout it runs in. |

## `[review]`

```toml
[review]
sign = ["conclusion", "protocol", "material"]
```

| Key | If missing | Meaning |
|-----|------------|---------|
| `sign` | as above | What of an agent's work waits for you: `conclusion` (an experiment it concluded), `experiment` (every experiment page it writes), `protocol`, `material`. Such a page must carry `review: pending` until it is approved. |

## `[data]`

```toml
[data]
push = ["lab"]
copies = 1
compression = "lz4"
git_max = "5MB"
outputs_min = "1MB"
```

| Key | If missing | Meaning |
|-----|------------|---------|
| `push` | none | The stores `yajna data push` copies to. Their addresses are each machine's own, under `[stores]` in the user config. |
| `copies` | 1 | How many other stores must hold a file whole before `yajna data drop` removes it from one. |
| `compression` | `lz4` | For new chunks. `zstd` is much smaller for images and tables, and readable by yajna only. |
| `git_max` | 5 MB | The largest file that may go into git, by `yajna data check`. |
| `outputs_min` | 1 MB | The smallest output of a run that is stored when it is recorded. |

See [Data](../guides/data.md).

## `learn.toml`

`~/.config/yajna/learn.toml` says what starts the teacher of a lesson on this machine. Without the file nothing does: a
lesson says what to type in an agent's session. With it, yajna is a client of a [saarthi](https://github.com/leoank/saarthi)
hub, of saarthi 0.30 or later, and starts the teacher as a session on this machine's own saarthi node, wakes it when you answer after you were away,
and resumes it when it has ended.

```toml
teacher = "saarthi"
hub = "http://hub.example:7700"
token_file = "~/.config/yajna/saarthi-token"
node = "bench1"
model = "opus"
```

| Key | If missing | Meaning |
|-----|------------|---------|
| `teacher` | `none` | `none` or `saarthi`. |
| `hub` | | The hub's address. |
| `token_file` | | The file with the client token the hub's admin page made for yajna on this machine. The token is a secret of the machine: `chmod 600`, and out of git and of the Nix store. yajna reads it when it uses it and writes it nowhere. |
| `node` | the machine's name | The hub's name for this machine. The notebook has to be under one of that node's spawn roots. |
| `model` | the node's | The model a teacher runs on. |
| `wait` | 540 | How long `yajna learn wait` waits for you, in seconds, before the teacher ends its turn. |

A server that runs reads the file when it starts, so start it again after a change; the commands read it each time. `yajna
learn doctor` says whether a teacher can be started from here, and why not. When a teacher it started stops on an error,
such as its account's limit, the lesson says which. A teacher runs in the `auto` permission
mode; what that holds back is shown in the lesson, and yajna never allows it by itself. Neither can an agent through a server it
started itself: such a server takes no answer of yours either. A server you run takes both from whoever has its token or your
socket, which on your machine an agent under your name can read. In a home-manager configuration
`services.yajna-node.learn.{hub, tokenFile, node, model, wait}` write the file.

## Other files yajna reads and writes

| Path | What |
|------|------|
| `notes/counters.yaml` | The next number for each counter prefix (`PRJ`, `PRO`, `MAT`, `EQP`, `BLD`). Written by the CLI; never edit it by hand. |
| `notes/exports.tsv` | One row per ELN export; the next export starts from the last. Commit it. |
| `.yajna/author` | The author for this worktree, written by `yajna worktree`. Not committed. |
| `.yajna/hosts.toml` | The machines `yajna run shell` and `reproduce` reach with `--on`: `[gpu1] root = "~/mylab"`, the checkout there, and `ssh`, options for every ssh to it. Yours, not committed. |
| `.claude/skills/yajna/` | The agent skill, written by `yajna init` and `yajna skill`. |
| `~/.cache/yajna/` | The index, a site and ELN bundles, worktrees of runs. Safe to delete. |
| `~/.local/share/yajna/store/` | The data store `local`. Not a cache: what is only here is gone when it is. |
| `~/.local/state/yajna/node.token`, `serve.sock` | The [node](../guides/node.md)'s token and socket. A hub keeps its `tokens.json` there too. |
| `~/.config/yajna/gdoc.json` | The Google refresh token from `yajna sync login`. A secret. |
| `~/.config/yajna/config.toml` | The user config, below. Never written by yajna. |
| `~/.config/yajna/learn.toml` | What starts a lesson's teacher on this machine, [above](#learntoml). Never written by yajna. |
| `.yajna/learn/` | What this checkout knows of its lessons' teachers. Not committed; it ignores itself. |
| `~/.local/state/yajna/repos.toml` | Every notebook yajna has run in, by namespace and main checkout, except those under the temporary directory. `yajna repos use <path>` chooses between checkouts of one, `forget <name>` drops one, `prune` drops those that are gone. |
| `~/.local/state/yajna/tasks.json` | The last `yajna tasks` listing, for `yajna todo done <n>`. |

## The user config

`~/.config/yajna/config.toml` (`$XDG_CONFIG_HOME/yajna/config.toml`) is per user, not per
notebook. It names the notebooks `--in` reaches and this machine's data stores.
yajna only reads it, so it can come from a home-manager module.

```toml
author = "ada"          # the human handle when a notebook names none
default = "mylab"       # where entries go outside any notebook
editor = "nvim"         # for -e, after $VISUAL and $EDITOR

[repos]                 # pinned notebooks; they win over the ones yajna recorded
mylab = "~/notebooks/mylab"
growth = { path = "~/code/growth" }

[stores]                # data stores, by name; `local` is there without being named
lab = "/mnt/lab-storage/yajna-store"
gpu1 = { ssh = "gpu1", path = "/data/yajna-store" }
```

Every notebook yajna runs in is also recorded by namespace in the state file above; when
two checkouts share a namespace, a note names the one that is not used. `yajna repos use <path>`
chooses, on this machine, and what you write from elsewhere then goes to that directory whatever
branch it is on; an entry here wins over it.
