//! Lessons (ADR-0062): the page and its blocks, the order the CLI holds, who writes which side.

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::common::*;

/// A lesson's page as a person could write it.
const PAGE: &str = "---\nid: LSN-20261021-0k3m9x\ntype: lesson\nschema_version: 1\ntitle: Why a phase is its commits\nasks: Why is a phase's work a set of commits?\nfound: null\nkind: teach\nstatus: waiting\nproject: null\nabout: []\nsources: [yajna.toml]\nclaims: []\nrange: null\nlearner: tester\nteacher: null\ncreated: 2026-10-21\nauthor: tester\n---\n\n## Goal\n\n## Assessment\n\n## Plan\n\n## Claims\n\n## Open\n";

#[test]
fn a_lesson_is_a_page_type_of_its_own() {
    let v = vault();
    let page = v.root.join("notes/lessons/LSN-20261021-0k3m9x-why.md");
    fs::create_dir_all(page.parent().unwrap()).unwrap();
    fs::write(&page, PAGE).unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    for (from, to, said) in [
        ("kind: teach", "kind: lecture", "kind: "),
        ("learner: tester", "learner: agent:claude", "learner: "),
        ("teacher: null", "teacher: ank", "teacher: "),
        ("claims: []", "claims: [C1]", "claims/0: "),
    ] {
        fs::write(&page, PAGE.replace(from, to)).unwrap();
        let out = v.run(&["validate"]);
        assert_eq!(out.code, 1, "{to}");
        assert!(out.stdout.contains(said), "{to}: {}", out.stdout);
    }
    // it is not one of the types `yajna new` makes
    let out = v.run(&["new", "lesson", "Why"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("yajna learn start"), "{}", out.stderr);
}

const TEACHER: &[(&str, &str)] = &[("CLAUDE_CODE_SESSION_ID", "s-teacher"), ("CLAUDECODE", "1")];
const FIT: &str = "code/growth/fit.py";

/// A committed notebook with a file worth teaching and a lesson on it, and the lesson's ID.
struct Lesson {
    v: Vault,
    id: String,
}

fn lesson() -> Lesson {
    let v = git_lab();
    let lines: Vec<String> = (1..=100).map(|n| format!("line {n}")).collect();
    fs::create_dir_all(v.root.join("code/growth")).unwrap();
    fs::write(v.root.join(FIT), lines.join("\n") + "\n").unwrap();
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "fit"]);
    let out = v.run(&["learn", "start", "Why log: space?", "--about", FIT]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = out.stdout.trim().to_string();
    assert!(page.starts_with("notes/lessons/LSN-"), "{page}");
    let id = page["notes/lessons/".len()..][.."LSN-20261021-000001".len()].to_string();
    assert!(out.stderr.contains(&format!("yajna learn teach {id}")));
    Lesson { v, id }
}

impl Lesson {
    fn teacher(&self, args: &[&str], body: Option<Value>) -> Out {
        let body = body.map(|b| b.to_string());
        let args = [&["learn", args[0], &self.id], &args[1..]].concat();
        self.v.run_with(&args, body.as_deref(), TEACHER)
    }

    fn posts(&self, kind: &str, body: Value) -> String {
        let out = self.teacher(&["post", kind], Some(body));
        assert_eq!(out.code, 0, "{kind}: {}", out.stderr);
        out.stdout.lines().last().unwrap().to_string()
    }

    /// Refused in one line of an error that says `why`, and nothing written.
    fn refused(&self, kind: &str, body: Value, why: &str) {
        let before = self.blocks().len();
        let out = self.teacher(&["post", kind], Some(body));
        assert_eq!(out.code, 1, "{kind} was taken: {why}");
        assert!(out.stderr.contains(why), "{why}: {}", out.stderr);
        assert_eq!(out.stderr.trim().lines().count(), 1, "{}", out.stderr);
        assert_eq!(self.blocks().len(), before);
    }

    fn sends(&self, kind: &str, body: Value) -> Out {
        let args = ["learn", "answer", &self.id, kind];
        self.v.run_with(&args, Some(&body.to_string()), &[])
    }

    fn answers(&self, body: Value) {
        let out = self.sends("answer", body);
        assert_eq!(out.code, 0, "{}", out.stderr);
    }

    fn file(&self) -> PathBuf {
        self.v
            .root
            .join(format!("notes/lessons/{}/blocks.jsonl", self.id))
    }

    fn blocks(&self) -> Vec<Value> {
        let text = fs::read_to_string(self.file()).unwrap_or_default();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn page_path(&self) -> PathBuf {
        let mut pages = walk(&self.v.root.join("notes/lessons"));
        let its = |p: &PathBuf| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&self.id)
        };
        pages.retain(|p| p.extension().is_some_and(|x| x == "md") && its(p));
        pages.remove(0)
    }

    fn page(&self) -> String {
        self.v.read(&self.page_path())
    }

    /// The lesson as far as teaching: probed, planned and agreed to.
    fn taught(self) -> Self {
        assert_eq!(self.teacher(&["teach"], None).code, 0);
        self.posts("quiz", quiz("probe", None));
        self.answers(json!({"pick": 1, "confidence": 40, "thinking": "a guess"}));
        self.posts(
            "assess",
            json!({"goal": "why the fit is in log space", "text": "## Held\nLines."}),
        );
        self.posts("plan", plan());
        self.answers(json!({"agree": true}));
        self
    }
}

fn quiz(role: &str, node: Option<&str>) -> Value {
    let mut q = json!({"question": "Which?", "options": ["this", "that"], "answer": 2, "explanation": "Because.", "role": role});
    if let Some(n) = node {
        q["node"] = n.into();
    }
    q
}

fn plan() -> Value {
    json!({"approach": "Up from lines.", "map": "graph TD\n  line[\"A line\"] --> window[\"A part\"]"})
}

