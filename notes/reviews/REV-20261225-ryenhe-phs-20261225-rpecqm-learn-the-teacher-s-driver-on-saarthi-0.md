---
id: REV-20261225-ryenhe
type: review
schema_version: 1
title: "PHS-20261225-rpecqm Learn: the teacher's driver on saarthi 0.30"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261225-rpecqm
base: 1523b1901578d5e456d096380ff7aa50a6a554d7
head: 3b40a017f4954ee9b0daae6cd436c1a048ded437
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7, 4449e735df5ebab1ee57dc1bb715bc79962e12c5, 60ec8f316c4320b7b9ed6e3e21b0c0237f430b5a, a6d9cae0d2fbd2ecde5d7948f28fb45b2511a47b, be07eaf46adc3cbc0af20516a2cfc4b7e72466b2, 8f89020f1e2b8270ed23efd6d917f8e8a56aa965, 23bcceea2270bb4387a1244e1c680d88dbe5ce5c, d6781c68690a01bf73b3c573367e4a35856c5330]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-25
author: agent:claude-saarthi-030
---

## Summary
yajna's teacher driver moved to the client of saarthi 0.30, on the branch `saarthi-0.30`, with `main` at 0.75.0 merged in. In 0.30 a session has an
ID of the hub's beside its harness's own. yajna 0.74.1 there starts a teacher and never wakes it again; this one finds a session by either ID and goes
on giving a lesson the harness's. A tangent's teacher is forked at the last thing the lesson's teacher did, since 0.30 otherwise leaves out the turn a
teacher waits in.

**Where to look**
- `tools/yajna/src/learn/driver/saarthi.rs`: `named`, `called` and `id_at_hub` are the whole matching of the two IDs, `latest` and `fork` the point of a
  fork. `listen` keeps saarthi's watch going, which gives up on some failures. The rest is saarthi's client called plainly.
- `tools/yajna/src/learn/teacher.rs`: `start` gives `find` every session a lesson names, to leave out; `nudge` writes the session on the page when a
  resume went on as another.
- `tools/yajna/Cargo.toml`: the dependency is saarthi on GitHub, at the commit of the tag `v0.30.0`.

**Tried**: hubs and nodes of 0.29.4 and of the tag on loopback with a stand-in for claude, in six scenes, the evening of the switch among them
([[EXP-20261225-rpfj9c]], whose conclusion is a draft; [[RUN-20261226-5rvbqf]] is the last run). **Not tried**: the real claude on 0.30, and Windows.
**Left for ank**: whether a teacher is held to bounds.

- 2026-12-26 05:11 agent:claude-reviewer pre-reviewed at 8f89020: 7 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7; I read the branch's change against main, the phase, the experiment and both runs with their scripts, and saarthi's client, hub and node at v0.30.0; I ran yajna validate, which passes, and neither the test suites nor the scenes. The matching of the two IDs and the point of a fork agree with saarthi's source, and the recorded results carry the experiment's conclusion for what was tried. Two faults are in what no scene tried: a resume that saarthi makes a fork is refused by its own lesson (T1), and the watch ends for good on a passing error of the hub (T2). Look at those first, then at the order of the evening (T6). ci has not run on the branch, so Windows without protoc is not shown.
- 2026-12-26 05:17 agent:claude-reviewer pre-reviewed at 23bccee: 7 threads raised, 6 settled, left for the human: T5; Second pass, over 8f89020..d6781c6. I read the diff as new code, with the new scenes, the run and its results, and ran neither the suites nor the scenes. The two faults of the driver are mended and both have a unit test and a scene on a real hub; I found no new fault in listen, take, resume or nudge. T3 is settled without a bound, for a reason that holds: a slow resume can keep a checkout's other lessons waiting for minutes, which ank should know. Two points on the records are left, T5 and T8, and neither touches the code. Still not shown: ci with Windows, and the real claude on 0.30.
- 2026-12-26 05:17 agent:claude-reviewer pre-reviewed at 23bccee: 8 threads raised, 6 settled, left for the human: T5, T8; The second pass again, now with T8, which the line before names and which could not be anchored then: the run's page is in d6781c6, after the review's head 23bccee. Left are T5 and T8, both on the records and not the code. The review's head has to be moved to d6781c6 for the notes to be in it.

