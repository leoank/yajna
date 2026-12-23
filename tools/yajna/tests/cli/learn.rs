//! Lessons (ADR-0062).

use std::fs;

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
