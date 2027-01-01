//! The guided start (ADR 0021): what volee found on this machine, two or three
//! simple choices, then an AI that registers the projects, or the person by
//! hand. State and keys, no IO: what must be read or written is returned as an
//! [`Ask`], and comes back as a [`Reply`]. Nothing is written without `↵`
//! then `y`.
//!
//! The steps run one after the other from `Step::Found`. The theme chosen on
//! the way is previewed at once and written with the other choices, never
//! before (`theme` holds it).

pub(crate) mod host;
mod language;
mod practice;
mod sessions;
mod theme;
pub(crate) mod view;

#[cfg(test)]
mod refused_tests;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;
use std::path::PathBuf;

use ratatui::crossterm::event::KeyCode;
use volee_proto::settings::{Setting, Source};
use volee_setup::proposal::Proposal;
use volee_setup::{Ai, Detection, Progress, Repository};

use crate::theme::settings::Settings;
pub use host::{AgentLink, Launched, SetupHost};
pub use sessions::RoleChoice;
pub(crate) use sessions::SessionsStep;
pub(crate) use theme::ThemeStep;

/// Where the setup is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The machine is being read.
    Looking,
    /// What was found.
    Found,
    /// The language of the AI, asked once (ADR 0091).
    Language,
    /// The choice of the colors.
    Theme,
    /// What volee does of good practice by itself, asked once (ADR 0079).
    Practice,
    /// The few choices, and what would be written.
    Choices,
    /// Which AI registers the projects.
    Ai,
    /// The AI's session works; volee follows it.
    Following,
    /// The projects, ticked by the person.
    Projects,
    /// The sessions already running, each with its role.
    Sessions,
    /// What was written and what volee knows now.
    Done,
    /// The projects volee knows, once there is a `config.lua`.
    Known,
}

/// One line of the choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    /// Connect volee to the AIs found.
    Agents,
    /// The review of every finished work, a setting the daemon keeps.
    Review,
    /// lazygit offered first by the diff, in `tui.json`.
    Lazygit,
    /// The theme chosen, in `tui.json`.
    Theme,
}

/// One thing to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    /// A `config.lua` for the person to fill: volee puts no choice in it, since
    /// what it says wins over what is chosen in volee.
    Config,
    /// Whether finished work is reviewed by itself, kept by the daemon in
    /// `settings.json` (ADR 0066).
    Review(bool),
    /// What volee does of good practice by itself, kept by the daemon in
    /// `settings.json` (ADR 0079).
    Practice(volee_core::practice::Position),
    /// The language of the AI, kept by the daemon (ADR 0091): the name the
    /// person typed, or nothing when they passed and the guess stays a guess.
    Language(Option<String>),
    /// The connection to the AIs found (`volee agents setup`).
    Agents,
    /// The theme chosen, in `tui.json`.
    Theme(Settings),
    /// lazygit offered first by the diff, in `tui.json`.
    Lazygit,
    /// A project, listed in `repos.json`.
    Project {
        /// Its name, to say what happened.
        name: String,
        /// Its main checkout.
        path: PathBuf,
    },
    /// The roles of the sessions already running.
    Roles(Vec<RoleChoice>),
    /// A project volee ignores from now on.
    Ignore {
        /// Its name, to say what happened.
        name: String,
        /// Its main checkout.
        path: PathBuf,
        /// Why.
        reason: String,
    },
}

/// What the setup asks of the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Look at the machine.
    Detect,
    /// Write what was agreed to.
    Write(Vec<Task>),
    /// How the AI's session is doing, after a short wait.
    Follow,
    /// List the repository at this path.
    Add(PathBuf),
    /// Forget a repository of `repos.json`.
    Forget(String),
    /// Connect volee to the AIs found.
    Connect,
    /// Open the AI's session.
    Claude,
    /// Start the lead `name` in `dir`.
    StartLead {
        /// The model it runs on; Claude Code's default when absent.
        model: Option<String>,
        /// Its name.
        name: String,
        /// Where it starts.
        dir: PathBuf,
    },
}

/// What comes back.
#[derive(Clone, Debug)]
pub enum Reply {
    /// The machine as read, and whether volee is connected to each AI.
    Found(Box<Detection>, Result<Vec<AgentLink>, String>),
    /// Each task and how it went.
    Wrote(Vec<(Task, Result<(), String>)>),
    /// One change of the projects screen.
    Changed(Result<String, String>),
    /// The AI's session: what to tell the person, or why there is none.
    Claude(Result<Launched, String>),
    /// How the session is doing.
    Followed(Box<Progress>),
    /// The lead started: what to tell the person, or why it did not.
    Lead(Result<Launched, String>),
}

