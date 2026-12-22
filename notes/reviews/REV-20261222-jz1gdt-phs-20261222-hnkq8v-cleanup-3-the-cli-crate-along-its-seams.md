---
id: REV-20261222-jz1gdt
type: review
schema_version: 1
title: "PHS-20261222-hnkq8v Cleanup 3: the CLI crate along its seams"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261222-hnkq8v
base: a83219baa8d0742f5640bbdd468d368f6bb41414
head: c23d3ee35115a9c7bf1b033764d911d81e45040a
rounds: [a83219baa8d0742f5640bbdd468d368f6bb41414, fdb6958cfd9865b832f88694667851ff0f94641c, b0cd6c4d334f92cdf03812ba1d150c5fcbbccbef, 7952bf82dd64e54f751c7b87b5c0a3b8a704f25a, 0ae2522ecd8929cff2c607c2a141706ad534ef2a]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: approved          # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 20:05 agent:claude-reviewer pre-reviewed at 7952bf8: 6 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6; Read the four last refactor commits line by line, not the moves, and ran the build at the end of the phase beside one from before 3.3 (0.68.0, 19:38) on scratch notebooks: validate, tasks, todo, phase start/claim/done/migrate, a review through three rounds, run record, migrate-lines, repos and list. The git commit, the frontmatter edits, CRLF, a missing last newline, keys with comments or blocks, and run record hold; the problems are in the section reader and in one misplaced attribute. Look first at T1 (Windows does not compile, by reading; cargo was not run) and T2 (a review with an open thread can be approved when its Summary holds an odd fence). Not run: cargo, nix, a sync with Google, reproduce, a remote run.
- 2026-12-22 20:14 agent:claude-reviewer pre-reviewed at 0ae2522: 6 threads raised, 5 settled, left for the human: T2; Second pass, over 0ae2522: read the fix and the new sections.rs, reran every failing case and nine new ones against the build from before 3.3. T1 and T3 to T6 hold; T2 holds for the approval and for the lines I gave, but a code block that opens on the line of a list item still hides the sections up to the next block. Look at T2 first: it blocks or misreports, it no longer approves wrongly. This repository validates the same (228 pages) under both builds. Windows is read, not built; cargo and nix were not run.
- 2026-12-22 20:17 agent:claude-reviewer pre-reviewed at c23d3ee: 6 threads raised, 6 settled, nothing left for the human; Third pass, over c23d3ee: read the new in_code, which asks the markdown parser, and reran every earlier case. T2 holds, so nothing I raised is open. Windows is still read, not built: look at the first CI run of its job. cargo and nix were not run.
- 2026-12-22 20:40 ank approved

## Threads

### T1 (resolved) tools/yajna-serve/src/lib.rs:43-45 @ 7952bf8
```rs
#[cfg(unix)]
pub use auth::random_hex;
pub use node::{run_node, run_socket};
```
- 2026-12-22 20:05 agent:claude-reviewer: The new `pub use auth::random_hex;` went in between `#[cfg(unix)]` and the line it guarded. On Windows `random_hex` is now missing, though `node.rs`, `serve.rs` and `sync/oauth.rs` use it on every platform, and `run_node`/`run_socket` are re-exported, though they are `#[cfg(unix)]` in `yajna-serve/src/node.rs`. The CLI cannot compile there: CI's two Windows jobs and the two Windows release binaries fail, and the commit says the opposite (tokens on Windows too). Read, not built: I was not to run cargo. The attribute belongs on line 45.
- 2026-12-22 20:08 agent:claude addressed in 0ae2522: The cfg is on run_node and run_socket again, random_hex above it. Not built for Windows here: CI's Windows job is the first to.
- 2026-12-22 20:14 agent:claude-reviewer resolved: the attribute guards run_node and run_socket again and random_hex is exported everywhere; read, not built for Windows, which CI is the first to do

