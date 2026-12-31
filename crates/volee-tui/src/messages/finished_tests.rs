//! Finished work in To review: nobody waits for an answer, each line says why
//! it is there and what can be done, and the person says when they saw it.

use ratatui::crossterm::event::KeyCode;
use volee_proto::notice::NoticeState;
use volee_proto::report::{Held, HeldWhy, ReportView};
use volee_proto::ui::Snapshot;

use super::night::night;
use super::tests::{SIZES, USUAL, answer, inbox, key, later, screen, select};
use crate::act::Call;
use crate::app::{App, Effect, Overlay};
use crate::drawer::Drawer;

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
        assert!(shown.contains("2 to review"), "{size:?}: {shown}");
        assert!(shown.contains("To review"), "{size:?}: {shown}");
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
            shown.contains("1 to review") && !shown.contains("2 to review"),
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

/// A question holds an agent up, finished work holds nobody: two windows.
#[test]
fn to_review_has_the_finished_work_and_messages_has_none_of_it() {
    let mut app = inbox(night());
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("R 2 to review"), "where it went: {shown}");
    assert!(!shown.contains("FINISHED"), "{shown}");
    assert_eq!(app.requests(), app.to_answer());
    let finished = |line: &String| line == DONE || line == OTHER;
    assert!(!app.requests().iter().any(finished));
    assert_eq!(key(&mut app, KeyCode::Char('R')), None);
    assert!(app.drawn(Drawer::ToReview));
    assert_eq!(app.requests(), [DONE, OTHER]);
    assert_eq!(app.line_here(), Some(DONE));
    let shown = screen(&mut app, USUAL);
    for words in ["To review", "2 to review", "FINISHED · 2", "M Messages 3"] {
        assert!(shown.contains(words), "{words}: {shown}");
    }
    assert!(
        !shown.contains("Between agents"),
        "it has one part: {shown}"
    );
    // Its key closes it, as the key of every window does.
    key(&mut app, KeyCode::Char('R'));
    assert_eq!(app.drawer(), None);
}

#[test]
fn the_arrows_walk_the_finished_work_and_n_goes_back_to_what_waits() {
    let mut app = on(night());
    assert!(app.drawn(Drawer::ToReview));
    key(&mut app, KeyCode::Down);
    assert_eq!(app.line_here(), Some(OTHER));
    key(&mut app, KeyCode::Char('j'));
    assert_eq!(app.line_here(), Some(OTHER), "the list ends there");
    key(&mut app, KeyCode::Char('k'));
    assert_eq!(app.line_here(), Some(DONE));
    let keys = screen(&mut app, USUAL);
    assert!(keys.contains("↑↓ next work"), "{keys}");
    // `n` is for who waits: it leaves the finished work for Messages.
    key(&mut app, KeyCode::Char('n'));
    assert!(app.drawn(Drawer::Messages));
    let on = app.selected.clone().unwrap();
    assert!(app.to_answer().contains(&on), "{on}");
    for _ in 0..6 {
        key(&mut app, KeyCode::Char('n'));
        assert!(app.drawn(Drawer::Messages));
        assert!(!app.to_review().contains(&app.selected.clone().unwrap()));
    }
}

#[test]
fn enter_with_nothing_chosen_opens_the_change_of_the_work_to_read() {
    let mut app = on(night());
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("↵ changes"), "{shown}");
    let effect = key(&mut app, KeyCode::Enter);
    assert_eq!(app.overlay, Some(Overlay::Review));
    assert!(
        matches!(&effect, Some(Effect::Call(Call::ChangeTree(asked))) if asked.session_id == DONE),
        "{effect:?}"
    );
    // Closing it comes back to the same line of the same window.
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, None);
    assert!(app.drawn(Drawer::ToReview));
    assert_eq!(app.line_here(), Some(DONE));
}

#[test]
fn o_on_a_finished_agent_opens_its_work_in_to_review() {
    let mut app = inbox(night());
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.drawer(), None);
    app.selected = Some(OTHER.to_owned());
    screen(&mut app, USUAL);
    let effect = key(&mut app, KeyCode::Char('o'));
    assert_eq!(effect, Some(Effect::Call(Call::Work(OTHER.to_owned()))));
    assert!(app.drawn(Drawer::ToReview), "{:?}", app.drawer());
    assert!(matches!(&app.act.mode, crate::act::Mode::Work(on) if on == OTHER));
    // Closing the work leaves its line of To review, not the tree.
    key(&mut app, KeyCode::Esc);
    assert!(app.drawn(Drawer::ToReview));
    assert_eq!(app.line_here(), Some(OTHER));
}

#[test]
fn with_nothing_finished_to_review_says_so_and_names_messages() {
    let mut machine = night();
    for agent in &mut machine.agents {
        agent.finished = false;
    }
    let mut app = inbox(machine);
    assert_eq!(app.to_review(), [""; 0]);
    key(&mut app, KeyCode::Char('R'));
    for size in SIZES {
        let shown = screen(&mut app, size);
        assert!(shown.contains("Nothing is to review."), "{size:?}: {shown}");
        assert!(!shown.contains("to review 0"), "{size:?}: {shown}");
    }
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let said = app.note.clone().unwrap_or_default();
    assert_eq!(said, "Nothing here is to review.");
}