#[test]
fn a_lesson_is_taught_from_its_start_to_its_end() {
    let l = lesson();
    assert!(
        l.page().contains("asks: \"Why log: space?\"")
            && l.page().contains("## Goal\nWhy log: space?")
    );
    assert!(l.page().contains(&format!("sources: [{FIT}]")));

    // the session that takes it on is written on the page, as an agent, though nobody named it
    let out = l.teacher(&["teach"], None);
    assert_eq!(out.code, 0, "{}", out.stderr);
    for said in [
        "# You are teaching",
        "# Stage: the probe",
        "# Questions",
        "stage **probing**",
        FIT,
    ] {
        assert!(out.stdout.contains(said), "{said}: {}", out.stdout);
    }
    assert!(!out.stdout.contains("# Stage: the plan") && !out.stdout.contains("LSN-…"));
    // the commands are this binary's, by its path
    let wait = format!("yajna learn wait {}`", l.id);
    assert!(out.stdout.contains(&wait) && !out.stdout.contains(&format!("`{wait}")));
    assert!(out.stderr.contains("next: read what the goal rests on"));
    for field in [
        "status: open",
        "teacher: agent:claude",
        "harness: claude-code",
        "session_id: s-teacher",
    ] {
        assert!(l.page().contains(field), "{field}: {}", l.page());
    }

    let at = l.posts("quiz", quiz("probe", None));
    assert_eq!(at, format!("notes/lessons/{}/blocks.jsonl: B1", l.id));
    l.answers(json!({"pick": 1, "confidence": 80, "thinking": "it reads so", "text": ""}));
    assert_eq!(l.blocks()[1]["correct"], false);
    assert!(
        l.blocks()[1].get("text").is_none(),
        "what was left empty is not kept"
    );
    let out = l.teacher(&["wait"], None);
    assert!(
        out.stdout
            .contains("picked: 1 \"this\"  -> wrong (the right option is 2)"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("confidence: 80") && out.stdout.contains("thinking: it reads so"));
    // shown once
    let out = l.teacher(&["wait"], None);
    assert!(
        out.stdout.contains("nothing waits for the learner"),
        "{}",
        out.stdout
    );

    l.posts(
        "assess",
        json!({"goal": "why log space", "text": "## Held\nLines."}),
    );
    assert!(l.page().contains("## Goal\nWhy log: space?\n\n*Concretely:* why log space\n\n## Assessment\n### Held\nLines.\n\n## Plan\n"), "{}", l.page());
    l.posts("plan", plan());
    // not agreed to: posted again, changed, it asks again
    l.answers(json!({"agree": false, "text": "start at the window"}));
    l.posts("plan", plan());
    l.answers(json!({"agree": true}));
    let out = l.teacher(&["wait"], None);
    assert!(
        out.stdout.contains("agrees to the plan: no")
            && out.stdout.contains("agrees to the plan: yes")
    );
    assert!(out.stderr.contains("teaching has its own method"));
    let out = l.teacher(&["brief"], None);
    for said in [
        "# Stage: teaching",
        "# The code is in the lesson",
        "Its nodes: line, window. Now on: (none yet)",
        "## The assessment",
    ] {
        assert!(out.stdout.contains(said), "{said}: {}", out.stdout);
    }
    // the plan as it was agreed to can be posted again in teaching, and asks nothing
    l.posts("plan", plan());

    l.posts("quiz", quiz("predict", Some("line")));
    l.answers(json!({"dont_know": true, "thinking": "no idea"}));
    l.posts("say", json!({"text": "So.", "node": "line"}));
    l.posts(
        "walk",
        json!({"path": FIT, "lines": "3-5", "text": "Look.", "node": "line"}),
    );
    let head = git(&l.v.root, &["rev-parse", "--short=7", "HEAD"]);
    let walk = l.blocks().pop().unwrap();
    assert_eq!(
        (walk["quote"].as_str(), walk["commit"].as_str()),
        (Some("line 3\nline 4\nline 5"), Some(head.trim()))
    );
    l.posts(
        "recall",
        json!({"question": "And?", "answer": "This.", "role": "check", "node": "line"}),
    );

    // beside the lesson: a side question is answered while a question is open
    assert_eq!(
        l.sends(
            "side",
            json!({"on": walk["n"], "quote": "line 4", "text": "why 4?"})
        )
        .code,
        0
    );
    assert_eq!(l.sends("note", json!({"text": "slower"})).code, 0);
    let out = l.teacher(&["wait"], None);
    assert!(
        out.stdout.contains("a side question about B12 (walk)")
            && out.stdout.contains("quotes: line 4"),
        "{}",
        out.stdout
    );
    let side = l.blocks().iter().find(|b| b["kind"] == "side").unwrap()["n"].clone();
    l.posts("reply", json!({"to": side, "text": "It is the middle."}));
    l.answers(json!({"text": "This, I think", "reading": "it was dense"}));
    let out = l.teacher(&["wait"], None);
    assert!(
        out.stdout.contains("you committed: This.")
            && out.stdout.contains("while reading: it was dense")
    );

    // a claim is a line of the page, anchored to what the files read as now
    fs::write(l.v.root.join("code/growth/new.py"), "one\n").unwrap();
    let at = l.posts("claim", json!({"statement": "The fit is\nin log space.", "at": [format!("{FIT}:3-5"), "code/growth/new.py", "EXP-20261021-000001"], "node": "line"}));
    assert!(at.ends_with(" C1"), "{at}");
    l.posts(
        "claim",
        json!({"statement": "Another.", "at": FIT, "rests_on": ["C1"], "node": "line"}),
    );
    let head = head.trim();
    let claims = format!(
        "## Claims\n- C1 The fit is in log space.\n  - at: {FIT}:3-5 @ {head}, code/growth/new.py @ work, [[EXP-20261021-000001]]\n  - from: B12\n  - by: agent:claude\n- C2 Another.\n  - rests on: C1\n  - at: {FIT} @ {head}\n  - from: B12\n  - by: agent:claude\n\n## Open"
    );
    assert!(l.page().contains(&claims), "{}", l.page());
    let c1 = l.blocks().into_iter().find(|b| b["id"] == "C1").unwrap();
    assert_eq!(
        (&c1["anchors"][0]["quote"], &c1["shown"]),
        (&json!("line 3\nline 4\nline 5"), &json!(13))
    );
    // git's own name for the whole file
    let blob = git(&l.v.root, &["hash-object", "code/growth/new.py"]);
    assert_eq!(c1["anchors"][1]["blob"], blob.trim());
    // a premise somebody else adds is a claim's `also`, and a line taken out lends its number to nobody
    l.posts("claim", json!({"also": "C1", "rests_on": ["C2"]}));
    assert!(l.page().contains("- C1 also\n  - rests on: C2\n"));
    let page = l.page();
    let cut = &page[page.find("- C2").unwrap()..page.find("- C1 also").unwrap()];
    fs::write(
        l.page_path(),
        page.replace(cut, "")
            .replace("- C1 also\n  - rests on: C2\n  - by: agent:claude\n", ""),
    )
    .unwrap();
    assert!(l
        .posts(
            "claim",
            json!({"statement": "Third.", "at": FIT, "node": "line"})
        )
        .ends_with(" C3"));

    let out = l.v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    l.posts(
        "done",
        json!({"summary": "It is\nin log space.", "open": ["the last hour"]}),
    );
    for said in [
        "status: done",
        "found: It is in log space.",
        "## Open\n- the last hour\n",
    ] {
        assert!(l.page().contains(said), "{said}: {}", l.page());
    }
    assert!(!l.page().contains("finished: null"));
    l.refused(
        "say",
        json!({"text": "more", "node": "line"}),
        "the lesson is done",
    );
    // what it established can still be read out of it
    l.posts(
        "claim",
        json!({"statement": "Fourth.", "at": FIT, "node": "window", "from": 11}),
    );
    assert_eq!(l.sends("note", json!({"text": "thanks"})).code, 1);
    let out = l.v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let out = l.v.run(&["learn", "list", "--json"]);
    let listed: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        (&listed["items"][0]["stage"], &listed["items"][0]["waits"]),
        (&json!("done"), &json!(false))
    );
    assert!(l.v.run(&["learn", "list", "--open"]).stdout.is_empty());
}

