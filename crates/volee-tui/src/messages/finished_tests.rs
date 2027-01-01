//! Finished work in To review: nobody waits for an answer, each line says why
//! it is there and what can be done, and the person says when they saw it.

use ratatui::crossterm::event::KeyCode;
use volee_proto::notice::NoticeState;
use volee_proto::report::{Held, HeldWhy, ReportView};
use volee_proto::ui::Snapshot;

use super::night::night;
use super::tests::{SIZES, USUAL, inbox, key, later, screen, select};
use crate::act::Call;
use crate::app::{App, Effect, Overlay};
use crate::drawer::Drawer;

const DONE: &str = "absent-birds";
const OTHER: &str = "take-over";

fn on(snapshot: Snapshot) -> App {
    let mut app = inbox(snapshot);
    select(&mut app, DONE);
    read(&mut app);
    app
}

/// The line of ASKED that To review draws for a request said `from`, written
/// `by` and launched by `launched`, two hours ago: what the review window
/// must say in the same words.
pub(crate) fn asked_in_to_review(
    from: &str,
    by: volee_proto::change::Writer,
    launched: Option<volee_proto::change::Writer>,
) -> String {
    let mut app = on(night());
    let mut told = parts(DONE);
    let asked = told.asked.as_mut().unwrap();
    from.clone_into(&mut asked.from);
    asked.by = by;
    asked.launched = launched;
    app.reply(crate::act::Reply::Summary(
        DONE.to_owned(),
        Ok(Box::new(told)),
    ));
    let shown = screen(&mut app, (200, 60));
    let line = shown.lines().find_map(|line| line.split_once("ASKED     "));
    let (_, said) = line.expect("To review says who asked");
    said.trim_end_matches(['║', '┃', '│', ' ']).to_owned()
}

/// What the daemon would say the work under the cursor is: the person's own
/// words in their language, the word of the agent, and volee's facts.
pub(super) fn parts(session: &str) -> volee_proto::change::WorkSummary {
    use volee_proto::change::{Counts, Facts, Group, Told, Voice, WorkSummary, Writer, from};
    let whole = "Retirer de l'arbre un lead arrêté, sans perdre ses missions.\n\nGarder \
                 son nom dans l'historique.\nNe rien fermer d'autre.";
    WorkSummary {
        session_id: session.to_owned(),
        tip: Some("4f1c2ab".to_owned()),
        asked: Some(Told {
            sentence: "Retirer de l'arbre un lead arrêté, sans perdre ses missions.".to_owned(),
            whole: whole.to_owned(),
            voice: Voice::Request,
            from: from::LAUNCH_TASK.to_owned(),
            by: Writer::Person,
            at: Some(crate::fixture::NOW - 2 * 3_600_000),
            ..Told::default()
        }),
        done: vec![Told {
            sentence: "Le lead arrêté quitte l'arbre, ses missions restent.".to_owned(),
            whole: "Le lead arrêté quitte l'arbre, ses missions restent. Tous les tests passent."
                .to_owned(),
            voice: Voice::Agent,
            from: from::RESULT.to_owned(),
            by: Writer::Agent {
                name: session.to_owned(),
            },
            ..Told::default()
        }],
        facts: Facts {
            commits: 1,
            counts: Counts {
                files: 2,
                added: 32,
                removed: 5,
                read: 1,
                ..Counts::default()
            },
            to_read: 2,
            parts: Some(2),
            start: Some("crates/tree/tests/leave.rs".to_owned()),
            start_group: Some(Group::default()),
            ..Facts::default()
        },
        ..WorkSummary::default()
    }
}

/// The daemon answers what the work under the cursor is.
fn read(app: &mut App) {
    if let Some(session) = app.summary_wanted() {
        app.reply(crate::act::Reply::Summary(
            session.clone(),
            Ok(Box::new(parts(&session))),
        ));
    }
}