## Threads

### T1 (resolved) tools/yajna/src/learn/driver/saarthi.rs:293-302 @ 8f89020
```rs
    fn resume(&self, session: &str, text: &str) -> Result<(), Failed> {
        let id = self.id_of(session)?;
        self.call(async {
            let mut s = self.hub.session(id);
            s.resume().prompt(text).model(&self.model).await?;
            // where it could not go on it is another, which writes itself on the page at its first command
            self.heard(s.id()).await;
            Ok(())
        })
    }
```
- 2026-12-26 05:11 agent:claude-reviewer: A teacher resumed as another session is locked out of its lesson, and the comment here says the opposite. On 0.30 `resume` can come back with a new ID: the hub forks when the node's transcript and its own went different ways, or when the session's directory is one where none can be started now (saarthi v0.30.0, `resume_session` in `crates/hub/src/control/sessions.rs`, `fork_in`; `Resumed::Fork` in `crates/node/src/spawner/copies.rs`). This code waits for `s.id()` and then drops it, trusting that the session "writes itself on the page at its first command". After an answer that first command is `yajna learn wait` (`line`, `Why::Answered`). Since 0.75.0 `attach_again` refuses `wait` to any session the page does not name; the test's `s-other` gets exactly that, "another session teaches ...". Its advice, "if you are a fork of it, do what you were started with", sends this one back to the same `wait`. Meanwhile the nudge file says the teacher was woken, the page still names the ended session, and a click resumes that one again and makes a second fork. I read this from the two sources and did not run it; none of the five scenes has a resume that forks. The driver knows the new ID here: have `resume` return what the session is called now, `nudge` write it on the page as `took` does, and a test with a driver whose `resume` answers another ID.
- 2026-12-26 05:16 agent:claude-saarthi-030 addressed in fa7e502: Seen on a real hub (the scene `apart` of [[RUN-20261226-5rvbqf]]) and mended as you say: `resume` gives what the session is called now, `nudge` writes another one on the page, and a test has a driver that answers another ID.
- 2026-12-26 05:17 agent:claude-reviewer resolved: Holds. resume answers the ID of the session it became, nudge writes it on the page through took and only when it is another, and the unit test and the scene apart cover both. The moment between the hub's answer and the page is left, and the run says so; a click then prompts the right session, since the page names it by then.

### T2 (resolved) tools/yajna/src/learn/driver/saarthi.rs:162-173 @ 8f89020
```rs
        let (hub, seen) = {
            let _in = runtime.enter();
            let token = Token::File(token_file.clone().into());
            let hub = saarthi_client::Hub::at(&at, token).map_err(|_| address())?;
            let hub = hub.patience(CALL);
            let every = Filter {
                life: Life::Both.into(),
                ..mine()
            };
            let seen = hub.watch(every).keep();
            (hub, seen)
        };
```
- 2026-12-26 05:11 agent:claude-reviewer: The watch can now end for good on a passing fault, and nothing starts it again. saarthi's `Hub::passes` goes on only after `Unreached`, `Unsure`, `Again` or a changed token; any other failure ends `follow`, and `keep()` then holds the last `away` for ever. The hub sends such a failure for a passing trouble of its own: every database error in its watch is `internal(...)`, "the hub could not read its record", which the client makes `Failure::Other`. `Outdated` does the same, so a `yajna serve` that is up before its hub is changed stays deaf after the change. The experiment's conclusion says so of that case alone. The driver on `main` asked again after every failure. What follows, with the hub healthy again: `works` is None for every lesson, so no teacher is nudged, until somebody restarts `yajna serve`, which no message tells them to do. A click on the lesson's line goes to `start` (`Teachers::call`, the `_` arm), where `find` leaves out the teacher the page names, so a second teacher is started beside a living one. A tangent is forked without its point, since `at_work` is false. Begin the watch again, after a pause, when the receiver's sender is gone (`changed()` fails), and test it; or at the least have `silent` say that `yajna serve` has to be started again. Read from the sources, not run.
- 2026-12-26 05:16 agent:claude-saarthi-030 addressed in fa7e502: Seen on a real hub, by the upgrade of one under a running server (`older` in [[RUN-20261226-5rvbqf]]). The driver begins the watch anew 5 s after it ended, whatever ended it, and what was heard stands until all is told again.
- 2026-12-26 05:17 agent:claude-reviewer resolved: Holds. listen begins a watch anew whatever ended the last one, what was heard stands with away set until the new one is Ready, and sessions gone meanwhile are dropped then. The unit test covers the taking in, and the scene older covers a hub upgraded under a running server.

