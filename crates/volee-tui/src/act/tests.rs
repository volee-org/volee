//! What keys decide, and what they refuse to decide.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use serde_json::json;
use volee_proto::act::{
    Acted, ChangedFile, Decision, Finding, ReviewView, Risk, WorkView, WorktreeList, WorktreeRow,
};
use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot};

use super::trees::Group;
use super::{Call, GUARD_MS, Mode, Open, Reply, WORK_PACE_MS};
use crate::app::{App, Effect, Overlay};
use crate::draw::draw;
use crate::end::Target as EndTarget;
use crate::fixture::{NOW, snapshot};
use crate::messages::{READ_MS, UNDO_MS};

pub(crate) fn screen(app: &mut App) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 100, 30));
    draw(app, &mut buffer);
    (0..30)
        .map(|y| {
            let line: String = (0..100).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// An interface that has shown `snapshot` long enough to act.
fn app_with(snapshot: Snapshot) -> App {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.take(snapshot);
    screen(&mut app);
    app.now += GUARD_MS;
    app
}

fn app() -> App {
    app_with(snapshot())
}

/// The request of the selected agent, open in Messages and read.
fn opened(mut app: App) -> App {
    keys(&mut app, "o");
    assert!(app.on_the_inbox());
    app.now += READ_MS;
    screen(&mut app);
    app
}

/// Sends what is chosen, and lets its time come.
fn sent(app: &mut App) -> Option<Effect> {
    assert_eq!(key(app, KeyCode::Enter), None, "it can be taken back");
    app.now += UNDO_MS;
    app.answer_due()
}

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    let effect = app.key(KeyEvent::new(code, KeyModifiers::NONE));
    screen(app);
    effect
}

pub(crate) fn keys(app: &mut App, typed: &str) -> Option<Effect> {
    typed.chars().fold(None, |_, c| key(app, KeyCode::Char(c)))
}

/// `y`, once its window was looked at for long enough.
pub(crate) fn yes(app: &mut App) -> Option<Effect> {
    app.by_itself(screen);
    app.now += GUARD_MS;
    key(app, KeyCode::Char('y'))
}

#[allow(clippy::unnecessary_wraps)] // Compared with what a key returns.
fn decided(decision: Decision) -> Option<Effect> {
    Some(Effect::Call(Call::Decide("d1".to_owned(), decision)))
}

fn allow() -> Option<Effect> {
    decided(Decision::Allow { suggestion: None })
}

#[test]
fn no_key_decides_as_a_request_appears() {
    let mut app = app();
    let mut next = snapshot();
    next.decisions[0].id = "d1-again".to_owned();
    app.take(next);
    keys(&mut app, "o");
    app.now += READ_MS - 1;
    for typed in ["1", "y", "a", "t"] {
        assert_eq!(keys(&mut app, typed), None, "{typed}");
        assert_eq!(key(&mut app, KeyCode::Enter), None, "{typed}");
    }
    assert!(!app.can_undo());
    app.now += 60_000;
    screen(&mut app);
    keys(&mut app, "y");
    assert_eq!(
        sent(&mut app),
        Some(Effect::Call(Call::Decide(
            "d1-again".to_owned(),
            Decision::Allow { suggestion: None }
        )))
    );
}

#[test]
fn deny_and_leave_to_the_terminal() {
    let mut app = opened(app());
    keys(&mut app, "2");
    assert_eq!(sent(&mut app), decided(Decision::Deny { message: None }));
    let mut app = opened(self::app());
    keys(&mut app, "t");
    assert_eq!(sent(&mut app), decided(Decision::Terminal));
}

#[test]
fn a_reason_is_typed_then_sent_with_the_denial() {
    let mut app = opened(app());
    assert_eq!(keys(&mut app, "irun it with -x, yaq"), None);
    assert_eq!(
        sent(&mut app),
        decided(Decision::Deny {
            message: Some("run it with -x, yaq".to_owned())
        })
    );
}

/// The request is read whole in Messages before anything answers it (ADR 0071).
#[test]
fn no_letter_answers_a_permission_from_the_tree_or_from_the_list() {
    for shape in ["", "v"] {
        let mut app = app();
        let session = snapshot().decisions[0].session_id.clone();
        keys(&mut app, shape);
        app.selected = Some(session);
        screen(&mut app);
        app.now += 2 * GUARD_MS;
        for typed in ["y", "a", "t", "r"] {
            assert_eq!(keys(&mut app, typed), None, "{typed}");
            assert_eq!(app.act.mode, Mode::None, "{typed}");
            let note = app.note.clone().unwrap_or_default();
            assert!(note.contains("M opens the request"), "{typed}: {note}");
            app.now += 5_000;
        }
        assert_eq!(app.snapshot.decisions.len(), snapshot().decisions.len());
    }
}

#[test]
fn a_line_wider_than_the_window_is_read_whole() {
    let mut wide = snapshot();
    let command = format!("echo {} && rm -r build", "x".repeat(150));
    wide.decisions[0].tool_input = json!({ "command": command });
    let mut app = opened(app_with(wide));
    // Cut between two words, never inside one.
    let shown = screen(&mut app);
    let (first, rest) = shown.split_once("&& rm -r ").expect("the end of it");
    assert!(first.contains("$ echo"), "{shown}");
    assert!(rest.contains(" build "), "{shown}");
    keys(&mut app, "y");
    assert_eq!(sent(&mut app), allow());
}

#[test]
fn hidden_characters_are_written_out() {
    let mut odd = snapshot();
    odd.decisions[0].tool_input = json!({ "command": "ls \u{202e}txt.sh\u{1b}[2K" });
    let mut app = opened(app_with(odd));
    let shown = screen(&mut app);
    assert!(shown.contains("\\u{202e}"), "{shown}");
    assert!(shown.contains("\\x1b[2K"), "{shown}");
}

#[test]
fn a_paste_is_text_never_a_key() {
    let mut app = opened(app());
    assert_eq!(app.paste("1"), None);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(!app.can_undo());
    keys(&mut app, "i");
    assert_eq!(app.paste("because\r\nof this"), None);
    assert_eq!(
        sent(&mut app),
        decided(Decision::Deny {
            message: Some("because\nof this".to_owned())
        })
    );
}

#[test]
fn a_paste_into_the_launch_dialog_is_typed_and_never_launches() {
    let mut app = app();
    keys(&mut app, " aw");
    assert_eq!(app.paste("pasted-name\nmore\n"), None);
    let shown = screen(&mut app);
    assert!(shown.contains("pasted-name-more"), "{shown}");
}

#[test]
fn a_request_that_goes_away_is_said_and_takes_no_key() {
    let mut app = opened(app());
    keys(&mut app, "1");
    let mut gone = snapshot();
    gone.decisions.clear();
    app.take(gone);
    assert_eq!(app.act.mode, Mode::None);
    assert!(screen(&mut app).contains("That request is gone"));
    // And the key that decided it does nothing.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(!app.can_undo());
}

fn question(questions: serde_json::Value) -> Snapshot {
    let mut snapshot = snapshot();
    snapshot.decisions = vec![DecisionCard {
        kind: DecisionKind::Question,
        tool_name: "AskUserQuestion".to_owned(),
        summary: "Which one?".to_owned(),
        tool_input: serde_json::Value::Null,
        questions,
        ..snapshot.decisions[0].clone()
    }];
    snapshot
}

fn asking(multi: bool) -> serde_json::Value {
    json!({
        "question": "Which format?",
        "header": "Format",
        "multiSelect": multi,
        "options": [
            { "label": "JSON", "description": "as the rest" },
            { "label": "CSV" }
        ]
    })
}

fn answers(pairs: &[(&str, &str)]) -> Option<Effect> {
    decided(Decision::Answer {
        answers: pairs
            .iter()
            .map(|(q, a)| ((*q).to_owned(), (*a).to_owned()))
            .collect(),
    })
}

#[test]
fn one_choice_answers() {
    let mut app = opened(app_with(question(json!([asking(false)]))));
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Down);
    assert_eq!(sent(&mut app), answers(&[("Which format?", "CSV")]));
}