/// A key that reads what the next work is, and sends nothing else.
fn reads(effect: Option<&Effect>, session: &str) -> bool {
    matches!(effect, Some(Effect::Call(Call::Summary(asked))) if asked == session)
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
            // Whose word the report is may take two lines where it is narrow.
            for part in ["ASKED", "DONE", "TO KNOW", "its word, not a"] {
                assert!(shown.contains(part), "{size:?} {part}: {shown}");
            }
            assert!(shown.contains("asked by you, 2 h ago"), "{size:?}: {shown}");
            assert!(
                shown.contains("\u{201c}Retirer de l'arbre un lead arrêté"),
                "{size:?}: {shown}"
            );
        }
        assert!(!shown.contains("TO READ"), "{size:?}: {shown}");
        // The five long choices are gone: one line of keys says what can be done.
        for choice in ["Merge it", "Ask for a correction", "Keep it for later"] {
            assert!(!shown.contains(choice), "{size:?} {choice}: {shown}");
        }
        assert!(shown.contains("↵ read"), "{size:?}: {shown}");
        assert!(shown.contains("2 to review"), "{size:?}: {shown}");
        assert!(shown.contains("To review"), "{size:?}: {shown}");
    }
}

#[test]
fn seen_takes_it_out_of_the_list_and_of_every_count_until_its_work_changes() {
    let mut app = on(night());
    assert_eq!(finished(&app), [DONE, OTHER]);
    assert_eq!(app.counts().1, 2);
    let effect = key(&mut app, KeyCode::Char('x'));
    assert!(
        reads(effect.as_ref(), OTHER),
        "nothing is sent to anybody: {effect:?}"
    );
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
    let effect = key(&mut app, KeyCode::Char('z'));
    assert!(reads(effect.as_ref(), OTHER), "{effect:?}");
    assert_eq!(finished(&app), [DONE, OTHER], "it stays");
    assert_eq!(app.counts().1, 2);
    let said = app.note.clone().unwrap_or_default();
    assert!(said.contains("Kept for later"), "{said}");
    assert_ne!(app.line_here(), Some(DONE), "the next one is in front");
    assert!(app.kept.seen.is_empty());
}

/// One line of keys in place of the five choices: what fits is shown, the
/// first ones last to go.
#[test]
fn one_line_of_keys_says_what_can_be_done_and_the_digits_are_gone() {
    let mut app = on(night());
    let wide = screen(&mut app, (200, 60));
    for keys in [
        "↵ read the change",
        "m merge",
        "f ask for a fix",
        "z later",
        "x seen",
        "i write",
        "o its conversation",
        "v the request",
        "a the explanation",
        "↑↓ next work",
    ] {
        assert!(wide.contains(keys), "{keys}: {wide}");
    }
    assert!(
        !wide.contains("choose") && !wide.contains("c context"),
        "{wide}"
    );
    // At 100 columns every letter is still there, with shorter words, and
    // the three parts have the rows of the sentence that the keys say.
    let narrow = screen(&mut app, (100, 30));
    for keys in [
        "↵ read",
        "m merge",
        "f fix",
        "z later",
        "x seen",
        "i write",
        "o talk",
        "v request",
        "a explain",
    ] {
        assert!(narrow.contains(keys), "{keys}: {narrow}");
    }
    assert!(!narrow.contains("One place to read"), "{narrow}");
    for part in ["TO KNOW", "check  ", "size  "] {
        assert!(narrow.contains(part), "{part}: {narrow}");
    }
    // A digit and the old letter of the context choose nothing, and say so.
    for (code, words) in [
        ('1', "The digits are gone here"),
        ('5', "The digits are gone here"),
        ('c', "c is a remark"),
    ] {
        later(&mut app, crate::act::GUARD_MS);
        assert_eq!(key(&mut app, KeyCode::Char(code)), None);
        let said = screen(&mut app, (200, 60));
        assert!(said.contains(words), "{code}: {said}");
        assert_eq!(finished(&app), [DONE, OTHER]);
        assert_eq!(app.act.mode, crate::act::Mode::None);
    }
}

