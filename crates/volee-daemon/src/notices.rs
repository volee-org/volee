//! The notice of a role (ADR 0025): what a session is told, once, when the
//! person links it. It waits for the session's next turn and leaves with the
//! answer to its next hook, as `additionalContext`. volee never types it and
//! never wakes a session to deliver it; the person can ask for it now, which
//! is their turn, not volee's.
//!
//! The notices are one JSON file in the state directory, read and written
//! under a lock: the hook server, the socket and the snapshot all use it.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use volee_proto::notice::{NoticeState, NoticeView};
use volee_proto::roles::Role;

/// The name of the file, in the state directory.
pub(crate) const FILE: &str = "role-notices.json";

/// A notice waits this long for a turn, then it is not delivered.
pub(crate) const WAITS_MS: i64 = 24 * 60 * 60 * 1000;

/// The hooks whose answer may carry a notice. Never `Stop`: its answer is
/// read as "keep going".
pub(crate) const HOOKS: [&str; 4] = [
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "SessionStart",
];

/// One notice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Notice {
    /// The session.
    pub(crate) session_id: String,
    /// Its name when told.
    #[serde(default)]
    pub(crate) name: Option<String>,
    /// The words.
    pub(crate) text: String,
    /// When it was made.
    pub(crate) created_at: i64,
    /// Where it is.
    pub(crate) state: NoticeState,
    /// The hook that carried it.
    #[serde(default)]
    pub(crate) hook: Option<String>,
}

impl Notice {
    /// The notice as the interface shows it at `now`: a waiting one older
    /// than 24 hours is not delivered.
    #[must_use]
    pub(crate) fn view(&self, now: i64) -> NoticeView {
        let state = if self.state == NoticeState::Waiting && now - self.created_at >= WAITS_MS {
            NoticeState::NotDelivered
        } else {
            self.state
        };
        NoticeView {
            state,
            text: self.text.clone(),
            created_at: self.created_at,
            hook: self.hook.clone(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    notices: Vec<Notice>,
}

static LOCK: Mutex<()> = Mutex::new(());

fn read_file(path: &Path) -> File {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_file(path: &Path, file: &File) -> std::io::Result<()> {
    let temporary = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(file).map_err(std::io::Error::other)?;
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

/// Every notice.
#[must_use]
pub(crate) fn read(path: &Path) -> Vec<Notice> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    read_file(path).notices
}

/// Makes `notice` the one of its session: a waiting one is replaced, and a
/// delivered one is kept only as history of the last.
///
/// # Errors
///
/// When the file cannot be written.
pub(crate) fn put(path: &Path, notice: Notice) -> std::io::Result<()> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read_file(path);
    file.notices.retain(|n| n.session_id != notice.session_id);
    file.notices.push(notice);
    write_file(path, &file)
}

/// Adds the text of its role to the notice that waits for `session` (ADR
/// 0078): once per naming, and within the limit of a hook's added context.
///
/// # Errors
///
/// In one sentence, why nothing was added.
pub(crate) fn instruct(path: &Path, session: &str, text: &str, now: i64) -> Result<(), String> {
    use volee_proto::notice::{ROLE_TEXT, ROLE_TOLD_MAX};
    if text.trim().is_empty() || text.chars().count() > ROLE_TOLD_MAX {
        return Err(format!(
            "the text of a role is 1 to {ROLE_TOLD_MAX} characters"
        ));
    }
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read_file(path);
    let waiting = file.notices.iter_mut().find(|notice| {
        notice.session_id == session && notice.view(now).state == NoticeState::Waiting
    });
    let Some(notice) = waiting else {
        return Err("no notice of a role waits for this session".to_owned());
    };
    if notice.text.contains(ROLE_TEXT) {
        return Err("its role's text is already in the notice: it is said once".to_owned());
    }
    notice.text = format!("{}\n\n{ROLE_TEXT}\n{}", notice.text, text.trim_end());
    write_file(path, &file).map_err(|error| format!("the notice could not be written: {error}"))
}

/// Gives the notices to the sessions that have the work now (ADR 0063). One
/// that has its own keeps it. Whether one moved.
///
/// # Errors
///
/// When the file cannot be written.
pub(crate) fn carry(path: &Path, ways: &crate::follow::Ways) -> std::io::Result<bool> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read_file(path);
    let gone: Vec<Notice> = file
        .notices
        .extract_if(.., |notice| ways.left(&notice.session_id))
        .collect();
    if gone.is_empty() {
        return Ok(false);
    }
    for mut notice in gone {
        ways.lead(&mut notice.session_id);
        let of_it = |n: &Notice| n.session_id == notice.session_id;
        if !file.notices.iter().any(of_it) {
            file.notices.push(notice);
        }
    }
    write_file(path, &file)?;
    Ok(true)
}

/// What a conversation that was cleared is told of its role, and of what it was
/// `doing` in its mission: it goes on.
#[must_use]
pub(crate) fn cleared(role: &Role, doing: Option<&str>) -> String {
    let under = match role {
        Role::Lead | Role::Coordinator { .. } => {
            " The agents under it are still there, and their reports come here."
        }
        Role::Worker { .. } | Role::Alone => "",
    };
    let doing = doing.map_or_else(String::new, |doing| format!("\n\n{doing}"));
    format!(
        "From volee (said once): the person cleared this conversation, and it goes on with the \
         same work: volee still follows it as {}.{under} Nothing was started again.{doing}",
        what(role, None)
    )
}

/// Drops the waiting notice of a session (it was linked to nothing).
///
/// # Errors
///
/// When the file cannot be written.
pub(crate) fn cancel(path: &Path, session: &str) -> std::io::Result<bool> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read_file(path);
    let before = file.notices.len();
    file.notices
        .retain(|n| !(n.session_id == session && n.state == NoticeState::Waiting));
    let changed = file.notices.len() != before;
    if changed {
        write_file(path, &file)?;
    }
    Ok(changed)
}

/// What a hook found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    /// Carry this text in the answer.
    Text(String),
    /// It waited too long: it is marked not delivered.
    Expired,
}

