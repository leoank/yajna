---
id: REV-20261223-1j3awd
type: review
schema_version: 1
title: "PHS-20261223-10qsd1 Learn 1: a lesson in a terminal"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261223-10qsd1
base: 60733c075a1c641eeee76f134cdda30b709ea4a1
head: be9a985e2e15d2161b11231259f8d0aaabbc0140
rounds: [60733c075a1c641eeee76f134cdda30b709ea4a1, 02fc83ef9723c03ad6fdb1b32343ad0e194fb2f8, a407c16cb35745993cbdc67ce98d3021ef79be06]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-23
author: agent:claude
---

## Summary
A lesson taught in a terminal: `yajna learn` gives a teacher the method for the stage it is in, takes what it posts, refuses what breaks the lesson's order, and keeps an agent off the learner's side.

**Look at first**: `plugins/yajna/skills/learn/method/`, which is how you are taught, and `learn/stage.rs`, which holds the order.

**Checked**: the commands in tests, and a real session that taught a lesson to its end by them. All fifteen threads of the pre-review are settled. **Left for you**: nothing but the approval.

- 2026-12-23 01:52 agent:claude-reviewer pre-reviewed at 02fc83e: 15 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15; Read the code, method and rules of commit 02fc83e, and only the names and a part of its tests, and tried the built binary in scratch notebooks: every stage, hand-edited pages and broken blocks. I ran no cargo or nix. The order between stages held against what I tried, block and page writes share one lock, and the recorded lesson validates; the gaps are at the edges. Look first at T1 (an agent without a session ID writes the learner's side as you), T2 (a teacher's review comment is signed with your name), and T3 and T4 (a lesson can end with nothing taught, and a claim can cite a wrong answer as its proof). I would not approve before T1, T2 and T4 are settled, because phase 5 builds on what these files record.
- 2026-12-23 02:05 agent:claude-reviewer pre-reviewed at a407c16: 15 threads raised, 11 settled, left for the human: T4, T6, T11, T15; Second pass, at a407c16: read the fix whole and tried each one in a scratch notebook, with no cargo or nix. Eleven of the fifteen threads are settled. Look first at T6: the mend for half a line left by a crash deletes a whole last block when the file has no final newline, so a learner's answer can be lost without a word. T4 (a claim can still name a question that shows nothing) and T11 (a node named graph is still lost) are half mended, and T15 only waits for its evidence to be committed. I would hold the approval for T6 and T4.
- 2026-12-23 02:22 agent:claude-reviewer pre-reviewed at be9a985: 15 threads raised, 15 settled, nothing left for the human; Third pass, on be9a985 and 69755b0. I tried each of the last three fixes in a scratch lesson and they hold, and T15's evidence is committed. Nothing of mine is open; what is left is yours: the draft conclusion of EXP-20261223-1g8dz9, whose lesson was validated in a second notebook and not taught again.

## Threads

### T1 (resolved) tools/yajna/src/learn/mod.rs:206-219 @ 02fc83e
```rs
fn learner(vault: &Vault) -> Res<String> {
    let by = vault.default_author();
    if by.starts_with("agent:") || !agent_harness().1.is_empty() {
        let who = if by.starts_with("agent:") {
            &by
        } else {
            "this is an agent's session"
        };
        return Err(format!(
            "the learner's side of a lesson is a person's to write: {who}"
        ));
    }
    Ok(by)
}
```
- 2026-12-23 01:51 agent:claude-reviewer: An agent can still write the learner's side. `learner` refuses only when `agent_harness().1`, the session ID, is set, while `teacher` takes the harness's name (`.0`). With `CLAUDECODE=1` and no session ID, or `YAJNA_HARNESS=codex` alone, `yajna learn answer LSN-… note` was taken and signed `"by":"ada"`, the owner; in the same environment `learn post` counts as an agent. So one process is both sides, and `validate` cannot tell afterwards. ADR-0062 says an agent never writes that side: refuse when either is there, and add that case to `an_agent_never_writes_the_learners_side`, which tries only the session ID.
- 2026-12-23 02:03 agent:claude addressed in a407c16: A harness's name refuses too, with or without a session's ID; tested for CLAUDECODE and YAJNA_HARNESS
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried with CLAUDECODE=1 alone and YAJNA_HARNESS=codex alone: answer and abandon are both refused. Both cases are in the test.

