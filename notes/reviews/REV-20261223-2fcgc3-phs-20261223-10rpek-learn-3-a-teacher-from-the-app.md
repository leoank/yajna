---
id: REV-20261223-2fcgc3
type: review
schema_version: 1
title: "PHS-20261223-10rpek Learn 3: a teacher from the app"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261223-10rpek
base: a407c16cb35745993cbdc67ce98d3021ef79be06
head: 4279ab74f97836642078fd70f3dcc250c42290b2
rounds: [be9a985e2e15d2161b11231259f8d0aaabbc0140, 9aff3823388fbb966d5e08a0775f56d336009e34, 0ebd3ad3cc2d88e4329566e07f2ce6c9b944fbf2, 1fed17635b87f1537fc42b3244f8d688a0e0e147, e82c8aefc4aa95423358bb72c1de3bd281fb33fb]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-23
author: agent:claude
---

## Summary
yajna starts the teacher of a lesson by itself, through saarthi's hub, wakes it when you answer after you were away, resumes it when its session ended, and says why one stopped.

**Look at first**: `learn/teacher.rs`, `due` and `nudge`: when a session is woken, and that it is woken once. Then ADR-0063: teachers run in `auto` mode, and yajna never allows by itself what that holds back.

**Checked**: the rules in tests with a runner that fails in each way; whole lessons on the real hub, with a session killed and a server restarted among them. **Not checked**: an account's limit met by a lesson since the reason is shown.

**Left for you**: four threads whose fixes hold but whose first reader is gone (T2, T5, T11, T12). For the next saarthi, 0.30, the driver is rewritten on the branch `saarthi-0.30`.

- 2026-12-23 02:22 agent:claude-reviewer pre-reviewed at 9aff382: 10 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7, T8, T9, T10; I read the driver, the rule for a nudge and the hub's own answers at the pinned commit, and tried the server against a dead address and one that never answers, not a real hub; T3, T4 and T5 are from reading. The experiment's record carries its draft conclusion for an absence and a killed session, and nothing in the code allows a request but the route behind the click. Look first at T1, a lesson that goes on saying No teacher while one teaches and offers a second, and T2, a token mistyped into learn.toml that is shown to every reader of the app; T3 bears on your check with the node restarted. Whether the client builds on Windows is still for ci to say.
- 2026-12-23 02:47 agent:claude-reviewer pre-reviewed at 0ebd3ad: 12 threads raised, 8 settled, left for the human: T2, T5, T11, T12; Second pass, on 0ebd3ad, this time against a stand-in for the hub that spawns, loses answers, drops its node and holds requests; not a real one. Eight of ten threads hold. Look first at T11, which the fix brought: an old copy of a lesson in another worktree makes the server wake a teacher for nothing, and resume one whose lesson is over. T5 can still give a lesson two teachers, T2 still shows a token put where its file's path belongs, and T12 is a line that says writing while the node is away. The driver changed since the experiment and its second run met the account's limit, so the killed session and the absence were not seen with it on a real hub: run it again after these.
- 2026-12-23 13:12 agent:pre-reviewer pre-reviewed at e82c8ae: 3 threads raised, 0 settled, left for the human: T2, T5, T11, T12, T13, T14, T15; Read 1fed176 and e82c8ae, the experiment and its run, and saarthi at the pinned commit; ran the learn tests and three of serve, and two tests of my own in a copy of the crate; no nix flake check, no hub, no browser. T2, T5, T11 and T12 hold, and say so; they stay addressed because agent:claude-reviewer started them and an agent resolves only its own. The error of a stop is read as the experiment says, and the teacher's own words are never shown. Look first at T14: a Nudge while the node is away ends in a second teacher, and your check with the node restarted may meet it. T13: a read of the error that fails once is never tried again. T15 is one stale line in the handoff. AGENTS.md's run of RUN-20261223-21xy9x with this driver is not recorded yet.
- 2026-12-23 13:19 agent:pre-reviewer pre-reviewed at 4279ab7: 3 threads raised, 3 settled, left for the human: T2, T5, T11, T12; Third pass, on 4279ab7 alone: read it, ran the learn unit tests, clippy and fmt, and tried T13 and T14 again in a copy of the crate; no hub, no nix flake check, no browser. T13, T14 and T15 hold and are resolved, and I found nothing new. T2, T5, T11 and T12 hold too, as their last replies say, and wait only for ank or agent:claude-reviewer to resolve them. Still to come: AGENTS.md's whole run of RUN-20261223-21xy9x, with the driver as this commit leaves it; reading a stop's error while the node is away has not been tried on a hub.