/// What `event` of `session` takes from the file: the waiting notice, only
/// for a hook that may carry it.
#[must_use]
pub(crate) fn take(path: &Path, session: &str, event: &str, now: i64) -> Option<(Taken, Notice)> {
    if !HOOKS.contains(&event) {
        return None;
    }
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read_file(path);
    let notice = file
        .notices
        .iter_mut()
        .find(|n| n.session_id == session && n.state == NoticeState::Waiting)?;
    let taken = if now - notice.created_at >= WAITS_MS {
        notice.state = NoticeState::NotDelivered;
        Taken::Expired
    } else {
        notice.state = NoticeState::Delivered;
        notice.hook = Some(event.to_owned());
        Taken::Text(notice.text.clone())
    };
    let notice = notice.clone();
    write_file(path, &file).ok()?;
    Some((taken, notice))
}

/// Marks the waiting notice of `session` as carried by something other than a
/// hook (the person asked for it now).
#[must_use]
pub(crate) fn delivered_now(path: &Path, session: &str, how: &str) -> Option<Notice> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read_file(path);
    let notice = file.notices.iter_mut().find(|n| n.session_id == session)?;
    notice.state = NoticeState::Delivered;
    notice.hook = Some(how.to_owned());
    let notice = notice.clone();
    write_file(path, &file).ok()?;
    Some(notice)
}

/// The words a session is told. `lead` is the lead's name when the role is
/// under one. Signed, short, once: nothing changes for the work in progress.
#[must_use]
pub(crate) fn text(role: &Role, lead: Option<&str>) -> String {
    let what = what(role, lead);
    let under = match (role, lead) {
        (
            Role::Coordinator { .. }
            | Role::Worker {
                mission: Some(_),
                lead: Some(_),
            },
            Some(lead),
        ) => format!(" Its lead is \"{lead}\"."),
        _ => String::new(),
    };
    format!(
        "From volee (said once): volee now follows this session as {what}.{under} \
         Nothing changes for the work in progress. If you are unsure of your role, ask the \
         person you work for."
    )
}

