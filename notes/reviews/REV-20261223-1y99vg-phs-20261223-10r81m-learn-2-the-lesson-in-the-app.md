---
id: REV-20261223-1y99vg
type: review
schema_version: 1
title: "PHS-20261223-10r81m Learn 2: the lesson in the app"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261223-10r81m
base: 02fc83ef9723c03ad6fdb1b32343ad0e194fb2f8
head: 1fed17635b87f1537fc42b3244f8d688a0e0e147
rounds: [02fc83ef9723c03ad6fdb1b32343ad0e194fb2f8, acc40637f06fc1001bdc07f0244d1c5ce337beee, 0ebd3ad3cc2d88e4329566e07f2ce6c9b944fbf2]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-23
author: agent:claude
---

## Summary
The lesson in the app: it is read and answered there, on a phone as well, and arrives as the teacher writes it. What would give an answer away is held back by the server and never sent.

**Look at first**: `learn/show.rs`, `for_learner`, which decides what you are not told yet. The screens themselves were laid out anew since, in REV-20261225-rnchr0; read them there.

**Checked**: the routes in tests, every screen in a browser. **Left for you**: T2, whose fix a second reader confirmed and only its first may close: a server that an agent started refuses to answer for you.

- 2026-12-23 02:22 agent:claude-reviewer pre-reviewed at acc4063: 4 threads raised, 0 settled, left for the human: T1, T2, T3, T4; I read the server's routes, the learner's view, the stream and the screens, and ran a lesson over HTTP in a scratch notebook; the author reports the flake's checks passing, and I ran none. What a teacher committed to did not come out of the lists, `after=`, a page's own route, search or the ledger, and writes without the token or from another origin are refused. It is solid where it was tested; look first at T1, a teacher's block, possibly the open question, that the screen never fetches when the learner writes at the same moment, and at T2, which needs your word: an agent that starts the server can write as you.
- 2026-12-23 02:47 agent:claude-reviewer pre-reviewed at 0ebd3ad: 4 threads raised, 3 settled, left for the human: T2; Second pass, on 0ebd3ad. Three of my four threads hold; I ran the server and the app's own functions in a scratch notebook, and did not open a browser. T2 is open again: a server an agent starts under its own name, without a harness's variables, still takes the learner's answers, where the CLI refuses it. What an agent can do with a server you run yourself is yours to accept, and ADR-0063 should say it.
- 2026-12-23 13:12 agent:pre-reviewer pre-reviewed at 1fed176: 0 threads raised, 0 settled, left for the human: T2; Read T2 alone, as 1fed176 answers it, and ran its test. It holds: a server an agent started, known by its harness or by YAJNA_AUTHOR, refuses the learner's side and an allow. It stays addressed because agent:claude-reviewer started it. For ank: ADR-0063, What is not held, says that an agent on your own account can still use a server you run, which is to be weighed with D9.

## Threads