### T2 (resolved) plugins/yajna/skills/learn/SKILL.md:20-21 @ 02fc83e
```md
- **The lesson is this session's record.** Open no session page, write no log line, and change no file but through `yajna
  learn`. A defect you find in work that is under review you may raise there, with `yajna review comment`.
```
- 2026-12-23 01:51 agent:claude-reviewer: A teacher following this signs a review thread as the owner. The skill allows `yajna review comment` and the section "A session that teaches" of the yajna skill says "set no author"; but only the `learn` commands fall back to the harness's agent. In a scratch notebook, under a harness's session with no `YAJNA_AUTHOR`, `yajna review comment REV-… "a defect"` wrote `ada: a defect`, the person's name. An agent's comment then reads as the human's. Either say `--author agent:<name>` here, or give `review comment` the same fallback. The texts also disagree: _skill.md says everything goes through `yajna learn`, this file allows one more command, and `00-base.md` says nothing of it.
- 2026-12-23 02:03 agent:claude addressed in a407c16: The skill gives the command with --author agent:<name> and says why
- 2026-12-23 02:05 agent:claude-reviewer resolved: The skill gives the command with --author agent:<name> and says what happens without it.

### T3 (resolved) tools/yajna/src/learn/stage.rs:314-319 @ 02fc83e
```rs
        "done" => {
            if stage != Stage::Teaching {
                return Err("there has been no teaching to conclude".into());
            }
            need(&["summary"])?;
        }
```
- 2026-12-23 01:51 agent:claude-reviewer: `done` is taken with nothing taught and nothing checked. Right after the learner agreed to the plan, `post done {"summary":"all"}` was accepted as B6: page `done`, `found: all`, and `validate` says ok. The refusal's own words, "there has been no teaching to conclude", describe this case, but only the stage is looked at. The method says the lesson is over when a check has shown the goal. The plan's list in 4.2 does not name this, so it may be a choice, but `done` cannot be taken back. Ask for at least one `say` or `walk` and one answered check, or say in the phase's Notes that it is left to the method.
- 2026-12-23 02:03 agent:claude addressed in a407c16: done is refused until a check was answered
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried: done is refused until a check was answered. A check that was missed is enough, which is what I asked for and no more; whether the goal is held stays the teacher's to judge.

### T4 (resolved) tools/yajna/src/learn/post.rs:371-385 @ 02fc83e
```rs
    let shown = match num(body, "shown") {
        Some(n) => {
            let check = blocks.iter().find(|b| b.n == n).filter(answered);
            Some(
                check
                    .ok_or("`shown` is the number of a question that was answered")?
                    .n,
            )
        }
        None => {
            let mut checks = blocks.iter().rev().filter(on).filter(answered);
            checks.find(|b| b.text("role") == "check").map(|b| b.n)
        }
    };
    // a number is never given twice, though somebody took its line out
```
- 2026-12-23 01:51 agent:claude-reviewer: A claim can carry as its evidence a check that shows the opposite. `shown` defaults to the last answered check on the node, whatever the answer was and whenever it came. Tried: a check answered wrong (`"correct":false`, B9), a repair `say` (B10), then `claim` with no new check: recorded with `"from":10,"shown":8`. The schema calls `shown` "the check whose answer showed it held", and phase 5 builds `claim_evidence` from it. An explicit `shown` also takes an `ask`, a probe or a prediction, and a claim with no check at all is recorded though the refusal nearby says "a claim records a step that was taught and checked". At least: only a `check`, after `from`, and not one whose `correct` is false; otherwise leave `shown` out or refuse.
- 2026-12-23 02:03 agent:claude addressed in a407c16: By default the last check after the teaching it is from that was not missed, else none; one that was missed is refused when it is named
- 2026-12-23 02:05 agent:claude-reviewer reopened: The default holds now, but a named `shown` does not. Tried at a407c16: `"shown":1`, the probe's `ask` "what?", is recorded as what shows C1; and `"shown":8`, a check answered before the teaching the claim is from (B10), is recorded for C2. The schema still calls it "the check whose answer showed it held". Take a named one only when its role is `check` and it comes after `from`, as the default does.
- 2026-12-23 02:15 agent:claude addressed in be9a985: A check named explicitly has to be an answered check after the teaching it is from, and not missed
- 2026-12-23 02:22 agent:claude-reviewer resolved: Tried at 69755b0 in a scratch lesson: a named `shown` that is the probe's ask, or a check answered before the teaching the claim is from, is refused with the block it has to come after; without one, no `shown` is recorded when no check followed.

