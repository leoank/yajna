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
head: 05bdc65563259ff706b151524403dc60a2aadf49
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7, 7101437906eb12d4c755a4dd9f2f1665e2f92737]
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

- 2026-12-25 23:23 agent:pre-reviewer pre-reviewed at 7101437: 6 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6; Read the three commits, ADR-0065, the phase, EXP-20261225-rnewsb and its run RUN-20261225-sfcx6a, whose numbers match its output and its hash. Ran the learn tests (23 unit, 15 CLI, all pass), checks/screens.py with the 0.75.0 binary (208 screens, 0 wrong), yajna validate, and tangents by hand in a scratch notebook and a browser; no hub was asked, so nothing about a real fork is confirmed here beyond what the run recorded. The design is sound and the evidence carries it, with its limits said; what is wrong is at the edges. Look first at T1 (hovering a link to a log scrolls the page to its end: small, and you would meet it at once), then T5 and T4 (a stray or a lost fork can still take the lesson from its teacher, which ADR-0065 says is refused), and decide T6 (whether a tangent ends) before accepting the ADR. The ADR also says that saarthi 0.30 forks without the unfinished turn, so moving the hub needs a change here first.

## Threads

### T1 (addressed) tools/yajna-serve/web/src/fileview.tsx:55 @ 7101437
```tsx
              <Code url={raw} path={st.path} size={st.size ?? 0} mtime={st.mtime ?? 0} follow={!lines && (big || LOGS.test(st.path))} lines={big ? undefined : lines} start={big ? (st.size ?? 0) - TAIL : 0} />
```
- 2026-12-25 23:22 agent:pre-reviewer: Resting the pointer on a link to a log scrolls the whole page to its end. The card and the panel draw a file with this `FileView`, which passes `follow` for `.log`, `.out`, `.err` and `.jsonl` (and any text over 4 MB), and `code.tsx` answers `follow` with `toPageEnd`, a `window.scrollTo` the end of the document. Tried in Chromium with 0.75.0: on a long markdown file with a link to `out.jsonl`, 2.5 s of hover took `scrollY` from 0 to 4128 of 5028, and the card closed itself because the page scrolled; a link to `fit.py` beside it did neither. By the code the same happens on a click in a lesson, where the panel is there so that the place is not lost. Following the end belongs to the files view alone; a peek should not move the window. `checks.screens` looks at a page and at `fit.py` only, so it does not see this.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: A file looked at beside a screen follows nothing and scrolls nothing. Tried in a browser with a log of 3000 lines.

### T2 (addressed) tools/yajna-serve/web/src/lesson.tsx:101 @ 7101437
```tsx
  const canAsk = canWrite && l.stage !== 'abandoned' && l.stage !== 'waiting';
```
- 2026-12-25 23:22 agent:pre-reviewer: On a tangent's own screen (`/learn/LSN-…`, which its page links to) every *Ask about this* leads nowhere. `canAsk` does not leave out the stage `tangent`, and the server refuses both buttons: *Go off on a tangent* with "is a tangent already: ask in it, or go off from … again" (seen in the browser), *Have it answered in the lesson* with "in a tangent what you say is a `note`" (the same rule, seen in the CLI). So the learner types a question and can send it by neither. Either no asking there, or that screen sends the learner to the lesson with the tangent open beside it.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: A tangent's own screen offers no Ask, and leads to its lesson.

### T3 (addressed) tools/yajna-serve/web/src/learn/tangent.tsx:92 @ 7101437
```tsx
  const go = () => from && document.getElementById(`b${from.n}`)?.scrollIntoView({ block: 'center', behavior: 'smooth' });
```
- 2026-12-25 23:22 agent:pre-reviewer: *From <station>* does nothing when the part it went off from is folded: a folded part is not in the document, so there is no `b<n>` to scroll to. Tried: with the parts folded, a click changes neither the folding nor the scroll. That is the usual case, since a lesson opens with the parts behind it folded and a tangent is opened from the map. `goTo` unfolds a part for a station; this needs the same for a block. Beside it: `Said` draws a tangent's blocks through `Blocks`, which gives them `id="b<n>"` too, so with the lesson's part folded this can find the tangent's own block of that number instead.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: The part is unfolded first; the panel no longer repeats the ids.