#[test]
fn to_review_at_every_size() {
    for size in SIZES {
        let mut app = on(night());
        let name = format!("to_review_{}x{}", size.0, size.1);
        insta::assert_snapshot!(name, screen(&mut app, size));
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

/// The night, with what the daemon says of the check of each finished work.
fn proven() -> Snapshot {
    let mut snapshot = night();
    let says = [
        (
            DONE,
            "tested",
            "tested on this result: cargo test, 12 min ago",
        ),
        (OTHER, "changed", "changed since the test: 2 files"),
    ];
    for (session, key, words) in says {
        let agent = snapshot.agents.iter_mut().find(|a| a.session_id == session);
        agent.unwrap().proof = Some(volee_proto::act::ProofView {
            key: key.to_owned(),
            says: words.to_owned(),
        });
    }
    snapshot
}

#[test]
fn the_line_of_a_work_says_its_size_and_the_proof_of_its_check() {
    for size in SIZES {
        let mut app = on(proven());
        let shown = screen(&mut app, size);
        let (width, height) = size;
        insta::assert_snapshot!(format!("to_review_proof_{width}x{height}"), shown);
        // The work on screen says both whole, beside its name.
        let whole = "+32 −5 · 2 files · 1 commit · tested on this result";
        assert!(shown.contains(whole), "{size:?}: {shown}");
        if size.0 < 90 {
            continue;
        }
        // In the list each line has its size, and its proof in the words
        // that fit: never the count of commits, which the request says.
        let lines: Vec<&str> = shown.lines().collect();
        let under = |name: &str| {
            let at = lines
                .iter()
                .position(|line| line.contains(&format!("✓ {name}")));
            // Inside the window, left of the line that parts it in two.
            let inside = lines[at.unwrap() + 1].split('║').nth(1).unwrap();
            inside.split('│').next().unwrap().to_owned()
        };
        let (done, other) = (under(DONE), under(OTHER));
        assert!(done.contains("+32 −5"), "{size:?}: {done}");
        assert!(done.contains("tested"), "{size:?}: {done}");
        assert!(other.contains("changed"), "{size:?}: {other}");
        // Its branch moved since the check: it does not read as tested.
        assert!(!other.contains("tested"), "{size:?}: {other}");
        assert!(!done.contains("commit"), "{size:?}: {done}");
        if size.0 >= 200 {
            // The files left first: the proof keeps its agreed words.
            assert!(done.contains("+32 −5 · tested on this result"), "{done}");
            assert!(other.contains("changed since the test"), "{other}");
        }
    }
    // A daemon that says nothing of the check: the size alone, and no word.
    let mut app = on(night());
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("+32 −5 · 2 files · 1 commit  "), "{shown}");
    assert!(
        !shown.contains("tested") && !shown.contains("unknown"),
        "{shown}"
    );
}

#[test]
fn m_on_a_line_of_to_review_opens_the_work_and_asks_before_it_merges() {
    let mut app = on(night());
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("m merge"), "{shown}");
    // The first `m` only opens the work, and says what the next one does.
    let effect = key(&mut app, KeyCode::Char('m'));
    assert_eq!(effect, Some(Effect::Call(Call::Work(DONE.to_owned()))));
    assert!(matches!(&app.act.mode, crate::act::Mode::Work(on) if on == DONE));
    let said = app.note.clone().unwrap_or_default();
    assert!(said.contains("press m again"), "{said}");
    // The next one reads the work again, for the confirmation: nothing merges.
    later(&mut app, 1_000);
    let effect = key(&mut app, KeyCode::Char('m'));
    assert_eq!(effect, Some(Effect::Call(Call::MergeRead(DONE.to_owned()))));
}

/// The line reads the proof the daemon gives (`UiAgent.proof`) and adds
/// nothing to it: work whose branch moved since the check, whose check failed
/// or was never seen is never said tested.
#[test]
fn only_what_the_daemon_says_tested_reads_as_tested() {
    let says = [
        ("changed", "changed since the test: 1 file differs"),
        ("failed", "the test failed: it ended with 1"),
        ("never", "never tested"),
        ("unknown", "not known: the check was not seen whole"),
    ];
    for (key, words) in says {
        let proof = volee_proto::act::ProofView {
            key: key.to_owned(),
            says: words.to_owned(),
        };
        let mut snapshot = night();
        let agent = snapshot.agents.iter_mut().find(|a| a.session_id == DONE);
        agent.unwrap().proof = Some(proof.clone());
        for size in SIZES {
            let mut app = on(snapshot.clone());
            let shown = screen(&mut app, size);
            assert!(!shown.contains("tested on this result"), "{key} {size:?}");
            // Its own words, whole beside the work on screen.
            let whole = format!("1 commit · {}", proof.word());
            assert!(shown.contains(&whole), "{key} {size:?}: {shown}");
            if size.0 < 90 {
                continue;
            }
            let short = format!("+32 −5 · {}", proof.short());
            let long = format!("+32 −5 · {}", proof.word());
            let files = format!("+32 −5 · 2 files · {}", proof.word());
            let on_the_line = [short, long, files];
            assert!(
                on_the_line
                    .iter()
                    .any(|way| shown.contains(&format!("{way} "))),
                "{key} {size:?}: {shown}"
            );
        }
    }
}