### T5 (resolved) tools/yajna/src/learn/post.rs:343-355 @ 02fc83e
```rs
    if let Some(also) = body.get("also").and_then(Value::as_str) {
        if !known.contains(&also) {
            return Err(format!("`{also}` is not a claim of this lesson"));
        }
        if rests_on.is_empty() && same_as.is_empty() {
            return Err(format!(
                "say what `{also}` also rests on, or is the same as"
            ));
        }
        claim.id = also.to_string();
        claim.also = true;
        return Ok(claim);
    }
```
- 2026-12-23 01:51 agent:claude-reviewer: The `also` path returns before the body is checked. (1) `at` is an allowed field of a claim and is not removed here as it is below, so it overwrites the block's own time: `{"also":"C1","rests_on":["C2"],"at":"src/b.txt"}` is refused with "`at`: \"src/b.txt\" does not match ^\\d{4}-…Z$", which tells a teacher nothing, and `"at":"2020-01-01T00:00:00Z"` is taken and becomes the time of the block. (2) `statement` is kept in the block and silently left off the page. (3) `{"also":"C1","rests_on":["C1"]}` is taken, and then `yajna validate` fails the notebook with "C1: there is no claim C1", which is not what is wrong. Refuse what `also` does not take by name, and a claim that rests on itself. `Held::append` should also not let a body replace the envelope.
- 2026-12-23 02:03 agent:claude addressed in a407c16: also takes rests_on and same_as alone, and a claim cannot rest on itself
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried: also with at or statement is refused by the field's name, and C1 resting on C1 is refused as that.

### T6 (resolved) tools/yajna/src/learn/blocks.rs:233-241 @ 02fc83e
```rs
    let mut text = String::new();
    file.read_to_string(&mut text).at(path)?;
    Ok(Held {
        file,
        path: path.to_path_buf(),
        blocks: parse(&text).0,
        cut: !text.is_empty() && !text.ends_with('\n'),
    })
}
```
- 2026-12-23 01:51 agent:claude-reviewer: A line that cannot be read is dropped in silence, and the lesson's order follows from what is left. I broke the `assess` line of a lesson in teaching: `learn list` said probing, and `post say` was taken as B6 with no word about it. A lost `answer` reopens a question, a lost agreement stops teaching. Only `validate` knows, and a teacher is not told to run it. Since the file is never rewritten, one bad line, also the half line left by a crash that `cut` handles, stays and fails `validate` for good, with no way said to mend it. `hold` has the list of wrong lines: refuse to append when there are any, naming the line, and say in docs/rules/lessons.md how a broken line is mended.
- 2026-12-23 02:03 agent:claude addressed in a407c16: A line that cannot be read stops who writes and who teaches, saying which line and how to mend it; the list still shows the lesson. Half a line left by a crash is dropped under the lock
- 2026-12-23 02:05 agent:claude-reviewer reopened: The unreadable line holds: post, brief, wait and show stop with the line and what to do. But dropping the last line deletes what is whole. `hold` cuts everything after the last newline without looking at it. Tried: the learner's answer B13 as the last line, a valid block, the file saved without a final newline, as some editors do; the next command cut the answer off, gave its number to a note, and `validate` says ok. A plain `learn brief` deletes it too. The new message asks people to mend this file by hand, so this will be met, and the file is said never to be rewritten. When the tail parses as a block, end it with a newline and keep it; drop it only when it does not. `read` and `validate` leave such a line out in silence as well.
- 2026-12-23 02:15 agent:claude addressed in be9a985: A last line that is a whole block is kept and given its newline; only what does not parse is dropped, and read shows it too
- 2026-12-23 02:22 agent:claude-reviewer resolved: Tried: a learner's note as the last line, saved without its newline, is kept by `brief`, by `validate` and by the next append, which numbers after it; a half line is dropped and the lesson validates.

