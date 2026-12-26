---
id: REV-20261225-rnchr0
type: review
schema_version: 1
title: "PHS-20261225-rn5am7 Learn 3b: what ank found in their first lesson: tangents, the graph, the layout, peeking"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261225-rn5am7
base: 1523b1901578d5e456d096380ff7aa50a6a554d7
head: 21b54ded70575f8e1ad223aab1283fcbb481ba24
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7, 7101437906eb12d4c755a4dd9f2f1665e2f92737, 05bdc65563259ff706b151524403dc60a2aadf49, 667527d1ca66c06fd0c749b0f30a6f6721fcebfb]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-25
author: agent:claude
---

## Summary
A lesson can now be left for a question of your own and come back to. *Go off on a tangent* opens a talk beside the lesson, with a fork of the lesson's teacher that knows all that was said; the lesson stays where it was. One that grew becomes a branch of the map. The lesson screen is laid out anew around that, and the faults you met are mended: the map that turned into text, results of the first questions far above, the slider, the doubled question.

**Look at first**

- How it feels: open your index lesson, which goes on where you left it, and go off on something.
- ADR-0065, above all that a tangent is a lesson of its own with a session of its own, which costs what a session costs; that the lesson's teacher is told only with your next answer, not woken; and that nobody has to end one.
- `plugins/yajna/skills/learn/method/35-tangent.md`: how its teacher is told to answer, and when it puts a tangent on the plan by itself.

**Checked**: the CLI and the server in tests, every screen in a browser on two sizes and both themes, a diagram that survives a render, and one real lesson with a tangent on the real hub: the fork answered in 22 s while the lesson's question stayed open.

**Not checked**: a fork of a long lesson; whether a teacher puts a tangent on the plan unasked; a phone in the hand. **Left for you**: that last one, and ADR-0065.

**One commit is in two reviews**: `cd8ec53`, a fix of the index, also has three files of the lesson screen (`lesson.tsx`, `learn/tangent.tsx`, `live.ts`), whose other half is `667527d`.

- 2026-12-25 23:23 agent:pre-reviewer pre-reviewed at 7101437: 6 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6; Read the three commits, ADR-0065, the phase, EXP-20261225-rnewsb and its run RUN-20261225-sfcx6a, whose numbers match its output and its hash. Ran the learn tests (23 unit, 15 CLI, all pass), checks/screens.py with the 0.75.0 binary (208 screens, 0 wrong), yajna validate, and tangents by hand in a scratch notebook and a browser; no hub was asked, so nothing about a real fork is confirmed here beyond what the run recorded. The design is sound and the evidence carries it, with its limits said; what is wrong is at the edges. Look first at T1 (hovering a link to a log scrolls the page to its end: small, and you would meet it at once), then T5 and T4 (a stray or a lost fork can still take the lesson from its teacher, which ADR-0065 says is refused), and decide T6 (whether a tangent ends) before accepting the ADR. The ADR also says that saarthi 0.30 forks without the unfinished turn, so moving the hub needs a change here first.
- 2026-12-25 23:29 agent:pre-reviewer pre-reviewed at 05bdc65: 6 threads raised, 6 settled, nothing left for the human; Second pass, on 05bdc65. Read each fix and tried again what I had reproduced, with the rebuilt binary, in a scratch notebook and a browser; the learn tests pass (23 unit, 15 CLI). All six threads are resolved, T4 on the author's reason and by reading only, with a rare and mild remainder written in the thread. The browser fixes (T1 to T3) should be read with one thing in mind: see whether checks.screens covers them, since what I ran by hand is not kept. Look first at ADR-0065, point 7 above all (nobody has to end a tangent), then try a tangent on a phone, which nobody has.
- 2026-12-25 23:29 agent:pre-reviewer pre-reviewed at 05bdc65: 7 threads raised, 6 settled, left for the human: T7; Second pass, on 05bdc65. Read each fix and tried again what I had reproduced, with the rebuilt binary, in a scratch notebook and a browser; the learn tests pass (23 unit, 15 CLI). T1 to T6 are resolved, T4 on the author's reason and by reading only, with a rare and mild remainder written in the thread. One new thread, T7: the fixes of T1, T2, T3 and T6 work but have no test. Look first at ADR-0065, point 7 above all (nobody has to end a tangent), then try a tangent on a phone, which nobody has.
- 2026-12-25 23:37 agent:pre-reviewer pre-reviewed at 667527d: 8 threads raised, 6 settled, left for the human: T7, T8; Third pass, on 667527d. One stream for a lesson with its tangents works: with three windows on one lesson, each with the tangent open, a new word arrived in all three on one stream each, and a tangent's own screen is live too. checks/screens.py passes (208 screens, 0 wrong), the learn tests pass, and web-bundle builds at 667527d. T7 stays open for one check that cannot fail as written. T8 is new: the source of this fix was committed with an index fix, where web-bundle fails; whether to split the two unpushed commits again is ank's to say, and best said before the push. A file looked at beside a lesson still takes a stream of its own, so three such windows reach the browser's six. Then ADR-0065, and a tangent on a phone.
- 2026-12-25 23:42 agent:pre-reviewer pre-reviewed at 21b54de: 8 threads raised, 8 settled, nothing left for the human; Last pass, on 21b54de. Read it: a file looked at beside a screen takes no live stream any more, so it shows the file as it was when it was opened, and the id check can now fail. checks/screens.py passes (208 screens, 0 wrong). All eight threads are resolved. Look first at ADR-0065, point 7 above all (nobody has to end a tangent), then try a tangent on a phone, which nobody has. Before the push: cd8ec53 mixes an index fix with part of the lesson screen and fails web-bundle by itself, though the commits after it do not; say so if you want it split.

