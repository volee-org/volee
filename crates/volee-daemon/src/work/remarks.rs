//! `change.remarks`, `change.remark` and `change.send`: the remarks of the
//! person on a change (ADR 0086, point 5).
//!
//! A remark is written on a line, a file or the whole change, and is a
//! draft until it is sent: nothing leaves when one is written. Sending is
//! one fix request with every draft in it, numbered, by the way a fix
//! request already leaves (ADR 0013), and it is asked in two steps: the
//! daemon first says what would leave, word for word, and sends only when it
//! is given that same text back, which is the person's yes. A draft becomes
//! sent only once the request is delivered; one that could not be delivered
//! leaves them drafts.
//!
//! Only the person reads, writes and sends them: a draft is theirs, and the
//! request goes out in their name. An agent is refused, and so is a caller
//! volee cannot tell from one.
//!
//! They live in the file of the branch ([`super::kept`]), beside the marks.

use std::fmt::Write as _;
use std::sync::Arc;

use volee_core::change::{Anchor, Remark, Side};
use volee_proto::act::FixParams;
use volee_proto::change::{RemarkParams, Remarks, RemarksParams, SendParams, Sending};

use super::kept::{self, Found, Place};
use crate::acts::{caller_of, one_shown, services};
use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::review::Target;
use crate::server::Shared;
use crate::support::blocking;

/// The longest path a remark is kept for.
const MOST_PATH: usize = 4096;

/// The most of a line that is kept beside a remark on it, in characters:
/// enough to find the line again, and to show the agent which one it is.
const MOST_QUOTED: usize = 400;

/// Whether `caller` may read, write or send remarks: the person, and nobody
/// else.
pub(crate) fn may_remark(caller: &Caller) -> Result<(), String> {
    person_only(
        caller,
        "writes and sends remarks: they go out in their name",
    )
}

/// The branch a call is about, or why it has none.
async fn branch(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    session: &str,
) -> Result<Result<(Place, Target), String>, DaemonError> {
    let caller = caller_of(shared, peer, None).await.0;
    if let Err(why) = may_remark(&caller) {
        return Ok(Err(why));
    }
    let agent = one_shown(&services(shared)?.agents, session).await?;
    let Some(target) = Target::of(&agent) else {
        return Ok(Err(
            "this agent has no branch with a known base: there is no change to remark on"
                .to_owned(),
        ));
    };
    let Some(place) = super::marks::place(shared, &target) else {
        return Ok(Err(
            "volee has no state folder here (no database): a remark cannot be kept".to_owned(),
        ));
    };
    Ok(Ok((place, target)))
}

fn refused(why: impl Into<String>) -> Remarks {
    Remarks {
        ok: false,
        remarks: Vec::new(),
        note: Some(why.into()),
    }
}

fn not_sent(why: impl Into<String>) -> Sending {
    Sending {
        message: Some(why.into()),
        ..Sending::default()
    }
}

/// `change.remarks`.
pub(crate) async fn read(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: RemarksParams,
) -> Result<Remarks, DaemonError> {
    let (place, _) = match branch(shared, peer, &params.session_id).await? {
        Ok(found) => found,
        Err(why) => return Ok(refused(why)),
    };
    blocking(move || read_in(&place)).await
}

/// The remarks kept at `place`. A file that cannot be read is left where it
/// is and said: nothing is written here.
fn read_in(place: &Place) -> Remarks {
    match place.find() {
        (_, Found::Nothing) => Remarks {
            ok: true,
            ..Remarks::default()
        },
        (_, Found::Read(kept)) => Remarks {
            ok: true,
            remarks: kept.remarks(),
            note: None,
        },
        (file, Found::Unreadable(why)) => Remarks {
            ok: true,
            remarks: Vec::new(),
            note: Some(format!(
                "remarks not read: {} (kept as it is): {why}",
                file.display()
            )),
        },
    }
}

/// `change.remark`.
pub(crate) async fn write(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: RemarkParams,
) -> Result<Remarks, DaemonError> {
    let (place, target) = match branch(shared, peer, &params.session_id).await? {
        Ok(found) => found,
        Err(why) => return Ok(refused(why)),
    };
    let now = shared.now();
    blocking(move || write_in(&place, &target, &params, now)).await
}

