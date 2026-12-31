//! A mission of one agent that grows (ADR 0084): the fresh coordinator that is
//! proposed above its agents, what a client asks of the daemon to start one,
//! and the way back.
//!
//! The daemon starts nothing here (ADR 0015). It writes that the mission has a
//! coordinator from now on and gives what it knows of the mission; the client
//! that asked starts the session, as for any launch.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;

/// How many agents a mission nobody coordinates has when a coordinator is
/// proposed with no other fact (ADR 0084): a coordinator adds about a third
/// to what two workers cost, a quarter from three, and the works of three are seldom
/// apart.
pub const AGENTS_WITH_NO_FACT: usize = 3;

/// The measured fact a coordinator is proposed on. Never a guess from the
/// words of an agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fact", rename_all = "kebab-case")]
pub enum Fact {
    /// Two tasks name the same file or folder.
    Path {
        /// The path, as the first task writes it.
        path: String,
        /// The two agents, by name.
        one: String,
        other: String,
    },
    /// The task of one agent names the action another one does.
    Action {
        /// Who names it.
        who: String,
        /// The number of that action.
        action: u32,
        /// Whose it is.
        of: String,
    },
    /// So many agents work in it, with nothing else read.
    Many {
        /// How many.
        agents: usize,
    },
}

impl Fact {
    /// What was read, in one line.
    #[must_use]
    pub fn says(&self) -> String {
        match self {
            Self::Path { path, one, other } => {
                format!("the tasks of {one} and {other} both name {path}")
            }
            Self::Action { who, action, of } => {
                format!("the task of {who} names action {action}, which {of} does")
            }
            Self::Many { agents } => format!("{agents} agents work in it"),
        }
    }

    /// What names it in the id of an advice: the same fact is said once.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::Path { one, other, .. } => format!("path:{one}:{other}"),
            Self::Action { who, of, .. } => format!("action:{who}:{of}"),
            Self::Many { .. } => "many".to_owned(),
        }
    }
}

/// What a client does on the yes to an advice, when the act is a launch: the
/// daemon starts no agent, so the client that reads the yes does it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "does", rename_all = "kebab-case")]
pub enum Does {
    /// Start a fresh coordinator above the agents of this mission.
    Coordinate {
        /// The mission, as it was opened.
        mission: String,
    },
}

/// The mark a mission keeps of the coordinator it was given after it was
/// opened. Only the daemon writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grew {
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Who asked, in words.
    #[serde(default)]
    pub by: String,
    /// The name its launch had before: the way back gives it again.
    #[serde(default)]
    pub name_before: String,
    /// What else its launch said before, which the way back gives again.
    /// `None`: written by a volee that kept the name only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Box<Before>>,
    /// The agents that were told whom they report to, by session: each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told_to: Vec<String>,
}

/// What the launch of a mission said before it was turned into the launch of
/// its coordinator.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Before {
    /// Where it was opened.
    pub cwd: PathBuf,
    /// What somebody said of its session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<crate::records::SaidSession>,
    /// The options, the model and the worktree of its launch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_worktree: Option<bool>,
    /// When its agent was to start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<i64>,
}

/// Parameters of [`MissionGrow`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrowParams {
    /// The mission, by any of its names.
    pub mission: String,
    /// The name the client gives the session of the coordinator.
    pub name: String,
    /// The options of `claude` it starts it with, for a resume (ADR 0052).
    #[serde(default)]
    pub options: Vec<String>,
    /// Its model, as `--model` takes it.
    #[serde(default)]
    pub model: Option<String>,
    /// Where it starts.
    pub cwd: PathBuf,
    /// Asked by no one: the client launched an agent into the mission, and
    /// starts the coordinator only where the person set this practice to
    /// "volee looks after it" and a fact is read. Refused otherwise.
    #[serde(default)]
    pub by_setting: bool,
    /// The session of the agent that asks, as it says; the daemon reads the
    /// caller's process first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// **The one line a trial changes.** The whole path of a coordinator started by
/// volee itself was not seen twice in a row with real agents: until it is, a
/// coordinator is started only on a yes, and "volee looks after it" stays an
/// advice for this practice.
pub const ONLY_ON_A_YES: bool = true;