#[test]
fn several_choices_are_ticked_then_sent() {
    let mut app = opened(app_with(question(json!([asking(true)]))));
    // An arrow ticks nothing: nothing is sent.
    key(&mut app, KeyCode::Down);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(!app.can_undo());
    keys(&mut app, " j ");
    assert_eq!(sent(&mut app), answers(&[("Which format?", "JSON, CSV")]));
}

#[test]
fn another_answer_is_typed_and_asks_for_more_time() {
    let mut app = opened(app_with(question(json!([asking(false)]))));
    let extend = || Some(Effect::Call(Call::Extend("d1".to_owned())));
    assert_eq!(keys(&mut app, "i"), extend());
    assert_eq!(keys(&mut app, "XML, yaq"), None);
    app.now += 30_000;
    assert_eq!(keys(&mut app, "!"), extend());
    assert!(screen(&mut app).contains("XML, yaq!▏"));
    assert_eq!(sent(&mut app), answers(&[("Which format?", "XML, yaq!")]));
}

#[test]
fn a_question_of_no_listed_agent_waits_in_messages() {
    let mut snapshot = question(json!([asking(false)]));
    snapshot.decisions[0].id = "msg:1".to_owned();
    snapshot.decisions[0].session_id = "ask:1".to_owned();
    snapshot.decisions[0].asked_by = Some("reviewer".to_owned());
    snapshot.decisions[0].expires_at = 0;
    let mut app = app_with(snapshot);
    keys(&mut app, "M");
    app.come_to(Some("ask:1".to_owned()));
    let shown = screen(&mut app);
    assert!(shown.contains("reviewer"), "{shown}");
    app.now += READ_MS;
    // It has no terminal to leave it to.
    assert_eq!(keys(&mut app, "t"), None);
    assert!(!screen(&mut app).contains("in its own terminal"));
    app.now += 60_000;
    keys(&mut app, "1");
    assert!(matches!(
        sent(&mut app),
        Some(Effect::Call(Call::Decide(id, _))) if id == "msg:1"
    ));
}

pub(crate) fn work() -> WorkView {
    WorkView {
        session_id: "docs-api".to_owned(),
        branch: Some("docs/orders".to_owned()),
        base: Some("main".to_owned()),
        tip: Some("b07d3e81c2".to_owned()),
        summary: "The orders endpoints are documented.".to_owned(),
        files: vec![ChangedFile {
            path: "docs/orders.md".to_owned(),
            status: "A".to_owned(),
            insertions: 40,
            deletions: 0,
        }],
        tests: "no test run seen".to_owned(),
        risk: Some(Risk {
            level: "low".to_owned(),
            reasons: vec!["documentation only".to_owned()],
            computed: "low".to_owned(),
            overridden: false,
        }),
        review: ReviewView {
            status: "done".to_owned(),
            model: Some("haiku".to_owned()),
            findings: vec![Finding {
                file: "docs/orders.md".to_owned(),
                line: Some(12),
                severity: Some("minor".to_owned()),
                summary: "a link is broken".to_owned(),
            }],
            message: None,
        },
        pull_request: Some(12),
        mergeable: true,
        ..WorkView::default()
    }
}

