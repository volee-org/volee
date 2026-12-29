//! What `GhCli` says of checks it did not get, against a fake `gh`.

#![cfg(unix)]
#![allow(clippy::unwrap_used)] // Tests: a panic is the failure.

use std::fs;

use volee_core::delivery::ChecksState;
use volee_git::{BranchHead, Forge, GhCli, RepoSlug};

use crate::fixture::Sandbox;

/// What is said of a pull request read for the first time, whose answer has `rollup`.
fn first_read(rollup: &str) -> ChecksState {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let answer = sandbox.path("answer.json");
    let json = format!(
        r#"[{{"number":7,"url":"https://github.com/acme/alpha/pull/7","state":"OPEN",{rollup}"headRefOid":"c0ffee","headRepository":{{"name":"alpha"}},"headRepositoryOwner":{{"login":"acme"}}}}]"#
    );
    fs::write(&answer, json).unwrap();
    let gh = sandbox.script(
        "bin/gh",
        &format!("#!/bin/sh\ncat '{}'\n", answer.display()),
    );
    let origin = RepoSlug {
        owner: "acme".into(),
        name: "alpha".into(),
    };
    let head = BranchHead {
        branch: "feat",
        origin: Some(&origin),
        tip: "c0ffee",
    };
    let found = GhCli::with_program(gh).pull_request(&repo, &head).unwrap();
    found.unwrap().checks
}

#[test]
fn an_answer_without_the_checks_is_not_an_answer_without_checks() {
    assert_eq!(first_read(""), ChecksState::Unread);
    for unreadable in ["null", "\"later\"", "{}", "[1]", r#"[{"status":7}]"#] {
        let rollup = format!(r#""statusCheckRollup":{unreadable},"#);
        assert_eq!(first_read(&rollup), ChecksState::Unread, "{unreadable}");
    }
}

#[test]
fn checks_that_pass_at_the_first_look_may_not_be_all_of_them() {
    let one = r#""statusCheckRollup":[{"__typename":"CheckRun","name":"test","status":"COMPLETED","conclusion":"SUCCESS"}],"#;
    assert_eq!(first_read(one), ChecksState::PassingOnce);
}

#[test]
fn an_empty_list_right_after_a_push_does_not_say_that_there_are_no_checks() {
    assert_eq!(
        first_read(r#""statusCheckRollup":[],"#),
        ChecksState::Unknown
    );
}
