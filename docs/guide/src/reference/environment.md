# Environment variables

| Variable | Used for |
|----------|----------|
| `YAJNA_AUTHOR` | The author handle for everything created, ahead of `.yajna/author` and `author` in `yajna.toml`; `--author` overrides it. Agents set `agent:<name>`. |
| `YAJNA_CACHE` | Where the index, the site and ELN bundles go. Default `$XDG_CACHE_HOME/yajna`, else `~/.cache/yajna`. |
| `YAJNA_GDOC_CREDENTIALS` | The Google credentials file written by `yajna sync login` and read by `yajna sync`. Default `$XDG_CONFIG_HOME/yajna/gdoc.json`, else `~/.config/yajna/gdoc.json`. |
| `YAJNA_RUN`, `YAJNA_RUN_DIR`, `YAJNA_RUN_COMMIT` | Set by `yajna run shell` and `run reproduce` for what runs inside: the run's ID, the directory its outputs go in, and the commit. A run script writes to `$YAJNA_RUN_DIR` when it is set. |
| `YAJNA_SESSION_ID`, `YAJNA_HARNESS` | Set by an agent harness so `yajna new agent` records the session (`session_id`, `harness`, and `host`, this machine) on the `AGS` page, for a review to be sent back to it. Claude Code needs neither: its `CLAUDE_CODE_SESSION_ID` (and `CLAUDECODE`) are read. |
| `YAJNA_PROGRESS` | `0` turns off the progress bar `yajna data` draws on a terminal for a long transfer; `1` draws it even when stderr is not a terminal, at once (the tests use it). |
| `YAJNA_LOCK_WAIT` | Seconds a `yajna data` command waits for another to let go of a store; default 600. |
| `YAJNA_RECONCILE_SECS` | How often `yajna serve` and the node walk a notebook they watch, for a change the watcher missed; default 300. |
| `COMPLETE` | `COMPLETE=zsh yajna` (or `bash`, `fish`) prints the shell's completion hook; see [Install](../install.md#shell-completion). |
| `VISUAL`, `EDITOR` | The editor for `-e` on `yajna log` and `yajna todo` (then `editor` in the user config, then `nvim`, then `vi`); `EDITOR` is also offered for opening a page right after `yajna new`, in interactive mode. |
| `XDG_CACHE_HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_DATA_HOME` | The base directories above and below, when set; the data store `local` is under `$XDG_DATA_HOME/yajna` (`~/.local/share/yajna`). `yajna serve` keeps the ids of the writes it applied under `$XDG_STATE_HOME/yajna/writes/` (ADR-0045). |

For testing yajna itself:

| Variable | Used for |
|----------|----------|
| `YAJNA_FIXED_TIME` | A fixed clock, so IDs and timestamps are reproducible. |
| `YAJNA_NOW` | The time now, as `2026-12-22T14:00:00Z`: for a day long after another, as when a session turns stale. |
| `YAJNA_REMEMBER_TEMP` | Set, a notebook under a temporary directory is remembered in the registry as any other is. |
| `YAJNA_TRACE_INDEX` | A file each update of the index appends a line to: `walk`, or how many paths it looked at. |
| `YAJNA_ANSWERS` | Newline-separated answers that interactive prompts consume instead of asking. |
| `YAJNA_GDOC_TOKEN` | A Google access token to use as is, skipping the refresh. |
| `YAJNA_GDOC_API` | Another base URL for the Google APIs, such as a local fake. |
| `YAJNA_DOI_URL`, `YAJNA_CROSSREF_URL` | Other base URLs for doi.org and Crossref in `yajna checkrefs`, such as a local fake. |