/// The work screen at 80x24, as the Rex journey sees it.
fn screen_80x24(app: &mut App) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 80, 24));
    draw(app, &mut buffer);
    (0..24)
        .map(|y| {
            let line: String = (0..80).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The work of a finished agent whose summary has `extra` more lines.
fn long_work(extra: usize) -> App {
    let mut app = app();
    app.selected = Some("docs-api".to_owned());
    keys(&mut app, "o");
    let mut long = work();
    long.review.findings.clear();
    long.summary = (0..6 + extra)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    long.commits = vec!["feat: add the first line".to_owned()];
    app.reply(Reply::Work(Box::new(long)));
    screen_80x24(&mut app);
    app
}

fn commit_under_its_title(shown: &str) -> bool {
    shown
        .split_once("COMMITS")
        .is_some_and(|(_, below)| below.contains("feat: add the first line"))
}

/// Why the journey rex-paths failed on 669ed78 ("11 more lines"): its old loop
/// pressed `j` five at a time and stopped on the title COMMITS, which can sit on
/// the last visible row with the commit one row below. `j` itself is exact:
/// scrolling one line at a time always brings the commit into view.
#[test]
fn j_brings_the_commits_into_view_for_any_summary_length() {
    let mut old_fails = Vec::new();
    for extra in 0..30 {
        // The old journey: batches of five, stop as soon as the title shows.
        let mut app = long_work(extra);
        for _ in 0..8 {
            if screen_80x24(&mut app).contains("COMMITS") {
                break;
            }
            for _ in 0..5 {
                keys(&mut app, "j");
            }
        }
        if !commit_under_its_title(&screen_80x24(&mut app)) {
            old_fails.push(extra);
        }
        // The fixed journey: one line at a time until the commit shows under its title.
        let mut app = long_work(extra);
        for _ in 0..40 {
            if commit_under_its_title(&screen_80x24(&mut app)) {
                break;
            }
            keys(&mut app, "j");
        }
        assert!(
            commit_under_its_title(&screen_80x24(&mut app)),
            "extra {extra}: {}",
            screen_80x24(&mut app)
        );
    }
    assert!(!old_fails.is_empty(), "the old loop never failed");
    eprintln!("old loop fails for extra = {old_fails:?}");
}

fn reading() -> App {
    let mut app = app();
    app.selected = Some("docs-api".to_owned());
    assert_eq!(
        keys(&mut app, "o"),
        Some(Effect::Call(Call::Work("docs-api".to_owned())))
    );
    app.reply(Reply::Work(Box::new(work())));
    screen(&mut app);
    app
}

/// `m` asks for a read made now; the confirmation is built from its reply.
fn confirm(app: &mut App, fresh: WorkView) {
    assert_eq!(
        keys(app, "m"),
        Some(Effect::Call(Call::MergeRead("docs-api".to_owned())))
    );
    app.reply(Reply::MergeWork(Box::new(fresh)));
}

fn guessed_again() -> WorkView {
    let mut guessed = work();
    guessed.base_source = Some("guess".to_owned());
    guessed
}

#[test]
fn a_guessed_base_is_said_on_the_work_and_on_the_merge_confirmation() {
    let mut app = reading();
    let mut guessed = work();
    guessed.base_source = Some("guess".to_owned());
    app.reply(Reply::Work(Box::new(guessed)));
    assert!(screen(&mut app).contains("main (guess)"));
    confirm(&mut app, guessed_again());
    insta::assert_snapshot!("merge_guess_100x30", screen(&mut app));
}

/// The work with what volee says of its proof.
fn proven(key: &str, says: &str) -> WorkView {
    let mut work = work();
    work.proof = Some(volee_proto::act::ProofView {
        key: key.to_owned(),
        says: says.to_owned(),
    });
    work
}

#[test]
fn the_proof_is_said_on_the_work_and_before_the_merge_key() {
    let tested = "tested on this result: `just check` passed on exactly these files";
    let changed =
        "changed since the test: `just check` passed, and 2 files differ from what it ran on";
    let mut app = reading();
    // A daemon that does not say: nothing is drawn of it.
    assert!(!screen(&mut app).contains("PROOF"));
    app.reply(Reply::Work(Box::new(proven("tested", tested))));
    let shown = screen(&mut app);
    assert!(
        shown.contains("PROOF · seen, never run by volee"),
        "{shown}"
    );
    assert!(shown.contains(tested), "{shown}");
    insta::assert_snapshot!("work_proof_100x30", shown);
    // The read of `m` is a new one: what it says is what the window shows.
    confirm(&mut app, proven("changed", changed));
    let asked = screen(&mut app);
    assert!(asked.contains("changed since the test"), "{asked}");
    assert!(asked.contains("y merge"), "{asked}");
    insta::assert_snapshot!("merge_proof_100x30", asked);
    // It forbids nothing: `y` merges.
    assert!(matches!(yes(&mut app), Some(Effect::Call(Call::Merge(..)))));
}

#[test]
fn finished_work_is_read_then_merged_at_the_tip_that_was_read() {
    let mut app = reading();
    insta::assert_snapshot!("work_100x30", screen(&mut app));
    confirm(&mut app, work());
    insta::assert_snapshot!("merge_100x30", screen(&mut app));
    // Only `y` merges.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert_eq!(
        yes(&mut app),
        Some(Effect::Call(Call::Merge(
            "docs-api".to_owned(),
            "b07d3e81c2".to_owned(),
            Some("main".to_owned())
        )))
    );
    // What it says comes back to the screen, and the work is read again.
    let again = app.reply(Reply::Acted {
        title: "merge",
        acted: Acted {
            ok: false,
            message: "Not merged, nothing changed: checks fail".to_owned(),
        },
    });
    assert_eq!(again, Some(Effect::Call(Call::Work("docs-api".to_owned()))));
    assert!(screen(&mut app).contains("checks fail"));
}

#[test]
fn merge_from_the_list_reads_the_work_first() {
    let mut app = app();
    app.selected = Some("docs-api".to_owned());
    assert_eq!(
        keys(&mut app, "m"),
        Some(Effect::Call(Call::Work("docs-api".to_owned())))
    );
}

#[test]
fn the_first_m_on_a_line_says_it_reads_the_work_first() {
    let mut app = app();
    app.selected = Some("docs-api".to_owned());
    keys(&mut app, "m");
    assert!(
        app.note
            .as_deref()
            .is_some_and(|note| note.contains("press m again"))
    );
}

#[test]
fn m_on_the_work_screen_asks_at_once_even_before_the_work_arrived() {
    let mut app = app();
    app.selected = Some("docs-api".to_owned());
    keys(&mut app, "o");
    // The read of `o` is still on its way: `m` is not lost, and the window
    // says it is working.
    assert_eq!(
        keys(&mut app, "m"),
        Some(Effect::Call(Call::MergeRead("docs-api".to_owned())))
    );
    assert!(app.act.busy.is_some());
    app.reply(Reply::MergeWork(Box::new(work())));
    assert!(app.act.busy.is_none());
    assert!(matches!(app.act.mode, Mode::Merge { .. }));
}

#[test]
fn m_on_the_open_work_says_it_is_reading_until_the_confirmation_opens() {
    let mut app = reading();
    assert_eq!(
        keys(&mut app, "m"),
        Some(Effect::Call(Call::MergeRead("docs-api".to_owned())))
    );
    assert!(app.act.busy.is_some());
}

#[test]
fn a_fix_request_is_typed_and_sent() {
    let mut app = reading();
    keys(&mut app, "ffix the link");
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        Some(Effect::Call(Call::Fix(
            "docs-api".to_owned(),
            "fix the link".to_owned()
        )))
    );
}

