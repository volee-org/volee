//! The role of a session: lead, coordinator of a mission, worker, or on its
//! own. A role is a fact of volee, kept in `roles.json` in its state
//! directory, and it is the same for a session of any AI: linking never types
//! into a session and never moves it.
//!
//! Roles come from four sources, from the weakest to the strongest: the
//! registry of rex-cockpit (read only), what volee launched, what the person
//! linked (`L`, `volee link`), what an AI proposed and the person validated.
//! The last two live in `roles.json`; they win over the first two.

use serde::{Deserialize, Serialize};

use crate::methods::Method;
use crate::ui::UiAgent;

/// Whether `session` is `parent` or above it: put under it, they would lead
/// each other in a circle, with nobody on top.
#[must_use]
pub fn circles(session: &str, parent: &str, agents: &[UiAgent]) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    let mut at = Some(parent);
    while let Some(id) = at.filter(|id| !seen.contains(id)) {
        if id == session {
            return true;
        }
        seen.push(id);
        let agent = agents.iter().find(|a| a.session_id == id);
        at = agent.and_then(|a| a.parent.as_deref());
    }
    false
}

/// What a session is to the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Role {
    /// You talk to it, it starts the others.
    Lead,
    /// It splits one goal of a mission among workers.
    Coordinator {
        /// The mission's name.
        mission: String,
        /// What the mission is for, when known.
        #[serde(default)]
        objective: Option<String>,
        /// The lead it reports to: a session id, a name or a prefix.
        #[serde(default)]
        lead: Option<String>,
    },
    /// One task. Of a mission (under its coordinator), else of a lead.
    Worker {
        /// The mission it works for.
        #[serde(default)]
        mission: Option<String>,
        /// The lead it works for when it has no mission.
        #[serde(default)]
        lead: Option<String>,
    },
    /// Linked to nothing; this is also how a session is unlinked.
    Alone,
}

impl Role {
    /// The role in a few words, as the interface and the CLI say it.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Lead => "lead".to_owned(),
            Self::Coordinator { mission, .. } => format!("coordinator of {mission}"),
            Self::Worker {
                mission: Some(mission),
                lead: Some(lead),
            } => format!("worker of {lead}, with its mission {mission}"),
            Self::Worker {
                mission: Some(mission),
                ..
            } => format!("worker of {mission}"),
            Self::Worker {
                lead: Some(lead), ..
            } => format!("worker of {lead}"),
            Self::Worker { .. } => "worker".to_owned(),
            Self::Alone => "on its own".to_owned(),
        }
    }
}

/// Where a role comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoleSource {
    /// The registry of rex-cockpit, read and never written.
    Registry,
    /// volee launched the session in this role.
    Launched,
    /// The person linked it (`L`, `volee link`).
    Linked,
    /// An AI proposed it and the person validated it.
    Proposed,
}

impl RoleSource {
    /// Said under the role: `linked by you`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Registry => "from the rex-cockpit registry",
            Self::Launched => "launched by volee",
            Self::Linked => "linked by you",
            Self::Proposed => "proposed by its AI, validated by you",
        }
    }
}

/// One role kept in `roles.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleRecord {
    /// The session, by its id.
    pub session_id: String,
    /// Its name when linked, to read the file.
    #[serde(default)]
    pub name: Option<String>,
    /// The role.
    pub role: Role,
    /// [`RoleSource::Linked`] or [`RoleSource::Proposed`].
    pub source: RoleSource,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// The file: `roles.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolesFile {
    /// Always 1.
    #[serde(default)]
    pub version: u32,
    /// The roles, one per session.
    #[serde(default)]
    pub roles: Vec<RoleRecord>,
}

/// The name of the file, in the state directory.
pub const FILE: &str = "roles.json";

impl RolesFile {
    /// Sets the role of a session, replacing its earlier one.
    pub fn set(&mut self, record: RoleRecord) {
        self.version = 1;
        self.roles.retain(|r| r.session_id != record.session_id);
        self.roles.push(record);
    }
}

/// Links a session: `volee link`, the `L` window.
#[derive(Debug, Clone, Copy)]
pub struct RolesLink;

impl Method for RolesLink {
    const NAME: &'static str = "roles.link";
    type Params = LinkParams;
    type Output = Linked;
}

/// Parameters of [`RolesLink`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkParams {
    /// The session: its id, the start of its id, or its name. It must be
    /// listed and the choice must be single.
    pub session: String,
    /// The role to record.
    pub role: Role,
    /// [`RoleSource::Linked`] (the default) or [`RoleSource::Proposed`].
    #[serde(default = "linked")]
    pub source: RoleSource,
    /// The session of the agent that asks, when one runs the command.
    #[serde(default)]
    pub by: Option<String>,
}

fn linked() -> RoleSource {
    RoleSource::Linked
}

/// What was recorded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Linked {
    /// The session's id.
    pub session_id: String,
    /// Its name.
    pub name: Option<String>,
    /// The role it has now, in words.
    pub said: String,
    /// What happens to the notice of the role, in words.
    #[serde(default)]
    pub told: String,
    /// The words of the notice, to give to an AI that has no hook.
    #[serde(default)]
    pub notice: Option<String>,
}