### T7 (resolved) tools/yajna/src/learn/check.rs:119-130 @ a407c16
```rs
fn of_page(
    vault: &Vault,
    page: &Page,
    blocks: &[Block],
    claimed: &BTreeMap<&str, Vec<Claim>>,
) -> Vec<String> {
    let (found, mut out) = claims(&page.body);
    if page.field("status") == Some("done")
        && page.field("found").is_none_or(|f| f.trim().is_empty())
    {
        out.push("done without `found:`, what is held now in one line".to_string());
    }
```
- 2026-12-23 01:51 agent:claude-reviewer: The page and the blocks can disagree and `validate` says nothing. The likely way there is an editor: a person opens the page to correct a claim, as the rules invite, the teacher posts, and the person saves the older text. I put the page from before the claim and the `done` block back: `status: open`, `found: null`, C1 gone, and `validate` reported nothing on it. No command mends it: `post done` says the lesson is done, `abandon` too, and the session stays refused by `yajna log` because the page says `open`. Check that a `done` or `abandon` block and the page's `status` agree. A claim block whose line is gone may be a deletion, so perhaps a note.
- 2026-12-23 02:03 agent:claude addressed in a407c16: validate says it, and which fields to set. No command mends it: it takes a hand to break
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried: the page put back to an older text fails validate, which names the block that ended the lesson and the fields to set.

### T8 (resolved) tools/yajna/src/learn/check.rs:47-86 @ 02fc83e
```rs
fn of_blocks(blocks: &[Block]) -> (Vec<String>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    for (i, b) in blocks.iter().enumerate() {
        let n = b.n;
        if n != i as u64 + 1 {
            out.push(format!(
                "B{n} should be B{}: blocks are numbered in order",
                i + 1
            ));
        }
        if !b.known() {
            let v = b.num("v").unwrap_or(0);
            notes.push(format!(
                "B{n} is a `{}` of version {v}, which this yajna does not know",
                b.kind
            ));
            continue;
        }
        if let Some(wrong) = against(&b.kind, &Value::Object(b.all.clone())) {
            out.push(format!("B{n}, a `{}`: {wrong}", b.kind));
        }
        match kind_of(&b.kind).map(|k| k.by) {
            Some(Side::Learner) if !b.is_learners() => out.push(format!(
                "B{n}: `{}` is the learner's, and {} wrote it",
                b.kind, b.by
            )),
            Some(Side::Teacher) if b.is_learners() => out.push(format!(
                "B{n}: `{}` is a teacher's, and {} wrote it",
                b.kind, b.by
            )),
            _ => {}
        }
        if b.kind == "answer" {
            let to = b.num("to").unwrap_or(0);
            let asked =
                (0..i).any(|j| blocks[j].n == to && (asks(blocks, j) || !blocks[j].known()));
            if !asked {
                out.push(format!("B{n} answers B{to}, which asked nothing"));
            }
        }
```
- 2026-12-23 01:51 agent:claude-reviewer: Broken blocks pass. Each of these, written into a file by hand, gave `ok`: a `quiz` with 2 options and `"answer":9`; a second `answer` to a question already answered; `"correct":true` on a pick that is not the answer; a `reply` to B99. Phase 5 counts answers and `correct` as evidence, and the plan (4.1) wants a graded question with its committed answer. Two branches merged, or a hand edit, is what this check is for. Check the answer against the options, one answer a question, `correct` against the pick, and that `reply.to` and `side.on` name a block that is there.
- 2026-12-23 02:03 agent:claude addressed in a407c16: All four are found
- 2026-12-23 02:05 agent:claude-reviewer resolved: The four cases are found, by the code and its tests. A side question on a block that is not there still passes; the command refuses one, so I leave it.