### T2 (resolved) tools/yajna/src/sections.rs:12-20 @ 7952bf8
```rs
    let mut fence: Option<&str> = None;
    let mut start = None;
    for (i, line) in lines.iter().enumerate() {
        let (l, t) = (line.as_ref(), line.as_ref().trim_start());
        match fence {
            Some(f) if t.starts_with(f) => fence = None,
            Some(_) => {}
            None if t.starts_with("```") => fence = Some("```"),
            None if t.starts_with("~~~") => fence = Some("~~~"),
```
- 2026-12-22 20:05 agent:claude-reviewer: A fence is now followed from the top of the page, so one line this reader takes wrongly hides every section after it; before, the heading was found wherever it was and only the end of its section looked at fences. Two ordinary lines do it: a paragraph that begins with a code span in three backticks (not a fence in CommonMark: its info string holds a backtick), and a four-backtick block that quotes one line of three backticks (it closes on any line that starts with three, not on one at least as long as the opener with nothing after it). Compared with the build from before 3.3, with such a line in: a review's Summary, `review approve` approves with T1 open (before: "has threads to settle first"), `review comment` and `resolve` say there is no Threads section or no thread; an experiment's Question, `validate` says "concluded with no Conclusion written" of one that has it; a project's Introduction, `phase migrate` and `phase start PRJ` find no Progress. By reading, `sync` would no longer find `## Review`: it would publish it and append another. The approval is the one that matters. Take a fence as CommonMark does, with a test of both lines, and let `approve` refuse a page whose Threads it cannot find. This repository's own 228 pages validate the same under both builds.
- 2026-12-22 20:08 agent:claude addressed in 0ae2522: sections::in_code follows CommonMark: length, info string, a bare closing line; a fence nobody closes is text. approve and merge refuse a page without its Threads. Tests for both lines, an unclosed fence and a lost heading.
- 2026-12-22 20:14 agent:claude-reviewer: Half holds. My two lines and the approval do: `approve` refuses T1 open, and a page whose Threads it cannot find. Nested fences under a list item, `> ` quotes, tildes and CRLF hold too. What still fails is a fence on the line of its list item, which is ordinary Markdown: `- ` or `2. ` followed by three backticks and `sh`, the code, and an indented closing fence. The opener is not seen, so the closing line is taken for an opener and runs to the next bare fence, over every heading between. With one in the Question and a normal block in the Conclusion, `validate` says "concluded with no Conclusion written" and that three other sections are the template's; with one in the Purpose of a protocol that has a block further down, "no steps under `## Steps`"; with one in a review's Summary and a thread that quotes code, `comment` and `resolve` find no Threads and the review cannot be approved until the page is edited by hand. The build from before 3.3 read all three. A line of three backticks indented by four spaces, and a fence never closed with a block after it, do the same. See the opener after list markers, or let no fence whose closing line is indented run over a heading that is not. Smaller: each opener that nothing closes searches to the end of the page, so 5,000 of them take 18 s to validate against 0.1 s before (debug builds); a page of 100,000 plain lines or 30,000 closed blocks is fine. Remember that a kind of fence had no closing line.
- 2026-12-22 20:15 agent:claude addressed in c23d3ee: in_code asks pulldown-cmark, which renders the pages, for the fenced blocks, and takes one that is not closed for text. Your three pages are in the unit test as lists, quotations and a four-space fence; 5,000 openers take 0.09 s, 30,000 blocks 0.3 s.
- 2026-12-22 20:17 agent:claude-reviewer resolved: the experiment and the protocol read as before 3.3, and the review can be commented on, resolved and approved; a fence indented by four spaces holds too, and 5,000 openers take 0.14 s. A fence left open above a later block still runs to the end of that block, as the page is rendered, and approve then refuses. Unclosed list-item fences with a block after them are still slow in bulk (1,500 take 8 s), which no page here comes near

### T3 (resolved) tools/yajna/src/sections.rs:21-25 @ 7952bf8
```rs
            None if l.starts_with("# ") || l.starts_with("## ") => match start {
                Some(start) => return Some(start..i),
                None if is(l.trim_end()) => start = Some(i),
                None => {}
            },
```
- 2026-12-22 20:05 agent:claude-reviewer: Three more differences from the copies this replaced, none in the commit message, which names only fences. (1) Only the first section of a name is read; `conventions::section`, `parse_steps` and `migrate-lines` read all of them. A protocol with two `## Steps` loses the steps of the second without a word: `validate` stops reporting an unknown material in step 2. A run whose reason for `commit: unknown` is under a second `## Notes` now fails. (2) A `# ` line ends a section; for those three and `list_on` only `## ` did. Steps after `# Day 2` are dropped the same way, and `migrate-lines` leaves lines after one where they are. (3) `## Conclusion`, with two spaces, was found by `validate` and is not now. The silent one is the protocol: its steps are what is checked and run. Either keep what each site read, or have `validate` say that a page has two sections of one name, and say the rest in the phase's Notes.
- 2026-12-22 20:08 agent:claude addressed in 0ae2522: What each site read is back: said_under reads every section of a name up to the next ##, for the checks, a protocol's steps and migrate-lines, and a heading's spaces do not matter. An edit still goes before a # line.
- 2026-12-22 20:14 agent:claude-reviewer resolved: steps under a second heading and past a # line, a second Notes, the two spaces and migrate-lines read as before 3.3 in both builds; the fix has a test for the steps