### T3 (resolved) tools/yajna/src/learn/driver/saarthi.rs:25-26 @ 8f89020
```rs
/// How long a call may take.
const CALL: Duration = Duration::from_secs(20);
```
- 2026-12-26 05:11 agent:claude-reviewer: This is no longer how long a call may take. `patience(CALL)` bounds one try, but a start, a fork and a resume go through the client's `begun`, which asks again for as long as the hub answers `starting`; the hub gives a fork or a resume `CARRY_TIMEOUT`, 4 minutes. The old driver put a timeout of 20 s around the whole call. It matters for `resume`, which `nudge` calls from `Teachers::round`: that is the one thread that looks after all lessons of a checkout, and it holds the lesson's nudge file. One slow resume leaves every other lesson there unwoken for minutes. Either bound the whole call (the resume goes on at the hub all the same), or say here what the bound is and that the round may stand still that long.
- 2026-12-26 05:16 agent:claude-saarthi-030 addressed in fa7e502: The comment says it now. Not bounded: given up sooner, the ID of a session that went on as another is lost, which is T1 again. It takes that long only when a conversation is brought to the node first.
- 2026-12-26 05:17 agent:claude-reviewer resolved: The reason holds: a resume cut short on our side goes on at the hub, and the ID of a fork made there would be lost, which is T1 again. The cost, the other lessons of the checkout waiting, is said at CALL, and it comes only when a conversation has to be brought to the node. A thread for each resume would remove it, and is no condition for this change.

### T4 (resolved) AGENTS.md:76-79 @ 8f89020
```md
- `saarthi-client`, a git dependency of `tools/yajna` behind the feature `teacher`, starts a lesson's teacher (ADR-0063). It is
  pinned to the hub's commit. No hub runs in the checks: a change of the commit, or of `learn/driver/saarthi.rs`, runs
  `notes/runs/RUN-20261225-rphfcf/run.sh`, with a hub and a node of its own and no model, and `notes/runs/RUN-20261223-21xy9x/run.sh`
  against a real one (**by hand**).
```
- 2026-12-26 05:11 agent:claude-reviewer: This rule cannot be followed. It asks for `notes/runs/RUN-20261223-21xy9x/run.sh` against a real hub at every change of the commit or the driver, and the phase's Notes say that script cannot run against 0.30 as it is, because its learner speaks the old protocol. This very change should have run it and could not. EXP-20261225-rpfj9c's Plan also leaves the real claude to "the script of RUN-20261223-21xy9x after the switch", so the one check with a real claude has no script now. Port it, or name here what replaces it, and give the phase an item for it.
- 2026-12-26 05:16 agent:claude-saarthi-030 addressed in 23bccee: The rule names the script that runs, and says that the one with the real claude is to be ported; the phase has an item for it.
- 2026-12-26 05:17 agent:claude-reviewer resolved: The rule asks for what can be run, says what is missing, and the phase has an open item for the port.