/// What a key asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Still in the setup.
    Stay,
    /// Leave it.
    Close,
    /// Leave volee.
    Quit,
    /// Play the demo over the interface; the setup stays under it.
    Demo,
    /// Ask the machine.
    Ask(Ask),
    /// Open a program in volee's own terminal, over the setup.
    Terminal(crate::terminal::Attach),
    /// Open the AI's session again, in volee's own terminal.
    Reopen(crate::terminal::Attach),
}

/// A small thing on top of the screen that takes the keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Prompt {
    /// `y` writes what is ticked.
    Write,
    /// `y` lists a project seen.
    Add { name: String, path: PathBuf },
    /// `y` forgets a project.
    Forget(String),
    /// `y` connects volee to the AIs.
    Connect,
    /// A file read whole.
    Whole(Vec<String>),
}

/// The state of the setup.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct Wizard {
    pub(crate) step: Step,
    pub(crate) found: Option<Box<Detection>>,
    /// Whether volee is connected to each AI, as last read.
    pub(crate) agents: Result<Vec<AgentLink>, String>,
    /// The automatic review as the daemon said it is, when it did.
    pub(crate) review: Option<Setting>,
    /// The line the arrows are on, of the current list.
    pub(crate) cursor: usize,
    /// The choices and their ticks.
    pub(crate) items: Vec<(Item, bool)>,
    /// The projects the person ticked or left, by path; the others follow what
    /// is found.
    chosen: HashMap<PathBuf, bool>,
    /// The projects the person ignores (`Z`) or takes back, by path; the
    /// others follow what the AI proposed to ignore.
    ignoring: HashMap<PathBuf, bool>,
    /// What the AI proposed, once it did.
    proposal: Option<Proposal>,
    /// The rows of that proposal.
    proposed: Vec<Repository>,
    pub(crate) prompt: Option<Prompt>,
    /// What was written, once it was.
    pub(crate) wrote: Vec<(Task, Result<(), String>)>,
    /// The theme step, once it was shown.
    pub(crate) theme: Option<ThemeStep>,
    /// The line chosen on the question of good practice, when this setup asks it.
    pub(crate) practice: Option<usize>,
    /// The field of the language of the AI, when this setup asks it.
    pub(crate) language: Option<language::LanguageStep>,
    /// What the AI's session opening said.
    pub(crate) told: Vec<String>,
    /// How the session is doing, once it was seen at least once.
    pub(crate) session: Option<&'static str>,
    /// Whether it was ever listed: it has ended when it was and is gone.
    pub(crate) seen_session: bool,
    /// The person asked for the result now.
    now: bool,
    /// The projects listed, as the last light look says.
    pub(crate) listed: Vec<(String, PathBuf)>,
    /// One line to say until the next key.
    pub(crate) note: Option<String>,
    /// Whether something is being read or written.
    pub(crate) busy: bool,
    /// The list is already written: the last screen comes as soon as the
    /// machine is read.
    finished: bool,
    /// The sessions step, built when the last screen comes.
    pub(crate) sessions: Option<SessionsStep>,
    /// The sessions step is due once the machine is read again.
    sessions_next: bool,
    /// The sessions step was passed: it is not shown twice.
    sessions_done: bool,
    /// The AI's session still works while its list is on screen: a later
    /// proposal replaces the one shown.
    watching: bool,
    /// The AI's session as it was opened, to open it again.
    pub(crate) reopen: Option<crate::terminal::Attach>,
    /// The AI's session did not start: `t` opens Claude Code where it would.
    pub(crate) refused: bool,
    /// Claude Code is open for that: the session starts again once it is closed.
    pub(crate) asking: bool,
    /// How many times the session was looked at without being listed.
    pub(crate) unlisted_looks: u32,
    /// The lead that was started, for the last screen.
    pub(crate) lead_started: Option<String>,
    /// The lead to start once the roles are recorded.
    lead_pending: Option<(String, PathBuf, Option<String>)>,
    /// The person's home directory, where a lead starts when the projects
    /// share no folder.
    pub(crate) home: PathBuf,
}

impl Wizard {
    /// The setup that was done elsewhere (`volee setup` in a terminal): it
    /// reads the machine and shows its last screen.
    pub(crate) fn finished() -> (Self, Ask) {
        let (mut wizard, ask) = Self::new();
        wizard.finished = true;
        (wizard, ask)
    }

    /// The setup, about to look at the machine.
    pub(crate) fn new() -> (Self, Ask) {
        let wizard = Self {
            step: Step::Looking,
            found: None,
            agents: Ok(Vec::new()),
            review: None,
            cursor: 0,
            items: Vec::new(),
            chosen: HashMap::new(),
            ignoring: HashMap::new(),
            proposal: None,
            proposed: Vec::new(),
            prompt: None,
            wrote: Vec::new(),
            theme: None,
            practice: None,
            language: None,
            told: Vec::new(),
            session: None,
            seen_session: false,
            now: false,
            listed: Vec::new(),
            note: None,
            busy: true,
            finished: false,
            sessions: None,
            sessions_next: false,
            sessions_done: false,
            watching: false,
            reopen: None,
            refused: false,
            asking: false,
            unlisted_looks: 0,
            lead_started: None,
            lead_pending: None,
            home: PathBuf::new(),
        };
        (wizard, Ask::Detect)
    }

