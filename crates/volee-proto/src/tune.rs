//! The settings of one agent: what they are today, what can be changed, and
//! the change that waits (ADR 0067).
//!
//! Claude Code only takes other options when a session starts, so a change
//! stops the agent and resumes its conversation. A change is only ever asked
//! by the person, or by the lead above the agent for its model and effort.

use serde::{Deserialize, Serialize};

use volee_core::state::AgentState;

use crate::act::{Acted, AgentRef};
use crate::methods::Method;
use crate::ui::{Snapshot, UiAgent};

/// One setting of an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Field {
    /// The model.
    Model,
    /// The effort.
    Effort,
    /// The permission mode.
    PermissionMode,
    /// Whether the lead answers its questions for the person (ADR 0031).
    LeadAnswers,
}

impl Field {
    /// All of them, in the order they are shown.
    pub const ALL: [Self; 4] = [
        Self::Model,
        Self::Effort,
        Self::PermissionMode,
        Self::LeadAnswers,
    ];

    /// Its name in a sentence.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Effort => "effort",
            Self::PermissionMode => "permission mode",
            Self::LeadAnswers => "\"the lead answers for it\"",
        }
    }

    /// Whether changing it stops the agent and resumes it. The last one is
    /// volee's own.
    #[must_use]
    pub fn restarts(self) -> bool {
        self != Self::LeadAnswers
    }
}

/// The efforts Claude Code takes.
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The permission modes volee offers. Not `bypassPermissions`, which asks
/// nothing, nor `dontAsk`, which refuses in silence.
pub const MODES: [&str; 4] = ["manual", "acceptEdits", "auto", "plan"];

/// What a mode that [asks](asks_before_a_command) means for the person, as they
/// read it before their yes.
pub const MODE_ASKS: &str = "In this mode it may ask you before a command, `volee done` included";

/// Whether an agent in the permission mode `mode` may ask the person before a
/// command that no rule allows. In `plan` it does when Claude Code has no auto
/// mode there, or is told not to use it for plans.
#[must_use]
pub fn asks_before_a_command(mode: &str) -> bool {
    matches!(mode, "manual" | "acceptEdits" | "plan")
}

/// Where a value is known from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    /// Its last turn ran with it: Claude Code said so.
    Turn,
    /// It was asked at its launch, and no turn said it yet.
    Launch,
    /// The last change set it, and no turn said it since.
    Change,
    /// The person chose it for this agent.
    Agent,
    /// It follows the general setting.
    General,
    /// Nothing says it.
    #[default]
    Unknown,
}

/// The value of a setting today, and whether it can be changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    /// Which one.
    pub field: Field,
    /// Its value; `None` when nothing says it.
    pub value: Option<String>,
    /// Where it is known from.
    pub source: Source,
    /// Why it cannot be changed for this agent; `None` when it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<String>,
}

/// What a change does to the conversation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    /// It goes on in the same session.
    Same,
    /// Claude Code goes on in a copy of it, under another session id, and the
    /// first one stays ended.
    #[default]
    Copy,
}

/// The header by which a `SessionStart` hook says the folder Claude Code gave its
/// session for its temporary files (`CLAUDE_JOB_DIR`), when it gave one. It is not
/// one of the pane variables: those are handed to what volee launches, and this one
/// never is.
pub const JOB_DIR_HEADER: &str = "x-volee-job-dir";

/// What volee knows of the folder Claude Code gives a background session for its
/// temporary files (`$CLAUDE_JOB_DIR/tmp`). Claude Code removes it with the session
/// when the session is taken out of its list, which a change in the same session
/// does: so only an agent whose folder is known and empty goes on in the same
/// session (ADR 0067). Entries are counted, never named nor read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "known")]
pub enum Temporary {
    /// Nothing says where the folder is, or it could not be counted: it is
    /// taken as holding something.
    #[default]
    Unknown,
    /// It is known, and holds nothing.
    Empty,
    /// It holds `count` entries, in `folder`.
    Holds {
        /// How many entries, at the first level.
        count: usize,
        /// The folder, as Claude Code named it.
        folder: std::path::PathBuf,
    },
}