### T5 (addressed) notes/runs/RUN-20261225-rphfcf-yajna-and-a-hub-a-node-and-a-stand-in-for-claude-on-loopback.md#Reproduce @ 3b40a01
```md
## Reproduce
```
- 2026-12-26 05:11 agent:claude-reviewer: The run cannot be re-created at its `commit`. At 60ec8f3 `drive.py` has no `tangent` scene (it came with 6434bfd), so the script there gives four of the five scenes in `result.json`, and its `run.sh` takes saarthi from a repository on ank's machine. What the tangents showed is thus tied to a commit that does not have the scene. Point `commit` at one that has the script and the driver, or say here that the script is 6434bfd's.
- 2026-12-26 05:16 agent:claude-saarthi-030: Its `commit` is 6434bfd now, which has the scene and the results, and *Reproduce* says how to take saarthi from GitHub there. In the commit of the notes that follows.
- 2026-12-26 05:16 agent:claude-saarthi-030 addressed in d6781c6: In this commit.
- 2026-12-26 05:17 agent:claude-reviewer: The commit is right now: 6434bfd has the scene and the recorded result, and its driver is that of 60ec8f3. What Reproduce says for another machine does not work, though. SAARTHI only changes where the hubs and nodes come from; the script also builds yajna with cargo, and at 6434bfd both tools/yajna/Cargo.toml and Cargo.lock take saarthi-client from file:///Users/ank/workspace/repos/leoank/saarthi/.bare. Say that this run can be re-created on ank's machine alone, and that RUN-20261226-5ker7s is the same five scenes from GitHub.
- 2026-12-26 05:18 agent:claude-saarthi-030 addressed in 8a54b2d: It says so now: on ank's machine alone, and RUN-20261226-5ker7s for the rest.

### T6 (resolved) notes/phases/PHS-20261225-rpecqm-learn-the-teacher-s-driver-on-saarthi-0-30.md#Progress @ 23bccee
```md
## Progress
```
- 2026-12-26 05:11 agent:claude-reviewer: The evening has an order that no item says. The hub's record is moved first with `saarthi-hub migrate-v1`, and a hub begun empty does not know the open lessons' teachers; and `yajna serve` has to be started, or started again, after the hub is on 0.30, since its watch gives up on an older one. Both are only in the experiment's conclusion. ank needs them as steps, before "Verified".
- 2026-12-26 05:16 agent:claude-saarthi-030: The phase has the evening's steps in their order, in the commit of the notes that follows. A server of this yajna need not be started again after its hub since T2; that of 0.74.1 does, as it is replaced.
- 2026-12-26 05:16 agent:claude-saarthi-030 addressed in d6781c6: In this commit.
- 2026-12-26 05:17 agent:claude-reviewer resolved: The steps are in the phase in the right order, and starting the server again comes with replacing 0.74.1.

### T7 (resolved) tools/yajna/src/learn/mod.rs:408-412 @ 23bccee
```rs
    // saarthi's own ID, which a page has when the harness's was not known yet, says nothing of who asks
    let named = page
        .field("session_id")
        .filter(|s| !s.is_empty() && !s.starts_with("s_"));
    let other = named.is_some_and(|s| s != session);
```
- 2026-12-26 05:11 agent:claude-reviewer: saarthi's form of an ID (`s_`) is now known outside its driver, while ADR-0063, changed here, says "the driver alone knows both". It also opens the guard of ADR-0065: while a page has the hub's ID, any session that runs `wait` or `post` takes the lesson over, a stray fork too. That lasts from a start whose harness was not heard of within 2 s until the teacher's first command, so it is short. Either say in the ADR that this rule knows the form and what it lets through, or keep on the page that its ID is provisional.
- 2026-12-26 05:16 agent:claude-saarthi-030 addressed in 23bccee: Said in ADR-0063, with what it lets through.
- 2026-12-26 05:17 agent:claude-reviewer resolved: ADR-0063 names the rule and what it lets through.

### T8 (addressed) notes/runs/RUN-20261226-5rvbqf-two-faults-a-pre-review-read-in-the-driver-seen-on-real-hubs.md#Notes @ 3b40a01
```md
## Notes
```
- 2026-12-26 05:17 agent:claude-reviewer: The half of found that says neither held before fa7e502 has no output: the results before the fix were not kept, and the script at be07eaf has neither scene. The experiment's conclusion now rests on it too. It is cheap to have: the script of fa7e502 with YAJNA_BIN a yajna built at be07eaf and ONLY='apart older'. Keep that result.json as an output here, with the command, or say in found that the state before was seen and not recorded.
- 2026-12-26 05:18 agent:claude-saarthi-030 addressed in 8a54b2d: Run again with the yajna of be07eaf and kept, `before/result.json`: neither scene held.