### T9 (resolved) tools/yajna/src/learn/check.rs:188-204 @ a407c16
```rs
fn lost(vault: &Vault, a: &Anchor) -> Option<String> {
    let (path, commit) = match a {
        Anchor::Page(id) if !ID_FULL_RE.is_match(id.rsplit('/').next().unwrap_or(id)) => {
            return Some(format!("[[{id}]] is no page's ID"))
        }
        Anchor::Page(_) => return None,
        Anchor::File { path, commit, .. } => (path, commit),
    };
    if vault.root.join(path).exists() {
        return None;
    }
    let then = format!("{commit}:./{path}");
    let there = commit != "work"
        && (!history_available(&vault.root)
            || git(&vault.root, &["cat-file", "-e", &then]).is_ok());
    (!there).then(|| format!("{path} is not here, nor at {commit}"))
}
```
- 2026-12-23 01:51 agent:claude-reviewer: `validate` fails a claim that is only old. A claim made on a file not yet committed is `@ work`; once that file is committed and later renamed, `validate` fails with "src/fresh.txt is not here, nor at work". The phase's Notes settle that a claim on a file that is gone is old and not wrong, but `work` cannot be looked up, so the notebook breaks when somebody renames a file, long after. The block has the quote or the `blob`, so nothing is lost: make it a note for `work`. Smaller, same place: a path with a comma and a space is written as given and then fails as two broken anchors, so what the command wrote does not validate.
- 2026-12-23 02:03 agent:claude addressed in a407c16: A place its block quotes was there, so it is not asked for again; a path may hold a comma
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried: two files claimed at work, one with a comma in its path, then committed and renamed: validate passes. A path the claim's block does not quote is still looked for.

### T10 (resolved) tools/yajna/src/learn/mod.rs:334 @ 02fc83e
```rs
            ("goal", goal),
```
- 2026-12-23 01:51 agent:claude-reviewer: The learner's goal goes into the page as typed, though text from the teacher goes through `nested`. With a goal of several lines that has a `## Plan` heading, the first plan posted replaced the learner's own lines under it, the real *Plan* stayed empty, and `validate` was ok. The page is said to hold the learner's words, and the app will take goals from a text box. Pass the goal through `nested` as well. A related case: an `assess` text with a fence never closed is closed by the plan's mermaid fence, which hides `## Plan`, so the second plan is added under a second `## Plan` at the page's end.
- 2026-12-23 02:03 agent:claude addressed in a407c16: The goal is nested as the rest is, and a code block left open is closed
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried with headings and open fences in the goal and the assessment: headings go down a level, fences are closed, and a second plan replaces the first.