#[test]
fn the_diff_and_the_editors_are_asked_for() {
    let mut app = reading();
    // On finished work `d` opens the review window; their own tool is on `D` there.
    assert!(matches!(
        keys(&mut app, "d"),
        Some(Effect::Call(Call::ChangeTree(_)))
    ));
    assert_eq!(app.overlay, Some(Overlay::Review));
    app.review.tool = true;
    assert!(matches!(
        keys(&mut app, "D"),
        Some(Effect::Open(Open::Diff { base, branch: Some(branch), .. }))
            if base == "main" && branch == "docs/orders"
    ));
    keys(&mut app, "q");
    assert_eq!(app.overlay, None);
    app.act.settings.editors = vec![volee_proto::act::EditorInfo {
        name: "nvim".to_owned(),
        run_in: volee_proto::act::RunIn::Pane,
    }];
    // On the work screen `e` opens the file, at the line the review named.
    assert!(matches!(
        keys(&mut app, "e"),
        Some(Effect::Open(Open::Editor(p)))
            if p.file.as_deref() == Some("docs/orders.md") && p.line == 12
    ));
}

#[test]
fn a_worktree_goes_only_with_proof_and_a_yes() {
    let mut app = app();
    keys(&mut app, "W");
    let row = |branch: &str, kept: Option<&str>| WorktreeRow {
        repo: "/w/shop".into(),
        repo_name: "shop".to_owned(),
        path: format!("/w/shop-{branch}").into(),
        branch: Some(branch.to_owned()),
        base: Some("main".to_owned()),
        delivered: kept.is_none().then(|| "merged into main".to_owned()),
        kept_because: kept.map(str::to_owned),
        ..WorktreeRow::default()
    };
    app.reply(Reply::Worktrees(WorktreeList {
        rows: vec![row("busy", Some("uncommitted changes")), row("done", None)],
        errors: vec![],
        reading: false,
        silent: vec![],
    }));
    screen(&mut app);
    // Refused, and read again: the reason may be gone the next time.
    assert_eq!(keys(&mut app, "c"), Some(Effect::Call(Call::Worktrees)));
    let shown = screen(&mut app);
    assert!(shown.contains("Not removed: uncommitted changes."));
    assert!(!shown.contains("c remove"), "not offered: {shown}");
    // Files git ignores: said, with what to do, and nothing is removed.
    let mut lab = row(
        "lab",
        Some("it holds files git ignores: lab/ (3 files, 6.1 KB)"),
    );
    lab.holds_ignored = true;
    app.act.worktrees.rows.push(lab);
    keys(&mut app, "jj");
    assert_eq!(keys(&mut app, "c"), None);
    let shown = screen(&mut app);
    // Too long for the bottom line: a window has it whole.
    let words = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words.contains("lab/ (3 files, 6.1 KB)") && words.contains("press c again"));
    key(&mut app, KeyCode::Esc);
    app.act.worktrees.rows.pop();
    // The one that took its place is under the cursor.
    keys(&mut app, "c");
    insta::assert_snapshot!("tidy_100x30", screen(&mut app));
    assert_eq!(
        yes(&mut app),
        Some(Effect::Call(Call::Tidy(
            "/w/shop".into(),
            "/w/shop-done".into(),
            false
        )))
    );
}

#[test]
fn a_worktree_that_only_lacks_a_proof_can_be_set_aside() {
    let mut app = app();
    keys(&mut app, "W");
    let row = |branch: &str, only: bool| WorktreeRow {
        repo: "/w/shop".into(),
        repo_name: "shop".to_owned(),
        path: format!("/w/shop-{branch}").into(),
        branch: Some(branch.to_owned()),
        kept_because: Some("no proof that its work landed".to_owned()),
        unproven_only: only,
        ..WorktreeRow::default()
    };
    let list = |rows| {
        Reply::Worktrees(WorktreeList {
            rows,
            ..WorktreeList::default()
        })
    };
    app.reply(list(vec![row("left", true)]));
    assert!(screen(&mut app).contains("s set aside"));
    let look = volee_proto::act::SetAside {
        path: "/w/shop-left".into(),
        ..volee_proto::act::SetAside::default()
    };
    assert_eq!(keys(&mut app, "s"), Some(Effect::Call(Call::Aside(look))));
    app.reply(Reply::Aside(volee_proto::act::Aside {
        message: "Kept: sleep (pid 7) runs in it".to_owned(),
        ..volee_proto::act::Aside::default()
    }));
    assert!(screen(&mut app).contains("sleep (pid 7) runs in it"));
    key(&mut app, KeyCode::Esc);
    // Work of an open mission: the daemon says whether it goes with it.
    let of = WorktreeRow {
        mission: Some("refunds".to_owned()),
        ..row("left", true)
    };
    app.reply(list(vec![of]));
    assert!(matches!(
        keys(&mut app, "s"),
        Some(Effect::Call(Call::Aside(_)))
    ));
    let unread = WorktreeRow {
        unread: true,
        ..row("left", true)
    };
    let cases = [
        (row("left", false), "no proof that its work landed"),
        (unread, "still being read"),
    ];
    for (row, why) in cases {
        app.reply(list(vec![row]));
        assert!(!screen(&mut app).contains("s set aside"), "{why}");
        assert_eq!(keys(&mut app, "s"), None);
        let shown = screen(&mut app);
        assert!(shown.contains(why), "{why}\n{shown}");
    }
}

#[test]
fn the_request_windows() {
    let mut app = app();
    keys(&mut app, "o");
    insta::assert_snapshot!("permission_100x30", screen(&mut app));
    let mut app = app_with(question(json!([asking(true)])));
    keys(&mut app, "o");
    insta::assert_snapshot!("question_100x30", screen(&mut app));
    let mut app = app_with(snapshot());
    keys(&mut app, "M");
    insta::assert_snapshot!("messages_100x30", screen(&mut app));
}

