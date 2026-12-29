//! The automatic review, off until it is chosen (ADR 0066): what an install that
//! already runs keeps, with the files and the database of a daemon.

use serde_json::json;
use volee_proto::settings::Source;
use volee_store::NewHookEvent;

use super::tests::{Bench, row};
use super::{By, Live, REVIEW};

const STAYS: &str = "review.auto stays on, as it was here: it is off by default on a new \
                     install now. The settings (,) turn it off";

/// A database an earlier volee wrote its memory in.
fn used() -> Bench {
    let bench = Bench::new();
    let memory = r#"{"files":["settings.json"],"held":{"review.auto":true},"lua":{}}"#;
    bench.store().keep("settings", memory).unwrap();
    bench
}

fn review(live: &Live) -> (bool, Source) {
    let row = row(live, REVIEW);
    (row.on(), row.source)
}

#[test]
fn a_new_install_reviews_nothing_unasked() {
    let bench = Bench::new();
    // The person may bring their files, and `volee` may have made the database.
    bench.write("tui.json", r#"{ "theme": "nord" }"#);
    drop(bench.store());
    assert_eq!(review(&bench.live()), (false, Source::Default));
    // It has run since, and is no older install for all that.
    let event = NewHookEvent {
        received_at: 1,
        event: "Stop".to_owned(),
        session_id: None,
        cwd: None,
        payload: "{}".to_owned(),
    };
    bench.store().append_hook_event(&event).unwrap();
    assert_eq!(review(&bench.live()), (false, Source::Default));
    assert!(!bench.dir.path().join("settings.json").exists());
    assert_eq!(bench.journal(), Vec::<String>::new());
}

#[test]
fn an_install_that_runs_keeps_its_reviews_written_and_said_once() {
    // From before the settings: it only has the events of its agents.
    let older = Bench::new();
    let event = NewHookEvent {
        received_at: 1,
        event: "Stop".to_owned(),
        session_id: None,
        cwd: None,
        payload: "{}".to_owned(),
    };
    older.store().append_hook_event(&event).unwrap();
    for bench in [used(), older] {
        bench.write(
            "settings.json",
            r#"{ "reports": { "wake": false }, "mine": 1 }"#,
        );
        for live in [bench.live(), bench.live()] {
            assert_eq!(review(&live), (true, Source::Chosen));
            assert!(!live.read_now().reports().wake, "nothing else changes");
        }
        let kept: serde_json::Value = serde_json::from_str(&bench.text("settings.json")).unwrap();
        let expected =
            json!({ "reports": { "wake": false }, "mine": 1, "review": { "auto": true } });
        assert_eq!(kept, expected);
        assert_eq!(bench.journal(), [STAYS]);
        // Taken away, it is off, and is not written again.
        assert!(bench.live().set(REVIEW, None, By::Interface).ok);
        assert_eq!(review(&bench.live()), (false, Source::Default));
    }
}

#[test]
fn what_is_said_already_is_not_written_again() {
    for (file, text, on) in [
        ("config.lua", "return { review = { auto = true } }", true),
        ("config.lua", "return { review = { auto = false } }", false),
        ("settings.json", r#"{ "review": { "auto": false } }"#, false),
    ] {
        let bench = used();
        bench.write(file, text);
        assert_eq!(bench.live().on(REVIEW), on, "{text}");
        assert_eq!(bench.text(file), text);
        assert!(!bench.journal().iter().any(|line| line == STAYS));
        // Its line removed later: off, as for everybody.
        bench.write(
            file,
            if file == "config.lua" {
                "return {}"
            } else {
                "{}"
            },
        );
        assert_eq!(review(&bench.live()), (false, Source::Default), "{text}");
    }
}

#[test]
fn nothing_is_guessed_while_a_file_cannot_be_read() {
    for (file, broken, whole) in [
        ("config.lua", "return {", "return {}"),
        ("settings.json", "{ broken", "{}"),
    ] {
        let bench = used();
        bench.write(file, broken);
        let live = bench.live();
        assert!(!live.on(REVIEW), "{file}: it spends nothing");
        assert_eq!(bench.text(file), broken);
        assert!(!bench.journal().iter().any(|line| line == STAYS));
        // Corrected, even after a restart: it keeps what it had.
        drop(live);
        let live = bench.live();
        bench.write(file, whole);
        assert_eq!(review(&live), (true, Source::Chosen), "{file}");
        assert!(bench.journal().iter().any(|line| line == STAYS));
    }
}