    /// Whether nothing was written in this run of the setup.
    pub(crate) fn nothing_written(&self) -> bool {
        matches!(
            self.step,
            Step::Looking
                | Step::Found
                | Step::Language
                | Step::Theme
                | Step::Practice
                | Step::Choices
        )
    }

    /// Takes what came back; what it returns is asked next.
    #[allow(clippy::too_many_lines)] // one arm per reply
    pub(crate) fn take(&mut self, reply: Reply) -> Option<Ask> {
        self.busy = false;
        match reply {
            Reply::Found(found, agents) => {
                let configured = found.configuration.exists;
                self.found = Some(found);
                self.agents = agents;
                self.items = self.choices();
                if self.step == Step::Looking {
                    self.step = if self.finished {
                        self.sessions_next = true;
                        Step::Done
                    } else if configured {
                        Step::Known
                    } else if self.language_is_asked_first() {
                        Step::Language
                    } else {
                        Step::Found
                    };
                    self.cursor = 0;
                }
                if self.step == Step::Projects && self.watching {
                    return Some(Ask::Follow);
                }
                if self.step == Step::Done && self.sessions_next && !self.sessions_done {
                    self.sessions_next = false;
                    self.sessions_done = true;
                    let built = self
                        .found
                        .as_deref()
                        .map(|found| SessionsStep::build(found, &self.home))
                        .filter(|step| !step.is_empty());
                    if let Some(step) = built {
                        self.sessions = Some(step);
                        self.step = Step::Sessions;
                        self.cursor = 0;
                    }
                }
                self.cursor = self.cursor.min(self.lines().saturating_sub(1));
                None
            }
            Reply::Wrote(wrote) => {
                let failed = wrote.iter().any(|(_, outcome)| outcome.is_err());
                let projects = wrote
                    .iter()
                    .any(|(task, _)| matches!(task, Task::Project { .. } | Task::Ignore { .. }));
                let roles = wrote.iter().any(|(task, _)| matches!(task, Task::Roles(_)));
                self.wrote = wrote;
                self.cursor = 0;
                if roles {
                    // The roles are recorded; the lead, if one was asked for,
                    // starts now.
                    return Some(match self.lead_pending.take() {
                        Some((name, dir, model)) => Ask::StartLead { name, dir, model },
                        None => self.finish(),
                    });
                }
                if projects || failed {
                    self.sessions_next = !self.sessions_done;
                    // Said on the last screen, with what volee knows now.
                    return Some(self.finish());
                }
                // The choices are made: the AI comes next.
                self.step = Step::Ai;
                self.cursor = self.first_usable().unwrap_or(0);
                None
            }
            // The session works: volee follows it.
            Reply::Claude(Ok(launched)) => {
                self.refused = false;
                // What was said while it started, or of a refusal before, is over.
                self.note = None;
                self.told = launched.lines;
                self.step = Step::Following;
                self.cursor = 0;
                self.seen_session = false;
                self.now = false;
                self.session = None;
                Some(Ask::Follow)
            }
            Reply::Claude(Err(why)) => {
                self.refused = true;
                // On as many lines as it takes, whatever its own were.
                let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
                self.note = Some(format!(
                    "Not started yet. Claude Code says: {why} · It often asks you to trust \
                     volee's empty folder first: t opens Claude Code there, in volee. Answer, \
                     close it, and the session starts. m goes on without an AI."
                ));
                None
            }
            Reply::Followed(progress) => {
                if self.step == Step::Projects && self.watching {
                    return self.watch(*progress);
                }
                if self.step != Step::Following {
                    return None;
                }
                self.listed = progress.listed;
                self.session = progress.session;
                self.seen_session |= progress.session.is_some();
                self.unlisted_looks = if self.seen_session {
                    0
                } else {
                    self.unlisted_looks + 1
                };
                if progress.proposal != self.proposal {
                    self.proposed = progress
                        .proposal
                        .iter()
                        .flat_map(|p| p.projects.iter().chain(&p.ignore))
                        .map(proposed_row)
                        .collect();
                    self.proposal = progress.proposal;
                    // The list is shown as soon as it is handed over.
                    if !self.proposed.is_empty() {
                        // The session may hand over another list: keep looking
                        // while it works.
                        self.watching = !matches!(progress.session, None | Some("ended"));
                        return Some(self.after_session());
                    }
                }
                let over = self.now
                    || (self.seen_session && matches!(progress.session, None | Some("ended")));
                Some(if over {
                    self.after_session()
                } else {
                    Ask::Follow
                })
            }
            Reply::Lead(done) => {
                match done {
                    Ok(launched) => {
                        self.told = launched.lines;
                        self.lead_started = self
                            .sessions
                            .as_ref()
                            .and_then(|s| s.lead.as_ref())
                            .map(|lead| lead.name.clone());
                    }
                    Err(why) => self.note = Some(format!("The lead did not start: {why}")),
                }
                Some(self.finish())
            }
            Reply::Changed(said) => {
                self.note = Some(said.unwrap_or_else(|why| why));
                self.busy = true;
                Some(Ask::Detect)
            }
        }
    }