#[test]
fn what_breaks_the_order_is_refused_with_what_to_do() {
    let l = lesson();
    l.refused(
        "say",
        json!({"text": "x"}),
        "no session teaches this lesson yet: run `",
    );
    let out = l.teacher(&["wait"], None);
    assert!(
        out.code == 1 && out.stderr.contains("no session teaches this lesson yet"),
        "{}",
        out.stderr
    );
    assert_eq!(l.teacher(&["teach"], None).code, 0);
    // the probe
    l.refused(
        "sing",
        json!({}),
        "`sing` is not a kind of block; yours are say, walk, ask,",
    );
    l.refused(
        "answer",
        json!({"pick": 1}),
        "`answer` is the learner's to post, not yours",
    );
    l.refused("say", json!({"txt": "x"}), "`text` is missing");
    l.refused(
        "say",
        json!({"text": "x", "colour": "red"}),
        "`say` has no field `colour`; its fields are text, node",
    );
    l.refused(
        "quiz",
        quiz("check", None),
        "a graded question here has role probe",
    );
    l.refused(
        "quiz",
        json!({"question": "?", "options": ["a", "b"], "explanation": "x", "role": "probe"}),
        "`answer` is missing",
    );
    let mut q = quiz("probe", None);
    q["answer"] = 3.into();
    l.refused("quiz", q, "`answer` is the number of the right option");
    let mut q = quiz("probe", None);
    q["options"] = json!(["a"]);
    l.refused("quiz", q, "`options` is 2 to 5 strings");
    l.refused(
        "quiz",
        quiz("guess", None),
        "`role` is probe, predict or check",
    );
    l.refused(
        "assess",
        json!({"goal": "g", "text": "t"}),
        "ask before you assess",
    );
    l.refused("plan", plan(), "post the assessment before the plan");
    l.refused(
        "walk",
        json!({"path": FIT, "lines": "1", "text": "x"}),
        "a walk is part of teaching",
    );
    l.refused(
        "claim",
        json!({"statement": "s", "at": FIT}),
        "taught and checked",
    );
    l.refused("done", json!({"summary": "s"}), "no teaching to conclude");
    l.posts("ask", json!({"question": "What for?"}));
    l.refused(
        "say",
        json!({"text": "x"}),
        "B1 waits for the learner's answer: run `",
    );
    l.refused(
        "reply",
        json!({"to": 1, "text": "x"}),
        "something the learner sent",
    );
    l.answers(json!({"text": "to fix it"}));
    l.posts("assess", json!({"goal": "g", "text": "t"}));
    // the plan
    l.refused(
        "assess",
        json!({"goal": "g", "text": "t"}),
        "posted already",
    );
    l.refused("say", json!({"text": "x"}), "this stage is the plan");
    l.refused("quiz", quiz("check", None), "this stage is the plan");
    l.refused(
        "plan",
        json!({"approach": "a", "map": "graph TD\n  one"}),
        "fewer than two nodes",
    );
    l.refused(
        "plan",
        json!({"approach": "a", "map": "graph TD\n  One --> two"}),
        "cannot be read: `One --> two`",
    );
    l.posts("plan", plan());
    l.answers(json!({"agree": true}));
    // teaching
    l.refused("done", json!({"summary": "s"}), "nothing was checked yet");
    l.refused("quiz", quiz("probe", Some("line")), "the probe is over");
    l.refused("say", json!({"text": "x"}), "`node` is missing");
    l.refused(
        "say",
        json!({"text": "x", "node": "moon"}),
        "`moon` is not a node of the plan; its nodes are line, window",
    );
    l.refused(
        "quiz",
        quiz("check", Some("line")),
        "a check follows teaching: nothing was taught on `line`",
    );
    l.posts("say", json!({"text": "x", "node": "window"}));
    l.refused(
        "quiz",
        quiz("check", Some("line")),
        "a check follows teaching",
    );
    for (path, lines, why) in [
        ("code/none.py", "1", "code/none.py: no such file"),
        (FIT, "90-101", "the file has 100 lines"),
        (FIT, "5-3", "the file has 100 lines"),
        (FIT, "all", "lines are `from-to`"),
        (
            FIT,
            "1-81",
            "81 lines is more than a step needs; show 80 at most",
        ),
        ("../x", "1", "a path is from the repository's root"),
    ] {
        l.refused(
            "walk",
            json!({"path": path, "lines": lines, "text": "x", "node": "line"}),
            why,
        );
    }
    l.posts(
        "walk",
        json!({"path": FIT, "lines": "1-80", "text": "x", "node": "line"}),
    );
    l.refused(
        "walk",
        json!({"path": FIT, "lines": "1", "text": "x", "node": "line", "quote": "y"}),
        "`quote` is written by yajna",
    );
    for (claim, why) in [
        (
            json!({"statement": "s", "at": "code/none.py:1", "node": "line"}),
            "no such file",
        ),
        (
            json!({"statement": "s", "at": "ADR-0003", "node": "line"}),
            "named by its file",
        ),
        (
            json!({"statement": "s", "at": "EXP-20261021-0k3m9x", "node": "line"}),
            "no page has that ID",
        ),
        (
            json!({"statement": "s", "at": FIT, "node": "line", "rests_on": ["C7"]}),
            "`C7` is not a claim anybody recorded; this lesson's are (none yet)",
        ),
        (
            json!({"statement": "s", "at": FIT, "node": "line", "from": 1}),
            "`from` is the `say` or the `walk`",
        ),
        (
            json!({"also": "C1", "rests_on": ["C2"]}),
            "not a claim anybody recorded",
        ),
    ] {
        l.refused("claim", claim, why);
    }
    // the learner's side is refused what it cannot mean, too
    l.posts("quiz", quiz("check", Some("line")));
    for (body, why) in [
        (json!({"pick": 3}), "`pick` is the number of an option"),
        (
            json!({"thinking": "hm"}),
            "pick an option, or say `dont_know`",
        ),
        (json!({"pick": 1, "to": 2}), "the question that is open is"),
        (
            json!({"pick": 1, "correct": true}),
            "`correct` is written by yajna",
        ),
        (json!({"pick": 1, "agree": true}), "not a plan"),
        (json!({"pick": 1, "confidence": 101}), "confidence"),
    ] {
        let out = l.sends("answer", body);
        assert!(
            out.code == 1 && out.stderr.contains(why),
            "{why}: {}",
            out.stderr
        );
    }
    let out = l.sends("side", json!({"on": 99, "text": "?"}));
    assert!(
        out.stderr.contains("`on` is the number of the block"),
        "{}",
        out.stderr
    );
}