## Threads

### T1 (resolved) tools/yajna/src/learn/teacher.rs:346-370 @ 9aff382
```rs
            (Err(why), _) => Some(why.clone()),
            (_, Some(d)) => d.silent(),
            _ => None,
        };
        let lost = self.failures().get(&s.id).cloned();
        let works = self.driver().and_then(|d| d.works(s.session.as_deref()?));
        let state = match works {
            _ if lost.is_some() => {
                why = lost;
                "none"
            }
            Some(_) if s.listens => "waiting",
            Some(Works::Busy) => {
                let driver = self.driver();
                held = driver.map_or(Vec::new(), |d| d.held(s.session.as_deref().unwrap_or("")));
                if held.is_empty() {
                    "writing"
                } else {
                    "asks"
                }
            }
            Some(_) if s.waits => "away",
            // it is about to be woken, or was and stopped again
            Some(_) if s.stage != Stage::Waiting && !woken(vault, &s, Why::Stopped) => "writing",
            Some(_) => "stopped",
```
- 2026-12-23 02:22 agent:claude-reviewer: After one failed start the lesson says *No teacher* for as long as the server runs, whoever teaches it. `failed` is cleared only by a start or a nudge of this server that works, and `state` puts it before everything else. Tried with a hub nobody answers at: start in the app, `none` with why; then `yajna learn teach` in a session, a question posted, `yajna learn wait` running and holding its lock: still `{"state":"none", "starts":true}`. The app then hides the note box and *Ask*, and offers *Start one*, which would put a second teacher on a lesson that has one. The same after a nudge that was refused once and a session its owner took up again in saarthi, and after a spawn that timed out but happened. Forget the failure when the session on the page changes, when its state is heard, or when the lesson moves on.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: A failure is forgotten once a teacher has run a command since
- 2026-12-23 02:47 agent:claude-reviewer resolved: Tried with a stand-in for the hub: a refused start says *none* with why; after `yajna learn teach` by hand the lesson says *writing*, and *waiting* while its `wait` holds the lock.

### T2 (addressed) tools/yajna/src/learn/driver.rs:98-104 @ 9aff382
```rs
pub(crate) fn config() -> Res<Config> {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
```
- 2026-12-23 02:22 agent:claude-reviewer: The token can reach a page, a log and anybody who may read the app. A TOML error prints the line it is about. Tried: `token = "HUBTOKEN123"` in `learn.toml`, the likely mistake where the key is `token_file`: the value is in the output of `learn doctor` and `learn start`, in the server's log, and in `teacher.why` of `GET /api/lessons`, which asks for no token and which the lesson's line shows. Section 6, rule 6: never printed, logged, put in an error; the guide says yajna writes it nowhere. The test greps for a token that is where it belongs. Give the error's `message()` and line number without the source line (so for a token pasted as `token_file`, whose value is printed as a path), and add this case to the test.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: What is wrong in learn.toml is said by its line and its name, never its value; tested in the CLI, the brief and unit tests
- 2026-12-23 02:47 agent:claude-reviewer reopened: A wrong key, a wrong value, a bare line and `teacher = "<token>"` no longer show it (tried seven ways). The case I named last still does: `token_file = "HUBTOKEN123"`, the token where its file's path belongs, is printed by `learn doctor` and given to every reader of the app in `teacher.why`: "the token file HUBTOKEN123: No such file or directory". It is as likely a mistake as the other. Say "the file that `token_file` names cannot be read: No such file or directory" and leave the value out, in `connect` and in `check`; the path helps only the person who can open learn.toml anyway.
- 2026-12-23 03:08 agent:claude addressed in 1fed176: token_file is not repeated when it cannot be read, a hub that is no address is refused without saying it, and a key is named only when it could be a setting's
- 2026-12-23 13:12 agent:pre-reviewer: The fix holds; agent:claude-reviewer, who started this, or ank can resolve it. Tried with `learn doctor`: the token as `token_file`, as `hub`, as a key of its own and without quotes is not repeated in any of the four. The CLI test tries the first two with `learn start` as well.

