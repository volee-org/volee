//! The list of projects the setup's AI proposes, in one piece: a file in
//! volee's state directory that `volee propose` writes and the setup screens
//! read. Writing it changes nothing else; the person's Enter does.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file, in the state directory.
pub const FILE: &str = "setup-proposal.json";

/// One project, with why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposed {
    /// Its main checkout.
    pub path: PathBuf,
    /// Why, in the AI's words.
    #[serde(default)]
    pub note: String,
}

/// What the AI proposes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    /// The projects to list.
    #[serde(default)]
    pub projects: Vec<Proposed>,
    /// The projects to ignore (trials, copies), each with its reason.
    #[serde(default)]
    pub ignore: Vec<Proposed>,
    /// The roles of the sessions already running (lead, coordinator, worker,
    /// on its own), each with its reason.
    #[serde(default)]
    pub roles: Vec<crate::roles::RoleLine>,
}

/// The proposal in `state_dir`, when there is a readable one.
#[must_use]
pub fn read(state_dir: &Path) -> Option<Proposal> {
    let text = std::fs::read_to_string(state_dir.join(FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keeps `proposal` in `state_dir`.
///
/// # Errors
///
/// When the file cannot be written.
pub fn write(state_dir: &Path, proposal: &Proposal) -> Result<(), String> {
    std::fs::create_dir_all(state_dir)
        .map_err(|e| format!("cannot create {}: {e}", state_dir.display()))?;
    let file = state_dir.join(FILE);
    let text = serde_json::to_string_pretty(proposal).map_err(|e| e.to_string())?;
    std::fs::write(&file, text).map_err(|e| format!("cannot write {}: {e}", file.display()))
}

/// Forgets the proposal, when a new session starts.
pub fn clear(state_dir: &Path) {
    let _ = std::fs::remove_file(state_dir.join(FILE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proposal_is_kept_read_and_cleared() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()), None);
        let proposal = Proposal {
            projects: vec![Proposed {
                path: "/w/api".into(),
                note: "an API".into(),
            }],
            ignore: vec![Proposed {
                path: "/w/trial".into(),
                note: "a trial".into(),
            }],
            roles: vec![crate::roles::RoleLine {
                id: None,
                unsure: false,
                session: "chief".into(),
                harness: "claude".into(),
                role: crate::roles::Role::Lead,
                under: None,
                source: crate::roles::Source::Ai,
                note: "it started three sessions".into(),
            }],
        };
        write(dir.path(), &proposal).unwrap();
        assert_eq!(read(dir.path()), Some(proposal));
        clear(dir.path());
        assert_eq!(read(dir.path()), None);
    }
}