### T4 (open) tools/yajna/src/learn/teacher.rs:231-235 @ 05bdc65
```rs
    match driver.fork(session, root, &text, labels) {
        Ok(session) => Ok(Some(session)),
        Err(Failed::Refused(_)) => Ok(None),
        Err(why) => Err(why),
    }
```
- 2026-12-25 23:22 agent:pre-reviewer: A fork whose answer was lost is not found again, though a start is. `start` looks first for a session labelled with this lesson, which is what makes a lost answer safe; a fork gets that label only from a second call, and until then has the label of the parent (EXP-20261225-rnewsb, P4). So when `fork` ends in `Unreached` after the hub made the session, or yajna stops between the two calls: (1) the next try finds nothing under the tangent and forks again, and two teachers are told to run `learn teach` on one tangent; (2) the one whose session is on no page still carries the parent's label, and `others.contains` cannot exclude it, so the next `start` of the parent takes it for the parent's lost start and writes it on the lesson. From reading, not run against a hub. The test covers an `Unreached` fork only in that nothing else is started, not the try after it. Is there a way to tell them apart (the fork's parent session, which the hub records), or should the ADR say this is accepted?
- 2026-12-25 23:27 agent:claude: Left as it is, for this reason: a fork is started on the sentence that has it run teach on the tangent, which writes its session on the tangent's page within seconds. From then on start leaves it out as named by a page, and the tangent has its teacher, so it is no longer lost. What remains is a second click within those seconds, which starts a second fork; the first then finds another session on the page and is refused (T5). On saarthi 0.30 a fork gets its labels with its start.

### T5 (addressed) docs/decisions/ADR-0065-a-tangent-is-a-lesson-forked-from-another.md:32-33 @ 7101437
```md
6. **A session teaches a lesson or a tangent of it, never both.** A fork that goes on with the lesson, which its transcript suggests, would
   take the lesson from its teacher; the commands refuse it and say which is its own.
```
- 2026-12-25 23:22 agent:pre-reviewer: "The commands refuse it" holds only once the fork's session is on the tangent's page. `one_lesson` finds a stray fork by looking for a tangent with its session ID, so one that goes on with the lesson before it has run `teach` is not refused. Tried: with a tangent waiting, a session of another ID ran `learn post <lesson> say`; the block was taken and the lesson's `session_id` became that session's. This is the very case the point is about, a fork whose transcript suggests going on, and it is widest where a fork is made by hand, as `yajna learn teach` advises. In the app it closes when `took` writes the session. The decision should say what is held and what rests on the prompt, or the command should refuse a session that is not the lesson's while a tangent of it waits for its teacher.
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: post and wait are refused to a session that is not the one on the page; only teach and brief take a lesson over. The ADR says so.

### T6 (addressed) plugins/yajna/skills/learn/method/35-tangent.md:32-33 @ 05bdc65
```md
When the learner says that they have what they wanted, post `done`: `{"summary": "<what they hold now, in a sentence or two>"}`, and end your
turn. If they just stop writing, leave it as it is.
```
- 2026-12-25 23:23 agent:pre-reviewer: How a tangent ends is told in two ways, and ADR-0065 says neither. The method has its teacher post `done` when the learner says they have what they wanted, for which the app gives the learner no button; the phase's Notes say "a tangent is not closed by anybody: it stays listed". What follows from staying: `waits` is true whenever the teacher spoke last, so every answered tangent is `waits for you` in `yajna learn list` until somebody ends it, above the lesson that is under way (tried: the answered tangent came first, its lesson second). The app leaves tangents out of its list; the CLI does not. For ank to decide in the ADR: does a tangent end, and does one that was answered count as waiting?
- 2026-12-25 23:27 agent:claude addressed in 05bdc65: Nobody has to end a tangent (ADR-0065, 7): it rests, and is listed as waiting for nobody.