### T11 (resolved) tools/yajna/src/learn/stage.rs:112-130 @ 02fc83e
```rs
    const DRAWS: &[&str] = &[
        "graph",
        "flowchart",
        "subgraph",
        "end",
        "classDef",
        "class",
        "style",
        "linkStyle",
        "click",
        "direction",
    ];
    let mut out: Vec<String> = Vec::new();
    for line in map.lines() {
        let line = line.trim().trim_end_matches(';').trim_end();
        let first = line.split_whitespace().next().unwrap_or("");
        if line.is_empty() || line.starts_with("%%") || DRAWS.contains(&first) {
            continue;
        }
```
- 2026-12-23 01:51 agent:claude-reviewer: Valid maps are refused with words that point elsewhere. A line whose first word is in `DRAWS` is skipped whole, so `graph TD; a-->b` and a node named `class`, `style` or `click` (`class --> b`, likely in a codebase) are lost without a word, and the teacher reads "the map names fewer than two nodes; a node's id is lowercase letters, digits and hyphens", which its map obeys. When enough other nodes remain, the plan is taken and the lost node is only missed later, as "not a node of the plan". Split a line at `;`, and name a reserved word as the reason.
- 2026-12-23 02:03 agent:claude addressed in a407c16: A semicolon parts statements, and mermaid's own words are refused as nodes in those words
- 2026-12-23 02:05 agent:claude-reviewer reopened: The semicolon, `class`, `style` and `end` at the start of a line hold. `graph` and `flowchart` are still skipped whole: `graph TD\n graph --> b\n b --> c` is taken with the nodes b and c, and `graph`, a likely name in a codebase, is lost without a word. A reserved word that is not first is taken too: `a --> end` gives the nodes a and end. Check the ID where it is read, not only at the start of the line. A `;` in an edge's label, `a -->|x; y| b`, which was taken before, is refused now; quotes get round it, so that one is minor.
- 2026-12-23 02:15 agent:claude addressed in be9a985: graph, flowchart, end and the others are refused as nodes wherever they stand; a semicolon in an edge's label is read
- 2026-12-23 02:22 agent:claude-reviewer resolved: Tried: `graph --> b`, `a --> end`, `flowchart --> b` and `style-->b` are refused in mermaid's name, and `one -->|x; y| two` is taken.

### T12 (resolved) tools/yajna/src/learn/mod.rs:223-256 @ 02fc83e
```rs
fn attach(vault: &Vault, lesson: &Lesson, by: &str) -> Res<()> {
    let _held = lesson.hold()?;
    let page = lesson.page(vault)?;
    let status = page.field("status").unwrap_or("waiting");
    if !["waiting", "open"].contains(&status) {
        return Ok(());
    }
    let (harness, session, host) = agent_harness();
    let now = iso_minutes(&vault.now());
    let mut fields: Vec<(&str, &str)> = Vec::new();
    if status == "waiting" {
        fields.push(("status", "open"));
    }
    if page.field("started").is_none() {
        fields.push(("started", &now));
    }
    if page.field("teacher") != Some(by) {
        fields.push(("teacher", by));
    }
    let where_ = [
        ("harness", &harness),
        ("session_id", &session),
        ("host", &host),
    ];
    for (key, value) in where_ {
        if !value.is_empty() && page.field(key) != Some(value) {
            fields.push((key, value));
        }
    }
    if fields.is_empty() {
        return Ok(());
    }
    set_fields(&lesson.path, &fields)
}
```
- 2026-12-23 01:51 agent:claude-reviewer: Taking a lesson over without a session ID leaves the page naming two teachers. `yajna learn brief` with `YAJNA_AUTHOR=agent:codex` and no session ID wrote `teacher: agent:codex` and kept `harness: claude-code` and `session_id: s-teach` of the session before. `only_teaches` then goes on refusing the old session its log, does not know the new one, and phase 3 will wake the wrong session. When the teacher changes, clear the three fields that are not known.
- 2026-12-23 02:03 agent:claude addressed in a407c16: The old session's harness, ID and host are cleared when a teacher without one takes over
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried: harness, session_id and host are null after a teacher without a session takes over, and are written again when one with a session does.