#[test]
fn an_agent_never_writes_the_learners_side() {
    let l = lesson();
    assert_eq!(l.teacher(&["teach"], None).code, 0);
    l.posts("ask", json!({"question": "What for?"}));
    let body = json!({"text": "x"}).to_string();
    let args = ["learn", "answer", &l.id];
    for env in [
        &[("YAJNA_AUTHOR", "agent:claude")][..],
        // one that did not say who it is, nor which session it is in
        &[("CLAUDE_CODE_SESSION_ID", "s-other")][..],
        &[("CLAUDECODE", "1")][..],
        &[("YAJNA_HARNESS", "opencode")][..],
    ] {
        let out = l.v.run_with(&args, Some(&body), env);
        assert_eq!(out.code, 1);
        assert!(out.stderr.contains("a person's to write"), "{}", out.stderr);
        assert_eq!(
            l.v.run_with(&["learn", "abandon", &l.id], None, env).code,
            1
        );
    }
    // and a person teaches nobody here
    let out =
        l.v.run_with(&["learn", "post", &l.id, "ask"], Some("{}"), &[]);
    assert!(
        out.stderr
            .contains("taught by an agent, and you are tester"),
        "{}",
        out.stderr
    );
    assert_eq!(l.v.run(&["learn", "brief", &l.id]).code, 1);
    // another session takes the lesson over
    let named = [("YAJNA_SESSION_ID", "s-2"), ("YAJNA_HARNESS", "Open Code")];
    assert_eq!(
        l.v.run_with(&["learn", "brief", &l.id], None, &named).code,
        0
    );
    for field in ["teacher: agent:open-code", "session_id: s-2"] {
        assert!(l.page().contains(field), "{field}: {}", l.page());
    }
    // and one that cannot say which session it is leaves no other's on the page
    let named = [("YAJNA_AUTHOR", "agent:third")];
    assert_eq!(
        l.v.run_with(&["learn", "brief", &l.id], None, &named).code,
        0
    );
    for field in [
        "teacher: agent:third",
        "harness: null",
        "session_id: null",
        "host: null",
    ] {
        assert!(l.page().contains(field), "{field}: {}", l.page());
    }
    // the learner may give it up
    let out = l.v.run(&["learn", "abandon", &l.id, "no", "time"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(l.page().contains("status: abandoned"));
    l.refused("ask", json!({"question": "?"}), "gave this lesson up");
    let out = l.teacher(&["wait"], None);
    assert!(
        out.stdout.contains("gave the lesson up") && out.stdout.contains("no time"),
        "{}",
        out.stdout
    );
}

#[test]
fn a_session_that_only_teaches_has_no_session_page_and_no_log_line() {
    let l = lesson();
    let as_claude = |args: &[&str], sid: &str| {
        let env = [
            ("CLAUDE_CODE_SESSION_ID", sid),
            ("YAJNA_AUTHOR", "agent:claude"),
        ];
        l.v.run_with(args, None, &env)
    };
    assert_eq!(as_claude(&["learn", "teach", &l.id], "s-1").code, 0);
    for args in [&["new", "agent", "Teach it"][..], &["log", "taught"][..]] {
        let out = as_claude(args, "s-1");
        assert_eq!(out.code, 1);
        let said = format!(
            "error: this session teaches {}; the lesson is its record\nnext: run `",
            l.id
        );
        assert!(out.stderr.contains(&said), "{}", out.stderr);
    }
    // one that has not said who it is hears the same, and not how to get past it
    let unnamed = [("CLAUDE_CODE_SESSION_ID", "s-1"), ("CLAUDECODE", "1")];
    let out = l.v.run_with(&["new", "agent", "Teach it"], None, &unnamed);
    assert!(
        out.stderr.contains("this session teaches"),
        "{}",
        out.stderr
    );
    assert!(walk(&l.v.root.join("notes/agents")).is_empty());
    // any other session works as it did
    assert_eq!(as_claude(&["log", "work"], "s-2").code, 0);
    // one that was at a task when it began to teach has its page, and keeps logging
    assert_eq!(as_claude(&["new", "agent", "A task"], "s-3").code, 0);
    assert_eq!(as_claude(&["learn", "teach", &l.id], "s-3").code, 0);
    assert_eq!(as_claude(&["log", "more"], "s-3").code, 0);
    assert_eq!(
        as_claude(&["log", "again"], "s-1").code,
        0,
        "it teaches no more"
    );
}

/// `yajna learn wait` as a process of its own.
fn waiting(l: &Lesson, timeout: &str) -> std::process::Child {
    let mut cmd = l.v.command();
    cmd.arg("--root").arg(&l.v.root);
    cmd.args(["learn", "wait", &l.id, "--timeout", timeout]);
    cmd.envs(TEACHER.iter().copied());
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn wait_returns_when_the_learner_answers_and_says_when_they_are_away() {
    let l = lesson();
    assert_eq!(l.teacher(&["teach"], None).code, 0);
    l.posts("ask", json!({"question": "What for?"}));
    let out = l.teacher(&["wait", "--timeout", "0"], None);
    assert_eq!(out.code, 0);
    assert!(
        out.stdout.contains("they are away. End your turn now"),
        "{}",
        out.stdout
    );

    let child = waiting(&l, "60");
    // it holds the lock while it waits, by which the app knows that somebody listens
    let lock = l.v.root.join(format!(".yajna/learn/{}.wait", l.id));
    let held = || fs::File::open(&lock).is_ok_and(|f| f.try_lock_shared().is_err());
    let since = Instant::now();
    while !held() {
        assert!(since.elapsed() < Duration::from_secs(30), "nobody waits");
        std::thread::sleep(Duration::from_millis(20));
    }
    let since = Instant::now();
    l.answers(json!({"text": "to fix it"}));
    let out = child.wait_with_output().unwrap();
    assert!(since.elapsed() < Duration::from_secs(20));
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("wrote: to fix it"), "{said}");
    assert!(!held());
    // none of it is git's to see
    let status = git(&l.v.root, &["status", "--porcelain", "-uall"]);
    assert!(!status.contains(".yajna"), "{status}");
}

#[test]
fn two_who_write_at_once_write_two_blocks() {
    let l = lesson();
    assert_eq!(l.teacher(&["teach"], None).code, 0);
    std::thread::scope(|s| {
        for i in 0..8 {
            let l = &l;
            s.spawn(move || {
                let out = if i % 2 == 0 {
                    l.sends("note", json!({"text": format!("note {i}")}))
                } else {
                    l.teacher(&["post", "say"], Some(json!({"text": format!("say {i}")})))
                };
                assert_eq!(out.code, 0, "{}", out.stderr);
            });
        }
    });
    let n: Vec<u64> = l
        .blocks()
        .iter()
        .map(|b| b["n"].as_u64().unwrap())
        .collect();
    assert_eq!(n, (1..=8).collect::<Vec<_>>());
}

#[test]
fn a_notebook_changes_how_it_is_taught() {
    let l = lesson();
    let out = l.v.run(&["learn", "method", "--sources"]);
    assert_eq!(out.stdout.lines().count(), 7, "{}", out.stdout);
    let own = l.v.root.join("notes/lessons/method");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("40-questions.md"), "Ask in rhyme.\n").unwrap();
    fs::write(own.join("50-code.md"), "\n").unwrap();
    fs::write(
        own.join("45-tone.md"),
        "Be brief; see `yajna learn show LSN-…`.\n",
    )
    .unwrap();
    let out =
        l.v.run(&["learn", "method", "--sources", "--stage", "teaching"]);
    let said: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        said,
        [
            "00-base  yajna's own",
            "30-teach  yajna's own",
            "40-questions  notes/lessons/method/40-questions.md",
            "45-tone  notes/lessons/method/45-tone.md",
        ]
    );
    // the plan has no questions of its own, changed or not
    let out = l.v.run(&["learn", "method", "--stage", "planning"]);
    assert!(!out.stdout.contains("rhyme") && out.stdout.contains("Be brief"));
    let out = l.teacher(&["teach"], None);
    assert!(out.stdout.contains("Ask in rhyme.") && !out.stdout.contains("# Questions"));
    assert!(out.stdout.contains(&format!("yajna learn show {}`", l.id)));
    assert_eq!(l.v.run(&["validate"]).code, 0);
}

