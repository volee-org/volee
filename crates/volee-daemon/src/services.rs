//! What the hook server and the actions of the socket share: the agents view,
//! the held requests, the pre-reviews, the risk rules and the actions on
//! finished changes.

use std::path::PathBuf;
use std::sync::Arc;

use crate::agents_view::Agents;
use crate::assess::Assessments;
use crate::decisions::Decisions;
use crate::review::Reviews;

/// The services, set when the hook server starts.
#[derive(Clone, Debug)]
pub(crate) struct Services {
    pub(crate) agents: Arc<Agents>,
    pub(crate) decisions: Arc<Decisions>,
    pub(crate) reviews: Option<Arc<Reviews>>,
    /// The risk of changes, from the rules, with the person's overrides.
    pub(crate) assessments: Option<Arc<Assessments>>,
    /// Claude Code's projects directory, where transcripts live.
    pub(crate) projects: Option<PathBuf>,
    /// Merge, fix requests and the journal.
    pub(crate) actions: Option<Arc<crate::actions::Actions>>,
    /// Where the notices of roles wait for a turn of their session.
    pub(crate) notices_file: Option<PathBuf>,
    /// Where the reports to parents wait for a turn of their parent.
    pub(crate) reports_file: Option<PathBuf>,
    /// The messages written for agents, and who carries them.
    pub(crate) post: Option<Arc<crate::letters::Post>>,
    /// Where the hook events are.
    pub(crate) database: Option<PathBuf>,
}

impl Services {
    /// The services over `agents`, reading transcripts where Claude Code
    /// puts them.
    pub(crate) fn detect(agents: Arc<Agents>, decisions: Arc<Decisions>) -> Self {
        let projects = std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".claude")))
            .map(|dir| dir.join("projects"));
        Self {
            agents,
            decisions,
            reviews: None,
            assessments: None,
            projects,
            actions: None,
            notices_file: None,
            reports_file: None,
            post: None,
            database: None,
        }
    }

    /// The rules, when there are any.
    pub(crate) fn rules(&self) -> Option<Arc<crate::rules::RulesService>> {
        self.assessments
            .as_ref()
            .map(|assessments| Arc::clone(assessments.rules()))
    }
}