    /// A look at the session while its list is shown: the last proposal is
    /// the one that counts.
    fn watch(&mut self, progress: Progress) -> Option<Ask> {
        if progress.proposal != self.proposal {
            self.proposed = progress
                .proposal
                .iter()
                .flat_map(|p| p.projects.iter().chain(&p.ignore))
                .map(proposed_row)
                .collect();
            self.proposal = progress.proposal;
            self.cursor = self.cursor.min(self.lines().saturating_sub(1));
        }
        self.listed = progress.listed;
        if matches!(progress.session, None | Some("ended")) {
            self.watching = false;
            return None;
        }
        Some(Ask::Follow)
    }

    /// The session is over: what the AI proposed is shown to be validated;
    /// without a proposal, the last screen.
    fn after_session(&mut self) -> Ask {
        if self.proposed.is_empty() {
            self.sessions_next = !self.sessions_done;
            return self.finish();
        }
        self.step = Step::Projects;
        self.cursor = 0;
        self.busy = true;
        Ask::Detect
    }

    /// The last screen, once the machine is read again.
    fn finish(&mut self) -> Ask {
        self.step = Step::Done;
        self.cursor = 0;
        self.busy = true;
        Ask::Detect
    }

    /// The choices: connect the AIs that are not, the review, the theme.
    fn choices(&self) -> Vec<(Item, bool)> {
        let was = |item: Item| self.items.iter().find(|(i, _)| *i == item).map(|(_, t)| *t);
        let mut items = Vec::new();
        if self.to_connect() {
            items.push((Item::Agents, was(Item::Agents).unwrap_or(true)));
        }
        // What config.lua says is an answer already: the settings change it.
        if self.review_is_written().is_none() {
            // Unticked until somebody chose: it spends quota, so it waits for a
            // yes.
            let chosen = |review: &&Setting| review.source == Source::Chosen;
            let on = self.review.as_ref().filter(chosen).is_some_and(Setting::on);
            items.push((Item::Review, was(Item::Review).unwrap_or(on)));
        }
        // Unticked: volee's own diff is the one that shows the whole change.
        if self.has_lazygit() {
            items.push((Item::Lazygit, was(Item::Lazygit).unwrap_or(false)));
        }
        if self.chosen_theme().is_some() {
            items.push((Item::Theme, true));
        }
        items
    }

    fn has_lazygit(&self) -> bool {
        self.found
            .as_deref()
            .is_some_and(|found| found.tools.iter().any(|t| t.found && t.name == "lazygit"))
    }

    /// Whether there is an AI volee works with that it is not connected to.
    pub(crate) fn to_connect(&self) -> bool {
        let usable = self
            .found
            .as_deref()
            .is_some_and(|found| found.ais.iter().any(|ai| ai.usable));
        usable
            && match &self.agents {
                Ok(links) => links.is_empty() || links.iter().any(|link| !link.connected),
                // Not readable: offered, and the write says why it fails.
                Err(_) => true,
            }
    }

    /// The AIs of the detection, usable first.
    pub(crate) fn ais(&self) -> Vec<&Ai> {
        let Some(found) = &self.found else {
            return Vec::new();
        };
        let mut ais: Vec<&Ai> = found.ais.iter().collect();
        ais.sort_by_key(|ai| !ai.usable);
        ais
    }

    fn first_usable(&self) -> Option<usize> {
        self.ais().iter().position(|ai| ai.usable)
    }

    /// The projects the person may take: the ones not listed yet that an AI
    /// worked in or left a mark in, a session runs in, or volee started in.
    pub(crate) fn candidates(&self) -> Vec<&Repository> {
        if !self.proposed.is_empty() {
            // What the AI proposed, minus what is listed already.
            return self
                .proposed
                .iter()
                .filter(|r| r.exists && !self.is_listed(&r.path))
                .collect();
        }
        self.found.as_deref().map_or_else(Vec::new, |found| {
            found
                .repositories
                .iter()
                .filter(|r| r.exists && r.listed_in.is_none())
                .filter(|r| r.sessions > 0 || r.started_here || !r.ais.is_empty())
                .collect()
        })
    }