#[test]
fn a_kind_of_block_nobody_knows_is_kept_and_noted() {
    let l = lesson();
    assert_eq!(l.teacher(&["teach"], None).code, 0);
    l.posts("say", json!({"text": "one"}));
    let odd = r#"{"n":2,"at":"2026-10-21T00:00:00Z","by":"agent:claude","kind":"drawing","v":1,"text":"a cat"}"#;
    let text = l.v.read(&l.file());
    fs::write(l.file(), format!("{text}{odd}\n")).unwrap();
    l.posts("say", json!({"text": "three"}));
    let text = l.v.read(&l.file());
    assert!(text.contains(odd) && text.lines().count() == 3, "{text}");
    let out = l.v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stderr
            .contains("B2 is a `drawing` of version 1, which this yajna does not know"),
        "{}",
        out.stderr
    );
    assert!(l.v.run(&["learn", "show", &l.id]).stdout.contains("a cat"));
    // what else it holds may be an answer, and is not shown while the lesson lasts
    let text = l.v.read(&l.file()).replace(
        "\"text\":\"a cat\"",
        "\"text\":\"a cat\",\"solution\":\"SECRET\"",
    );
    fs::write(l.file(), text).unwrap();
    let shown = l.v.run(&["learn", "show", &l.id, "--json"]).stdout;
    assert!(
        shown.contains("a cat") && !shown.contains("SECRET"),
        "{shown}"
    );
}