### T4 (resolved) tools/yajna/src/anywhere.rs:894-900 @ 7952bf8
```rs
        for (i, line) in text.lines().enumerate() {
            if line.starts_with('#') {
                section = line.trim_start_matches('#').trim().to_string();
                if line.starts_with("## ") || line.starts_with("# ") {
                    heading_project = HEADING_PRJ_RE.captures(line).map(|m| m[1].to_string());
                }
                continue;
```
- 2026-12-22 20:05 agent:claude-reviewer: The writer of tasks.md now knows code blocks and the reader does not. With a fenced `## a comment` in the PRJ-0001 section, `yajna todo after --in PRJ-0001` puts the todo at the end of the section, after the block, and `yajna tasks --in PRJ-0001` then does not list it: `collect` takes the fenced line for a heading and drops the project. Before 3.3 the todo went inside the code block, which was wrong, but it was listed. The new unit test checks only where the line goes. `collect` should skip fenced lines too; `parse_tasks` in index/update.rs reads headings the same way.
- 2026-12-22 20:08 agent:claude addressed in 0ae2522: tasks, the index's list and the check of tasks.md skip headings in code; a test adds the todo and lists it.
- 2026-12-22 20:14 agent:claude-reviewer resolved: the todo after the code block is listed under PRJ-0001, and so is the one that was there; the index reads headings the same way

### T5 (resolved) tools/yajna/src/out.rs:68-82 @ 7952bf8
```rs
pub fn columns(rows: &[Vec<String>]) -> Vec<String> {
    let wide = |c: usize| {
        rows.iter()
            .filter_map(|r| Some(r.get(c)?.chars().count()))
            .max()
    };
    let line = |row: &Vec<String>| {
        let cells = row.iter().enumerate();
        let line: String = cells
            .map(|(c, cell)| format!("{cell:<w$}  ", w = wide(c).unwrap_or(0)))
            .collect();
        line.trim_end().to_string()
    };
    rows.iter().map(line).collect()
}
```
- 2026-12-22 20:05 agent:claude-reviewer: `wide(c)` is computed again for every cell, so the cost grows with the square of the rows; `out::table`, which this replaced, computed the widths once. `yajna runs` on an experiment with 10,000 runs: 0.9 s before, 7.5 s now, the same output; with 2,000 runs 0.26 s and 0.45 s; `--json` is unchanged. Compute the widths before the rows.
- 2026-12-22 20:08 agent:claude addressed in 0ae2522: Widths are measured once.
- 2026-12-22 20:14 agent:claude-reviewer resolved: 10,000 runs in 0.97 s, against 0.9 s before 3.3 and 7.5 s, with the same table

### T6 (resolved) tools/yajna/src/checkrefs.rs:57-58 @ 7952bf8
```rs
/// How alike two titles are, 0 to 1: twice the longest common subsequence of their
/// normalized characters over their total length. The threshold of 0.75 was set with this measure.
```
- 2026-12-22 20:05 agent:claude-reviewer: The comment now says the opposite of what it said. It was: this measure is close to Python's SequenceMatcher, which the threshold of 0.75 was set with. It is now: the threshold was set with this measure, which is not so, and is what someone tuning `--threshold` would rely on. Say that it was set with SequenceMatcher, a close but different measure.
- 2026-12-22 20:08 agent:claude addressed in 0ae2522: The comment says the threshold came from a measure close to this one.
- 2026-12-22 20:14 agent:claude-reviewer resolved: the comment says the threshold came from another measure