#[test]
fn the_cursor_of_to_review_takes_the_place_of_a_line_that_left() {
    let mut snapshot = snapshot();
    // A second finished work, so that one is left when the first is merged.
    let docs = snapshot.agents.iter().find(|a| a.finished).unwrap();
    let changes = docs.changes;
    let other = snapshot
        .agents
        .iter_mut()
        .find(|a| a.session_id == "try-ratatui");
    let other = other.unwrap();
    (other.finished, other.changes) = (true, changes);
    let mut app = app_with(snapshot.clone());
    keys(&mut app, "R");
    let before = app.requests();
    assert!(before.len() > 1, "{before:?}");
    assert_eq!(app.selected.as_ref(), before.first());
    let merged = before.first().unwrap().clone();
    let at = 0;
    // Its work is read, then merged from the card: the card stays.
    screen(&mut app);
    app.now += READ_MS;
    keys(&mut app, "m");
    assert!(matches!(app.act.mode, Mode::Work(_)));
    for agent in &mut snapshot.agents {
        if agent.session_id == merged {
            agent.finished = false;
        }
    }
    app.take(snapshot);
    assert_eq!(app.selected.as_ref(), Some(&merged), "the card is open");
    key(&mut app, KeyCode::Esc);
    let after = app.requests();
    assert!(!after.contains(&merged));
    assert_eq!(app.selected.as_ref(), after.get(at.min(after.len() - 1)));
    assert!(screen(&mut app).contains('▌'), "a line is highlighted");
}

#[test]
fn a_line_that_leaves_while_nothing_is_open_hands_over_the_cursor_at_once() {
    let mut snapshot = snapshot();
    let mut app = app_with(snapshot.clone());
    keys(&mut app, "M");
    let before = app.messages();
    // Its session is gone altogether, not only off the list.
    let gone = before[0].clone();
    assert_eq!(app.selected.as_ref(), Some(&gone));
    snapshot.agents.retain(|a| a.session_id != gone);
    snapshot.decisions.retain(|d| d.session_id != gone);
    app.take(snapshot);
    assert_eq!(app.selected.as_ref(), app.messages().first());
}

pub(crate) fn worktree_row(name: &str) -> WorktreeRow {
    WorktreeRow {
        repo: "/w/shop".into(),
        repo_name: "shop".to_owned(),
        path: format!("/w/shop-{name}").into(),
        branch: Some(name.to_owned()),
        base: Some("main".to_owned()),
        delivered: Some("merged into main".to_owned()),
        ..WorktreeRow::default()
    }
}

fn worktree_list(names: &[&str]) -> Reply {
    Reply::Worktrees(WorktreeList {
        rows: names.iter().map(|name| worktree_row(name)).collect(),
        errors: vec![],
        reading: false,
        silent: vec![],
    })
}

#[test]
fn worktrees_are_read_again_only_when_an_agent_in_one_moves() {
    let read = Some(Effect::Call(Call::Worktrees));
    let mut snapshot = snapshot();
    let mut app = app_with(snapshot.clone());
    assert_eq!(keys(&mut app, "W"), read);
    app.reply(worktree_list(&["done"]));
    assert_eq!(app.refresh(), None, "no timer reads them");

    // What an agent is doing changes no row.
    snapshot.agents[0].doing = Some("Read the readme".to_owned());
    assert_eq!(app.take(snapshot.clone()), None);
    // Its end does.
    snapshot.agents[0].alive = false;
    assert_eq!(app.take(snapshot.clone()), read);
    // While that read runs, another change waits for its answer.
    snapshot.agents[0].branch = Some("elsewhere".to_owned());
    assert_eq!(app.take(snapshot.clone()), None);
    assert_eq!(app.reply(worktree_list(&["done"])), read);
    assert_eq!(app.reply(worktree_list(&["done"])), None);

    // Elsewhere, nothing is read: entering the view reads.
    keys(&mut app, "W");
    snapshot.agents[0].alive = true;
    assert_eq!(app.take(snapshot), None);
}

#[test]
fn a_removal_says_it_works_and_the_row_leaves_when_it_is_done() {
    let mut app = app();
    keys(&mut app, "W");
    app.reply(worktree_list(&["first", "done", "next"]));
    screen(&mut app);
    keys(&mut app, "jc");
    assert!(yes(&mut app).is_some());
    insta::assert_snapshot!("tidy_working_100x30", screen(&mut app));
    assert_eq!(keys(&mut app, "c"), None, "one removal at a time");
    app.reply(Reply::Acted {
        title: "tidy",
        acted: Acted {
            ok: true,
            message: "Removed; the branch done is kept".to_owned(),
        },
    });
    key(&mut app, KeyCode::Esc);
    let shown = screen(&mut app);
    assert!(!shown.contains("done"), "{shown}");
    // The line that took its place has the cursor, not the top of the list.
    assert!(!shown.contains("working…"), "{shown}");
    assert_eq!(app.worktree().unwrap().branch.as_deref(), Some("next"));
}

#[test]
fn a_refused_removal_keeps_the_row() {
    let mut app = app();
    keys(&mut app, "W");
    app.reply(worktree_list(&["done"]));
    screen(&mut app);
    keys(&mut app, "cy");
    app.reply(Reply::Acted {
        title: "tidy",
        acted: Acted {
            ok: false,
            message: "Kept: locked".to_owned(),
        },
    });
    key(&mut app, KeyCode::Esc);
    let shown = screen(&mut app);
    assert!(shown.contains("can go: merged into main"), "{shown}");
}

#[test]
fn cancelling_a_removal_leaves_the_cursor_on_its_row() {
    let mut app = app();
    keys(&mut app, "W");
    app.reply(worktree_list(&["first", "done"]));
    screen(&mut app);
    keys(&mut app, "jc");
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.worktree().unwrap().branch.as_deref(), Some("done"));
}

#[test]
fn ending_an_agent_is_looked_up_then_confirmed() {
    let mut app = app();
    let session = app.selected.clone().unwrap();
    assert_eq!(
        keys(&mut app, " ak"),
        Some(Effect::CheckEnd(session.clone()))
    );
    let target = EndTarget::Pane {
        multiplexer: "Rex",
        pid: 4242,
    };
    app.can_end(session.clone(), Ok(target.clone()));
    insta::assert_snapshot!("end_100x30", screen(&mut app));
    // A `y` on its way for the permission under the cursor ends nothing.
    assert_eq!(keys(&mut app, "y"), None);
    // `esc` keeps it running; `y` ends it.
    assert_eq!(key(&mut app, KeyCode::Esc), None);
    assert_eq!(app.act.mode, Mode::None);
    keys(&mut app, " ak");
    app.can_end(session.clone(), Ok(target.clone()));
    assert_eq!(yes(&mut app), Some(Effect::End(session, target)));
}

