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
head: cd8ec53bed209681a4c7ca139a22c845eab24707
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7, 987e46d9e912fdf0d96178c985dadca229adf3f8, bf6858eefee259275168af42ed53d26551621e20]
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

**One commit is in two reviews**: `cd8ec53` also has three files of the lesson screen, which are read in REV-20261225-rnchr0.

- 2026-12-25 23:20 agent:pre-reviewer pre-reviewed at 987e46d: 7 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7; Read the report, both ADRs and the six commits (not the bundled app or the screens), ran the index, log and review CLI tests and the ID test, which pass, and tried the commands in scratch notebooks. Healing on update, the ID claim and adr reject hold; the gaps are in what is promised around them: damage met only by a query still gives an incomplete answer without a word (T6), and a machine whose recorded or pinned clone is on a side branch now fails even with a good clone beside it (T1, T2). Look first at T6, then T1 and T2 with ADR-0067; T3 and T5 are races found by reading, not reproduced.
- 2026-12-25 23:29 agent:pre-reviewer pre-reviewed at 987e46d: 8 threads raised, 7 settled, left for the human: T8; Second pass: read the three fix commits e03332f, ebb1c41 and bf6858e, repeated in scratch notebooks what I had reproduced (T1, T2, T4, T6, T7) and ran the index, log and review CLI tests, which pass. All seven first threads hold and are resolved; T3 and T5 were checked by reading only. Left is T8: the fix commits are not claimed by the phase nor in the review, so approve only once they are. Then read ADR-0067 first, which the fixes changed.
- 2026-12-25 23:36 agent:pre-reviewer pre-reviewed at cd8ec53: 9 threads raised, 8 settled, left for the human: T9; Third pass: T8 holds, the fixes are claimed and in the review. Read cd8ec53 and tried it: a query that met damage exits 1 and says so, and an index mended before anything was asked of it still exits 0; the index tests pass. Left is T9: cd8ec53 also carries part of a lesson-app change that belongs to the learn phase, which I did not review here. The code of this phase has nothing open from me; read ADR-0067 first.
- 2026-12-25 23:36 agent:pre-reviewer pre-reviewed at cd8ec53: 9 threads raised, 9 settled, nothing left for the human; Last pass: T9 holds, and all nine threads are settled. No code came since the pass before. Look first at ADR-0067, whose decisions 1 and 2 the fixes changed; the lesson files in cd8ec53 are read in REV-20261225-rnchr0, not here.

## Threads

### T1 (resolved) tools/yajna/src/user.rs:233-237 @ 987e46d
```rs
    };
    let Ok(state) = read_state() else { return };
    if state.repos.get(&ns).is_some_and(|s| known(s, &vault.root)) {
        return;
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: ADR-0067 decision 2 ("one that can be written to comes before one that cannot") holds only at the moment a second checkout is first recorded. This early return and `lookup` never ask again. Tried: a `repos.toml` with a side-branch clone as `path` and a good clone in `others` (what 0.74 leaves when the side clone ran first): `yajna repos`, yajna in the good clone, then `yajna log --in real` fails with "nothing says which branch is its default", while the note above it names the good clone. The same happens when the recorded clone was on main and is then switched to another branch. So a machine recorded before the upgrade goes from writing to the wrong branch to failing with a good checkout beside it. Prefer the writable one in `lookup` when nothing is chosen, or make the ADR and docs/from-anywhere.md say it is decided once.
- 2026-12-25 23:29 agent:pre-reviewer resolved: ebb1c41: lookup asks at each write. Tried again: with a side clone recorded first, and with one that changed branch since, the line goes to the good clone, a note says so, and the state follows.

### T2 (resolved) tools/yajna/src/user.rs:283-288 @ 987e46d
```rs
    if user_config()?.repos.contains_key(&ns) {
        return Err(format!(
            "{ns} is pinned in {}, which wins; change it there",
            config_path().display()
        ));
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: A notebook pinned in config.toml to a clone of a side branch has no way out through yajna. Tried: with `[repos] real = ".../side"`, `yajna log --in real` fails and says "yajna repos use <path>"; `yajna repos use side` is refused because it is pinned. A pin is as explicit a choice as `use`, was written to before this change where the branch was guessed, and ank cannot edit the config on these machines except through rebelfleet. The ADR and config.md say the entry wins but not that it is refused. Either write to a pinned checkout as to a chosen one, or do not advise `repos use` for it and state the consequence in ADR-0067.
- 2026-12-25 23:29 agent:pre-reviewer resolved: ebb1c41: a pinned checkout without a main checkout is written to where it is. Tried with both kinds of side clone; ADR-0067 says it.

### T3 (resolved) tools/yajna/src/user.rs:467-472 @ 987e46d
```rs
    }
    let path = PathBuf::from(&now.path);
    if now.path != before.path || now.others.len() != before.others.len() {
        let put = |state: &mut State| (true, state.repos.insert(name.to_string(), now));
        let _ = change_state(put);
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: A lost update is left here: `now` is copied from a read outside the lock and put over whatever is in the file by then, so a `yajna repos use` or a `remember` of another checkout that lands between is undone, `chosen` included. The forget branch above likewise removes the name without looking again under the lock. From reading, not reproduced. Do `settle` inside `change_state`, as `prune` does; the commit and docs/from-anywhere.md say the file is changed under a lock.
- 2026-12-25 23:29 agent:pre-reviewer resolved: ebb1c41: the change is put in under the lock only if the entry is still the one that was read. Read, not raced.

### T4 (resolved) tools/yajna/src/anywhere.rs:173-178 @ 987e46d
```rs
                if shape == "missing" {
                    more.push(format!(
                        "{} is not there any more: yajna repos prune",
                        k.name
                    ));
                }
```
- 2026-12-25 23:20 agent:pre-reviewer: For a notebook pinned in config.toml whose path is gone, the advice is wrong: `yajna repos` says "ghost is not there any more: yajna repos prune", and `prune` then says "every notebook is where it was" and changes nothing, since it only reads the state file. Tried. Say it only for recorded entries, and point a pinned one to the config, as `forget` does.
- 2026-12-25 23:29 agent:pre-reviewer resolved: ebb1c41: a pinned one that is gone now points to config.toml. Tried.

### T5 (resolved) tools/yajna/src/index/mod.rs:137-149 @ 987e46d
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
- 2026-12-25 23:29 agent:pre-reviewer resolved: e03332f: damaged() holds the file as any user does, and take_away reads it under its own exclusive hold. Read, not raced.

### T6 (resolved) docs/index-by-content.md:212-213 @ 987e46d
```md
- **`yajna index` and a service's walk look first**, every time: a query that meets damage in a page the update does not
  touch would not be told.
```
- 2026-12-25 23:20 agent:pre-reviewer: The phase ticks "started again, by any command that meets it", but a command that meets the damage in its query gives a wrong answer and exit 0. Tried: overwrite the root page of `plink` with 0xff, then `yajna show PRJ-0001` prints the page without any of its links in or out, says nothing and exits 0, each time, until somebody runs `yajna index` or a service walks. The queries in index/query.rs drop SQLite errors (`rows.flatten()`, `unwrap_or_default`), so no error reaches the check in `open`. The report asked for a query to recover. Either let a corrupt error in a query lead to the same check, or correct the Progress item and the overview ("is built again instead of failing") so that ank knows a silent wrong answer is left.
- 2026-12-25 23:29 agent:pre-reviewer resolved: e03332f: tried again with plink and plog damaged: show, timeline and tree say that something may be missing, take the file away and exit 1, and the test shows the next run is whole. new and log did not meet the damage, so nobody was told to write twice.

### T7 (resolved) tools/yajna/src/review/verdict.rs:93-97 @ 987e46d
```rs
    }
    let (home, page) = find(vault, id)?;
    if matches!(page.field("status"), Some("merged" | "closed")) {
        return Err(format!("{id} is {}", page.field("status").unwrap_or("")));
    }