/// `v` shows the whole request as it was written, and gives the parts back.
#[test]
fn v_shows_the_whole_request_and_back() {
    let mut app = on(night());
    let parts = screen(&mut app, (200, 60));
    assert!(
        parts.contains("the first sentence of 3 lines · v the whole request"),
        "{parts}"
    );
    assert!(!parts.contains("Garder son nom"), "{parts}");
    assert_eq!(key(&mut app, KeyCode::Char('v')), None);
    let whole = screen(&mut app, (200, 60));
    for words in [
        "Garder son nom dans l'historique.",
        "Ne rien fermer d'autre.",
        "v back to the three parts",
    ] {
        assert!(whole.contains(words), "{words}: {whole}");
    }
    assert!(!whole.contains("TO KNOW"), "{whole}");
    // `y` copies it as it was written, and sends nothing to anybody.
    let copied = key(&mut app, KeyCode::Char('y'));
    assert!(
        matches!(&copied, Some(Effect::Copy(text)) if text.ends_with("Ne rien fermer d'autre.")),
        "{copied:?}"
    );
    key(&mut app, KeyCode::Char('v'));
    assert!(screen(&mut app, (200, 60)).contains("TO KNOW"));
    // Going to another work leaves it.
    key(&mut app, KeyCode::Char('v'));
    key(&mut app, KeyCode::Down);
    read(&mut app);
    assert!(screen(&mut app, (200, 60)).contains("TO KNOW"));
}

/// `a` opens the same window as `↵` and `d`: the explanation is read there.
#[test]
fn a_opens_the_review_window_for_the_explanation() {
    let mut app = on(night());
    let effect = key(&mut app, KeyCode::Char('a'));
    assert_eq!(app.overlay, Some(Overlay::Review));
    assert!(
        matches!(&effect, Some(Effect::Call(Call::ChangeTree(asked))) if asked.session_id == DONE)
    );
    // On the explanation, not on the diff: the window of `↵` has none open.
    assert!(app.review.explaining());
    let mut read = on(night());
    key(&mut read, KeyCode::Enter);
    assert!(!read.review.explaining());
}

/// Whose word each part is, and what is said when nobody knows or nothing is read.
#[test]
fn each_part_says_whose_word_it_is() {
    use volee_proto::change::Writer;
    let mut app = on(night());
    let mut told = parts(DONE);
    told.asked.as_mut().unwrap().by = Writer::Unknown;
    app.reply(crate::act::Reply::Summary(
        DONE.to_owned(),
        Ok(Box::new(told.clone())),
    ));
    let shown = screen(&mut app, (200, 60));
    assert!(
        shown.contains("ASKED     volee cannot tell who wrote it"),
        "{shown}"
    );
    assert!(!shown.contains("your words"), "{shown}");
    told.asked.as_mut().unwrap().by = Writer::Agent {
        name: "birds-nests".to_owned(),
    };
    told.done.clear();
    app.reply(crate::act::Reply::Summary(
        DONE.to_owned(),
        Ok(Box::new(told)),
    ));
    let shown = screen(&mut app, (200, 60));
    assert!(
        shown.contains("ASKED     birds-nests, 2 h ago · its words"),
        "{shown}"
    );
    assert!(
        shown.contains("DONE      it said nothing volee can read"),
        "{shown}"
    );
    // The daemon that cannot say: its reason, and the keys still work.
    app.reply(crate::act::Reply::Summary(
        DONE.to_owned(),
        Err("git does not answer".to_owned()),
    ));
    let shown = screen(&mut app, (200, 60));
    assert!(
        shown.contains("volee could not read what this work is"),
        "{shown}"
    );
    assert!(
        shown.contains("git does not answer") && shown.contains("↵ read the change"),
        "{shown}"
    );
    // An answer for a work the cursor left is dropped.
    app.reply(crate::act::Reply::Summary(
        OTHER.to_owned(),
        Ok(Box::new(parts(OTHER))),
    ));
    assert!(app.summary_of(OTHER).is_none());
}

/// What the daemon says approved as it is now leaves To review and every
/// count, at the next snapshot; when it says the work is back, it is.
#[test]
fn an_approved_work_leaves_to_review_and_comes_back_with_its_reason() {
    use volee_proto::ui::ToReview;
    let says = |waits: bool, why: &str| {
        let mut snapshot = night();
        for agent in &mut snapshot.agents {
            if agent.session_id == DONE {
                agent.to_review = Some(ToReview {
                    waits,
                    why: Some(why.to_owned()),
                });
            }
        }
        snapshot
    };
    let mut app = on(night());
    assert_eq!(finished(&app), [DONE, OTHER]);
    assert_eq!(app.counts().1, 2);
    // Approved with one file edited and not committed: it holds, and leaves.
    app.take(says(
        false,
        "approved at 4f1c2ab, 1 file edited and not committed",
    ));
    assert_eq!(finished(&app), [OTHER]);
    assert_eq!(app.counts().1, 1);
    let shown = screen(&mut app, (200, 60));
    assert!(
        shown.contains("✓ 1 to review") && shown.contains("1 to review ·"),
        "{shown}"
    );
    let agent = app.agent(DONE).unwrap();
    assert!(!app.own_status(agent).is_to_read());
    // That file changes: the daemon says it is back, and why.
    app.take(says(
        true,
        "back in To review: lib.rs changed since you approved",
    ));
    assert_eq!(finished(&app), [DONE, OTHER]);
    assert_eq!(app.counts().1, 2);
    select(&mut app, DONE);
    let shown = screen(&mut app, (200, 60));
    assert!(
        shown.contains("↺ back: lib.rs changed since you approved"),
        "{shown}"
    );
}