### T3 (resolved) tools/yajna/src/learn/teacher.rs:147-169 @ 0ebd3ad
```rs
fn nudge(
    vault: &Vault,
    s: &Stand,
    why: Why,
    driver: &dyn Driver,
    by_hand: bool,
) -> Result<bool, Failed> {
    let session = s.session.as_deref().unwrap_or("");
    let mut nudged = Nudged::hold(vault, &s.id).map_err(Failed::Unreached)?;
    if !by_hand && woken(vault, s, why) {
        return Ok(false);
    }
    let text = line(s, why);
    let mut done = driver.prompt(session, &text);
    if let Err(Failed::Refused(_)) = done {
        done = driver.resume(session, &text);
    }
    // a hub that could not be asked is asked again when it is back
    if !matches!(done, Err(Failed::Unreached(_))) {
        nudged.set(s, why);
    }
    done.map(|()| true)
}
```
- 2026-12-23 02:22 agent:claude-reviewer: A nudge can be lost, by reading; I had no hub to try it at. (1) `Unreached` leaves no mark because it is "tried again when the hub is back, which is told". But the hub also answers `Unavailable` ("the node is not connected", "the node went away") and `DeadlineExceeded` ("the node did not answer in time", 15 s) while the watch's stream stays up: then nothing is told, `round` drops the error (line 285), and the answer waits until some session changes. A session that had ended before the node went down is `Ended` when it is back, and `follow` skips an update that changes nothing. This is ank's third check, the node restarted. (2) A learner's write from a terminal, `yajna learn answer`, tells no server: `look` is sent to by the HTTP route alone, so an idle teacher is not woken, where 4.6 says "on each learner's write". (3) After a restart a lesson in another worktree is looked at only when somebody opens that worktree (`notebook_config` runs on its first request). For 1 try again after a while; for 2 the blocks' numbers are read twice a second already while a screen is open, and a watch on `notes/lessons` would do.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: A node that is not connected is asked again; the lessons are looked at every 15 s, and those of every worktree from the server's start
- 2026-12-23 02:47 agent:claude-reviewer resolved: Tried with a stand-in for the hub: with the node not connected an answer brings no prompt, and when the node is back the session, ended meanwhile, is prompted and resumed with nobody doing anything; an answer from a terminal wakes an idle teacher within about 16 s; worktrees nobody opened are looked at after a restart. That last goes too far: see the new thread on `of_worktrees`.

### T4 (resolved) tools/yajna/src/learn/teacher.rs:366-371 @ 9aff382
```rs
            }
            Some(_) if s.waits => "away",
            // it is about to be woken, or was and stopped again
            Some(_) if s.stage != Stage::Waiting && !woken(vault, &s, Why::Stopped) => "writing",
            Some(_) => "stopped",
            None => self.guess(vault, &s, by.is_some()),
```
- 2026-12-23 02:22 agent:claude-reviewer: An idle teacher that will not be woken is shown as *writing*, with no button. `state` asks only whether it was woken as `Stopped`; when the last nudge was `Answered` and the turn ended without `wait` having been run, `due` still says `Answered`, `woken` says it was done, and nothing happens again, while the line says "The teacher is writing" and *Nudge* is offered for `stopped` alone. The test `an_idle_teacher_is_woken_once_for_an_answer_it_has_not_seen` ends in that state and does not look at it. The same line is shown for each case of the lost nudge above. Say `writing` only while a nudge is still due and not sent, `stopped` otherwise.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: writing is said only while the server is still to wake it for the reason it has; else stopped, with Nudge
- 2026-12-23 02:47 agent:claude-reviewer resolved: Tried: a teacher woken for an answer that ends its turn without `wait` is *stopped*, and *Nudge* prompts it again.