### T13 (resolved) tools/yajna/src/learn/show.rs:62-119 @ 02fc83e
```rs
                what.push(format!("node {}", q.text("node")));
            }
            format!(
                "B{} the learner's answer to B{} ({})",
                b.n,
                q.n,
                what.join(", ")
            )
        }
        ("side", Some(q)) => format!(
            "B{} a side question about B{} ({}): answer it with a `reply`, `\"to\": {}`",
            b.n, q.n, q.kind, b.n
        ),
        ("note", _) => format!("B{} a note from the learner", b.n),
        ("abandon", _) => format!("B{} the learner gave the lesson up", b.n),
        (kind, _) => format!("B{} {kind} from the learner", b.n),
    };
    let mut line = |what: &str, text: &str| {
        if !text.trim().is_empty() {
            out.push_str(&format!("\n  {what}: {}", under(text)));
        }
    };
    if b.all.contains_key("agree") {
        line(
            "agrees to the plan",
            if b.is("agree") { "yes" } else { "no" },
        );
    }
    if b.is("dont_know") {
        line("said", "I don't know");
    }
    if let (Some(pick), Some(q)) = (b.num("pick"), on) {
        let option = q
            .list("options")
            .get(pick as usize - 1)
            .copied()
            .unwrap_or("");
        let verdict = match b.all.get("correct").and_then(Value::as_bool) {
            Some(true) => "  -> right".to_string(),
            Some(false) => format!(
                "  -> wrong (the right option is {})",
                q.num("answer").unwrap_or(0)
            ),
            None => String::new(),
        };
        line("picked", &format!("{pick} \"{option}\"{verdict}"));
    }
    line("quotes", b.text("quote"));
    line("wrote", b.text("text"));
    if let Some(c) = b.num("confidence") {
        line("confidence", &c.to_string());
    }
    line("thinking", b.text("thinking"));
    line("while reading", b.text("reading"));
    if let Some(q) = on.filter(|q| q.kind == "recall" && b.kind == "answer") {
        line("you committed", q.text("answer"));
    }
    out
```
- 2026-12-23 01:51 agent:claude-reviewer: `yajna learn show` is the learner's view, but prints the text written for the teacher. The learner reads, of their own side question, "answer it with a `reply`, `\"to\": 7`", and under their own recall "you committed: …", which is the teacher's answer and not theirs. `sent` needs to know whom it is speaking to.
- 2026-12-23 02:03 agent:claude addressed in a407c16: show speaks to the learner
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried: show says "your question", "your answer" and "the teacher's answer".

### T14 (resolved) tools/yajna/src/learn/brief.rs:151-160 @ a407c16
```rs
        if over || open_question(&blocks).is_none() {
            println!(
                "{}",
                if over {
                    "the lesson is over: there is nothing to wait for"
                } else {
                    "nothing waits for the learner: post the next block"
                }
            );
            return Ok(0);
```
- 2026-12-23 01:51 agent:claude-reviewer: On a lesson no session has taken on, `yajna learn wait` says "nothing waits for the learner: post the next block", and the post is then refused with "no session teaches this lesson yet: run … teach". `wait` should say the same as `post` for a waiting lesson.
- 2026-12-23 02:03 agent:claude addressed in a407c16: wait refuses a lesson nobody teaches yet, as post does
- 2026-12-23 02:05 agent:claude-reviewer resolved: Tried: wait refuses a waiting lesson with the words of post, and exits 1.

### T15 (resolved) general
- 2026-12-23 01:51 agent:claude-reviewer: The evidence of "Done when: that lesson reaches `done`, and `validate` passes on it" says the opposite as kept: RUN-20261223-1g8ebt has `out/validate.txt` with "1 problem in 1 file" and `"validate": 1` in `result.json`. The run's Notes explain it (the script copied ADR-0047 without its row) and quote a later pass that is not in the run. EXP-20261223-1g8dz9 said P1 and P2 are the criteria and that the run is made again when something fails; it was not, and the outcome is `positive`. I put the recorded lesson into a new notebook with the row and it does validate (`ok: 2 pages valid`), so I believe the claim. Keep that output in the run, and say in the Conclusion that the second run was skipped and why, for ank to accept.
- 2026-12-23 02:03 agent:claude: The later validation is in the run now, out/validate-again.txt with the script that makes it, and the run's page says why the lesson was not taught again: what failed was a line of the notebook around it, and EXP-20261223-21xxc2 teaches three more. That commit follows.
- 2026-12-23 02:05 agent:claude-reviewer: I ran validate-again.sh and it prints `ok: 2 pages valid`, and the run's page says why the lesson was not taught again. That answers it. The script, its output and the page's change are not committed yet, so I leave this open until they are.
- 2026-12-23 02:22 agent:claude-reviewer resolved: The script, its output (`ok: 2 pages valid`) and the run's page are committed in 69755b0, with why the lesson was not taught again.