/// An approval is said on the line of its work and over its parts.
#[test]
fn what_an_approval_says_is_on_the_line_of_the_work() {
    use volee_proto::ui::ToReview;
    let mut snapshot = night();
    for agent in &mut snapshot.agents {
        if agent.session_id == DONE {
            agent.to_review = Some(ToReview {
                waits: true,
                why: Some("back in To review: 1 commit since you approved 4f1c2ab".to_owned()),
            });
        }
    }
    let mut app = on(snapshot);
    for size in [(200, 60), (100, 30)] {
        let shown = screen(&mut app, size);
        assert!(shown.contains("↺ back: "), "{size:?}: {shown}");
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
    let effect = key(&mut app, KeyCode::Char('R'));
    assert!(
        reads(effect.as_ref(), DONE),
        "it reads what the first work is: {effect:?}"
    );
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
    let keys = screen(&mut app, (200, 60));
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
    assert!(shown.contains("↵ read"), "{shown}");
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
        if size.0 < 90 {
            let whole = "+32 −5 · 2 files · 1 commit · ✓ tested on this result";
            assert!(shown.contains(whole), "{size:?}: {shown}");
            continue;
        }
        // The work on screen says both whole, among what volee checked.
        for whole in [
            "check         ✓ tested on this result",
            "size          +32 −5 · 2 files · 1 commit",
        ] {
            assert!(shown.contains(whole), "{size:?} {whole}: {shown}");
        }
        // In the list each line has its size, and its proof in the words
        // that fit: never the count of commits, which the request says.
        let lines: Vec<&str> = shown.lines().collect();
        // Each line is titled by what its work is about.
        let under = |subject: &str| {
            let at = lines
                .iter()
                .position(|line| line.contains(&format!("✓ {subject}")));
            // Inside the window, left of the line that parts it in two.
            let inside = lines[at.unwrap() + 1].split('║').nth(1).unwrap();
            inside.split('│').next().unwrap().to_owned()
        };
        let (done, other) = (under("A stopped"), under("The design"));
        assert!(done.contains("+32 −5"), "{size:?}: {done}");
        assert!(done.contains("tested"), "{size:?}: {done}");
        assert!(other.contains("changed"), "{size:?}: {other}");
        // Its branch moved since the check: it does not read as tested.
        assert!(!other.contains("tested"), "{size:?}: {other}");
        assert!(!done.contains("commit"), "{size:?}: {done}");
        if size.0 >= 200 {
            // The files left first: the proof keeps its agreed words.
            assert!(
                done.contains("absent-birds · +32 −5 · ✓ tested on this result"),
                "{done}"
            );
            assert!(other.contains("changed since the test"), "{other}");
        }
    }
    // A daemon that says nothing of the check: the size alone, and no word.
    let mut app = on(night());
    let shown = screen(&mut app, USUAL);
    assert!(
        shown.contains("check         volee knows no check for this work"),
        "{shown}"
    );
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
        // Each with its sign, as in the review window.
        let sign = match key {
            "changed" => "≠",
            "failed" => "✗",
            _ => "○",
        };
        for size in SIZES {
            let mut app = on(snapshot.clone());
            let shown = screen(&mut app, size);
            assert!(!shown.contains("tested on this result"), "{key} {size:?}");
            if size.0 < 90 {
                // Over the three parts, whole too: never cut to one word.
                let whole = format!("+32 −5 · 2 files · 1 commit · {sign} {}", proof.word());
                assert!(shown.contains(&whole), "{key} {size:?}: {shown}");
                continue;
            }
            // Its own words, whole, among what volee checked itself.
            let whole = format!("check         {sign} {}", proof.word());
            assert!(shown.contains(&whole), "{key} {size:?}: {shown}");
            let short = format!("+32 −5 · {sign} {}", proof.short());
            let long = format!("+32 −5 · {sign} {}", proof.word());
            let files = format!("+32 −5 · 2 files · {sign} {}", proof.word());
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

/// The two sizes the pictures of this screen were approved at.
#[test]
fn the_three_parts_at_the_sizes_of_the_pictures() {
    for (width, height) in [(200, 60), (100, 30)] {
        let mut app = on(proven());
        let shown = screen(&mut app, (width, height));
        insta::assert_snapshot!(format!("three_parts_{width}x{height}"), shown);
        key(&mut app, KeyCode::Char('v'));
        let whole = screen(&mut app, (width, height));
        insta::assert_snapshot!(format!("whole_request_{width}x{height}"), whole);
    }
}

/// ASKED follows the one rule of `Told::whose`, case by case: the person's
/// words only for what they typed in the session, and a launch or an action
/// never reads as their words.
#[test]
fn asked_says_whose_request_it_is_from_what_is_proven() {
    use volee_proto::change::{Writer, from};
    let lead = || Writer::Agent {
        name: "birds-nests".to_owned(),
    };
    let person = || Some(Writer::Person);
    let cases = [
        (
            from::FIRST_PROMPT,
            Writer::Person,
            None,
            "you, 2 h ago · your words",
        ),
        (from::ACTION, Writer::Person, None, "asked by you, 2 h ago"),
        (
            from::LAUNCH_TASK,
            Writer::Unknown,
            person(),
            "launched by you, 2 h ago · volee cannot tell who wrote it",
        ),
        (
            from::LAUNCH_TASK,
            lead(),
            person(),
            "birds-nests wrote it, you launched it, 2 h ago",
        ),
        (
            from::LAUNCH_TASK,
            lead(),
            Some(lead()),
            "birds-nests, 2 h ago · its words",
        ),
        (
            from::ACTION,
            lead(),
            None,
            "birds-nests, 2 h ago · its words",
        ),
        (
            from::FIRST_PROMPT,
            Writer::Unknown,
            None,
            "volee cannot tell who wrote it",
        ),
    ];
    for (from, by, launched, says) in cases {
        let mut app = on(night());
        let mut told = parts(DONE);
        let asked = told.asked.as_mut().unwrap();
        from.clone_into(&mut asked.from);
        asked.by = by;
        asked.launched = launched;
        // The screen says what the rule says, word for word.
        let ago = format!("{} ago", crate::draw::age(app.now - asked.at.unwrap()));
        assert_eq!(asked.whose().says(Some(&ago)), says);
        app.reply(crate::act::Reply::Summary(
            DONE.to_owned(),
            Ok(Box::new(told)),
        ));
        let shown = screen(&mut app, (200, 60));
        assert!(
            shown.contains(&format!("ASKED     {says}")),
            "{says}: {shown}"
        );
        let theirs = says.contains("your words");
        assert_eq!(shown.contains("your words"), theirs, "{says}: {shown}");
    }
}

/// Nothing of TO KNOW is cut where the screen is narrow: what does not fit on
/// the line of a fact goes on under it.
#[test]
fn a_fact_of_to_know_too_long_for_its_line_goes_on_under_it() {
    let mut app = on(night());
    let mut told = parts(DONE);
    told.facts.parts = Some(3);
    told.facts.counts.edited = 2;
    told.facts.start = Some("packages/api/tests/orders/order_page_refunds.test.ts".to_owned());
    app.reply(crate::act::Reply::Summary(
        DONE.to_owned(),
        Ok(Box::new(told)),
    ));
    let shown = screen(&mut app, (100, 30));
    let know = &shown[shown.find("TO KNOW").expect("TO KNOW is there")..];
    let facts: String = know.lines().take(9).collect::<Vec<_>>().join("\n");
    assert!(!facts.contains('…'), "{facts}");
    for whole in [
        "3 parts",
        "2 edited, not committed",
        "order_page_refunds.test.ts",
    ] {
        let met = facts.contains(whole)
            || facts
                .split_whitespace()
                .collect::<String>()
                .contains(&whole.replace(' ', ""));
        assert!(met, "{whole}: {facts}");
    }
}