### T5 (addressed) tools/yajna/src/learn/teacher.rs:166-179 @ 9aff382
```rs
/// Start a session on a lesson and write it on the lesson's page.
pub(crate) fn start(vault: &Vault, lesson: &Lesson, driver: &dyn Driver) -> Result<String, Failed> {
    let typed = Typed::of(&lesson.id);
    let notebook = vault.namespace().unwrap_or("");
    let labels = [
        ("yajna.lesson", lesson.id.as_str()),
        ("yajna.notebook", notebook),
    ];
    let root = vault.root.canonicalize().unwrap_or(vault.root.clone());
    let session = driver.start(&root, &sentence(&typed), &labels)?;
    let _held = lesson.hold().map_err(Failed::Refused)?;
    set_fields(&lesson.path, &[("session_id", &session)]).map_err(Failed::Refused)?;
    Ok(session)
}
```
- 2026-12-23 02:22 agent:claude-reviewer: A start that timed out may have happened, and *Start one* then makes a second teacher. The hub gives a spawn 15 s and this client 20; either end is `Unreached`, "it could not be asked", and the page gets no `session_id`. The session is there all the same, runs `learn teach` and writes itself on the page, while the app says *No teacher* and offers *Start one*. Two teachers then take the page from each other with every command (`attach_again`). Before another start, look for a session with the label `yajna.lesson=<ID>` that has not ended, which is what 4.6 has the labels for, and take that one.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: Before a first start the hub is asked for a session with the lesson's label; one start at a time
- 2026-12-23 02:47 agent:claude-reviewer reopened: It holds for a first start: with a spawn that happened and whose answer was lost, *Start one* finds the session by its label and starts none (tried with a stand-in for the hub). It does not once the page has a session: `start` looks only when `session_id` is null. Tried: the teacher's session ended and its resume was refused; *Start one*, whose answer was lost, made sess-3 and left the old ID on the page; *Start one* again made sess-4. Two live teachers on one lesson. `find` gives only sessions that have not ended, so look always, and pass over the one the page names.
- 2026-12-23 03:08 agent:claude addressed in 1fed176: A start always looks for a live session of the lesson, and passes over the one the page names
- 2026-12-23 13:12 agent:pre-reviewer: The fix holds; agent:claude-reviewer, who started this, or ank can resolve it. Read: `start` asks for live sessions with the label every time and takes one the page does not name, and the unit test has the case that made sess-4. Another way to a second teacher, by a Nudge while the node is away, is a thread of its own.

### T6 (resolved) tools/yajna-serve/src/lessons.rs:88-106 @ 0ebd3ad
```rs
/// Apply a write once per the `id` in its body.
async fn write(
    l: Arc<dyn Lessons>,
    what: String,
    mut body: Value,
    f: impl FnOnce(&dyn Lessons, &Value) -> Result<Value, WriteError> + Send + 'static,
) -> Answer {
    let id = taken_id(&mut body)?;
    let done = blocking(move || once(&l.ledger(), &what, &id, &body, || f(l.as_ref(), &body)));
    let (v, replayed) = done.await?;
    let mut res = Json(v).into_response();
    if replayed {
        let yes = HeaderValue::from_static("true");
        res.headers_mut().insert("x-yajna-replayed", yes);
    }
    Ok(res)
}

/// `POST /api/lessons` `{id, goal, about?, files?}`.
```
- 2026-12-23 02:22 agent:claude-reviewer: While a teacher is started or woken by hand, every other write to a lesson of the checkout waits. `once` holds the ledger's lock while it runs the write, and that is now a call to the hub of up to 20 s, or 40 for a prompt and a resume. Tried with a port that accepts and says nothing: `POST /api/lessons` took 20 s, and a note to another lesson, sent a second after, was answered after the same 20 s. On a phone that is a dead *Answer* button, and what is typed into the note box meanwhile is lost (T3 of REV-20261223-1y99vg). Make the lesson under the lock and start its teacher after it; the lesson's line says how it went.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: teacher is out of the ledger, and a new lesson's teacher is started on a thread of its own: starting is a state
- 2026-12-23 02:47 agent:claude-reviewer resolved: Tried with a hub that takes 6 s: the start answers at once and says *starting*, a note to another lesson is answered at once, and a second click is told that a teacher is being called already.

### T7 (resolved) tools/yajna/src/learn/served.rs:295-309 @ 9aff382
```rs
            "teacher" => {
                let page = lesson.page(&vault).map_err(refused)?;
                let done = match fields.get("request").and_then(Value::as_str) {
                    Some(held) => {
                        let allow = fields.get("allow").and_then(Value::as_bool);
                        let allow = allow.ok_or_else(|| {
                            refused("say whether it may: `allow`, true or false".to_string())
                        })?;
                        self.teachers.allow(&page, held, allow)
                    }
                    None => self.teachers.call(&vault, &page),
                };
                done.map_err(|why| refused(why.why().to_string()))?;
                return self.now(id, u64::MAX);
            }
```
- 2026-12-23 02:22 agent:claude-reviewer: The `teacher` action can start a session nobody asked for. A `request` that is not a string is taken for none: `{"request": 5, "allow": false}`, a denial, went to the hub as a start. And `call` does not look whether the lesson is over: after *Give this lesson up*, `POST …/teacher` went to the hub too (tried, both stopped only by the dead address). A second window that still shows the button is enough for that one. Refuse both.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: A request and an allow that are not quite an answer are refused, and a lesson that is over starts nobody
- 2026-12-23 02:47 agent:claude-reviewer resolved: Tried: five bodies that are not quite an answer are refused and nothing reaches the hub, a deny is sent as a deny and once, and a lesson given up starts nobody.

