//! Words a worker reads at its next hook (ADR 0050): the branch of its mission
//! moved under its feet, or another worker changes the same file. Nobody is
//! woken for them: a session at rest reads them when it works again.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// The file, beside the database.
pub(crate) const FILE: &str = "mission-notices.json";

/// The hooks whose answer may carry words into the conversation.
const HOOKS: [&str; 4] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
];

/// Older than this, it says nothing useful any more.
const WAITS_MS: i64 = 24 * 60 * 60 * 1000;

/// One reader and writer of the file at a time.
static LOCK: Mutex<()> = Mutex::new(());

/// Something to say to a session, once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Aside {
    pub(crate) session: String,
    pub(crate) text: String,
    pub(crate) at: i64,
    /// What it is about: newer words about the same take its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) about: Option<String>,
}

fn read(path: &Path) -> Vec<Aside> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write(path: &Path, asides: &[Aside]) -> std::io::Result<()> {
    let text = serde_json::to_string(asides).map_err(std::io::Error::other)?;
    let new = path.with_extension("json.new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

/// Keeps `aside` for the next hook of its session.
pub(crate) fn put(path: &Path, aside: Aside) {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut asides = read(path);
    asides.retain(|old| {
        let replaced =
            aside.about.is_some() && (&old.session, &old.about) == (&aside.session, &aside.about);
        !replaced && aside.at - old.at < WAITS_MS
    });
    asides.push(aside);
    if let Err(error) = write(path, &asides) {
        tracing::warn!(%error, "cannot keep what a worker must be told");
    }
}

/// Gives what waits to the sessions that have the work now (ADR 0063). Whether
/// something moved.
pub(crate) fn carry(path: &Path, ways: &crate::follow::Ways) -> std::io::Result<bool> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut asides = read(path);
    let mut moved = false;
    for aside in &mut asides {
        moved |= ways.lead(&mut aside.session);
    }
    if moved {
        write(path, &asides)?;
    }
    Ok(moved)
}

/// Takes back what `session` did not read yet about `about`.
pub(crate) fn withdraw(path: &Path, session: &str, about: &str) {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut asides = read(path);
    let before = asides.len();
    asides.retain(|old| !(old.session == session && old.about.as_deref() == Some(about)));
    if asides.len() != before
        && let Err(error) = write(path, &asides)
    {
        tracing::warn!(%error, "cannot take back what a worker had to be told");
    }
}

/// Whether something waits for `session`.
#[cfg(test)]
fn waits(path: &Path, session: &str) -> bool {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    read(path).iter().any(|aside| aside.session == session)
}

/// What `event` of `session` carries, taken from the file.
pub(crate) fn take(path: &Path, session: &str, event: &str, now: i64) -> Option<String> {
    if !HOOKS.contains(&event) || !path.exists() {
        return None;
    }
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let (own, rest): (Vec<Aside>, Vec<Aside>) = read(path)
        .into_iter()
        .partition(|aside| aside.session == session);
    if own.is_empty() {
        return None;
    }
    // Not taken when it would be said again at each hook.
    write(path, &rest).ok()?;
    let said: Vec<String> = own
        .into_iter()
        .filter(|aside| now - aside.at < WAITS_MS)
        .map(|aside| format!("From volee: {}", aside.text))
        .collect();
    (!said.is_empty()).then(|| said.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_reads_its_own_words_once_at_a_hook_that_carries_them() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let aside = |session: &str, text: &str, at: i64| Aside {
            session: session.to_owned(),
            text: text.to_owned(),
            at,
            about: None,
        };
        assert_eq!(take(&path, "a", "PreToolUse", 0), None);
        put(&path, aside("a", "one", 1));
        put(&path, aside("b", "other", 1));
        put(&path, aside("a", "two", 2));
        assert_eq!(take(&path, "a", "Stop", 3), None, "Stop would wake it");
        let said = take(&path, "a", "PostToolUse", 3).unwrap();
        assert_eq!(said, "From volee: one\n\nFrom volee: two");
        assert_eq!(take(&path, "a", "PostToolUse", 4), None);
        assert!(waits(&path, "b") && !waits(&path, "a"));
        assert_eq!(take(&path, "b", "PreToolUse", WAITS_MS + 1), None);
        assert!(!waits(&path, "b"));
    }
}
