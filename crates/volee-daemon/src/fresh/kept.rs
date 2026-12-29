//! What is written down of the leads and their fresh conversations, in
//! `fresh.json` of the state directory: the step a replacement reached, where a
//! lead went on, and when it last wrote its notes. Never what the notes say.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use volee_proto::fresh::Fresh;

use super::steps::{Plan, Stage};

/// The name of the file.
pub(crate) const FILE: &str = "fresh.json";

/// The person's yes, until it is served.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Asked {
    pub(crate) at: i64,
    /// It is the key back.
    #[serde(default)]
    pub(crate) back: bool,
}

/// The steps that are being made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Making {
    pub(crate) stage: Stage,
    pub(crate) plan: Plan,
    /// When it was last taken up.
    #[serde(default)]
    pub(crate) tried_at: i64,
}

/// A lead that goes on in a fresh conversation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Went {
    /// Its earlier conversation, stopped.
    pub(crate) from: String,
    /// The fresh one.
    pub(crate) into: String,
    pub(crate) at: i64,
    pub(crate) handover: PathBuf,
    /// The size of the earlier conversation.
    pub(crate) tokens: Option<u64>,
    /// The options its launch had before: the way back writes them again.
    pub(crate) options_before: Vec<String>,
    /// When it read its handover.
    pub(crate) read_at: Option<i64>,
    /// Claude Code no longer lists the earlier conversation.
    pub(crate) gone: bool,
}

/// What is kept of one lead.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Lead {
    /// The session it runs in, as last seen: what its line is shown on.
    pub(crate) session: String,
    /// When volee last added to its notes.
    pub(crate) noted_at: Option<i64>,
    /// When volee last asked it for its notes.
    pub(crate) note_asked_at: Option<i64>,
    pub(crate) asked: Option<Asked>,
    pub(crate) making: Option<Making>,
    pub(crate) went: Option<Went>,
    /// What its line says.
    pub(crate) shown: Option<Fresh>,
    /// The handover prepared for a lead in a terminal of the person.
    pub(crate) prepared: Option<PathBuf>,
}

/// The file: the leads, by the id of their launch, or by their session for one
/// that volee did not launch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    pub(crate) leads: BTreeMap<String, Lead>,
}

static LOCK: Mutex<()> = Mutex::new(());

/// One that is there and cannot be read is an error: written over, it would
/// lose the step of a lead that is between two conversations.
fn read_file(path: &Path) -> Result<Kept, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Kept::default()),
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    };
    serde_json::from_str(&text).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// What is kept now.
pub(crate) fn read(path: &Path) -> Result<Kept, String> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    read_file(path)
}

/// Lets `change` change what is kept, and writes it when it did, under the
/// lock. When this fails nothing changed, and nothing that depends on it may be
/// done.
pub(crate) fn update<T>(
    path: &Path,
    change: impl FnOnce(&mut Kept) -> Result<T, String>,
) -> Result<T, String> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let before = read_file(path)?;
    let mut kept = before.clone();
    let out = change(&mut kept)?;
    if kept != before {
        let write = || -> std::io::Result<()> {
            let temporary = path.with_extension("json.tmp");
            std::fs::write(&temporary, serde_json::to_string_pretty(&kept)?)?;
            std::fs::rename(&temporary, path)
        };
        write().map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(out)
}

/// The same, for one lead.
pub(crate) fn lead<T>(
    path: &Path,
    key: &str,
    change: impl FnOnce(&mut Lead) -> T,
) -> Result<T, String> {
    update(path, |kept| {
        Ok(change(kept.leads.entry(key.to_owned()).or_default()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_survives_a_restart_and_a_broken_file_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        assert_eq!(read(&path).unwrap(), Kept::default());
        let making = Making {
            stage: Stage::Moving,
            plan: Plan {
                session: "old".to_owned(),
                ..Plan::default()
            },
            tried_at: 3,
        };
        lead(&path, "L", |lead| lead.making = Some(making.clone())).unwrap();
        lead(&path, "L", |lead| lead.noted_at = Some(7)).unwrap();
        let kept = read(&path).unwrap();
        assert_eq!(kept.leads["L"].making, Some(making));
        assert_eq!(kept.leads["L"].noted_at, Some(7));
        std::fs::write(&path, "{ broken").unwrap();
        assert!(read(&path).is_err());
        assert!(lead(&path, "L", |lead| lead.noted_at = None).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ broken");
    }
}