impl Temporary {
    /// What a change does to these files, as the one who asks is told before
    /// their yes; `None` when there is nothing to say. `way` is how the
    /// conversation goes on.
    #[must_use]
    pub fn said(&self, way: Way) -> Option<String> {
        match (self, way) {
            // The same session only ever goes with an empty folder.
            (_, Way::Same) | (Self::Empty, Way::Copy) => None,
            (Self::Holds { count, folder }, Way::Copy) => Some(format!(
                "Its temporary files ({count} in {}) stay there, with the old session: its \
                 copy gets an empty folder of its own, and is told where they are",
                folder.display()
            )),
            (Self::Unknown, Way::Copy) => Some(
                "Its temporary files ($CLAUDE_JOB_DIR/tmp), if it wrote some, stay with the \
                 old session: its copy gets an empty folder of its own"
                    .to_owned(),
            ),
        }
    }
}

/// The settings of one agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tuning {
    /// Its session.
    pub session_id: String,
    /// Its name.
    pub name: String,
    /// Its settings, in the order of [`Field::ALL`].
    pub settings: Vec<Setting>,
    /// How its conversation goes on after a change of the first three.
    pub way: Way,
    /// The tokens of its conversation, as its last reply counted them: what
    /// another model reads again without its cache.
    #[serde(default)]
    pub context_tokens: Option<u64>,
    /// What runs with it and ends with it.
    #[serde(default)]
    pub ends_with_it: Vec<Ends>,
    /// Its permission mode was changed in its session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode_moved: Option<ModeMoved>,
    /// What is known of its temporary files, which decides [`Tuning::way`].
    #[serde(default)]
    pub temporary: Temporary,
    /// The newest change asked for it.
    #[serde(default)]
    pub change: Option<Change>,
}

impl Tuning {
    /// The setting `field`.
    #[must_use]
    pub fn setting(&self, field: Field) -> Option<&Setting> {
        self.settings.iter().find(|setting| setting.field == field)
    }
}

/// A permission mode that is not the one volee wrote down when the person chose
/// it: it was changed in the session. A start gives none, so that the
/// conversation keeps its own, unless the change names one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeMoved {
    /// The one written down.
    pub chosen: String,
    /// The one its hooks say now.
    pub now: String,
}

impl ModeMoved {
    /// What the person reads before the yes.
    #[must_use]
    pub fn said(&self) -> String {
        let Self { chosen, now } = self;
        format!(
            "Its permission mode is {now} today, and you had chosen {chosen}. It comes back in \
             {now}: volee does not set {chosen} again. To have another one, choose it here"
        )
    }
}

/// How the id of a request about the settings of an agent starts.
pub const CARD_PREFIX: &str = "tune:";

/// Something that runs with an agent, and ends when it is stopped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ends {
    /// Its id, which the yes carries back ([`AskParams::seen`]).
    pub id: String,
    /// What it is, in one short line.
    pub what: String,
    /// Nothing but a mark says that it is the agent's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncertain: bool,
}

impl Ends {
    /// Those proven to be the agent's own, then the others.
    pub fn sorted(all: &[Self]) -> impl Iterator<Item = &Self> {
        let of = |uncertain| all.iter().filter(move |ends| ends.uncertain == uncertain);
        of(false).chain(of(true))
    }

    /// What the person reads of it, the same everywhere.
    pub fn said(&self) -> String {
        if self.uncertain {
            format!(
                "Not sure that it is its own, may end with it: {}",
                self.what
            )
        } else {
            format!("Ends with it: {}", self.what)
        }
    }
}

/// Whether the lead answers for one agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Answers {
    /// As the general setting says.
    General,
    /// Yes, whatever the general setting says.
    Yes,
    /// No, whatever the general setting says.
    No,
}