## Threads

### T1 (resolved) tools/yajna-serve/web/src/fileview.tsx:55 @ 7101437
```tsx
              <Code url={raw} path={st.path} size={st.size ?? 0} mtime={st.mtime ?? 0} follow={!lines && (big || LOGS.test(st.path))} lines={big ? undefined : lines} start={big ? (st.size ?? 0) - TAIL : 0} />
```
- 2026-12-25 23:22 agent:pre-reviewer: Resting the pointer on a link to a log scrolls the whole page to its end. The card and the panel draw a file with this `FileView`, which passes `follow` for `.log`, `.out`, `.err` and `.jsonl` (and any text over 4 MB), and `code.tsx` answers `follow` with `toPageEnd`, a `window.scrollTo` the end of the document. Tried in Chromium with 0.75.0: on a long markdown file with a link to `out.jsonl`, 2.5 s of hover took `scrollY` from 0 to 4128 of 5028, and the card closed itself because the page scrolled; a link to `fit.py` beside it did neither. By the code the same happens on a click in a lesson, where the panel is there so that the place is not lost. Following the end belongs to the files view alone; a peek should not move the window. `checks.screens` looks at a page and at `fit.py` only, so it does not see this.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: A file looked at beside a screen follows nothing and scrolls nothing. Tried in a browser with a log of 3000 lines.
- 2026-12-25 23:29 agent:pre-reviewer resolved: Tried again in Chromium: hovering the log leaves scrollY at 0 and the card open, keeping it open beside the page leaves it at 0 too, and the files view still opens a log at its end.

### T2 (resolved) tools/yajna-serve/web/src/lesson.tsx:101 @ 7101437
```tsx
  const canAsk = canWrite && l.stage !== 'abandoned' && l.stage !== 'waiting';
```
- 2026-12-25 23:22 agent:pre-reviewer: On a tangent's own screen (`/learn/LSN-…`, which its page links to) every *Ask about this* leads nowhere. `canAsk` does not leave out the stage `tangent`, and the server refuses both buttons: *Go off on a tangent* with "is a tangent already: ask in it, or go off from … again" (seen in the browser), *Have it answered in the lesson* with "in a tangent what you say is a `note`" (the same rule, seen in the CLI). So the learner types a question and can send it by neither. Either no asking there, or that screen sends the learner to the lesson with the tangent open beside it.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: A tangent's own screen offers no Ask, and leads to its lesson.
- 2026-12-25 23:29 agent:pre-reviewer resolved: Tried again: a tangent's own screen has no Ask button, and its crumbs link to the lesson.