#[test]
fn an_agent_that_cannot_be_ended_says_why() {
    let mut app = app();
    let session = app.selected.clone().unwrap();
    keys(&mut app, " ak");
    app.can_end(session, Err("no pane for sure.".to_owned()));
    let shown = screen(&mut app);
    assert!(
        shown.contains("Not ended, nothing changed: no pane for sure."),
        "{shown}"
    );
    // An answer for what is no longer selected opens nothing.
    key(&mut app, KeyCode::Esc);
    keys(&mut app, " ak");
    app.can_end("someone-else".to_owned(), Err("late".to_owned()));
    assert!(!screen(&mut app).contains("late"));
}

#[test]
fn an_older_read_of_the_work_never_replaces_a_newer_one() {
    let mut app = reading();
    let mut newer = work();
    newer.tip = Some("c0ffee0002".to_owned());
    newer.commits.push("c0ffee0 second".to_owned());
    newer.read_at = 2_000;
    app.reply(Reply::Work(Box::new(newer)));
    // The reply of a read begun earlier arrives late.
    let mut older = work();
    older.read_at = 1_000;
    app.reply(Reply::Work(Box::new(older)));
    // The agent commits again and finishes; the screen still holds the old
    // read when `m` is pressed, so the confirmation must come from a fresh one.
    let mut fresh = work();
    fresh.tip = Some("c0ffee0003".to_owned());
    fresh.read_at = 3_000;
    confirm(&mut app, fresh);
    assert_eq!(
        yes(&mut app),
        Some(Effect::Call(Call::Merge(
            "docs-api".to_owned(),
            "c0ffee0003".to_owned(),
            Some("main".to_owned())
        )))
    );
}

#[test]
fn the_merge_confirmation_names_the_tip_read_at_m_not_the_one_on_screen() {
    // Work read, new commit, finish event, list refreshed, then `m`.
    let mut app = reading();
    assert_eq!(
        app.refresh(),
        Some(Effect::Call(Call::Work("docs-api".to_owned())))
    );
    // No reply to that refresh has come back: the screen holds the first tip.
    let mut fresh = work();
    fresh.tip = Some("deadbeef02".to_owned());
    fresh.read_at = 9_000;
    confirm(&mut app, fresh);
    assert_eq!(
        yes(&mut app),
        Some(Effect::Call(Call::Merge(
            "docs-api".to_owned(),
            "deadbeef02".to_owned(),
            Some("main".to_owned())
        )))
    );
}

/// `R` is To review from every screen: an open work gives it its place.
#[test]
fn r_leaves_an_open_work_for_to_review() {
    let mut app = reading();
    assert!(matches!(app.act.mode, Mode::Work(_)));
    // It reads what the work under the cursor is, and sends nothing.
    let read = keys(&mut app, "R");
    assert!(
        matches!(read, Some(Effect::Call(Call::Summary(_)))),
        "{read:?}"
    );
    assert!(app.drawn(crate::drawer::Drawer::ToReview));
    assert!(matches!(app.act.mode, Mode::None));
}

/// `K` never asks for the level the rules already gave: it would change nothing,
/// and the key would seem dead. It was `R` until 0.33.0, which is To review now.
#[test]
fn k_moves_the_risk_up_from_what_is_shown() {
    let mut app = reading();
    assert_eq!(
        keys(&mut app, "K"),
        Some(Effect::Call(Call::Risk(
            "docs-api".to_owned(),
            Some("medium".to_owned())
        )))
    );
    let mut raised = work();
    raised.risk = Some(Risk {
        level: "high".to_owned(),
        reasons: vec!["set by you (the rules said low)".to_owned()],
        computed: "low".to_owned(),
        overridden: true,
    });
    app.reply(Reply::Work(Box::new(raised)));
    assert_eq!(
        keys(&mut app, "K"),
        Some(Effect::Call(Call::Risk("docs-api".to_owned(), None)))
    );
}

/// Each of its keys does one thing there, `R` too, whatever `R` is elsewhere.
#[test]
fn finished_work_keeps_its_keys_and_n_leaves_it_for_the_next_one() {
    let opened = || {
        let mut app = reading();
        app.now += 2 * GUARD_MS;
        app
    };
    let id = || "docs-api".to_owned();
    let calls = |typed: &str| keys(&mut opened(), typed);
    // `d` reads the change in the review window, which asks for its tree.
    assert!(matches!(
        calls("d"),
        Some(Effect::Call(Call::ChangeTree(asked))) if asked.session_id == id()
    ));
    assert_eq!(calls("r"), Some(Effect::Call(Call::Review(id()))));
    assert_eq!(calls("m"), Some(Effect::Call(Call::MergeRead(id()))));
    let risk = Call::Risk(id(), Some("medium".to_owned()));
    assert_eq!(calls("K"), Some(Effect::Call(risk)));
    let mut app = opened();
    assert_eq!(keys(&mut app, "f"), None);
    assert!(matches!(app.act.mode, Mode::Fix { .. }));
    for typed in ["y", "a", "t"] {
        let mut app = opened();
        assert_eq!(keys(&mut app, typed), None, "{typed}");
        assert!(matches!(app.act.mode, Mode::Work(_)), "{typed}");
    }
    let mut app = opened();
    keys(&mut app, "n");
    assert_eq!(app.act.mode, Mode::None);
    assert!(app.drawn(crate::drawer::Drawer::Messages));
}

#[test]
fn n_neither_merges_nor_leaves_the_merge() {
    let mut app = reading();
    app.reply(Reply::MergeWork(Box::new(work())));
    screen(&mut app);
    let asks = app.act.mode.clone();
    assert!(matches!(asks, Mode::Merge { .. }));
    app.now += 2 * GUARD_MS;
    assert_eq!(keys(&mut app, "n"), None);
    assert_eq!(app.act.mode, asks);
    key(&mut app, KeyCode::Esc);
    assert!(matches!(app.act.mode, Mode::Work(_)));
}