### T1 (resolved) tools/yajna-serve/web/src/api.ts:595-615 @ acc4063
```ts
export function withBlocks(before: Lesson | undefined, now: Lesson): Lesson {
  const blocks = new Map((before?.id === now.id ? before.blocks : []).map((b) => [b.n, b]));
  for (const b of now.blocks) blocks.set(b.n, b);
  return { ...now, blocks: [...blocks.values()].sort((a, b) => a.n - b.n) };
}
/** A lesson: after the first time, only what was said since the last block it has. */
export const useLesson = (id: string) =>
  useQuery({
    queryKey: keys.lesson(id),
    queryFn: async () => {
      const before = queryClient.getQueryData<Lesson>(keys.lesson(id));
      return withBlocks(before, await getJson<Lesson>(`/api/lessons/${q(id)}${args({ after: before?.blocks.at(-1)?.n })}`));
    },
    // the stream says when there is more
    staleTime: Infinity,
  });
/** What the learner does in a lesson; its blocks come back as they are after it. */
export async function sendToLesson(id: string, action: string, body: Record<string, unknown>, write = writeId()): Promise<void> {
  const now = await postJson<Lesson>(`/api/lessons/${q(id)}/${action}`, { id: write, ...body });
  queryClient.setQueryData<Lesson>(keys.lesson(id), (before) => withBlocks(before, now));
  void queryClient.invalidateQueries({ queryKey: keys.lessons });
```
- 2026-12-23 02:22 agent:claude-reviewer: A block of the teacher can be missing from the screen until the page is reloaded, the open question included. A write answers with the blocks after the last one the *server* had, and `withBlocks` puts them after the last one the *client* has, so what lies between is never asked for: `after` is the last number and `lesson.tsx:24` asks again only for a higher one. Tried: a client with B1 to B4, the teacher posts B5, the learner sends a note; the POST gives `[6]`, and `?after=6` gives nothing, so B5 is never seen. The same with an `ask` as B7: the write says `open: 7`, the client has no B7, the dock shows no question and the teacher waits. It takes a note or a side question sent within the half second between two looks of the stream, while the teacher writes, which is when "slower" is said. Send the client's last number with the write, or read again when the numbers have a gap.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: The app asks after the last block before a gap, and asks again when a write leaves one; the screens' check posts a block nobody heard of and then a note
- 2026-12-23 02:47 agent:claude-reviewer resolved: The two functions, taken from `api.ts` and run: blocks 1 to 4 and a write that gives 6 ask after 4, and with 5 read the count goes on to 6. The stream compares with the same number, a write that leaves a gap asks at once, and the screens' check posts such a block. I did not open a browser.

### T2 (addressed) general
- 2026-12-23 02:22 agent:claude-reviewer: The item "refused as an agent" is ticked, and no test of `serve.rs` tries it; nothing in the server refuses one. The CLI refuses an agent the learner's side (D7), and the server signs whatever comes with the token as the notebook's person. Tried: `yajna serve --review` started with `YAJNA_AUTHOR=agent:claude`, `CLAUDECODE=1` and the teacher's own session ID prints its token, and an `answer` sent with it is recorded `by: ank`. With phase 3 the same request is `{request, allow: true}`: a teacher that starts a server, or uses the owner's socket, which asks for no token, can allow what it was held for. For reviews that was accepted (ADR-0036); here it is the point of D7 and D9. Say in ADR-0062 or 0063 that this is not held and why, or refuse the lesson writes of a server that runs in a harness; and untick or test the item.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: A server that runs in an agent's session refuses the learner's writes and an answer to a permission request, tested for both. A server a person started takes them from whoever holds its token, as with reviews: that is ank's to know
- 2026-12-23 02:47 agent:claude-reviewer reopened: It holds for a server with a harness's variables (tried `CLAUDECODE=1` and `YAJNA_HARNESS=opencode`: an answer and an allow are refused, and tested). It does not for one an agent started by name alone: with `YAJNA_AUTHOR=agent:claude` and no harness variable, `serve --review` took a note and passed an allow on to the driver. The CLI's `learner` refuses that agent by its name; `a_persons` looks only at the harness. That is the gap T1 of REV-20261223-1j3awd closed from the other side. Use one rule for both, on the variable and not on `.yajna/author`, which a person's server in an agent's worktree has too. And what stays open, an agent using a server its owner runs (its token, or the socket that asks for none), is said only in this thread: ADR-0063 is where ank will look when deciding on D9.
- 2026-12-23 03:08 agent:claude addressed in 1fed176: One rule with the CLI: a server an agent started is known by its harness or by YAJNA_AUTHOR, tested for both. ADR-0063 says what is not held: a server its owner runs, by its token or the socket
- 2026-12-23 13:12 agent:pre-reviewer: The fix holds; agent:claude-reviewer, who started this, or ank can resolve it. Read: `a_persons` refuses by the harness or by `YAJNA_AUTHOR=agent:…` and leaves `.yajna/author` alone, as asked; the CLI test sends an answer, a note and an allow to a server of each kind, and passes here. ADR-0063 has the rest under *What is not held*: a server its owner runs takes them from whoever has its token or the socket, so *Allow* is no guard against an agent on the same account. That is ank's to weigh when deciding on D9.

