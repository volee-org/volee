//! What volee keeps for a lead, counted before it gets a fresh conversation and
//! again on the fresh one (ADR 0080, section 3, steps 2 and 8): numbers only.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_proto::roles::Role;
use volee_store::LetterState;
use volee_store::Store;

use crate::ui::roles;

/// How many things name one session, in each place volee keeps them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Count {
    /// The launches it is the session of: its own.
    pub(crate) launches: usize,
    /// The launches it asked for: the agents under it.
    pub(crate) under: usize,
    /// The actions it asked, started or ended.
    pub(crate) actions: usize,
    /// The roles that are its own, or name it as their lead.
    pub(crate) roles: usize,
    /// The reports made for it, or about it.
    pub(crate) reports: usize,
    /// Whether a notice waits for it.
    pub(crate) notices: usize,
    /// The words that wait for its next hook.
    pub(crate) asides: usize,
    /// The messages that wait for it.
    pub(crate) letters: usize,
    /// What was chosen for it alone.
    pub(crate) choices: usize,
}

impl Count {
    /// What of `self`, counted before, is not found in `after`: in words, with
    /// both numbers. `None` when everything is there.
    pub(crate) fn lacks(&self, after: &Self) -> Option<String> {
        let all = [
            ("its launch", self.launches, after.launches),
            ("the agents under it", self.under, after.under),
            ("the actions it asked", self.actions, after.actions),
            ("its roles", self.roles, after.roles),
            ("its reports", self.reports, after.reports),
            ("the notice that waited for it", self.notices, after.notices),
            (
                "the words that waited for its next turn",
                self.asides,
                after.asides,
            ),
            (
                "the messages that waited for it",
                self.letters,
                after.letters,
            ),
            ("what you chose for it alone", self.choices, after.choices),
        ];
        let missing: Vec<String> = all
            .into_iter()
            .filter(|(_, before, after)| after < before)
            .map(|(what, before, after)| format!("{what} ({after} of {before})"))
            .collect();
        (!missing.is_empty()).then(|| missing.join(", "))
    }
}

/// The entries of the JSON list in `file` whose `key` is `session`. A file that
/// is missing holds none; one that cannot be read is an error.
fn named(file: &Path, key: &str, session: &str) -> Result<usize, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(format!("{}: {error}", file.display())),
    };
    let value: Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))?;
    let list = value
        .as_array()
        .or_else(|| value.get("notices")?.as_array());
    let is = |entry: &&Value| entry.get(key).and_then(Value::as_str) == Some(session);
    Ok(list.map_or(0, |list| list.iter().filter(is).count()))
}

/// Counts what is kept for `session`. `dir` is the state directory.
pub(crate) fn read(store: &Store, dir: &Path, session: &str) -> Result<Count, String> {
    let failed = |error: volee_store::StoreError| error.to_string();
    let is = |id: &Option<String>| id.as_deref() == Some(session);
    let mut launches = crate::launches::open(store).map_err(failed)?;
    let mut count = Count {
        launches: launches.iter().filter(|r| is(&r.session_id)).count(),
        under: (launches.iter())
            .filter(|r| is(&r.parent) || is(&r.launched_by))
            .count(),
        ..Count::default()
    };
    for record in &mut launches {
        for action in &mut record.actions {
            count.actions += action.people().filter(|by| is(&by.session)).count();
        }
    }
    let file = roles::read(&dir.join(volee_proto::roles::FILE));
    count.roles = (file.roles.iter())
        .filter(|record| {
            let lead = match &record.role {
                Role::Coordinator { lead, .. } | Role::Worker { lead, .. } => is(lead),
                Role::Lead | Role::Alone => false,
            };
            record.session_id == session || lead
        })
        .count();
    let reports = crate::reports::read(&dir.join(crate::reports::FILE));
    count.reports = (reports.reports.iter())
        .filter(|report| report.parent == session || report.child == session)
        .count();
    let notices = named(&dir.join(crate::notices::FILE), "session_id", session)?;
    count.notices = notices.min(1);
    count.asides = named(&dir.join(crate::asides::FILE), "session", session)?;
    let letters = store.open_letters(i64::MAX).map_err(failed)?;
    count.letters = (letters.iter())
        .filter(|letter| letter.session_id == session && letter.state == LetterState::Waiting)
        .count();
    let kept = crate::tune::kept::read(&dir.join(crate::tune::FILE))?;
    count.choices = usize::from(kept.answers.contains_key(session))
        + usize::from(kept.given.contains_key(session));
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_missing_is_named_with_both_numbers() {
        let before = Count {
            launches: 1,
            under: 2,
            letters: 3,
            ..Count::default()
        };
        assert_eq!(before.lacks(&before), None);
        // More on the fresh one is no loss: a report can come meanwhile.
        let more = Count {
            reports: 4,
            ..before
        };
        assert_eq!(before.lacks(&more), None);
        let after = Count {
            under: 1,
            letters: 0,
            ..before
        };
        assert_eq!(
            before.lacks(&after).as_deref(),
            Some("the agents under it (1 of 2), the messages that waited for it (0 of 3)")
        );
    }
}