impl Answers {
    /// The agent's own value; `None` follows the general setting.
    #[must_use]
    pub fn own(self) -> Option<bool> {
        match self {
            Self::General => None,
            Self::Yes => Some(true),
            Self::No => Some(false),
        }
    }
}

/// The settings to change: only those that are named.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wanted {
    /// A model, as `--model` takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// An effort of [`EFFORTS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// A permission mode of [`MODES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<String>,
    /// Whether its lead answers for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_answers: Option<Answers>,
}

impl Wanted {
    /// The settings it names.
    #[must_use]
    pub fn fields(&self) -> Vec<Field> {
        let named = [
            self.model.is_some(),
            self.effort.is_some(),
            self.permission_mode.is_some(),
            self.lead_answers.is_some(),
        ];
        let all = Field::ALL.into_iter().zip(named);
        all.filter(|(_, named)| *named).map(|(f, _)| f).collect()
    }

    /// Whether it needs the agent to be stopped and resumed.
    #[must_use]
    pub fn restarts(&self) -> bool {
        self.fields().into_iter().any(Field::restarts)
    }

    /// In words: `model sonnet, effort high`.
    #[must_use]
    pub fn words(&self) -> String {
        let named = [
            ("model", &self.model),
            ("effort", &self.effort),
            ("permission mode", &self.permission_mode),
        ];
        let mut words: Vec<String> = named
            .into_iter()
            .filter_map(|(name, value)| Some(format!("{name} {}", value.as_ref()?)))
            .collect();
        words.extend(self.lead_answers.map(|answers| {
            match answers {
                Answers::General => "lead answers as set for all",
                Answers::Yes => "lead answers yes",
                Answers::No => "lead answers no",
            }
            .to_owned()
        }));
        words.join(", ")
    }
}

/// How far a change got.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Progress {
    /// It waits until the agent rests; `why` says what for.
    Waiting {
        /// What it waits for.
        why: String,
    },
    /// Something runs now that was not there at the yes, or the agent is in
    /// another session: nothing was touched, and it needs a new yes.
    AskAgain {
        /// What changed.
        why: String,
    },
    /// The agent is stopped for it, and comes back in a few seconds.
    Stopped,
    /// The agent runs again with it, in `session_id`: another one than before
    /// when its conversation went on in a copy.
    Back {
        /// The session it goes on in.
        session_id: String,
        /// Its model is another one, and no turn proved yet that it exists.
        #[serde(default)]
        model_to_confirm: bool,
    },
    /// It was not done; `restored` says whether the agent runs as before.
    Failed {
        /// What went wrong.
        why: String,
        /// It runs again with the settings it had.
        restored: bool,
    },
    /// It was let go before anything was touched: cancelled, or the agent
    /// ended.
    Dropped {
        /// Why.
        why: String,
    },
}

impl Progress {
    /// Whether something is still to come.
    #[must_use]
    pub fn open(&self) -> bool {
        matches!(
            self,
            Self::Waiting { .. } | Self::AskAgain { .. } | Self::Stopped
        )
    }

    /// Whether the change can still be let go: nothing was touched.
    #[must_use]
    pub fn can_be_cancelled(&self) -> bool {
        matches!(self, Self::Waiting { .. } | Self::AskAgain { .. })
    }
}

/// A change asked for an agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// What is asked.
    pub wanted: Wanted,
    /// The name of the lead that asked; `None` for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// When it was asked, in milliseconds since the Unix epoch.
    pub asked_at: i64,
    /// Since when it is where it is.
    pub since: i64,
    /// How far it got.
    pub progress: Progress,
    /// Nobody could see for a while what became of the agent it stopped: why,
    /// and what the person can do. volee goes on looking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doubt: Option<String>,
    /// The person said that this agent is gone: the change ends, and what waited for
    /// the agent is not delivered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}

impl Change {
    /// Whether the agent was stopped for it and was not seen since: only the person
    /// can say that it is gone.
    #[must_use]
    pub fn is_lost(&self) -> bool {
        self.progress == Progress::Stopped && self.doubt.is_some()
    }