#[test]
fn z_ignores_a_project_only_after_a_yes_and_the_projects_window_takes_it_back() {
    use volee_proto::act::{ProjectList, ProjectRow};
    let mut app = app();
    key(&mut app, KeyCode::Esc);
    // Nothing is sent by the key alone: a line names the project.
    assert_eq!(keys(&mut app, "Z"), None);
    let window = screen(&mut app);
    assert!(window.contains("ignore the project"), "{window}");
    assert!(
        window.contains("are hidden and their events are ignored"),
        "{window}"
    );
    insta::assert_snapshot!("ignore_100x30", window);
    // Another key than y sends nothing, and `n` is no answer.
    assert_eq!(keys(&mut app, "n"), None);
    assert!(screen(&mut app).contains("ignore the project"));
    assert_eq!(key(&mut app, KeyCode::Esc), None);
    assert!(!screen(&mut app).contains("ignore the project"));
    keys(&mut app, "Z");
    let sent = yes(&mut app);
    assert!(
        matches!(sent, Some(Effect::Call(Call::Ignore(_)))),
        "{sent:?}"
    );

    // The projects window.
    assert_eq!(keys(&mut app, "P"), Some(Effect::Call(Call::Projects)));
    app.reply(Reply::Projects(ProjectList {
        projects: vec![
            ProjectRow {
                path: "/w/trial".into(),
                name: "trial".to_owned(),
                ignored: true,
                reason: Some("a trial".to_owned()),
                sessions: 0,
            },
            ProjectRow {
                path: "/w/shop".into(),
                name: "shop".to_owned(),
                ignored: false,
                reason: None,
                sessions: 2,
            },
        ],
    }));
    insta::assert_snapshot!("projects_100x30", screen(&mut app));
    // z takes back an ignored row, and nothing else.
    assert_eq!(
        keys(&mut app, "z"),
        Some(Effect::Call(Call::Restore("/w/trial".into())))
    );
    keys(&mut app, "j");
    assert_eq!(keys(&mut app, "z"), None);
    // Z on a listed project asks, and comes back to the window.
    assert_eq!(keys(&mut app, "Z"), None);
    assert!(screen(&mut app).contains("ignore the project shop?"));
    assert_eq!(
        yes(&mut app),
        Some(Effect::Call(Call::Ignore("/w/shop".into())))
    );
    assert!(screen(&mut app).contains("projects"));
}

#[test]
fn a_long_project_moves_no_column_and_one_session_is_said_as_one() {
    use volee_proto::act::{ProjectList, ProjectRow};
    let mut app = app();
    key(&mut app, KeyCode::Esc);
    keys(&mut app, "P");
    let row = |name: &str, sessions| ProjectRow {
        path: format!("/w/{name}").into(),
        name: name.to_owned(),
        ignored: false,
        reason: None,
        sessions,
    };
    app.reply(Reply::Projects(ProjectList {
        projects: vec![row("shop", 1), row("a-project-with-a-long-name", 2)],
    }));
    let window = screen(&mut app);
    let column = |words: &str| {
        let mut lines = window.lines();
        let before = lines.find_map(|line| Some(line.split_once(words)?.0));
        before.unwrap_or_else(|| panic!("{window}")).chars().count()
    };
    assert_eq!(column("1 session "), column("2 sessions "), "{window}");
}

#[test]
fn the_projects_window_says_an_ignored_folder_takes_the_projects_under_it() {
    use volee_proto::act::{ProjectList, ProjectRow};
    let mut app = app();
    key(&mut app, KeyCode::Esc);
    assert_eq!(keys(&mut app, "P"), Some(Effect::Call(Call::Projects)));
    let row = |path: &str, name: &str, ignored: bool| ProjectRow {
        path: path.into(),
        name: name.to_owned(),
        ignored,
        reason: ignored.then(|| "test folder".to_owned()),
        sessions: 0,
    };
    app.reply(Reply::Projects(ProjectList {
        projects: vec![
            row("/w/sandbox", "sandbox", true),
            row("/w/sandbox/alpha", "alpha", true),
            row("/w/trial", "trial", true),
        ],
    }));
    let window = screen(&mut app);
    assert!(
        window.contains("sandbox/ and every project under it (1 known)"),
        "{window}"
    );
    assert!(!window.contains("trial/ and every"), "{window}");
    insta::assert_snapshot!("projects_folder_100x30", window);
}

#[test]
fn the_open_work_is_read_again_when_its_agent_moves_and_not_too_often() {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(snapshot());
    app.act.mode = Mode::Work("docs-api".to_owned());
    app.take(app.snapshot.clone());
    assert_eq!(app.next_work(), None, "nothing moved");
    let moves = |app: &mut App, session: &str| {
        let mut next = app.snapshot.clone();
        for agent in &mut next.agents {
            if agent.session_id == session {
                agent.finished = !agent.finished;
            }
        }
        app.take(next);
    };
    moves(&mut app, "web-checkout");
    assert_eq!(app.next_work(), None, "another agent");
    let read = Some(Effect::Call(Call::Work("docs-api".to_owned())));
    moves(&mut app, "docs-api");
    assert_eq!(app.next_work(), read);
    assert_eq!(app.next_work(), None);
    app.now += WORK_PACE_MS - 1;
    moves(&mut app, "docs-api");
    assert_eq!(app.next_work(), None, "too soon");
    assert_eq!(app.pace_ms(), Some(1000), "the screen wakes for it");
    app.now += 1;
    assert_eq!(app.next_work(), read);
}

#[test]
fn the_worktrees_show_themselves_while_they_are_read() {
    let step = |rows: Vec<WorktreeRow>, reading| {
        Reply::Worktrees(WorktreeList {
            rows,
            reading,
            ..WorktreeList::default()
        })
    };
    let mut app = app();
    keys(&mut app, "W");
    app.reply(step(Vec::new(), true));
    assert!(screen(&mut app).contains("reading the worktrees…"));
    let named = |name: &str| WorktreeRow {
        delivered: None,
        kept_because: Some("it is still being read".to_owned()),
        unread: true,
        ..worktree_row(name)
    };
    let half = WorktreeRow {
        unread: true,
        ..worktree_row("half")
    };
    app.reply(step(
        vec![worktree_row("read"), half.clone(), named("named")],
        true,
    ));
    insta::assert_snapshot!("worktrees_reading_100x30", screen(&mut app));
    // A row nothing was read of is not removed, and is not asked for twice.
    keys(&mut app, "jj");
    assert_eq!(keys(&mut app, "c"), None);
    let shown = screen(&mut app);
    assert!(shown.contains("Not removed: it is still being read."));

    // The cursor stays on its worktree. The key asked for another reading.
    let read = ["read", "half", "named"].map(worktree_row).to_vec();
    let again = Some(Effect::Call(Call::Worktrees));
    assert_eq!(app.reply(step(read.clone(), false)), again);
    let weigh = Some(Effect::Call(Call::Disk));
    assert_eq!(
        app.reply(step(read, false)),
        weigh,
        "weighed once the list is read"
    );
    let shown = screen(&mut app);
    assert!(shown.contains("3 worktrees · 3 can go "), "{shown}");
    assert!(shown.contains("▸ named"), "{shown}");
}