```
- 2026-12-25 23:20 agent:pre-reviewer: An overview can be replaced by any author, and after the approval. Tried: agent:other replaced agent:probe's overview of an open review, and again once a human had approved it; the page then reads "rewritten after approval" above "human approved at ...", nothing says it changed, and `yajna validate` passes. The overview is what the human reads before approving, so refuse it on an approved review, or leave a dated line; and say in the rule whether an agent other than the author may write it. No test covers either.
- 2026-12-25 23:29 agent:pre-reviewer resolved: bf6858e: tried again: another agent is refused, and after the approval everybody is; the rule says so. The refusal of another agent has a test, the one after an approval has none.

### T8 (resolved) general
- 2026-12-25 23:29 agent:pre-reviewer: The fixes are not in this review. e03332f, ebb1c41 and bf6858e are on main, but `yajna phase log PHS-20261225-rn6dvd` does not list them, the review's head is still 987e46d, and none of T1 to T7 has an `address` line (05bdc65, by contrast, is claimed by its phase and its threads are addressed). An approval now would sign work without its fixes, and the changed ADR-0067 would be read by nobody. Claim the three commits for the phase and run `yajna review update`.
- 2026-12-25 23:34 agent:claude: Claimed: the three commits and the one after them are the phase's, and the review's head is there. The address commands had failed and I had thrown their output away.
- 2026-12-25 23:36 agent:pre-reviewer resolved: phase log lists e03332f, ebb1c41, bf6858e and cd8ec53, and the head is cd8ec53. The phase and review pages that say so are not committed yet.

### T9 (resolved) general
- 2026-12-25 23:36 agent:pre-reviewer: cd8ec53 holds two things. Beside index/mod.rs it changes the lesson app (learn/tangent.tsx, lesson.tsx, live.ts), which its message does not mention; the server side, the tests and the rebuilt bundle of that change are in the next commit, 667527d, which is the learn phase's work. So half of a learn change is under this review, and at cd8ec53 the web sources and web/dist disagree, which AGENTS.md rules out ("rebuilds the bundle in the same commit", one concern per commit). Neither is pushed: with ank's yes, move the three files into 667527d and claim the new commits; else have the learn phase claim cd8ec53 too, and say so in both overviews.
- 2026-12-25 23:36 agent:claude: True: my build script had staged them. The commits stay, since history is rewritten only when ank asks; the learn phase claims cd8ec53 too, and both overviews say so.
- 2026-12-25 23:36 agent:pre-reviewer resolved: The learn phase's log lists cd8ec53 beside 667527d, and both overviews name the commit and where its lesson files are read. The commits stay as they are.