#[test]
fn validate_reads_the_blocks_and_the_claims() {
    let l = lesson().taught();
    l.posts("say", json!({"text": "x", "node": "line"}));
    l.posts(
        "claim",
        json!({"statement": "One.", "at": FIT, "node": "line"}),
    );
    let out = l.v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let (page, blocks) = (l.page(), l.v.read(&l.file()));
    let says = |why: &str| {
        let out = l.v.run(&["validate"]);
        assert_eq!(out.code, 1, "{why}");
        assert!(out.stdout.contains(why), "{why}: {}", out.stdout);
    };
    for (from, to, why) in [
        ("\"n\":3", "\"n\":4", "B4 should be B3"),
        ("\"answer\":2,", "", "\"answer\" is a required property"),
        (
            "\"role\":\"probe\"",
            "\"role\":\"guess\"",
            "B1, a `quiz`: `role`",
        ),
        (
            "\"by\":\"tester\"",
            "\"by\":\"agent:claude\"",
            "B2: `answer` is the learner's, and agent:claude wrote it",
        ),
        (
            "\"by\":\"agent:claude\"",
            "\"by\":\"tester\"",
            "B1: `quiz` is a teacher's, and tester wrote it",
        ),
        ("\"to\":1", "\"to\":9", "B2 answers B9, which asked nothing"),
        (
            "\"to\":4",
            "\"to\":1",
            "B5 answers B1, which was answered already",
        ),
        (
            "\"correct\":false",
            "\"correct\":true",
            "B2 says of its pick what B1 does not",
        ),
        (
            "\"answer\":2",
            "\"answer\":3",
            "B1 has 2 options, and its answer is none of them",
        ),
        ("{\"n\":2", "\"n\":2", "line 2: "),
    ] {
        let broken = blocks.replacen(from, to, 1);
        assert_ne!(broken, blocks, "{from}");
        fs::write(l.file(), broken).unwrap();
        says(why);
    }
    let reply = r#"{"n":8,"at":"2026-10-21T00:00:00Z","by":"agent:claude","kind":"reply","v":1,"to":1,"text":"x"}"#;
    fs::write(l.file(), format!("{blocks}{reply}\n")).unwrap();
    says("B8 replies to something the learner did not send");
    let done = reply
        .replace("reply", "done")
        .replace("\"text\"", "\"summary\"");
    fs::write(l.file(), format!("{blocks}{done}\n")).unwrap();
    says("B8 ended the lesson and the page says open: set `status: done`");
    // a line nobody can read: the lesson is still listed, and not gone on with
    fs::write(l.file(), blocks.replacen("{\"n\":2", "\"n\":2", 1)).unwrap();
    let out = l.teacher(&["post", "say"], Some(json!({"text": "x", "node": "line"})));
    assert!(
        out.code == 1 && out.stderr.contains("line 2: ") && out.stderr.contains("mend that line"),
        "{}",
        out.stderr
    );
    assert_eq!(l.teacher(&["brief"], None).code, 1);
    assert!(l.v.run(&["learn", "list"]).stdout.contains(&l.id));
    fs::write(l.file(), &blocks).unwrap();
    for (from, to, why) in [
        (
            "- C1 One.",
            "- C1 One.\n- C1 Two.",
            "C1 is the number of two claims",
        ),
        (
            "  - by: agent",
            "  - rests on: C9\n  - by: agent",
            "C1: there is no claim C9",
        ),
        (
            "  - by: agent",
            "  - same as: LSN-20261021-0k3m9x#C1\n  - by: agent",
            "there is no claim LSN-20261021-0k3m9x#C1",
        ),
        ("from: B6", "from: B2", "C1: B2 taught nothing"),
        (FIT, "code/none.py", "code/none.py is not here, nor at "),
        ("status: open", "status: done", "done without `found:`"),
        ("status: open", "status: done", "done, and no block says so"),
    ] {
        let broken = page.replace(from, to);
        assert_ne!(broken, page, "{from}");
        fs::write(l.page_path(), broken).unwrap();
        says(why);
    }
    // a file that is gone since is old, not wrong
    fs::write(l.page_path(), &page).unwrap();
    git(&l.v.root, &["rm", "-q", FIT]);
    let sourceless = page.replace(&format!("sources: [{FIT}]"), "sources: []");
    fs::write(l.page_path(), sourceless).unwrap();
    let out = l.v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

#[test]
fn a_lesson_left_open_is_listed_first_and_then_as_stale() {
    let l = lesson().taught();
    l.posts("ask", json!({"question": "Go on?", "node": "line"}));
    let out = l.v.run(&["learn", "start", "Another?"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = l.v.run(&["learn", "list"]);
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert!(
        lines[0].starts_with(&l.id) && lines[0].contains("teaching  waits for you"),
        "{}",
        out.stdout
    );
    assert!(
        lines[1].contains("waiting") && lines[1].ends_with("Another?"),
        "{}",
        out.stdout
    );
    let later = [("YAJNA_NOW", "2099-01-01T00:00:00Z")];
    let out = l.v.run_with(&["learn", "list", "--open"], None, &later);
    assert!(
        out.stdout.contains("stale: waits for you"),
        "{}",
        out.stdout
    );
    // the learner is shown what was committed to only when it gives nothing away
    let shown = |what: &str| l.v.run(&["learn", "show", &l.id]).stdout.contains(what);
    assert!(shown("(the teacher's answer: 2)") && shown("Go on?") && shown("your answer to B1"));
    let _ = l.sends("answer", json!({"text": "yes"}));
    l.posts("quiz", json!({"question": "Q", "options": ["a", "b"], "answer": 1, "explanation": "SECRET", "role": "predict", "node": "line"}));
    let json = l.v.run(&["learn", "show", &l.id, "--json"]).stdout;
    assert!(!json.contains("SECRET"), "{json}");
    l.answers(json!({"pick": 2}));
    let json = l.v.run(&["learn", "show", &l.id, "--json"]).stdout;
    assert!(json.contains("SECRET"));
}

#[test]
fn in_a_lab_a_lesson_lives_with_its_project() {
    let v = git_lab();
    let out = v.run(&["learn", "start", "Why?", "--about", "EXP-20261021-000001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .starts_with("notes/projects/PRJ-0001-toy/lessons/LSN-"),
        "{}",
        out.stdout
    );
    let page = v.read(&v.path(&out));
    assert!(page.contains("project: PRJ-0001") && page.contains("about: [EXP-20261021-000001]"));
    assert!(v.run(&["learn", "list"]).stdout.contains("Why?"));
    // what is said after a long question is on the page, not in its name
    let long = format!("Why is it {}? I want to fix it.", "so ".repeat(40).trim());
    let page = v.read(&v.path(&v.run(&["learn", "start", &long])));
    assert!(
        page.contains(" so so?\nasks: ") && page.contains("so? I want to fix it.\n"),
        "{page}"
    );
    assert_eq!(v.run(&["validate"]).code, 0);
    for (args, why) in [
        (&["learn", "start", " "][..], "say what you want"),
        (
            &["learn", "start", "x", "--about", "none.py"][..],
            "no such page or file",
        ),
        (
            &["learn", "start", "x", "--about", "/"][..],
            "not inside the notebook",
        ),
    ] {
        let out = v.run(args);
        assert!(out.code != 0 && out.stderr.contains(why), "{}", out.stderr);
    }
}

#[test]
fn a_claim_names_the_check_that_showed_it_and_no_other() {
    let l = lesson().taught();
    let shown = |l: &Lesson| l.blocks().last().unwrap()["shown"].clone();
    let claim = |more: Value| {
        let mut c = json!({"statement": "One.", "at": FIT, "node": "line"});
        c.as_object_mut()
            .unwrap()
            .extend(more.as_object().cloned().unwrap());
        c
    };
    l.posts("say", json!({"text": "x", "node": "line"}));
    l.posts("quiz", quiz("check", Some("line")));
    l.answers(json!({"pick": 1}));
    let missed = l.blocks().len() - 1;
    // one answered wrong shows nothing held
    l.posts("claim", claim(json!({})));
    assert!(shown(&l).is_null());
    l.refused(
        "claim",
        claim(json!({"shown": missed})),
        "was missed, so it shows nothing held",
    );
    // nor does a question of the probe, or a check of what was taught before
    l.refused(
        "claim",
        claim(json!({"shown": 1})),
        "`shown` is the number of a check",
    );
    // after the repair, the check of the repair
    l.posts("say", json!({"text": "smaller", "node": "line"}));
    l.posts("claim", claim(json!({})));
    assert!(shown(&l).is_null());
    l.posts("quiz", quiz("check", Some("line")));
    let check = l.blocks().len();
    l.answers(json!({"pick": 2}));
    l.posts("claim", claim(json!({})));
    assert_eq!(shown(&l), check);
    // what is added to a claim is what it rests on or is the same as
    l.refused(
        "claim",
        json!({"also": "C1", "rests_on": ["C1"]}),
        "`C1` cannot rest on itself",
    );
    l.refused(
        "claim",
        json!({"also": "C1", "rests_on": ["C2"], "at": FIT}),
        "leave `at` out",
    );
    assert_eq!(l.v.run(&["validate"]).code, 0);
}

#[test]
fn what_is_written_under_a_heading_stays_there() {
    let v = git_lab();
    fs::write(v.root.join("a, b.py"), "x\n").unwrap();
    let out = v.run(&["learn", "start", "Why?\n\n## Plan\nmine, from before"]);
    let id = out.stdout.trim()["notes/lessons/".len()..][.."LSN-20261021-000001".len()].to_string();
    let l = Lesson { v, id };
    assert_eq!(l.teacher(&["teach"], None).code, 0);
    l.posts("ask", json!({"question": "?"}));
    l.answers(json!({"text": "x"}));
    l.posts("assess", json!({"goal": "g", "text": "```sh\nls"}));
    l.posts("plan", plan());
    let page = l.page();
    assert!(
        page.contains("### Plan\nmine, from before")
            && page.contains("```sh\nls\n```\n\n## Plan\nUp from lines."),
        "{page}"
    );
    assert_eq!(page.matches("\n## Plan\n").count(), 1);
    l.answers(json!({"agree": true}));
    l.posts("say", json!({"text": "x", "node": "line"}));
    // a place whose path has a comma, read at a file nobody committed that is gone since
    l.posts(
        "claim",
        json!({"statement": "One.", "at": ["a, b.py:1", "a, b.py"], "node": "line"}),
    );
    assert_eq!(
        l.v.run(&["validate"]).code,
        0,
        "{}",
        l.v.run(&["validate"]).stdout
    );
    fs::remove_file(l.v.root.join("a, b.py")).unwrap();
    let out = l.v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

/// A run of `yajna learn …` on any lesson in a session of its own, with a body.
fn in_session(l: &Lesson, session: &str, args: &[&str], body: Option<Value>) -> Out {
    let env = [("CLAUDE_CODE_SESSION_ID", session), ("CLAUDECODE", "1")];
    let body = body.map(|b| b.to_string());
    let args = [&["learn"][..], args].concat();
    l.v.run_with(&args, body.as_deref(), &env)
}

#[test]
fn a_tangent_is_a_lesson_of_its_own_that_can_be_put_on_the_plan() {
    let l = lesson().taught();
    l.posts("say", json!({"text": "A line is a line.", "node": "line"}));
    let on = l.blocks().len().to_string();
    assert_eq!(l.teacher(&["wait"], None).code, 0);
    // a person goes off, from something a teacher showed
    let ask = [
        "learn",
        "tangent",
        &l.id,
        "What of two writers?",
        "--on",
        &on,
    ];
    let agents = l.v.run_with(&ask, None, TEACHER);
    assert!(
        agents.stderr.contains("a person's to write"),
        "{}",
        agents.stderr
    );
    let wrong = l.v.run(&["learn", "tangent", &l.id, "What?", "--on", "2"]);
    assert!(
        wrong.stderr.contains("B2 is nothing a teacher showed"),
        "{}",
        wrong.stderr
    );
    let out = l.v.run(&ask);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = l.v.read(&l.v.root.join(out.stdout.trim()));
    let t = out.stdout.trim()["notes/lessons/".len()..][..l.id.len()].to_string();
    for line in [
        "kind: tangent".into(),
        format!("parent: {}", l.id),
        format!("from: B{on}"),
    ] {
        assert!(page.contains(&line), "{line}: {page}");
    }
    let nested = l.v.run(&["learn", "tangent", &t, "And?", "--on", "1"]);
    assert!(
        nested.stderr.contains("is a tangent already"),
        "{}",
        nested.stderr
    );

    // the lesson's own session does not take it, and its fork does not go on with the lesson
    let out = l.teacher(&["brief"], None);
    assert!(out
        .stdout
        .contains(&format!("- {t}, from B{on}: What of two writers?")));
    let own = in_session(&l, "s-teacher", &["teach", &t], None);
    assert!(own.stderr.contains("--fork-session"), "{}", own.stderr);
    let brief = in_session(&l, "s-fork", &["teach", &t], None);
    assert_eq!(brief.code, 0, "{}", brief.stderr);
    for said in [
        "# Stage: a tangent",
        "stage **tangent**",
        "A line is a line.",
        "What of two writers?",
    ] {
        assert!(brief.stdout.contains(said), "{said}: {}", brief.stdout);
    }
    // nor does one that has not begun yet, or any other session but by saying so
    let early = in_session(&l, "s-other", &["wait", &l.id, "--timeout", "0"], None);
    assert!(
        early.stderr.contains("another session teaches"),
        "{}",
        early.stderr
    );
    // but the hub's own ID on the page names nobody that asks
    let hubs = "session_id: s_0123456789abcdef01234567";
    let page = l.page().replace("session_id: s-teacher", hubs);
    fs::write(l.page_path(), page).unwrap();
    assert_eq!(l.teacher(&["wait", "--timeout", "0"], None).code, 0);
    assert!(l.page().contains("session_id: s-teacher"));
    let stray = in_session(
        &l,
        "s-fork",
        &["post", &l.id, "say"],
        Some(json!({"text": "x", "node": "line"})),
    );
    assert!(
        stray.stderr.contains(&format!("this session teaches {t}")),
        "{}",
        stray.stderr
    );
    assert!(l.page().contains("session_id: s-teacher"));

    // it is talked in: whoever spoke last waits for the other
    let quiz = in_session(
        &l,
        "s-fork",
        &["post", &t, "quiz"],
        Some(quiz("check", None)),
    );
    assert!(
        quiz.stderr.contains("a tangent has no `quiz`"),
        "{}",
        quiz.stderr
    );
    let heard = in_session(&l, "s-fork", &["wait", &t, "--timeout", "0"], None);
    assert!(
        heard.stdout.contains("wrote: What of two writers?"),
        "{}",
        heard.stdout
    );
    let heard = in_session(&l, "s-fork", &["wait", &t, "--timeout", "0"], None);
    assert!(
        heard.stdout.contains("nothing waits for the learner"),
        "{}",
        heard.stdout
    );
    let ask = json!({"question": "On one machine?"});
    assert_eq!(
        in_session(&l, "s-fork", &["post", &t, "ask"], Some(ask)).code,
        0
    );
    let heard = in_session(&l, "s-fork", &["wait", &t, "--timeout", "0"], None);
    assert!(heard.stdout.contains("they are away"), "{}", heard.stdout);
    let note = json!({"text": "Yes, one."}).to_string();
    assert_eq!(
        l.v.run_with(&["learn", "answer", &t, "note"], Some(&note), &[])
            .code,
        0
    );
    let say = json!({"text": "The second waits."});
    let out = in_session(&l, "s-fork", &["post", &t, "say"], Some(say));
    assert_eq!(
        out.code, 0,
        "what is said after a question answers it: {}",
        out.stderr
    );

    // answered, it rests: it asks for nothing in a list
    let list = l.v.run(&["learn", "list"]).stdout;
    let its = list.lines().find(|r| r.starts_with(&t)).unwrap();
    assert!(!its.contains("waits for you"), "{list}");

    // it grew: a block of the lesson, a line of its plan, and the teacher is told with the next answer
    l.posts("quiz", self::quiz("check", Some("line")));
    let link = json!({"label": "Two writers", "text": "They hold that a lock is waited for."});
    let out = in_session(&l, "s-fork", &["link", &t], Some(link.clone()));
    assert_eq!(out.code, 0, "{}", out.stderr);
    let again = in_session(&l, "s-fork", &["link", &t], Some(link));
    assert!(
        again.stderr.contains("on the plan already"),
        "{}",
        again.stderr
    );
    let put = l.blocks().pop().unwrap();
    assert_eq!(
        (&put["kind"], &put["node"]),
        (&json!("tangent"), &json!("line"))
    );
    let line = format!("- Two writers ([[{t}]], from `line`)");
    assert!(l.page().contains(&line), "{}", l.page());
    let alone = l.teacher(&["wait", "--timeout", "0"], None);
    assert!(alone.stdout.contains("they are away"), "{}", alone.stdout);
    l.answers(json!({"pick": 2}));
    let told = l.teacher(&["wait", "--timeout", "0"], None);
    assert!(
        told.stdout.contains("a lock is waited for"),
        "{}",
        told.stdout
    );
    // a plan that is changed keeps it
    l.posts("plan", plan());
    assert!(l.page().contains(&line), "{}", l.page());

    let done = json!({"summary": "The second writer waits."});
    assert_eq!(
        in_session(&l, "s-fork", &["post", &t, "done"], Some(done)).code,
        0
    );
    let list = l.v.run(&["learn", "list"]);
    assert!(
        list.stdout.contains(&format!("(of {})", l.id)),
        "{}",
        list.stdout
    );
    let valid = l.v.run(&["validate"]);
    assert_eq!(valid.code, 0, "{}{}", valid.stdout, valid.stderr);
}