/// Why, in the one sentence the launch and the settings say while
/// [`ONLY_ON_A_YES`] holds.
pub const WHY_ONLY_ON_A_YES: &str = "volee asks before it starts a coordinator above a mission that grows, even where it \
     looks after this: in this version that start was not yet seen whole twice in a row";

/// What the daemon answers to [`MissionGrow`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grown {
    /// Whether the mission has a coordinator from now on, to be started.
    pub ok: bool,
    /// Why not, in one sentence; else what was read.
    #[serde(default)]
    pub message: String,
    /// What volee knows of the mission, whole, for the brief of the coordinator.
    #[serde(default)]
    pub handover: String,
    /// Asked "by the setting", and the setting does not ask for it here: no fact,
    /// or a position that is not "volee looks after it". Nothing is to be said
    /// of that; any other refusal is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
}

/// Turns an open mission nobody coordinates into one whose coordinator the
/// caller starts right after. For the person, or the lead above the mission.
#[derive(Clone, Copy, Debug)]
pub struct MissionGrow;

impl Method for MissionGrow {
    const NAME: &'static str = "mission.grow";
    type Params = GrowParams;
    type Output = Grown;
}

/// Parameters of [`MissionGrowBack`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackParams {
    /// The mission, by any of its names.
    pub mission: String,
    /// Why its coordinator did not start, when the client that asked for it
    /// says so. `None`: the way back, asked by the person or the lead above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// The session of the agent that asks, as it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// The way back: the mission is again what it was, under whoever asked for
/// it. Its agents are told once. The coordinator is told that it coordinates
/// nothing any more, and is stopped by nobody but the person.
#[derive(Clone, Copy, Debug)]
pub struct MissionGrowBack;

impl Method for MissionGrowBack {
    const NAME: &'static str = "mission.grow_back";
    type Params = BackParams;
    type Output = Acted;
}

/// A name for the coordinator of `mission` that none of `taken` has: the name
/// of the mission when it is free, which it is not when its first agent took
/// it (ADR 0061).
#[must_use]
pub fn free_name(mission: &str, taken: &[String]) -> String {
    let longest = crate::work::LONGEST_NAME;
    let is_free = |name: &str| !taken.iter().any(|one| one == name);
    if is_free(mission) {
        return mission.to_owned();
    }
    let cut = |end: &str| {
        let room = longest.saturating_sub(end.len());
        let start: String = mission.chars().take(room).collect();
        format!("{}{end}", start.trim_end_matches(['-', '_', '.']))
    };
    let mut ends = std::iter::once("-coordinator".to_owned())
        .chain((2..100).map(|n| format!("-coordinator-{n}")));
    ends.find_map(|end| Some(cut(&end)).filter(|name| is_free(name)))
        .unwrap_or_else(|| cut("-coordinator"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fact_says_what_was_read_in_one_line() {
        let path = Fact::Path {
            path: "src/cart.rs".to_owned(),
            one: "cart".to_owned(),
            other: "totals".to_owned(),
        };
        assert_eq!(
            path.says(),
            "the tasks of cart and totals both name src/cart.rs"
        );
        let action = Fact::Action {
            who: "totals".to_owned(),
            action: 2,
            of: "cart".to_owned(),
        };
        assert_eq!(
            action.says(),
            "the task of totals names action 2, which cart does"
        );
        assert_eq!(Fact::Many { agents: 3 }.says(), "3 agents work in it");
        for fact in [path, action, Fact::Many { agents: 3 }] {
            assert!(!fact.says().contains('\n'));
        }
    }

    #[test]
    fn the_coordinator_gets_a_name_no_agent_has() {
        let none: [String; 0] = [];
        assert_eq!(free_name("refunds", &none), "refunds");
        // The first agent of a mission has its name.
        let first = ["refunds".to_owned()];
        assert_eq!(free_name("refunds", &first), "refunds-coordinator");
        let both = ["refunds".to_owned(), "refunds-coordinator".to_owned()];
        assert_eq!(free_name("refunds", &both), "refunds-coordinator-2");
        let long = "a".repeat(crate::work::LONGEST_NAME);
        let name = free_name(&long, std::slice::from_ref(&long));
        assert!(crate::work::check_name(&name).is_ok(), "{name}");
        assert!(name.ends_with("-coordinator"), "{name}");
    }
}