    /// How many other projects volee knows under a path (the list, the
    /// proposal, what was found): what ignoring a folder that is not a
    /// repository takes along, since an ignored path covers everything under it.
    pub(crate) fn known_under(&self, path: &std::path::Path) -> usize {
        let mut seen = std::collections::BTreeSet::new();
        let found = self.found.as_deref().into_iter().flat_map(|f| {
            f.repositories
                .iter()
                .filter(|r| r.exists)
                .map(|r| r.path.as_path())
        });
        let proposed = self.proposed.iter().map(|r| r.path.as_path());
        let listed = self.listed.iter().map(|(_, p)| p.as_path());
        for other in found.chain(proposed).chain(listed) {
            if other != path && other.starts_with(path) {
                seen.insert(other);
            }
        }
        seen.len()
    }

    fn is_listed(&self, path: &std::path::Path) -> bool {
        self.listed.iter().any(|(_, listed)| listed == path)
            || self.found.as_deref().is_some_and(|found| {
                found
                    .repositories
                    .iter()
                    .any(|r| r.path == path && r.listed_in.is_some())
            })
    }

    /// Whether the project is to be ignored: the AI said so and the person
    /// did not take it back, or the person pressed `Z`.
    pub(crate) fn is_ignored(&self, repository: &Repository) -> bool {
        self.ignoring
            .get(&repository.path)
            .copied()
            .unwrap_or_else(|| {
                self.proposal
                    .as_ref()
                    .is_some_and(|p| p.ignore.iter().any(|i| i.path == repository.path))
            })
    }

    /// Whether a project is ticked: where a session runs, where volee was
    /// started, or where an AI volee works with left its marks.
    pub(crate) fn ticked(&self, repository: &Repository) -> bool {
        if self.is_ignored(repository) {
            return false;
        }
        if !self.proposed.is_empty() {
            return self.chosen.get(&repository.path).copied().unwrap_or(true);
        }
        self.chosen
            .get(&repository.path)
            .copied()
            .unwrap_or_else(|| {
                let usable = |id: &str| {
                    self.found
                        .as_deref()
                        .is_some_and(|f| f.ais.iter().any(|ai| ai.usable && ai.id == id))
                };
                repository.sessions > 0
                    || repository.started_here
                    || repository.ais.iter().any(|id| usable(id))
            })
    }

    /// The projects volee lists, with where they are listed.
    pub(crate) fn known(&self) -> Vec<&Repository> {
        self.found.as_deref().map_or_else(Vec::new, |found| {
            found
                .repositories
                .iter()
                .filter(|r| r.listed_in.is_some())
                .collect()
        })
    }

    /// The rows of the `Known` step: the projects listed, then the seen ones.
    /// What the arrows are on, for the lists that change by themselves.
    pub(crate) fn line(&self) -> Option<String> {
        let path = |row: &&Repository| row.path.display().to_string();
        match self.step {
            Step::Ai => self.ais().get(self.cursor).map(|ai| ai.id.to_owned()),
            Step::Projects => self.candidates().get(self.cursor).map(path),
            Step::Known => self.rows().get(self.cursor).map(path),
            Step::Sessions => self.sessions.as_ref()?.line_at(self.cursor),
            _ => None,
        }
    }

    pub(crate) fn rows(&self) -> Vec<&Repository> {
        let mut rows = self.known();
        rows.extend(self.candidates());
        rows
    }

    fn lines(&self) -> usize {
        match self.step {
            Step::Practice => volee_core::practice::Position::ALL.len(),
            Step::Language => 1,
            Step::Choices => self.items.len(),
            Step::Ai => self.ais().len(),
            Step::Projects => self.candidates().len(),
            Step::Sessions => self.sessions.as_ref().map_or(0, SessionsStep::lines),
            Step::Known => self.rows().len(),
            _ => 0,
        }
    }

    /// The automatic review, when `config.lua` says it.
    pub(crate) fn review_is_written(&self) -> Option<&Setting> {
        let written = |review: &&Setting| review.source == Source::ConfigLua;
        self.review.as_ref().filter(written)
    }

    /// What `y` writes on the choices. `config.lua` is written once, when there
    /// is none, and a setting only when it changes.
    pub(crate) fn tasks(&self) -> Vec<Task> {
        let Some(found) = &self.found else {
            return Vec::new();
        };
        let mut tasks = Vec::new();
        if !found.configuration.exists {
            tasks.push(Task::Config);
        }
        for (item, ticked) in &self.items {
            match item {
                Item::Agents if *ticked => tasks.push(Task::Agents),
                Item::Theme if *ticked => {
                    tasks.extend(self.chosen_theme().cloned().map(Task::Theme));
                }
                Item::Lazygit if *ticked => tasks.push(Task::Lazygit),
                // Nobody said: it is off.
                Item::Review if *ticked != self.review.as_ref().is_some_and(Setting::on) => {
                    tasks.push(Task::Review(*ticked));
                }
                Item::Agents | Item::Review | Item::Lazygit | Item::Theme => {}
            }
        }
        tasks.extend(self.chosen_practice().map(Task::Practice));
        tasks.extend(self.language_task());
        tasks
    }