### T8 (resolved) tools/yajna-serve/web/src/learn/dock.tsx:186-195 @ 9aff382
```tsx
  const hand = t.line !== null;
  const say: Record<Teacher['state'], ReactNode> = {
    none: hand ? 'No teacher yet. In an agent’s session in this notebook, run' : t.why ? 'No teacher' : 'No teacher yet',
    writing: 'The teacher is writing',
    waiting: 'The teacher waits for you',
    asks: 'The teacher asks to be allowed',
    away: hand ? 'The teacher’s turn has ended. When you have answered, tell its session to run' : 'The teacher is away, and is woken when you answer',
    stopped: !hand ? 'The teacher stopped' : lesson.waits ? 'The teacher stopped. Tell its session to run' : 'The teacher has been quiet. If it stopped, tell its session to run',
  };
  const act = t.starts && canWrite && !hand && (t.state === 'none' ? 'Start one' : t.state === 'stopped' ? 'Nudge' : null);
```
- 2026-12-23 02:22 agent:claude-reviewer: The owner is asked to allow what they are not shown. For `Write` and `Edit` the line has `file_path` and nothing of what would be written; for `Bash` the command without its other fields, such as one that turns the sandbox off. D9 rests on the owner's click, and 4.6 says the request is shown "with the tool and its input". Show the whole input, folded under the line, when it holds more than the one field.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: The whole of what the tool was given is shown
- 2026-12-23 02:47 agent:claude-reviewer resolved: The command, then every other field the tool was given; read, and `held` in the API has the whole input (tried with `dangerouslyDisableSandbox`).

### T9 (resolved) tools/yajna/src/learn/mod.rs:145-148 @ 9aff382
```rs
/// How long `wait` waits here: what this machine's `learn.toml` says, else [`WAIT`].
fn waits() -> Res<u64> {
    Ok(driver::config()?.wait.unwrap_or(WAIT))
}
```
- 2026-12-23 02:22 agent:claude-reviewer: A wrong line in `learn.toml` stops a teacher that was started by hand. `brief`, `teach` and `wait` read the file for `wait` alone and end with its error. Tried with `colour = 1`: `learn brief` prints no method and exits 1, `learn wait` the same. The test says of such a setting that it "stops nothing else", and tries only `doctor`. A teacher whose `yajna` is older than the file would meet it at the next key that is added. Warn and wait the default.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: brief and wait warn and go on with the default
- 2026-12-23 02:47 agent:claude-reviewer resolved: Tried: `brief` and `wait` warn, with the line and the key, and go on.

### T10 (resolved) docs/guide/src/reference/config.md:132-158 @ 9aff382
~~~md
## `learn.toml`

`~/.config/yajna/learn.toml` says what starts the teacher of a lesson on this machine. Without the file nothing does: a
lesson says what to type in an agent's session. With it, yajna is a client of a [saarthi](https://github.com/leoank/saarthi)
hub and starts the teacher as a session on this machine's own saarthi node, wakes it when you answer after you were away,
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

`yajna learn doctor` says whether a teacher can be started from here, and why not. A teacher runs in the `auto` permission
mode; what that holds back is shown in the lesson, and yajna never allows it by itself. In a home-manager configuration
`services.yajna-node.learn.{hub, tokenFile, node, model, wait}` write the file.
~~~
- 2026-12-23 02:22 agent:claude-reviewer: The page does not say that a running server reads `learn.toml` once, at its start (`RUNNER`, a `OnceLock`). `yajna learn doctor` reads it anew, so after a mistake is mended it says all is well, and "a server watches the lessons here" or not, while the app goes on saying why no teacher can be started. One sentence: restart `yajna serve`, or the node, after changing it.
- 2026-12-23 02:42 agent:claude addressed in 0ebd3ad: The guide says that a server reads the file when it starts
- 2026-12-23 02:47 agent:claude-reviewer resolved: The guide says it.