    /// Whether the change can be let go.
    #[must_use]
    pub fn can_be_let_go(&self) -> bool {
        self.progress.can_be_cancelled() || self.is_lost()
    }
}

/// The settings of an agent today.
#[derive(Debug, Clone, Copy)]
pub struct TuneRead;

impl Method for TuneRead {
    const NAME: &'static str = "tune.read";
    type Params = AgentRef;
    type Output = Tuning;
}

/// Asks for a change. One asked while another waits takes its place, for the
/// settings it names.
#[derive(Debug, Clone, Copy)]
pub struct TuneAsk;

impl Method for TuneAsk {
    const NAME: &'static str = "tune.ask";
    type Params = AskParams;
    type Output = Acted;
}

/// Parameters of [`TuneAsk`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskParams {
    /// The session of the agent.
    pub session_id: String,
    /// What to change.
    pub wanted: Wanted,
    /// The ids of what was shown to end with it ([`Tuning::ends_with_it`]).
    /// Anything else that runs at the stop asks again.
    #[serde(default)]
    pub seen: Vec<String>,
    /// The session of the agent that asks, as it says; empty for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// Lets go of a change that still waits.
#[derive(Debug, Clone, Copy)]
pub struct TuneCancel;

impl Method for TuneCancel {
    const NAME: &'static str = "tune.cancel";
    type Params = CancelParams;
    type Output = Acted;
}

/// Parameters of [`TuneCancel`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelParams {
    /// The session of the agent.
    pub session_id: String,
    /// The session of the agent that asks, as it says; empty for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// What an agent does or waits for that a change of its settings lets end first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    /// A question of its own, or a permission, waits for an answer.
    Answer,
    /// A subagent of it works.
    Subagent,
    /// It is in a turn.
    Turn,
}

impl Busy {
    /// What keeps `agent` from being at rest, as `snapshot` shows it. The daemon
    /// decides by it, and what a window says before the yes is read from it too.
    #[must_use]
    pub fn of(snapshot: &Snapshot, agent: &UiAgent) -> Option<Self> {
        let mut cards = snapshot.decisions.iter();
        if cards.any(|card| card.session_id == agent.session_id && !card.is_about_settings()) {
            return Some(Self::Answer);
        }
        if agent.runs_a_subagent() {
            return Some(Self::Subagent);
        }
        match agent.state {
            // A turn that failed is over: a model that does not exist is put back
            // from there, and what is asked of the agent can be what mends it.
            Some(AgentState::Idle | AgentState::Done | AgentState::Failed) => None,
            Some(AgentState::NeedsInput { .. }) => Some(Self::Answer),
            _ => Some(Self::Turn),
        }
    }

    /// Why the change waits.
    #[must_use]
    pub fn why(self) -> &'static str {
        match self {
            Self::Answer => "it waits for an answer",
            Self::Subagent => "a subagent of it works",
            Self::Turn => "it works: the change waits for the end of its turn",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_says_what_it_names_and_whether_it_restarts() {
        let wanted = Wanted {
            model: Some("sonnet".to_owned()),
            effort: Some("high".to_owned()),
            ..Wanted::default()
        };
        assert_eq!(wanted.words(), "model sonnet, effort high");
        assert!(wanted.restarts());
        let own = Wanted {
            lead_answers: Some(Answers::No),
            ..Wanted::default()
        };
        assert_eq!(own.fields(), [Field::LeadAnswers]);
        assert!(!own.restarts());
        assert_eq!(Wanted::default().fields(), []);
    }

    #[test]
    fn progress_reads_as_one_word_on_the_wire() {
        let back = Progress::Back {
            session_id: "s2".to_owned(),
            model_to_confirm: true,
        };
        let text = serde_json::to_string(&back).unwrap();
        assert_eq!(
            text,
            r#"{"state":"back","session_id":"s2","model_to_confirm":true}"#
        );
        assert!(!back.open());
        assert!(Progress::Stopped.open());
        assert!(!Progress::Stopped.can_be_cancelled());
    }
}