    /// What `y` writes on the projects.
    pub(crate) fn project_tasks(&self) -> Vec<Task> {
        self.candidates()
            .into_iter()
            .filter_map(|r| {
                if self.is_ignored(r) {
                    Some(Task::Ignore {
                        name: r.name.clone(),
                        path: r.path.clone(),
                        reason: r.seen.last().cloned().unwrap_or_default(),
                    })
                } else {
                    self.ticked(r).then(|| Task::Project {
                        name: r.name.clone(),
                        path: r.path.clone(),
                    })
                }
            })
            .collect()
    }

    fn ask(&mut self, ask: Ask) -> Outcome {
        self.busy = true;
        Outcome::Ask(ask)
    }

    /// A key press.
    pub(crate) fn key(&mut self, key: KeyCode, host: &dyn SetupHost) -> Outcome {
        self.note = None;
        if self.prompt.is_some() {
            return self.prompt_key(key);
        }
        // The lead's name is being typed: every key is a letter of it.
        if self.step == Step::Sessions
            && let Some(sessions) = &mut self.sessions
            && sessions.lead.as_ref().is_some_and(|lead| lead.editing)
        {
            sessions.type_name(key);
            return Outcome::Stay;
        }
        // The language is being typed: every key is a letter of it, and `esc`
        // passes the step, not the setup.
        if self.step == Step::Language && !self.busy {
            self.language_key(key);
            return Outcome::Stay;
        }
        match key {
            KeyCode::Char('q') => return Outcome::Quit,
            // Not out of the start: its last screen says what comes next.
            KeyCode::Esc if self.step == Step::Sessions && !self.busy => {
                self.sessions = None;
                return Outcome::Ask(self.finish());
            }
            KeyCode::Esc => return Outcome::Close,
            KeyCode::Char('D') if matches!(self.step, Step::Looking | Step::Found) => {
                return Outcome::Demo;
            }
            _ => {}
        }
        // Nothing else is taken while the machine is read or written.
        if self.busy {
            return Outcome::Stay;
        }
        match key {
            KeyCode::Up | KeyCode::Char('k') => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                self.cursor = (self.cursor + 1).min(self.lines().saturating_sub(1));
            }
            KeyCode::Char('c') if !matches!(self.step, Step::Done | Step::Following) => {
                return self.ask(Ask::Detect);
            }
            _ => return self.step_key(key, host),
        }
        Outcome::Stay
    }

    #[allow(clippy::too_many_lines)] // one arm per key of a step
    fn step_key(&mut self, key: KeyCode, host: &dyn SetupHost) -> Outcome {
        match (self.step, key) {
            (Step::Found, KeyCode::Enter) => self.go_on(),
            (Step::Found, KeyCode::Left) if self.language.is_some() => {
                self.step = Step::Language;
                self.cursor = 0;
            }
            (Step::Theme, KeyCode::Left) => {
                self.step = Step::Found;
                self.cursor = 0;
            }
            (Step::Practice, KeyCode::Left) => {
                self.step = Step::Theme;
                self.cursor = 0;
            }
            (Step::Practice, KeyCode::Enter) => self.keep_practice(),
            (Step::Choices, KeyCode::Left) => self.before_choices(),
            (Step::Choices, KeyCode::Char(' ')) => {
                if let Some((_, ticked)) = self.items.get_mut(self.cursor) {
                    *ticked = !*ticked;
                }
            }
            (Step::Choices, KeyCode::Char('o')) => self.read_whole(host),
            (Step::Choices, KeyCode::Enter) => self.prompt = Some(Prompt::Write),
            (Step::Ai, KeyCode::Enter) => return self.start_session(),
            (Step::Ai, KeyCode::Char('t')) if self.refused => match host.ask_there() {
                Ok(attach) => {
                    self.asking = true;
                    return Outcome::Terminal(attach);
                }
                Err(why) => self.note = Some(why),
            },
            (Step::Ai, KeyCode::Char('m')) => {
                self.step = Step::Projects;
                self.cursor = 0;
            }
            (Step::Projects, KeyCode::Char(' ')) => {
                if let Some(path) = self.candidates().get(self.cursor).map(|r| r.path.clone()) {
                    let on = !self
                        .candidates()
                        .get(self.cursor)
                        .is_some_and(|r| self.ticked(r));
                    self.chosen.insert(path.clone(), on);
                    // Taking a project back from the ignored ones.
                    if on {
                        self.ignoring.insert(path, false);
                    }
                }
            }
            // `Z`: ignore the project, or take it back.
            (Step::Projects, KeyCode::Char('Z')) => {
                if let Some(path) = self.candidates().get(self.cursor).map(|r| r.path.clone()) {
                    let now = self
                        .candidates()
                        .get(self.cursor)
                        .is_some_and(|r| self.is_ignored(r));
                    self.ignoring.insert(path, !now);
                }
            }
            // The one Enter that validates the whole list.
            (Step::Projects, KeyCode::Enter) => {
                if self.project_tasks().is_empty() && self.candidates().is_empty() {
                    // No project to list: on to what comes next, not a dead end.
                    self.sessions_next = !self.sessions_done;
                    return Outcome::Ask(self.finish());
                } else if self.project_tasks().is_empty() {
                    self.note = Some("Nothing is ticked: nothing to list.".to_owned());
                } else {
                    return self.write();
                }
            }
            (Step::Sessions, KeyCode::Char(' ')) => {
                let cursor = self.cursor;
                if let Some(sessions) = &mut self.sessions {
                    sessions.toggle(cursor);
                }
            }
            (Step::Sessions, KeyCode::Left | KeyCode::Right) => {
                let cursor = self.cursor;
                if let Some(sessions) = &mut self.sessions {
                    sessions.cycle(cursor, key == KeyCode::Right);
                }
            }
            (Step::Sessions, KeyCode::Tab) => {
                let cursor = self.cursor;
                if let Some(sessions) = &mut self.sessions {
                    sessions.next_under(cursor);
                }
            }
            (Step::Sessions, KeyCode::Char('m')) => {
                let cursor = self.cursor;
                if let Some(sessions) = &mut self.sessions
                    && sessions.on_lead(cursor)
                {
                    sessions.next_model();
                }
            }
            (Step::Sessions, KeyCode::Char('e')) => {
                let cursor = self.cursor;
                if let Some(sessions) = &mut self.sessions
                    && sessions.on_lead(cursor)
                    && let Some(lead) = &mut sessions.lead
                {
                    lead.editing = true;
                }
            }
            // The one Enter that validates the whole list.
            (Step::Sessions, KeyCode::Enter) => return self.write_sessions(),
            // Back into the session, where it is.
            (Step::Following, KeyCode::Enter) if self.reopen.is_some() => {
                if let Some(attach) = self.reopen.clone() {
                    return Outcome::Reopen(attach);
                }
            }
            (Step::Following, KeyCode::Enter | KeyCode::Char('n')) => {
                // A last look first: a list handed over a second ago is not
                // read yet.
                self.now = true;
                return Outcome::Ask(Ask::Follow);
            }
            (Step::Done, KeyCode::Enter) => return Outcome::Close,
            (Step::Projects, KeyCode::Left) | (Step::Known, KeyCode::Char('s')) => {
                self.step = Step::Ai;
                self.cursor = self.first_usable().unwrap_or(0);
            }
            (Step::Known, KeyCode::Char('g')) => {
                if self.to_connect() {
                    self.prompt = Some(Prompt::Connect);
                } else {
                    self.note = Some("volee is connected to the AIs it works with.".to_owned());
                }
            }
            (Step::Known, KeyCode::Char(' ')) => self.ask_add(),
            (Step::Known, KeyCode::Char('x')) => self.ask_forget(),
            _ => {}
        }
        Outcome::Stay
    }

    /// `↵` on the sessions: records every ticked role, then starts the lead
    /// when it is ticked.
    fn write_sessions(&mut self) -> Outcome {
        let Some(sessions) = &self.sessions else {
            return Outcome::Stay;
        };
        if sessions.count() == 0 {
            self.note = Some("Nothing is ticked: no role to record.".to_owned());
            return Outcome::Stay;
        }
        let choices = sessions.choices();
        let lead = sessions.lead_to_create();
        match (choices.is_empty(), lead) {
            (false, lead) => {
                self.lead_pending = lead;
                self.ask(Ask::Write(vec![Task::Roles(choices)]))
            }
            (true, Some((name, dir, model))) => self.ask(Ask::StartLead { name, dir, model }),
            (true, None) => Outcome::Stay,
        }
    }

    fn go_on(&mut self) {
        let Some(found) = &self.found else {
            return;
        };
        if !found.claude.supported && !found.ais.iter().any(|ai| ai.usable) {
            self.note = Some(format!(
                "volee needs Claude Code {} or later: nothing is proposed.",
                found.claude.minimum
            ));
        } else {
            self.step = Step::Theme;
            self.cursor = 0;
        }
    }

    /// `↵` on an AI: its session, when volee works with it.
    fn start_session(&mut self) -> Outcome {
        let Some(ai) = self.ais().get(self.cursor).copied() else {
            return Outcome::Stay;
        };
        if let Some(why) = ai.why_not.clone().filter(|_| !ai.usable) {
            self.note = Some(format!("{}: {why}.", ai.name));
            return Outcome::Stay;
        }
        self.ask(Ask::Claude)
    }

    /// `↵` then `y` on the last step of the choices or the projects.
    fn write(&mut self) -> Outcome {
        let tasks = if self.step == Step::Projects {
            self.project_tasks()
        } else {
            self.tasks()
        };
        if tasks.is_empty() {
            // Nothing to write on the choices: on to the AI.
            self.step = Step::Ai;
            self.cursor = self.first_usable().unwrap_or(0);
            return Outcome::Stay;
        }
        self.ask(Ask::Write(tasks))
    }

    /// `o`: the whole of what the choices would write.
    fn read_whole(&mut self, host: &dyn SetupHost) {
        let mut lines = Vec::new();
        for task in self.tasks() {
            match task {
                Task::Config => lines.extend(
                    view::config_text(&host.home(), host.command())
                        .lines()
                        .map(str::to_owned),
                ),
                Task::Review(on) => lines.push(format!(
                    "{}: review.auto = {on}",
                    volee_config::chosen::Kept::Settings.file()
                )),
                Task::Language(kept) => lines.push(match kept {
                    Some(name) => format!(
                        "{}: ai.language = \"{name}\"",
                        volee_config::chosen::Kept::Settings.file()
                    ),
                    None => format!(
                        "{}: ai.language_asked = \"skipped\"",
                        volee_config::chosen::Kept::Settings.file()
                    ),
                }),
                Task::Practice(position) => lines.push(format!(
                    "{}: practice.position = \"{}\"",
                    volee_config::chosen::Kept::Settings.file(),
                    position.word()
                )),
                Task::Theme(chosen) => lines.push(format!(
                    "{}: theme = \"{}\"",
                    crate::theme::settings::FILE,
                    chosen.theme.as_deref().unwrap_or_default()
                )),
                Task::Lazygit => {
                    lines.push(format!(
                        "{}: diff = \"lazygit\"",
                        crate::theme::settings::FILE
                    ));
                }
                Task::Agents => {
                    lines.push(format!("{} agents setup", host.command()));
                    lines.push("  volee's hooks, added to the account settings".to_owned());
                    let files: Vec<String> = host
                        .agents_status()
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|link| link.file.as_ref())
                        .map(|file| file.display().to_string())
                        .collect();
                    if files.is_empty() {
                        lines.push("of each AI that is connected.".to_owned());
                    }
                    lines.extend(files.into_iter().map(|file| format!("  {file}")));
                }
                Task::Project { .. } | Task::Ignore { .. } | Task::Roles(_) => {}
            }
            lines.push(String::new());
        }
        lines.pop();
        self.prompt = Some(Prompt::Whole(lines));
    }

    fn ask_add(&mut self) {
        let Some(repository) = self.rows().get(self.cursor).copied() else {
            return;
        };
        if repository.listed_in.is_some() {
            self.note = Some(format!("{} is listed already.", repository.name));
            return;
        }
        self.prompt = Some(Prompt::Add {
            name: repository.name.clone(),
            path: repository.path.clone(),
        });
    }

    fn ask_forget(&mut self) {
        let Some(repository) = self.rows().get(self.cursor).copied() else {
            return;
        };
        match repository.listed_in {
            Some(volee_config::REPOS_FILE) => {
                self.prompt = Some(Prompt::Forget(repository.name.clone()));
            }
            Some(_) => {
                self.note = Some(format!(
                    "{} is listed in config.lua, which volee never rewrites: remove it there.",
                    repository.name
                ));
            }
            None => self.note = Some(format!("{} is not in the list.", repository.name)),
        }
    }

    fn prompt_key(&mut self, key: KeyCode) -> Outcome {
        let Some(prompt) = self.prompt.take() else {
            return Outcome::Stay;
        };
        match prompt {
            Prompt::Write if key == KeyCode::Char('y') => self.write(),
            Prompt::Add { path, .. } if key == KeyCode::Char('y') => self.ask(Ask::Add(path)),
            Prompt::Forget(name) if key == KeyCode::Char('y') => self.ask(Ask::Forget(name)),
            Prompt::Connect if key == KeyCode::Char('y') => self.ask(Ask::Connect),
            Prompt::Write
            | Prompt::Add { .. }
            | Prompt::Forget(_)
            | Prompt::Connect
            | Prompt::Whole(_) => Outcome::Stay,
        }
    }
}

/// A row for a project the AI proposed, with its reason.
fn proposed_row(proposed: &volee_setup::proposal::Proposed) -> Repository {
    Repository {
        name: proposed
            .path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        path: proposed.path.clone(),
        exists: proposed.path.is_dir(),
        listed_in: None,
        seen: if proposed.note.is_empty() {
            Vec::new()
        } else {
            vec![proposed.note.clone()]
        },
        sessions: 0,
        started_here: false,
        ais: Vec::new(),
        marks: Vec::new(),
    }
}
