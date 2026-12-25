---
id: REV-20261225-rncm8v
type: review
schema_version: 1
title: "PHS-20261225-rn6dvd 0.75: a damaged index, several checkouts, IDs made at once, and what agents leave unsaid"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261225-rn6dvd
base: 1523b1901578d5e456d096380ff7aa50a6a554d7
head: 987e46d9e912fdf0d96178c985dadca229adf3f8
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-25
author: agent:claude
---

## Summary
Six things that went wrong outside of lessons no longer do. An index that is damaged is built again instead of failing for a day. Of several checkouts of a notebook you choose the one that is used, and yajna no longer writes to a branch it only guessed. Two pages made in the same moment never share an ID. A review says what it is before anybody is sent to it. A decision can be rejected, with the reason. And agents have a rule for writing and keeping `AGENTS.md`.

**Look at first**

- ADR-0067: on karkinos and spirit, whose one clone is on `g2a/main`, `yajna log` from elsewhere now fails until you run `yajna repos use <path>`; before, it committed to the g2a branch.
- `docs/rules/agents-md.md`: it is a rule on how agents treat a file of yours.
- `index/mod.rs`, `take_away`: the only place that still deletes an index, under a lock that every user of the file shares.

**Checked**: a test for each, among them a page of the index overwritten with 0xff, a write lock held longer than anybody waits, twelve notebooks recorded at once, and 800 IDs drawn by eight threads.

**Not known**: what damaged the two indexes on rogue. **Left for you**: ADR-0066 and ADR-0067, and whether `g2a-main` is to count as `manthan`.
- 2026-12-25 23:20 agent:pre-reviewer pre-reviewed at 987e46d: 7 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7; Read the report, both ADRs and the six commits (not the bundled app or the screens), ran the index, log and review CLI tests and the ID test, which pass, and tried the commands in scratch notebooks. Healing on update, the ID claim and adr reject hold; the gaps are in what is promised around them: damage met only by a query still gives an incomplete answer without a word (T6), and a machine whose recorded or pinned clone is on a side branch now fails even with a good clone beside it (T1, T2). Look first at T6, then T1 and T2 with ADR-0067; T3 and T5 are races found by reading, not reproduced.

## Threads

