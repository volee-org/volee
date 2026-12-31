//! Where the daemon reads what it knows about a change from.

use std::sync::Arc;
use std::time::Duration;

use volee_git::{Forge, Git};

/// What the daemon reads git, the forge and the interface's files from. The
/// default reads nothing and runs no Claude Code: its settings have the AI
/// pre-review off, no wake of a parent, and a program that does not exist, so
/// a test that forgets to name a fake never reaches the real `claude` (and the
/// person's account).
pub struct EvidenceSources {
    /// git, for repositories, worktrees and delivery evidence.
    pub git: Option<Arc<dyn Git>>,
    /// How long an act waits for git to be read for the states of now. Past it,
    /// nothing is done.
    pub git_patience: Duration,
    /// The forge, for pull requests and their checks.
    pub forge: Option<Arc<dyn Forge>>,
    /// How the running programs are read, to keep a worktree one works in
    /// (the default sees none).
    pub programs: volee_mux::programs::ReadMachine,
    /// How the process of a caller and what runs it are read (ADR 0059). The
    /// default is the machine's: only a test says who calls.
    pub callers: volee_mux::process::ReadLine,
    /// How the AI that runs a process is read, for the hook that says which session a
    /// launch started. The default is the machine's.
    pub agent_at: volee_mux::programs::ReadAgent,
    /// The person's configuration: the names and base branches of the
    /// repositories it lists.
    pub settings: volee_config::Config,
    /// Where fix requests are delivered and confirmed (the default is the
    /// real Claude Code).
    pub fix: crate::actions::FixSources,
    /// The files the terminal interface's snapshot reads beside the daemon's
    /// own (the default reads none).
    pub ui: crate::ui::UiFiles,
    /// Shows a system notification for a new request when no terminal
    /// interface is open (the default shows none).
    pub notifier: Option<crate::notify::Notifier>,
    /// Plays a sound when an agent needs the person (the default plays none).
    pub chime: Option<crate::chime::Chime>,
    /// The delays of the reports and of the missions: the default is what the
    /// daemon runs with, and only a test gives shorter ones.
    pub pace: crate::pace::Pace,
}

impl Default for EvidenceSources {
    fn default() -> Self {
        let mut settings = volee_config::Config::default();
        settings.review.enabled = false;
        // A wake writes to a session's socket: never one of the person's.
        settings.reports.wake = false;
        "volee-no-claude-configured".clone_into(&mut settings.claude.command);
        Self {
            git: None,
            git_patience: Duration::from_secs(30),
            forge: None,
            programs: || Ok(Vec::new()),
            callers: volee_mux::process::line_of,
            agent_at: volee_mux::programs::agent_at,
            settings,
            fix: crate::actions::FixSources::default(),
            ui: crate::ui::UiFiles::default(),
            notifier: None,
            chime: None,
            pace: crate::pace::Pace::default(),
        }
    }
}

impl EvidenceSources {
    /// Reads from `git`, with no forge and no configured repository.
    pub fn git(git: Arc<dyn Git>) -> Self {
        Self {
            git: Some(git),
            ..Self::default()
        }
    }
}

impl std::fmt::Debug for EvidenceSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EvidenceSources")
            .field("git", &self.git.is_some())
            .field("forge", &self.forge.is_some())
            .finish_non_exhaustive()
    }
}
