//! Finished work in « For you »: nobody waits for an answer, each line says why
//! it is there and what can be done, and the person says when they saw it.

use ratatui::crossterm::event::KeyCode;
use volee_proto::notice::NoticeState;
use volee_proto::report::{Held, HeldWhy, ReportView};
use volee_proto::ui::Snapshot;

use super::night::night;
use super::tests::{SIZES, USUAL, answer, inbox, key, later, screen, select};
use crate::app::App;

const DONE: &str = "absent-birds";
const OTHER: &str = "take-over";

fn on(snapshot: Snapshot) -> App {
    let mut app = inbox(snapshot);
    select(&mut app, DONE);
    app
}

fn finished(app: &App) -> Vec<String> {
    let (_, finished) = app.column();
    finished.iter().map(|a| a.session_id.clone()).collect()
}

#[test]
fn the_heading_says_that_nobody_waits_and_each_line_why_it_is_there() {
    for size in SIZES {
        let mut app = on(night());
        let shown = screen(&mut app, size);
        // Beside the request the list has headings; over it, the request says it.
        if size.0 >= 90 {
            assert!(shown.contains("FINISHED · 2"), "{size:?}: {shown}");
            assert!(
                shown.contains("nobody waits for an answer"),
                "{size:?}: {shown}"
            );
            assert!(
                shown.contains("1 commit is not in main"),
                "{size:?}: {shown}"
            );
        }
        assert!(
            !shown.contains("TO READ") && !shown.contains("to read"),
            "{size:?}: {shown}"
        );
        let said = shown.replace(['║', '\n'], " ");
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            said.contains("Finished, nobody waits for an answer: 1 commit is not in main."),
            "{size:?}: {shown}"
        );
        for choice in [
            "Merge it",
            "Ask for a correction",
            "Keep it for later",
            "Seen: put it away",
        ] {
            assert!(shown.contains(choice), "{size:?} {choice}: {shown}");
        }
        assert!(shown.contains("2 finished"), "{size:?}: {shown}");
    }
}

#[test]
fn seen_takes_it_out_of_the_list_and_of_every_count_until_its_work_changes() {
    let mut app = on(night());
    assert_eq!(finished(&app), [DONE, OTHER]);
    assert_eq!(app.counts().1, 2);
    assert_eq!(answer(&mut app, '5'), None, "nothing is sent to anybody");
    assert_eq!(finished(&app), [OTHER]);
    assert_eq!(app.counts().1, 1);
    for size in SIZES {
        let shown = screen(&mut app, size);
        assert!(
            shown.contains("1 finished") && !shown.contains("2 finished"),
            "{size:?}: {shown}"
        );
    }
    let said = app.note.clone().unwrap_or_default();
    assert!(said.contains("Seen: absent-birds left this list"), "{said}");
    // It is still an agent of the tree, with nothing that calls: neither green nor counted.
    let agent = app.agent(DONE).unwrap();
    assert!(app.listed(agent) && !app.own_status(agent).is_to_read());
    // The same snapshot again changes nothing, and the mark is kept with the views.
    app.take(night());
    assert_eq!(finished(&app), [OTHER]);
    assert!(app.kept.seen.contains_key(DONE));
    // One more commit: it is new again.
    let mut next = night();
    let agent = next
        .agents
        .iter_mut()
        .find(|a| a.session_id == DONE)
        .unwrap();
    agent.changes.as_mut().unwrap().ahead += 1;
    app.take(next);
    assert_eq!(finished(&app), [DONE, OTHER]);
    assert_eq!(app.counts().1, 2);
}

#[test]
fn later_keeps_it_and_goes_to_the_next() {
    let mut app = on(night());
    assert_eq!(answer(&mut app, '4'), None);
    assert_eq!(finished(&app), [DONE, OTHER], "it stays");
    assert_eq!(app.counts().1, 2);
    let said = app.note.clone().unwrap_or_default();
    assert!(said.contains("Kept for later"), "{said}");
    assert_ne!(app.line_here(), Some(DONE), "the next one is in front");
    assert!(app.kept.seen.is_empty());
}

#[test]
fn the_bottom_says_what_enter_does_with_each_choice() {
    let mut app = on(night());
    for (digit, verb) in [('4', "keep for later"), ('5', "put away")] {
        key(&mut app, KeyCode::Char(digit));
        later(&mut app, crate::act::GUARD_MS);
        let shown = screen(&mut app, USUAL);
        assert!(shown.contains(&format!("↵ {verb}")), "{verb}: {shown}");
    }
}

#[test]
fn a_held_report_is_one_quiet_line_that_counts_for_nothing() {
    let held = |until| {
        let mut next = night();
        let parent = next
            .agents
            .iter_mut()
            .find(|a| a.session_id == OTHER)
            .unwrap();
        parent.report = Some(ReportView {
            state: NoticeState::Waiting,
            summary: "absent-birds finished".to_owned(),
            created_at: 0,
            via: None,
            why: None,
            waiting: 2,
            held: Some(Held {
                until,
                why: HeldWhy::Cold,
            }),
        });
        next
    };
    let plain = on(night());
    let (counts, lines) = (plain.counts(), plain.requests());
    for size in SIZES {
        let mut app = on(held(None));
        assert_eq!((app.counts(), app.requests()), (counts, lines.clone()));
        let shown = screen(&mut app, size);
        if size.0 >= 90 {
            assert!(
                shown.contains("⏸ 2 reports for take-over"),
                "{size:?}: {shown}"
            );
            let said = shown.replace(['║', '│'], " ");
            let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                said.contains("sends now") || size.1 < 40,
                "{size:?}: {shown}"
            );
        }
        insta::assert_snapshot!(format!("held_report_{}x{}", size.0, size.1), shown);
    }
}