### T1 (open) tools/yajna/src/user.rs:233-237 @ 987e46d
```rs
    };
    let Ok(state) = read_state() else { return };
    if state.repos.get(&ns).is_some_and(|s| known(s, &vault.root)) {
        return;
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: ADR-0067 decision 2 ("one that can be written to comes before one that cannot") holds only at the moment a second checkout is first recorded. This early return and `lookup` never ask again. Tried: a `repos.toml` with a side-branch clone as `path` and a good clone in `others` (what 0.74 leaves when the side clone ran first): `yajna repos`, yajna in the good clone, then `yajna log --in real` fails with "nothing says which branch is its default", while the note above it names the good clone. The same happens when the recorded clone was on main and is then switched to another branch. So a machine recorded before the upgrade goes from writing to the wrong branch to failing with a good checkout beside it. Prefer the writable one in `lookup` when nothing is chosen, or make the ADR and docs/from-anywhere.md say it is decided once.

### T2 (open) tools/yajna/src/user.rs:283-288 @ 987e46d
```rs
    if user_config()?.repos.contains_key(&ns) {
        return Err(format!(
            "{ns} is pinned in {}, which wins; change it there",
            config_path().display()
        ));
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: A notebook pinned in config.toml to a clone of a side branch has no way out through yajna. Tried: with `[repos] real = ".../side"`, `yajna log --in real` fails and says "yajna repos use <path>"; `yajna repos use side` is refused because it is pinned. A pin is as explicit a choice as `use`, was written to before this change where the branch was guessed, and ank cannot edit the config on these machines except through rebelfleet. The ADR and config.md say the entry wins but not that it is refused. Either write to a pinned checkout as to a chosen one, or do not advise `repos use` for it and state the consequence in ADR-0067.

### T3 (open) tools/yajna/src/user.rs:467-472 @ 987e46d
```rs
    }
    let path = PathBuf::from(&now.path);
    if now.path != before.path || now.others.len() != before.others.len() {
        let put = |state: &mut State| (true, state.repos.insert(name.to_string(), now));
        let _ = change_state(put);
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: A lost update is left here: `now` is copied from a read outside the lock and put over whatever is in the file by then, so a `yajna repos use` or a `remember` of another checkout that lands between is undone, `chosen` included. The forget branch above likewise removes the name without looking again under the lock. From reading, not reproduced. Do `settle` inside `change_state`, as `prune` does; the commit and docs/from-anywhere.md say the file is changed under a lock.

### T4 (open) tools/yajna/src/anywhere.rs:173-178 @ 987e46d
```rs
                if shape == "missing" {
                    more.push(format!(
                        "{} is not there any more: yajna repos prune",
                        k.name
                    ));
                }
```
- 2026-12-25 23:20 agent:pre-reviewer: For a notebook pinned in config.toml whose path is gone, the advice is wrong: `yajna repos` says "ghost is not there any more: yajna repos prune", and `prune` then says "every notebook is where it was" and changes nothing, since it only reads the state file. Tried. Say it only for recorded entries, and point a pinned one to the config, as `forget` does.

### T5 (open) tools/yajna/src/index/mod.rs:137-149 @ 987e46d
```rs
pub(crate) fn damaged(path: &Path) -> bool {
    use rusqlite::{
        Error::SqliteFailure,
        ErrorCode::{DatabaseCorrupt, NotADatabase},
    };
    if !path.exists() {
        return false;
    }
    let found = Connection::open(path).and_then(|conn| {
        conn.busy_timeout(BUSY)?;
        conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
    });
    match found {
```
- 2026-12-25 23:20 agent:pre-reviewer: `damaged` opens the database without the shared hold on `<name>.lock`, both from `mend` and from `Index::open`, so the claim that every user of the file shares the lock is not true. Between this open and the end of `quick_check` another process can hold the lock alone, unlink the three files and start a new database; this connection then has the old file and finds the -wal and -shm by name, which are the new ones. That is the kind of unlinking the commit sets out to end, and two processes that meet one damaged file both take this path. From reading, not reproduced. Hold `used(path)` around the check in `mend` and `open` (not in `take_away`, which has it alone).

### T6 (open) docs/index-by-content.md:212-213 @ 987e46d
```md
- **`yajna index` and a service's walk look first**, every time: a query that meets damage in a page the update does not
  touch would not be told.
```
- 2026-12-25 23:20 agent:pre-reviewer: The phase ticks "started again, by any command that meets it", but a command that meets the damage in its query gives a wrong answer and exit 0. Tried: overwrite the root page of `plink` with 0xff, then `yajna show PRJ-0001` prints the page without any of its links in or out, says nothing and exits 0, each time, until somebody runs `yajna index` or a service walks. The queries in index/query.rs drop SQLite errors (`rows.flatten()`, `unwrap_or_default`), so no error reaches the check in `open`. The report asked for a query to recover. Either let a corrupt error in a query lead to the same check, or correct the Progress item and the overview ("is built again instead of failing") so that ank knows a silent wrong answer is left.

### T7 (open) tools/yajna/src/review/verdict.rs:93-97 @ 987e46d
```rs
    }
    let (home, page) = find(vault, id)?;
    if matches!(page.field("status"), Some("merged" | "closed")) {
        return Err(format!("{id} is {}", page.field("status").unwrap_or("")));
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: An overview can be replaced by any author, and after the approval. Tried: agent:other replaced agent:probe's overview of an open review, and again once a human had approved it; the page then reads "rewritten after approval" above "human approved at ...", nothing says it changed, and `yajna validate` passes. The overview is what the human reads before approving, so refuse it on an approved review, or leave a dated line; and say in the rule whether an agent other than the author may write it. No test covers either.