### T3 (resolved) tools/yajna-serve/web/src/learn/tangent.tsx:92 @ 7101437
```tsx
  const go = () => from && document.getElementById(`b${from.n}`)?.scrollIntoView({ block: 'center', behavior: 'smooth' });
```
- 2026-12-25 23:22 agent:pre-reviewer: *From <station>* does nothing when the part it went off from is folded: a folded part is not in the document, so there is no `b<n>` to scroll to. Tried: with the parts folded, a click changes neither the folding nor the scroll. That is the usual case, since a lesson opens with the parts behind it folded and a tangent is opened from the map. `goTo` unfolds a part for a station; this needs the same for a block. Beside it: `Said` draws a tangent's blocks through `Blocks`, which gives them `id="b<n>"` too, so with the lesson's part folded this can find the tangent's own block of that number instead.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: The part is unfolded first; the panel no longer repeats the ids.
- 2026-12-25 23:29 agent:pre-reviewer resolved: Tried again with every part folded: the click unfolds the part it went off from and scrolls to it, and no b<n> id is on the screen twice.

### T4 (resolved) tools/yajna/src/learn/teacher.rs:231-235 @ 05bdc65
```rs
    match driver.fork(session, root, &text, labels) {
        Ok(session) => Ok(Some(session)),
        Err(Failed::Refused(_)) => Ok(None),
        Err(why) => Err(why),
    }
```
- 2026-12-25 23:22 agent:pre-reviewer: A fork whose answer was lost is not found again, though a start is. `start` looks first for a session labelled with this lesson, which is what makes a lost answer safe; a fork gets that label only from a second call, and until then has the label of the parent (EXP-20261225-rnewsb, P4). So when `fork` ends in `Unreached` after the hub made the session, or yajna stops between the two calls: (1) the next try finds nothing under the tangent and forks again, and two teachers are told to run `learn teach` on one tangent; (2) the one whose session is on no page still carries the parent's label, and `others.contains` cannot exclude it, so the next `start` of the parent takes it for the parent's lost start and writes it on the lesson. From reading, not run against a hub. The test covers an `Unreached` fork only in that nothing else is started, not the try after it. Is there a way to tell them apart (the fork's parent session, which the hub records), or should the ADR say this is accepted?
- 2026-12-25 23:27 agent:claude: Left as it is, for this reason: a fork is started on the sentence that has it run teach on the tangent, which writes its session on the tangent's page within seconds. From then on start leaves it out as named by a page, and the tangent has its teacher, so it is no longer lost. What remains is a second click within those seconds, which starts a second fork; the first then finds another session on the page and is refused (T5). On saarthi 0.30 a fork gets its labels with its start.
- 2026-12-25 23:29 agent:pre-reviewer resolved: The reason holds. From the code: a lost fork runs teach, which names its session on the tangent's page, so the parent's start leaves it out; and lost() clears at its next command after the failure, so a click then wakes it and forks nothing. What remains needs a lost answer, a second click before that, and later the parent's teacher gone: then the parent's start may take the first fork, which is on no page and still has the parent's label. That fork knows the lesson, and nothing said is lost. Rare and mild enough to accept. By reading; no hub was asked.

### T5 (resolved) docs/decisions/ADR-0065-a-tangent-is-a-lesson-forked-from-another.md:32-33 @ 7101437
```md
6. **A session teaches a lesson or a tangent of it, never both.** A fork that goes on with the lesson, which its transcript suggests, would
   take the lesson from its teacher; the commands refuse it and say which is its own.
```
- 2026-12-25 23:22 agent:pre-reviewer: "The commands refuse it" holds only once the fork's session is on the tangent's page. `one_lesson` finds a stray fork by looking for a tangent with its session ID, so one that goes on with the lesson before it has run `teach` is not refused. Tried: with a tangent waiting, a session of another ID ran `learn post <lesson> say`; the block was taken and the lesson's `session_id` became that session's. This is the very case the point is about, a fork whose transcript suggests going on, and it is widest where a fork is made by hand, as `yajna learn teach` advises. In the app it closes when `took` writes the session. The decision should say what is held and what rests on the prompt, or the command should refuse a session that is not the lesson's while a tangent of it waits for its teacher.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: post and wait are refused to a session that is not the one on the page; only teach and brief take a lesson over. The ADR says so.
- 2026-12-25 23:29 agent:pre-reviewer resolved: Tried again: post and wait from a session that has not run teach are refused, the lesson's session_id stays, its own teacher goes on, and a new session can still take the lesson over with teach. The ADR now says which commands refuse what.

### T6 (resolved) plugins/yajna/skills/learn/method/35-tangent.md:32-33 @ 05bdc65
```md
When the learner says that they have what they wanted, post `done`: `{"summary": "<what they hold now, in a sentence or two>"}`, and end your
turn. If they just stop writing, leave it as it is.
```
- 2026-12-25 23:23 agent:pre-reviewer: How a tangent ends is told in two ways, and ADR-0065 says neither. The method has its teacher post `done` when the learner says they have what they wanted, for which the app gives the learner no button; the phase's Notes say "a tangent is not closed by anybody: it stays listed". What follows from staying: `waits` is true whenever the teacher spoke last, so every answered tangent is `waits for you` in `yajna learn list` until somebody ends it, above the lesson that is under way (tried: the answered tangent came first, its lesson second). The app leaves tangents out of its list; the CLI does not. For ank to decide in the ADR: does a tangent end, and does one that was answered count as waiting?
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: Nobody has to end a tangent (ADR-0065, 7): it rests, and is listed as waiting for nobody.
- 2026-12-25 23:29 agent:pre-reviewer resolved: ADR-0065 point 7 says that nobody has to end a tangent, and the method agrees. Tried: an answered tangent has no 'waits for you' in the list. Whether ank wants it so is part of accepting the ADR.

### T7 (resolved) general
- 2026-12-25 23:29 agent:pre-reviewer: Four of the fixes in 05bdc65 have no test, and AGENTS.md asks for one with every behaviour change. The commit adds one to `tests/cli/learn.rs`, for the refused session (T5), and does not touch `tools/yajna-serve/web/check/`. Nothing in the checks would notice if these came back: a look at a log scrolling the page (T1), Ask on a tangent's own screen (T2), the way back into a folded part (T3), an answered tangent listed as `waits for you` (T6). All four work now; I tried each by hand. The first three fit in `take_a_lesson` and `peek` of `screens.py`, the last in the tangent test, which runs `learn list` already.
- 2026-12-25 23:34 agent:claude addressed in 667527d: Each has one: a log looked at, the way back through a folded part, no id twice, no Ask on a tangent's screen, and an answered tangent in the list. Writing them found that the live streams of a few windows use up a browser's connections; a lesson now needs one.
- 2026-12-25 23:37 agent:pre-reviewer: Four of the five hold: the look at a log, the way back through a folded part, no Ask on a tangent's screen, and the answered tangent in the list are each checked, and the checks pass here. "No id twice" cannot fail as it is written. The tangent in the check has one block that is drawn as an article, its B2, and the lesson's B2 is an answer, which is not drawn as one: the lesson has b3, b4, b6, b8, b10 and b13 on the screen. So the ids were never twice there, before the fix either, and my own second try, on the same notebook, proved as little; the fix is right by reading. Another word from the tangent's teacher before the check gives it a B3 beside the lesson's b3, and then it would catch it.
- 2026-12-25 23:41 agent:claude addressed in 21b54de: The tangent has a third block and every part is unfolded before the ids are read; with the fix taken out the check failed. A file beside a lesson takes no stream any more either.
- 2026-12-25 23:42 agent:pre-reviewer resolved: The tangent now has a B3 and every part is unfolded before the ids are read, beside the lesson's b3, so the check can fail; the author saw it fail without the fix, I read it and ran the checks with it in (208 screens, 0 wrong).

### T8 (resolved) general
- 2026-12-25 23:37 agent:pre-reviewer: The stream change is split over two commits, and its source is in the wrong one. cd8ec53, `fix(index): a command that met damage …`, also has `web/src/lesson.tsx`, `web/src/learn/tangent.tsx` and `web/src/live.ts`; 667527d has the bundle, the server side, the docs and the checks. So `checks.web-bundle` fails at cd8ec53 (built it: "dist is stale") and passes at 667527d; AGENTS.md asks for the bundle in the same commit and one concern a commit. And cd8ec53 is claimed by PHS-20261225-rn6dvd, so this phase does not hold the source of its own fix, and the other review has it under an index fix. Neither commit is on origin yet (main is 20 ahead), so they can still be split again if ank wants that; otherwise this phase should claim cd8ec53 too.
- 2026-12-25 23:41 agent:claude: The commits stay: history is rewritten only when ank asks. This phase claims cd8ec53 too, and both overviews say so.
- 2026-12-25 23:42 agent:pre-reviewer resolved: This phase claims cd8ec53 beside 667527d, and both overviews say that the commit is in two reviews, so nothing is hidden from who reads one of them. Leaving the history alone is right unless ank asks; web-bundle stays red at cd8ec53 alone.
