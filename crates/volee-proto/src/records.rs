//! What volee remembers of the sessions it launched: who is a lead, which
//! mission a session leads or works for, and who asked for it. Claude Code
//! knows none of that.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::methods::{Empty, Method};
use crate::ui::Place;

/// One launch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchRecord {
    /// Names the record; putting the same one again replaces it.
    pub id: String,
    /// Lead, mission or worker.
    pub kind: Place,
    /// The session's `--name`.
    pub name: String,
    /// Its Claude Code session id, when volee chose or read it. Without one,
    /// the session is recognised by its name under `cwd`.
    pub session_id: Option<String>,
    /// The mission it leads or works for.
    pub mission: Option<String>,
    /// What its mission is for.
    pub objective: Option<String>,
    /// The session that asked for it.
    pub parent: Option<String>,
    /// The directory it was launched in.
    pub cwd: PathBuf,
}

/// Remembers a launch.
#[derive(Debug, Clone, Copy)]
pub struct RecordsPut;

impl Method for RecordsPut {
    const NAME: &'static str = "records.put";
    type Params = LaunchRecord;
    type Output = Empty;
}

/// Forgets a launch: its session is on its own again.
#[derive(Debug, Clone, Copy)]
pub struct RecordsClose;

impl Method for RecordsClose {
    const NAME: &'static str = "records.close";
    type Params = CloseParams;
    type Output = Empty;
}

/// Parameters of [`RecordsClose`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseParams {
    /// The record's id.
    pub id: String,
}

/// Closes a mission, at the person's request: it is kept with its date and a
/// line, and its sessions are on their own. Nothing else is touched.
#[derive(Debug, Clone, Copy)]
pub struct RecordsCloseMission;

impl Method for RecordsCloseMission {
    const NAME: &'static str = "records.close_mission";
    type Params = CloseMissionParams;
    type Output = Empty;
}

/// Parameters of [`RecordsCloseMission`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseMissionParams {
    /// The mission's name.
    pub name: String,
    /// The line to keep; empty keeps the first line of its objective.
    pub summary: String,
}