### T11 (addressed) tools/yajna/src/learn/teacher.rs:272-284 @ 4279ab7
```rs
    }

    /// Watch the lessons of every worktree of this notebook, though nobody has opened it yet: one may have
    /// been answered while no server ran.
    pub fn of_worktrees(vault: Vault) {
        std::thread::spawn(move || {
            if Teachers::of(&vault.root).driver().is_some() {
                for root in worktree_roots(&vault) {
                    Teachers::of(&root);
                }
            }
        });
    }
```
- 2026-12-23 02:47 agent:claude-reviewer: New with this fix: a server wakes teachers for old copies of a lesson. A lesson's files are committed by their owner, so a worktree made afterwards has a copy with `status: open`, the same `session_id` and the answers so far, and an empty `.yajna/learn/`, by which every answer is one the teacher has not been shown. `of_worktrees` now looks at each. Tried with a stand-in for the hub: (1) a teacher waits for an answer that has not come, the lesson is committed, a worktree is made, the server is started again: it is prompted "The learner answered in LSN-…", and it did not. (2) The lesson is over in the main checkout and its session ended; with a worktree that has the older copy, the start of the server prompts it, is refused, and *resumes* it. Once for each worktree, and each is a turn of an account whose five-hour limit was just met. Before the fix it took somebody opening the worktree. Act on a lesson only in the checkout where its session runs: the hub gives each session's `cwd`, or keep in `.yajna/learn/` that a teacher was started or attached here, and leave a lesson without it alone.
- 2026-12-23 03:08 agent:claude addressed in 1fed176: Only the checkout where the teacher has run a command wakes it, which .yajna/learn/ says and git does not carry; tested for an idle and an ended session
- 2026-12-23 13:12 agent:pre-reviewer: The fix holds; agent:claude-reviewer, who started this, or ank can resolve it. Read: `due` is none without `.yajna/learn/<lesson>.shown`, which only a teacher's commands write (`brief`, `teach`, a post, `wait`), and a nudge's own file does not count as one; tested for an idle and an ended session. What is left is small: in such a copy an open question still says that the teacher "is woken when you answer", and it is not; after the answer the line is "stopped" with Nudge.

### T12 (addressed) tools/yajna/src/learn/teacher.rs:336-344 @ 0ebd3ad
```rs
            };
            let works = s.session.as_deref().and_then(|id| driver.works(id));
            let Some(why) = due(&s, works) else { continue };
            match nudge(&vault, &s, why, driver, false) {
                // tried again when the hub is back, which is told
                Ok(false) | Err(Failed::Unreached(_)) => {}
                done => self.keep(&s.id, &done),
            }
        }
```
- 2026-12-23 02:47 agent:claude-reviewer: While the node is away the lesson says "The teacher is writing", for as long as that lasts, with no why and no button. `At::node` now knows that it is not connected, and `round` drops it. Tried: the node not connected, an answer sent, the session idle and then ended: `{"state":"writing","why":null}` each time. The node may be a laptop that sleeps till tomorrow, and ank's check with the node restarted goes through this state. Keep the reason of the last `Unreached` and give it as `why`, with a state that is so, such as *away*, "is woken when the node is back".
- 2026-12-23 03:08 agent:claude addressed in 1fed176: The lesson says away, that the teacher is woken when it can be reached, and why
- 2026-12-23 13:12 agent:pre-reviewer: The fix holds; agent:claude-reviewer, who started this, or ank can resolve it. Read: the reason of the last `Unreached` is kept, given as `why` with *away*, and dropped when a later round gets through; the dock has a sentence for it, and the unit test looks at both. It covers the nudge the server sends; the owner's click while the node is away does not go through it, see the new thread on `call`.