/// Rows of a mission, of nobody any more, and the main checkout.
fn grouped() -> Reply {
    let of = |name: &str, mission: Option<&str>| WorktreeRow {
        mission: mission.map(str::to_owned),
        ..worktree_row(name)
    };
    let kept = |row: WorktreeRow, why: &str| WorktreeRow {
        delivered: None,
        kept_because: Some(why.to_owned()),
        ..row
    };
    let proof = "held by pull request #9, merged into main";
    let main = WorktreeRow {
        main: true,
        ..kept(worktree_row("main"), "the main checkout")
    };
    let noted = WorktreeRow {
        if_agreed: Some(proof.to_owned()),
        ..kept(
            of("before-records", None),
            "held by pull request #9, merged into main, but volee did not note that it made this \
             worktree: only the person removes it",
        )
    };
    Reply::Worktrees(WorktreeList {
        rows: vec![
            main,
            of("done", Some("checkout")),
            kept(
                of("writing", Some("checkout")),
                "no proof that its work landed",
            ),
            of("last-year", None),
            noted,
            kept(of("lost", None), "uncommitted changes"),
        ],
        ..WorktreeList::default()
    })
}

#[test]
fn worktrees_are_grouped_by_mission_and_the_old_ones_are_folded() {
    let mut app = app();
    keys(&mut app, "W");
    app.reply(grouped());
    insta::assert_snapshot!("worktrees_grouped_100x30", screen(&mut app));
    assert_eq!(app.worktree().unwrap().branch.as_deref(), Some("done"));
    // The fold is a line of its own: no key of a worktree acts on it.
    keys(&mut app, "jj");
    assert!(app.worktree().is_none());
    assert_eq!(keys(&mut app, "c"), None);
    assert!(screen(&mut app).contains("No worktree is selected"));
    key(&mut app, KeyCode::Right);
    assert_eq!(app.worktree().unwrap().branch.as_deref(), Some("last-year"));
    keys(&mut app, "j");
    insta::assert_snapshot!("worktrees_unfolded_100x30", screen(&mut app));
    // One volee did not note: asked for in as many words.
    keys(&mut app, "c");
    let shown = screen(&mut app);
    assert!(shown.contains("volee did not note"), "{shown}");
    let call = |name: &str, agreed| {
        let path = format!("/w/shop-{name}").into();
        Some(Effect::Call(Call::Tidy("/w/shop".into(), path, agreed)))
    };
    assert_eq!(yes(&mut app), call("before-records", true));
    app.act.removing = None;
    // Read again: the cursor stays, and folded, it goes to the fold.
    app.reply(grouped());
    let on = app.worktree().unwrap().branch.clone();
    assert_eq!(on.as_deref(), Some("before-records"));
    key(&mut app, KeyCode::Left);
    app.reply(grouped());
    assert!(app.worktree().is_none() && app.list_at() == 2);
}

#[test]
fn a_worktree_reached_by_a_link_is_with_the_mission_of_its_agent() {
    let mut app = app();
    let mut agents = app.snapshot.agents.iter();
    let at = agents.position(|a| a.alive && a.mission.is_some());
    let at = at.unwrap();
    // git says where the link leads, the agent the path it was started in.
    app.snapshot.agents[at].cwd = "/link/shop-linked".into();
    let mission = app.snapshot.agents[at].mission.clone().unwrap();
    let row = WorktreeRow {
        agents: vec![App::name(&app.snapshot.agents[at])],
        ..worktree_row("linked")
    };
    assert_eq!(app.group_of(&row), Group::Mission(mission));

    // Another agent of that name works for nobody: which one is in it?
    let mut twin = app.snapshot.agents[at].clone();
    twin.session_id = "twin".to_owned();
    twin.mission = None;
    app.snapshot.agents.push(twin);
    assert_eq!(app.group_of(&row), Group::Own);

    // Nobody volee lists has the name.
    let row = WorktreeRow {
        agents: vec!["somebody else".to_owned()],
        ..row
    };
    assert_eq!(app.group_of(&row), Group::Own);
}

#[test]
fn one_yes_removes_all_that_can_go_and_says_what_stayed() {
    let mut app = app();
    keys(&mut app, "W");
    app.reply(grouped());
    screen(&mut app);
    keys(&mut app, "C");
    insta::assert_snapshot!("tidy_all_100x30", screen(&mut app));
    let acted = |ok, message: &str| Reply::Acted {
        title: "tidy",
        acted: Acted {
            ok,
            message: message.to_owned(),
        },
    };
    let call = |name: &str, agreed| {
        let path = format!("/w/shop-{name}").into();
        Some(Effect::Call(Call::Tidy("/w/shop".into(), path, agreed)))
    };
    // One at a time, and only what the window named: never `writing`, `lost`
    // or the main checkout.
    assert_eq!(yes(&mut app), call("done", false));
    assert!(screen(&mut app).contains("removing 1 of 3"));
    keys(&mut app, "C");
    assert!(matches!(app.act.mode, Mode::None), "one yes at a time");
    let next = app.reply(acted(true, "Removed"));
    assert_eq!(next, call("last-year", false));
    let next = app.reply(acted(false, "Kept: uncommitted changes"));
    assert_eq!(next, call("before-records", true));
    let read = app.reply(acted(true, "Removed"));
    assert_eq!(read, Some(Effect::Call(Call::Worktrees)));
    let shown = screen(&mut app);
    for said in ["Removed 2 worktrees", "Kept 1", "last-year: uncommitted"] {
        assert!(shown.contains(said), "{said}: {shown}");
    }
    assert!(app.act.tidying.is_none());
}

#[test]
fn a_daemon_that_stops_answering_ends_the_removals() {
    let mut app = app();
    keys(&mut app, "W");
    app.reply(grouped());
    screen(&mut app);
    keys(&mut app, "C");
    yes(&mut app);
    app.reply(Reply::Failed("no answer".to_owned()));
    let shown = screen(&mut app);
    assert!(shown.contains("no answer") && shown.contains("2 not looked at"));
    assert!(app.act.tidying.is_none() && app.act.removing.is_none());
}