/// What is kept of `anchor`: the same place, with no more of the line than
/// [`MOST_QUOTED`]. Or why it is no place of a change.
fn place_of(anchor: &Anchor) -> Result<Anchor, String> {
    let path_is_one = |path: &str| !path.is_empty() && path.len() <= MOST_PATH;
    match anchor {
        Anchor::Change => Ok(Anchor::Change),
        Anchor::File { path } if path_is_one(path) => Ok(anchor.clone()),
        Anchor::Line {
            path,
            side,
            line,
            last,
            quoted,
        } if path_is_one(path) => {
            if *line == 0 || last.is_some_and(|last| last < *line) {
                return Err("a remark is on a line from 1, and its last line follows it".to_owned());
            }
            if matches!(side, Side::Unknown) {
                return Err("a remark is on the old or on the new side of a file".to_owned());
            }
            Ok(Anchor::Line {
                path: path.clone(),
                side: *side,
                line: *line,
                last: *last,
                quoted: quoted.chars().take(MOST_QUOTED).collect(),
            })
        }
        Anchor::File { .. } | Anchor::Line { .. } => {
            Err("`path` is the path of a file of the change".to_owned())
        }
        Anchor::Unknown => Err("a remark is on a line, a file or the whole change".to_owned()),
    }
}

/// Keeps the draft `params` writes, changes or removes, and gives every
/// remark of the branch as it stands.
fn write_in(place: &Place, target: &Target, params: &RemarkParams, now: i64) -> Remarks {
    let anchor = match place_of(&params.anchor) {
        Ok(anchor) => anchor,
        Err(why) => return refused(why),
    };
    let commit = params
        .commit
        .as_deref()
        .filter(|commit| commit.len() <= 64 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let writing = kept::writing();
    let kept::Open {
        file,
        mut kept,
        note,
    } = match place.open(now) {
        Ok(open) => open,
        Err(why) => return refused(why),
    };
    if let Err(why) = kept.remark(params.number, &anchor, &params.text, commit, now) {
        return refused(why);
    }
    kept.base = Some(target.base.clone());
    if let Err(error) = place.write(&file, &mut kept, now) {
        return refused(format!("the remark could not be written: {error}"));
    }
    drop(writing);
    Remarks {
        ok: true,
        remarks: kept.remarks(),
        note,
    }
}

/// `change.send`.
pub(crate) async fn send(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SendParams,
) -> Result<Sending, DaemonError> {
    let (place, _) = match branch(shared, peer, &params.session_id).await? {
        Ok(found) => found,
        Err(why) => return Ok(not_sent(why)),
    };
    let reading = place.clone();
    let mut would = blocking(move || would_send(&reading)).await?;
    let Some(agreed) = params.text else {
        // Asked what would leave: nothing does.
        return Ok(would);
    };
    if !would.ok {
        return Ok(would);
    }
    if agreed != would.text {
        would.ok = false;
        would.message = Some(
            "NOT sent: the remarks changed since you read what leaves. Read it again.".to_owned(),
        );
        return Ok(would);
    }
    // By the way a fix request leaves, and under its rules: it asks again who
    // calls, and says how it was delivered or why it was not.
    let fix = FixParams {
        session_id: params.session_id,
        text: would.text.clone(),
    };
    let done = crate::acts::fix(shared, peer, fix).await?;
    if !done.ok {
        would.ok = false;
        // What stays comes first: a screen cuts the end of a long line.
        would.message = Some(format!(
            "NOT sent, the remarks stay drafts. {}",
            done.message
        ));
        return Ok(would);
    }
    let numbers: Vec<u32> = would
        .remarks
        .iter()
        .filter(|remark| remark.state == volee_core::change::RemarkState::Draft)
        .map(|remark| remark.number)
        .collect();
    let now = shared.now();
    let noted = blocking(move || note_sent(&place, &numbers, now)).await?;
    would.sent = true;
    match noted {
        Ok(remarks) => {
            would.remarks = remarks;
            would.message = Some(done.message);
        }
        Err(why) => {
            would.message = Some(format!(
                "{} But volee could not note that they left ({why}): they still show as \
                 drafts. Do not send them a second time.",
                done.message
            ));
        }
    }
    Ok(would)
}

/// What the drafts kept at `place` would send, and sends nothing.
fn would_send(place: &Place) -> Sending {
    let kept = match place.find() {
        (_, Found::Nothing) => return not_sent("There is no remark to send."),
        (_, Found::Read(kept)) => kept,
        (file, Found::Unreadable(why)) => {
            return not_sent(format!(
                "The remarks of this branch cannot be read ({}): {why}",
                file.display()
            ));
        }
    };
    let drafts = kept.drafts();
    if drafts.is_empty() {
        return Sending {
            remarks: kept.remarks(),
            ..not_sent("There is no remark to send.")
        };
    }
    Sending {
        ok: true,
        sent: false,
        text: request(&drafts),
        count: u32::try_from(drafts.len()).unwrap_or(u32::MAX),
        remarks: kept.remarks(),
        message: None,
    }
}

/// Notes that the drafts `numbers` left, and gives the remarks as they
/// stand.
fn note_sent(place: &Place, numbers: &[u32], now: i64) -> Result<Vec<Remark>, String> {
    let _writing = kept::writing();
    let kept::Open { file, mut kept, .. } = place.open(now)?;
    kept.sent(numbers, now)?;
    place
        .write(&file, &mut kept, now)
        .map_err(|error| error.to_string())?;
    Ok(kept.remarks())
}

/// The one fix request `drafts` make, as the agent reads it under the line
/// by which volee says it comes from the person ([`crate::actions::fix`]).
/// Each remark keeps its number: the agent answers by it.
pub(crate) fn request(drafts: &[Remark]) -> String {
    let count = drafts.len();
    let remarks = if count == 1 { "remark" } else { "remarks" };
    let mut text = format!("{count} {remarks} on your work");
    // The commit they were written at, when it is one and the same.
    let commit = drafts.first().and_then(|first| first.commit.as_deref());
    match commit {
        Some(commit) if drafts.iter().all(|d| d.commit.as_deref() == Some(commit)) => {
            let short: String = commit.chars().take(7).collect();
            let _ = write!(text, " at {short}");
        }
        _ => {}
    }
    text.push_str(
        ".\nAnswer each one by its number when you are done with it: what you did, or why \
         you did not.\n",
    );
    for draft in drafts {
        let _ = write!(text, "\n{}. {}\n", draft.number, said_place(&draft.anchor));
        if let Anchor::Line { quoted, .. } = &draft.anchor {
            for line in quoted.lines().filter(|line| !line.trim().is_empty()) {
                let _ = writeln!(text, "   > {}", line.trim_end());
            }
        }
        for line in draft.text.lines() {
            let _ = writeln!(text, "   {}", line.trim_end());
        }
    }
    text.trim_end().to_owned()
}

/// Where a remark is, in words an agent finds a line by.
pub(crate) fn said_place(anchor: &Anchor) -> String {
    match anchor {
        Anchor::Change | Anchor::Unknown => "The whole change".to_owned(),
        Anchor::File { path } => format!("{path} (the whole file)"),
        Anchor::Line {
            path,
            side,
            line,
            last,
            ..
        } => {
            let lines = match last {
                Some(last) if last > line => format!("{line}-{last}"),
                _ => line.to_string(),
            };
            let old = if matches!(side, Side::Old) {
                " (as it was before your change)"
            } else {
                ""
            };
            format!("{path}:{lines}{old}")
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use volee_core::change::RemarkState;

    use crate::delegation::Doubt;

    use super::*;

    fn target(root: &Path) -> Target {
        Target {
            repo_name: "shop".to_owned(),
            repo_root: root.to_owned(),
            cwd: root.to_owned(),
            branch: "feat/refunds".to_owned(),
            base: "main".to_owned(),
            guessed: false,
        }
    }

    fn on_line(path: &str, line: u32, quoted: &str) -> Anchor {
        Anchor::Line {
            path: path.to_owned(),
            side: Side::New,
            line,
            last: None,
            quoted: quoted.to_owned(),
        }
    }

    fn draft(anchor: Anchor, text: &str) -> RemarkParams {
        RemarkParams {
            session_id: "s".to_owned(),
            number: None,
            anchor,
            text: text.to_owned(),
            commit: Some("4f1c2ab0000000000000000000000000000000aa".to_owned()),
        }
    }

    fn place(state: &Path) -> (Place, Target) {
        let target = target(&PathBuf::from("/repos/shop"));
        (Place::of(state, &target.repo_root, &target.branch), target)
    }

    #[test]
    fn only_the_person_writes_and_sends_remarks() {
        assert_eq!(may_remark(&Caller::Person), Ok(()));
        let agent = may_remark(&Caller::Agent("worker".to_owned())).unwrap_err();
        assert!(agent.contains("only the person"), "{agent}");
        let unknown = may_remark(&Caller::Unknown(Doubt::Unread)).unwrap_err();
        assert!(unknown.contains("cannot tell who asks"), "{unknown}");
    }

    #[test]
    fn a_remark_is_kept_as_a_draft_and_nothing_leaves() {
        let state = tempfile::tempdir().unwrap();
        let (place, target) = place(state.path());
        assert_eq!(read_in(&place).remarks, Vec::new());

        let one = write_in(
            &place,
            &target,
            &draft(
                on_line("src/pay.rs", 31, "let ok = allows(order);"),
                "Count refunds too.",
            ),
            100,
        );
        assert!(one.ok, "{one:?}");
        let two = write_in(
            &place,
            &target,
            &draft(Anchor::Change, "No test of a failure."),
            101,
        );
        assert_eq!(two.remarks.len(), 2);
        assert!(two.remarks.iter().all(|r| r.state == RemarkState::Draft));

        // Read again from the disk: they are there, with their numbers.
        let read = read_in(&place);
        assert!(read.ok);
        assert_eq!(
            read.remarks.iter().map(|r| r.number).collect::<Vec<_>>(),
            vec![1, 2]
        );
        // The marks of the same file are untouched by a remark, and the file is the person's.
        let (file, _) = place.find();
        let kept: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(kept["remarks"].as_array().unwrap().len(), 2);
        assert_eq!(kept["base"], "main");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Changed, then removed with an empty text.
        let mut again = draft(Anchor::Change, "Count refunds too, and say so.");
        again.number = Some(1);
        let changed = write_in(&place, &target, &again, 102);
        assert_eq!(changed.remarks[0].text, "Count refunds too, and say so.");
        again.text = String::new();
        let removed = write_in(&place, &target, &again, 103);
        assert_eq!(removed.remarks.len(), 1);
        assert_eq!(removed.remarks[0].number, 2);
    }

    #[test]
    fn a_place_that_is_none_is_refused_before_anything_is_written() {
        let state = tempfile::tempdir().unwrap();
        let (place, target) = place(state.path());
        let long = "x".repeat(MOST_PATH + 1);
        for (anchor, why) in [
            (Anchor::Unknown, "a line, a file or the whole change"),
            (
                Anchor::File {
                    path: String::new(),
                },
                "`path`",
            ),
            (Anchor::File { path: long }, "`path`"),
            (on_line("a.rs", 0, ""), "from 1"),
            (
                Anchor::Line {
                    path: "a.rs".to_owned(),
                    side: Side::New,
                    line: 9,
                    last: Some(3),
                    quoted: String::new(),
                },
                "from 1",
            ),
            (
                Anchor::Line {
                    path: "a.rs".to_owned(),
                    side: Side::Unknown,
                    line: 9,
                    last: None,
                    quoted: String::new(),
                },
                "old or on the new side",
            ),
        ] {
            let said = write_in(&place, &target, &draft(anchor, "x"), 1);
            assert!(!said.ok);
            assert!(said.note.as_deref().unwrap().contains(why), "{said:?}");
        }
        assert!(!place.folder().exists(), "nothing was written");
        // No more of the line than what finds it again.
        let quoted = "y".repeat(MOST_QUOTED + 50);
        let kept = write_in(&place, &target, &draft(on_line("a.rs", 1, &quoted), "x"), 1);
        let Anchor::Line { quoted, .. } = &kept.remarks[0].anchor else {
            panic!("a line");
        };
        assert_eq!(quoted.chars().count(), MOST_QUOTED);
    }

    #[test]
    fn the_request_is_every_draft_numbered_word_for_word() {
        let state = tempfile::tempdir().unwrap();
        let (place, target) = place(state.path());
        let none = would_send(&place);
        assert!(!none.ok);
        assert_eq!(none.message.as_deref(), Some("There is no remark to send."));

        write_in(
            &place,
            &target,
            &draft(
                on_line("src/pay.rs", 31, "    let ok = allows(order);"),
                "Count what was already refunded,\nnot only what was captured.",
            ),
            1,
        );
        write_in(
            &place,
            &target,
            &draft(
                Anchor::File {
                    path: "README.md".to_owned(),
                },
                "Say it here.",
            ),
            2,
        );
        write_in(
            &place,
            &target,
            &draft(Anchor::Change, "No test of a failure."),
            3,
        );
        let would = would_send(&place);
        assert!(would.ok && !would.sent);
        assert_eq!(would.count, 3);
        assert_eq!(
            would.text,
            "3 remarks on your work at 4f1c2ab.\n\
             Answer each one by its number when you are done with it: what you did, or why you did not.\n\
             \n\
             1. src/pay.rs:31\n   \
             >     let ok = allows(order);\n   \
             Count what was already refunded,\n   \
             not only what was captured.\n\
             \n\
             2. README.md (the whole file)\n   \
             Say it here.\n\
             \n\
             3. The whole change\n   \
             No test of a failure."
        );
        // Asking what would leave sent nothing: they are drafts still.
        assert!(
            read_in(&place)
                .remarks
                .iter()
                .all(|r| r.state == RemarkState::Draft)
        );
    }

    #[test]
    fn what_left_is_sent_and_the_next_request_holds_only_what_is_new() {
        let state = tempfile::tempdir().unwrap();
        let (place, target) = place(state.path());
        write_in(&place, &target, &draft(Anchor::Change, "one"), 1);
        write_in(&place, &target, &draft(Anchor::Change, "two"), 2);
        let after = note_sent(&place, &[1, 2], 50).unwrap();
        assert!(after.iter().all(|r| r.state == RemarkState::Sent));
        assert!(!would_send(&place).ok, "nothing is left to send");

        let mut other = draft(Anchor::Change, "three");
        other.commit = None;
        write_in(&place, &target, &other, 60);
        let would = would_send(&place);
        assert_eq!(would.count, 1);
        assert_eq!(
            would.text,
            "1 remark on your work.\n\
             Answer each one by its number when you are done with it: what you did, or why you did not.\n\
             \n\
             3. The whole change\n   \
             three"
        );
        assert_eq!(would.remarks.len(), 3, "those sent are still shown");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_said_and_never_written_over() {
        let state = tempfile::tempdir().unwrap();
        let (place, target) = place(state.path());
        write_in(&place, &target, &draft(Anchor::Change, "one"), 1);
        let (file, _) = place.find();
        std::fs::write(&file, "{ not json").unwrap();

        let read = read_in(&place);
        assert!(
            read.note
                .as_deref()
                .unwrap()
                .starts_with("remarks not read: ")
        );
        assert!(!would_send(&place).ok);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ not json");

        // The next remark moves it beside itself, whole, and says where.
        let written = write_in(&place, &target, &draft(Anchor::Change, "two"), 77);
        assert!(written.ok);
        assert!(
            written.note.as_deref().unwrap().contains("unreadable-77"),
            "{written:?}"
        );
        let aside = std::fs::read_dir(place.folder())
            .unwrap()
            .filter_map(Result::ok)
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains("unreadable-77")
            })
            .unwrap();
        assert_eq!(std::fs::read_to_string(aside.path()).unwrap(), "{ not json");
    }

    #[test]
    fn where_a_remark_is_said_in_words() {
        assert_eq!(said_place(&Anchor::Change), "The whole change");
        let lines = Anchor::Line {
            path: "a.rs".to_owned(),
            side: Side::Old,
            line: 3,
            last: Some(5),
            quoted: String::new(),
        };
        assert_eq!(
            said_place(&lines),
            "a.rs:3-5 (as it was before your change)"
        );
    }
}