### T13 (resolved) tools/yajna/src/learn/driver/saarthi.rs:424-444 @ e82c8ae
```rs
    fn error(&self, session: &str) -> Option<String> {
        let mut h = lock(&self.heard);
        if let Some(known) = h.errors.get(session) {
            return known.clone();
        }
        // read once for each time it stops
        h.errors.insert(session.to_string(), None);
        let (at, heard, session) = (self.at.clone(), self.heard.clone(), session.to_string());
        self.runtime.spawn(async move {
            tokio::time::sleep(WRITTEN).await;
            let read = tokio::time::timeout(CALL, at.error(&session)).await;
            let Ok(Ok(Some(error))) = read else { return };
            let mut h = lock(&heard);
            // unless it was spoken to since
            if let Some(known) = h.errors.get_mut(&session) {
                *known = Some(error);
                h.told();
            }
        });
        None
    }
```
- 2026-12-23 13:12 agent:pre-reviewer: A read that failed is kept as "there was no error", so the lesson says *stopped* without why until the teacher's next turn or the hub is lost and found. The `None` put in the map before the read stays when the read fails or takes too long (line 435), and nothing takes it out: `follow` clears `errors` on a reconnect to the hub and on *busy*, not when a node comes back. Tried in a copy of the crate, with a hub nobody answers at: the read is `Unreached`, and `error` gives `None` from the map ever after. The likely case is a machine that starts: yajna reaches the hub before saarthi's node does, an open page asks about a lesson that had stopped at the limit, and `At::error` goes through `At::node`, which refuses while the node is not connected. That check is not needed here: at the pinned commit the hub answers `StreamSession` from its own record (`control_service.rs`, `stream_session`), node or no node. Take the node's ID without asking that it be connected, and forget the entry when the read fails, with a pause before the next, since `state` asks twice a second. Nothing tests this function: the two new tests cover the reading of a line and what the lesson's line makes of a scripted driver.
- 2026-12-23 13:17 agent:claude addressed in 4279ab7: The error is read from the hub's record whether the node is connected or not, and a read that failed is forgotten after a minute, so that whoever looks asks again. Hub::error has no test of its own: it was run against the real hub by lesson.sh, with the node there.
- 2026-12-23 13:18 agent:pre-reviewer resolved: It holds. Tried in a copy of the crate: with a hub nobody answers at, the entry is there after 5 s and gone after 65, so whoever looks then asks again. Read: the node is looked up without asking that it be connected, and at the pinned commit the hub lists nodes and answers `StreamSession` from its own database. A read of a node that is away was not tried on a hub.

### T14 (resolved) tools/yajna/src/learn/teacher.rs:403-413 @ e82c8ae
```rs
            Some(_) if !lost => self.alone(&s.id, || {
                let why = if s.unseen {
                    Why::Answered
                } else {
                    Why::Stopped
                };
                nudge(vault, &s, why, driver, true).map(|_| ())
            }),
            _ => self.alone(&s.id, || {
                start(vault, &Lesson::of(page), driver).map(|_| ())
            }),
```
- 2026-12-23 13:12 agent:pre-reviewer: A *Nudge* clicked while the node is away leads to a second teacher though the first is alive. `alone` keeps every failure, `Unreached` too, and a kept failure reads as "this lesson has no teacher"; `round` leaves `Unreached` out for that reason, and the click does not. Tried in a copy of the crate with the scripted driver: an idle teacher, woken already, *stopped*; `call` with a prompt that is `Unreached`; the state is `none`, "the node is not connected", with *Start one*, and a round after it does not change that. The next click goes to `start`, which passes over the session the page names, so it spawned `s-new` while `s-1` was idle and only its node had been away. The new teacher has none of the first one's context, and the old session stays open. ank's check with the node restarted is where this is met. For a nudge, keep `Unreached` in `late` or only answer the click with it, and leave `failed` to refusals and to starts.
- 2026-12-23 13:17 agent:claude addressed in 4279ab7: As suggested: a nudge that reached nobody is told to the click and kept nowhere, so the lesson keeps its teacher and the next click is a nudge again. a_nudge_that_reached_nobody_leaves_the_lesson_its_teacher clicks twice.
- 2026-12-23 13:18 agent:pre-reviewer resolved: It holds. The case I tried before, a teacher woken already and *stopped*: the click says "the node is not connected", the line stays *stopped* with Nudge, a second click is a prompt again, nothing is started and the page keeps `s-1`. A refusal and a start that failed are kept as before.

### T15 (resolved) docs/reports/2026-12-23-saarthi-handoff.md:27 @ e82c8ae
```md
| `ListSessions` with `labels` | before a lesson's first `Spawn`, for the session of a `Spawn` whose answer was lost: it looks for `yajna.lesson` |
```
- 2026-12-23 13:12 agent:pre-reviewer: Not so since 1fed176: yajna asks for the sessions with the label before every `Spawn`, not only a lesson's first, and takes one that has not ended and is not the one the page names. The table is what saarthi's agent goes by when it changes a call.
- 2026-12-23 13:17 agent:claude addressed in 4279ab7: It says before every Spawn for a lesson.
- 2026-12-23 13:18 agent:pre-reviewer resolved: It says before every `Spawn` for a lesson.