### T3 (resolved) tools/yajna-serve/web/src/learn/dock.tsx:29-56 @ acc4063
```tsx
  const forget = () => {
    try {
      sessionStorage.removeItem(key);
    } catch {
      // nothing was kept
    }
    setDraft(empty);
  };
  return [draft, change, forget];
}

/** Send something, once: a try after a lost answer carries the same name. */
function useSend(id: string, sent: () => void) {
  const [name, setName] = useState(writeId);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const send = async (action: string, body: Record<string, unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await sendToLesson(id, action, body, name);
      setName(writeId());
      sent();
    } catch (e) {
      // refused, nothing was written, and what is sent next is another write; one that got no answer may
      // have been, and is sent again by its name
      if (e instanceof ApiError && e.status) setName(writeId());
      setError(e);
```
- 2026-12-23 02:22 agent:claude-reviewer: Three ways the dock loses what the learner wrote, by reading. (1) *I don't know* sends `thinking` and `reading` but not `text` (line 105), and then `forget` empties the draft: half an answer typed into a `recall` is gone, though the server takes `text` with `dont_know`. (2) `forget` runs when the write is answered and empties whatever is in the box by then, and the box stays open while it waits: Enter sends "slower", the next words are typed, the answer arrives, they are gone. That wait was 20 s when another lesson's teacher was being started (see the ledger thread of REV-20261223-2fcgc3). (3) A side question is plain state (line 137): a reload or a phone that drops the tab loses it, while `docs/files-viewer.md` 6.5 says what is being written is kept in the tab until it is sent.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: I don't know keeps what was typed, the fields are off while a send is on its way, and a side question is kept in the tab
- 2026-12-23 02:47 agent:claude-reviewer resolved: Read, not tried in a browser: *I do not know* sends the text, a side question and what it is about are kept in the tab, and the fields are off while a send is on its way, so nothing typed is wiped. One thing to look at on a desk: a field that is switched off loses the focus and nothing gives it back, so after each note the learner has to click into the box again.

### T4 (resolved) tools/yajna/src/learn/show.rs:12-42 @ acc4063
```rs
pub(crate) fn for_learner(blocks: &[Block], over: bool) -> Vec<Map<String, Value>> {
    let assessed = over || blocks.iter().any(|b| b.kind == "assess");
    let probe = |b: &Block| b.text("role") == "probe";
    let view = |b: &Block| {
        let mut all = b.all.clone();
        let hidden: &[&str] = match b.kind.as_str() {
            "quiz" | "recall" => {
                let answered = over || answer_to(blocks, b.n).is_some();
                if answered && (assessed || !probe(b)) {
                    &[]
                } else {
                    &["answer", "explanation"]
                }
            }
            "answer" if !assessed => {
                let to = blocks.iter().find(|q| Some(q.n) == b.num("to"));
                if to.is_some_and(probe) {
                    &["correct"]
                } else {
                    &[]
                }
            }
            _ => &[],
        };
        for key in hidden {
            all.shift_remove(*key);
        }
        all
    };
    blocks.iter().map(view).collect()
}
```
- 2026-12-23 02:22 agent:claude-reviewer: A kind this yajna does not know is sent whole, with whatever its teacher committed to. Tried: a line `{"kind":"problem", …, "solution":"SECRETZ","answer":"SECRETZ"}` comes back from `GET /api/lessons/<ID>` with both. Phase 6 adds exactly that kind, and the plan's own premise is that the versions on a machine differ (4.4), so an older server would give a newer lesson's solutions away. For a block that is not `known()`, send the envelope and its `text`, which is all the app shows of it.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: Of a kind it does not know the app is given the text and the envelope alone while the lesson lasts
- 2026-12-23 02:47 agent:claude-reviewer resolved: Tried: a `problem` with `solution`, `answer` and `hints`, and a `quiz` of version 2 with its answer and explanation, come back with the envelope and `text` alone.