/// The role, in the words an agent reads.
fn what(role: &Role, lead: Option<&str>) -> String {
    match role {
        Role::Lead => "a lead".to_owned(),
        Role::Coordinator { mission, .. } => {
            format!("the coordinator of the mission \"{mission}\"")
        }
        Role::Worker {
            mission: Some(mission),
            ..
        } => format!("a worker of the mission \"{mission}\""),
        Role::Worker { .. } => match lead {
            Some(lead) => format!("a worker under the lead \"{lead}\""),
            None => "a worker".to_owned(),
        },
        Role::Alone => "on its own".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(session: &str, at: i64) -> Notice {
        Notice {
            session_id: session.to_owned(),
            name: None,
            text: "From volee: test".to_owned(),
            created_at: at,
            state: NoticeState::Waiting,
            hook: None,
        }
    }

    fn file() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let path = dir.path().join(FILE);
        (dir, path)
    }

    #[test]
    fn each_hook_that_may_carry_a_notice_delivers_it_once() {
        for hook in HOOKS {
            let (_dir, path) = file();
            put(&path, notice("s1", 1000)).expect("written");
            let (taken, after) = take(&path, "s1", hook, 2000).expect("a notice waits");
            assert_eq!(taken, Taken::Text("From volee: test".to_owned()));
            assert_eq!(after.state, NoticeState::Delivered);
            assert_eq!(after.hook.as_deref(), Some(hook));
            assert!(take(&path, "s1", hook, 3000).is_none(), "said once");
        }
    }

    /// ADR 0078: the text of a role goes with the notice that waits, once per
    /// naming and within the limit, and with no other.
    #[test]
    fn the_text_of_a_role_is_added_once_to_the_notice_that_waits() {
        use volee_proto::notice::{ROLE_TEXT, ROLE_TOLD_MAX};
        let (_dir, path) = file();
        assert!(
            instruct(&path, "s1", "Be brief.", 2000).is_err(),
            "no notice waits"
        );
        put(&path, notice("s1", 1000)).expect("written");
        assert!(instruct(&path, "s1", " ", 2000).is_err());
        assert!(instruct(&path, "s1", &"x".repeat(ROLE_TOLD_MAX + 1), 2000).is_err());
        assert!(
            instruct(&path, "s2", "Be brief.", 2000).is_err(),
            "another session"
        );
        instruct(&path, "s1", "Be brief.\n", 2000).expect("added");
        assert!(instruct(&path, "s1", "Again.", 2000).is_err(), "said once");
        let (taken, _) = take(&path, "s1", HOOKS[0], 3000).expect("a notice waits");
        let expected = format!("From volee: test\n\n{ROLE_TEXT}\nBe brief.");
        assert_eq!(taken, Taken::Text(expected));
        assert!(take(&path, "s1", HOOKS[0], 4000).is_none(), "said once");
        assert!(
            instruct(&path, "s1", "Later.", 5000).is_err(),
            "delivered: nothing more"
        );
        // A notice that waited too long takes nothing.
        put(&path, notice("s3", 0)).expect("written");
        assert!(instruct(&path, "s3", "Be brief.", WAITS_MS).is_err());
    }

    #[test]
    fn stop_and_the_other_hooks_deliver_nothing() {
        let (_dir, path) = file();
        put(&path, notice("s1", 1000)).expect("written");
        for hook in ["Stop", "PermissionRequest", "Notification", "SessionEnd"] {
            assert!(take(&path, "s1", hook, 2000).is_none(), "{hook}");
        }
        assert_eq!(read(&path)[0].state, NoticeState::Waiting);
    }

    #[test]
    fn another_session_is_not_told() {
        let (_dir, path) = file();
        put(&path, notice("s1", 1000)).expect("written");
        assert!(take(&path, "s2", "PreToolUse", 2000).is_none());
    }

    #[test]
    fn a_new_link_replaces_the_notice_that_waits() {
        let (_dir, path) = file();
        put(&path, notice("s1", 1000)).expect("written");
        let mut second = notice("s1", 1500);
        second.text = "From volee: second".to_owned();
        put(&path, second).expect("written");
        assert_eq!(read(&path).len(), 1);
        let (taken, _) = take(&path, "s1", "UserPromptSubmit", 2000).expect("waits");
        assert_eq!(taken, Taken::Text("From volee: second".to_owned()));
    }

    #[test]
    fn after_24_hours_it_is_not_delivered_and_the_view_says_so() {
        let (_dir, path) = file();
        put(&path, notice("s1", 1000)).expect("written");
        let late = 1000 + WAITS_MS;
        assert_eq!(read(&path)[0].view(late).state, NoticeState::NotDelivered);
        assert_eq!(read(&path)[0].view(late - 1).state, NoticeState::Waiting);
        let (taken, after) = take(&path, "s1", "PreToolUse", late).expect("found");
        assert_eq!(taken, Taken::Expired);
        assert_eq!(after.state, NoticeState::NotDelivered);
        assert!(take(&path, "s1", "PreToolUse", late + 1).is_none());
    }

    #[test]
    fn linking_to_nothing_drops_the_waiting_notice() {
        let (_dir, path) = file();
        put(&path, notice("s1", 1000)).expect("written");
        assert!(cancel(&path, "s1").expect("written"));
        assert_eq!(read(&path), Vec::new());
    }

    #[test]
    fn the_words_name_the_role_and_the_lead_and_are_signed() {
        let worker = Role::Worker {
            mission: None,
            lead: Some("l1".to_owned()),
        };
        let said = text(&worker, Some("lead-shop"));
        assert!(said.starts_with("From volee"), "{said}");
        assert!(
            said.contains("worker under the lead \"lead-shop\""),
            "{said}"
        );
        assert!(!said.contains('\u{2014}'));
        let coordinator = Role::Coordinator {
            mission: "refunds".to_owned(),
            objective: None,
            lead: Some("l1".to_owned()),
        };
        assert!(text(&coordinator, Some("lead-shop")).contains("Its lead is \"lead-shop\""));
    }
}
