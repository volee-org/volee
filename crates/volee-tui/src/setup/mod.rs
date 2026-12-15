//! The setup: what volee found on this machine, what it proposes to write,
//! what was written, and later the list of repositories. State and keys, no
//! IO: what must be read or written is returned as an [`Ask`], and comes back
//! as a [`Reply`]. Nothing is written without `↵` then `y`.
//!
//! The steps run one after the other from `Step::Found`. The theme chosen
//! between the first screen and the proposal is previewed at once and written
//! with the rest, never before (`theme` holds it).

pub(crate) mod host;
mod theme;
pub(crate) mod view;

#[cfg(test)]
pub(crate) mod tests;

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::KeyCode;
use volee_setup::{Detection, Repository};

use crate::launch::paths::{self, Suggestion};
use crate::theme::settings::Settings;
pub use host::SetupHost;
pub(crate) use theme::ThemeStep;

/// A line the person changed: what it is about, and its tick.
type Chosen = Vec<((Item, Option<PathBuf>), bool)>;

/// Where the setup is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The machine is being read.
    Looking,
    /// What was found.
    Found,
    /// The choice of the colors.
    Theme,
    /// What would be written.
    Proposal,
    /// What was written.
    Done,
    /// The repositories, once there is a `config.lua`.
    Repositories,
}

/// One line of the proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    /// A new `config.lua`.
    Config,
    /// One repository of that file, by its place in the detection.
    Repository(usize),
    /// The review of every finished work, a setting of that file.
    Review,
    /// The hooks of the repository at this place in the detection.
    Hooks(usize),
    /// The theme chosen, in `tui.json`.
    Theme,
}

/// One thing to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    /// A `config.lua`.
    Config {
        /// Its repositories.
        repositories: Vec<(String, PathBuf)>,
        /// Whether finished work is reviewed by itself.
        auto_review: bool,
    },
    /// The hooks of one repository.
    Hooks {
        /// Its name, to say what happened.
        name: String,
        /// Its main checkout.
        path: PathBuf,
    },
    /// The theme chosen, in `tui.json`.
    Theme(Settings),
}

/// What the setup asks of the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Look at the machine, with these typed repositories.
    Detect(Vec<PathBuf>),
    /// Write what was agreed to.
    Write(Vec<Task>),
    /// List the repository at this path.
    Add(PathBuf),
    /// Forget a repository of `repos.json`.
    Forget(String),
    /// Write (`true`) or remove the hooks of a repository.
    Hooks(PathBuf, bool),
    /// Open the setup session of Claude Code.
    Claude,
}

/// What comes back.
#[derive(Clone, Debug)]
pub enum Reply {
    /// The machine as read.
    Found(Box<Detection>),
    /// Each task and how it went.
    Wrote(Vec<(Task, Result<(), String>)>),
    /// One change of the repositories screen.
    Changed(Result<String, String>),
    /// The setup session: what to tell the person, or why there is none.
    Claude(Result<Vec<String>, String>),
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
}

/// A small thing on top of the screen that takes the keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Prompt {
    /// The path of a repository.
    Path {
        text: String,
        suggestions: Vec<Suggestion>,
        at: usize,
        refused: Option<String>,
    },
    /// `y` writes what is ticked.
    Write,
    /// `y` writes or removes the hooks of a repository.
    Hooks {
        name: String,
        path: PathBuf,
        on: bool,
    },
    /// `y` forgets a repository.
    Forget(String),
    /// A file read whole.
    Whole(Vec<String>),
}

/// Whether volee's hooks reach a repository, and from where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hooks {
    /// From its local settings, the file volee writes.
    Here,
    /// From a file volee does not write for it.
    Elsewhere(&'static str),
    /// volee's, for another daemon.
    OtherPort,
    /// None.
    No,
}

/// The hooks of `repository` as the machine has them.
pub(crate) fn hooks_of(found: &Detection, repository: &Repository) -> Hooks {
    let port = found.configuration.hook_port;
    // The project's settings, then its local ones.
    let project = repository.settings.first();
    let local = repository.settings.get(1);
    let reaches = |file: Option<&volee_setup::SettingsFile>| {
        file.is_some_and(|file| file.volee_ports.contains(&port))
    };
    if reaches(local) {
        Hooks::Here
    } else if reaches(project) {
        Hooks::Elsewhere(".claude/settings.json")
    } else if reaches(Some(&found.user_settings)) {
        Hooks::Elsewhere("~/.claude/settings.json")
    } else if [project, local, Some(&found.user_settings)]
        .into_iter()
        .flatten()
        .any(|file| file.volee > 0)
    {
        Hooks::OtherPort
    } else {
        Hooks::No
    }
}

/// The state of the setup.
#[derive(Clone, Debug)]
pub struct Wizard {
    pub(crate) step: Step,
    pub(crate) found: Option<Box<Detection>>,
    /// Repositories whose path the person typed.
    pub(crate) typed: Vec<PathBuf>,
    /// The person's changes, taken before a typed path joined the proposal.
    kept: Option<Chosen>,
    /// The line the arrows are on, of the proposal or of the repositories.
    pub(crate) cursor: usize,
    pub(crate) items: Vec<(Item, bool)>,
    pub(crate) prompt: Option<Prompt>,
    /// What was written, once it was.
    pub(crate) wrote: Vec<(Task, Result<(), String>)>,
    /// The theme step, once it was shown.
    pub(crate) theme: Option<ThemeStep>,
    /// One line to say until the next key.
    pub(crate) note: Option<String>,
    /// Whether something is being read or written.
    pub(crate) busy: bool,
}

impl Wizard {
    /// The setup, about to look at the machine.
    pub(crate) fn new() -> (Self, Ask) {
        let wizard = Self {
            step: Step::Looking,
            found: None,
            typed: Vec::new(),
            kept: None,
            cursor: 0,
            items: Vec::new(),
            prompt: None,
            wrote: Vec::new(),
            theme: None,
            note: None,
            busy: true,
        };
        (wizard, Ask::Detect(Vec::new()))
    }

    /// The step after the first screen.
    #[allow(clippy::unused_self)] // A later step will depend on the state.
    fn after_found(&self) -> Step {
        Step::Theme
    }

    /// Whether nothing was written in this run of the setup.
    pub(crate) fn nothing_written(&self) -> bool {
        matches!(
            self.step,
            Step::Looking | Step::Found | Step::Theme | Step::Proposal
        )
    }

    /// Takes what came back; what it returns is asked next.
    pub(crate) fn take(&mut self, reply: Reply) -> Option<Ask> {
        self.busy = false;
        match reply {
            Reply::Found(found) => {
                let configured = found.configuration.exists;
                // Taken before the path typed, if any, changed the proposal.
                let chosen = self.kept.take().unwrap_or_else(|| self.chosen());
                self.found = Some(found);
                match self.step {
                    Step::Looking => {
                        self.step = if configured {
                            Step::Repositories
                        } else {
                            Step::Found
                        };
                        self.cursor = 0;
                        self.items = self.propose();
                    }
                    Step::Found | Step::Theme | Step::Proposal => {
                        self.items = self.propose();
                        self.choose(&chosen);
                    }
                    Step::Done | Step::Repositories => {}
                }
                self.cursor = self.cursor.min(self.lines().saturating_sub(1));
                None
            }
            Reply::Wrote(wrote) => {
                self.wrote = wrote;
                self.step = Step::Done;
                None
            }
            // Opened, the setup makes way for its report (`App::setup_said`).
            Reply::Claude(said) => {
                self.note = said.err();
                None
            }
            Reply::Changed(said) => {
                self.note = Some(said.unwrap_or_else(|why| why));
                self.busy = true;
                Some(Ask::Detect(self.typed.clone()))
            }
        }
    }

    /// What a line is about, whatever its place after a new look.
    fn about(&self, item: Item) -> (Item, Option<PathBuf>) {
        let path = |at: usize| {
            let found = self.found.as_deref()?;
            Some(found.repositories.get(at)?.path.clone())
        };
        match item {
            Item::Repository(at) => (Item::Repository(0), path(at)),
            Item::Hooks(at) => (Item::Hooks(0), path(at)),
            Item::Config | Item::Review | Item::Theme => (item, None),
        }
    }

    /// The lines the person changed; the others follow what is found.
    fn chosen(&self) -> Chosen {
        let proposed = self.propose();
        self.items
            .iter()
            .filter(|line| !proposed.contains(line))
            .map(|(item, ticked)| (self.about(*item), *ticked))
            .collect()
    }

    /// Keeps the person's ticks on the lines that are still there.
    fn choose(&mut self, chosen: &[((Item, Option<PathBuf>), bool)]) {
        let ticks: Vec<bool> = self
            .items
            .iter()
            .map(|(item, ticked)| {
                let about = self.about(*item);
                chosen
                    .iter()
                    .find(|(was, _)| *was == about)
                    .map_or(*ticked, |(_, was)| *was)
            })
            .collect();
        for ((_, ticked), was) in self.items.iter_mut().zip(ticks) {
            *ticked = was;
        }
    }

    /// The proposal: a `config.lua` when there is none with its repositories,
    /// the review it may switch on, then the hooks of every repository that
    /// lacks them.
    fn propose(&self) -> Vec<(Item, bool)> {
        let Some(found) = &self.found else {
            return Vec::new();
        };
        let mut items = Vec::new();
        if !found.configuration.exists {
            items.push((Item::Config, true));
            // Ticked where a session runs, where volee was started, or where
            // the person typed.
            for (at, repository) in found.repositories.iter().enumerate() {
                if repository.exists {
                    let ticked = repository.sessions > 0
                        || repository.started_here
                        || self.typed.contains(&repository.path);
                    items.push((Item::Repository(at), ticked));
                }
            }
            // Unticked: it spends quota, so it waits for a yes.
            items.push((Item::Review, false));
        }
        for (at, repository) in found.repositories.iter().enumerate() {
            let hooks = hooks_of(found, repository);
            if repository.exists && !matches!(hooks, Hooks::Here | Hooks::Elsewhere(_)) {
                // Never ticked for a file git would commit (it holds a token),
                // nor to take over the hooks of another daemon.
                let ticked = hooks == Hooks::No
                    && (repository.sessions > 0 || repository.started_here)
                    && repository.hooks_file_ignored == Some(true);
                items.push((Item::Hooks(at), ticked));
            }
        }
        if self.chosen_theme().is_some() {
            items.push((Item::Theme, true));
        }
        items
    }

    /// The repositories of the detection that the repositories screen lists.
    pub(crate) fn rows(&self) -> Vec<&Repository> {
        self.found.as_deref().map_or_else(Vec::new, |found| {
            found
                .repositories
                .iter()
                .filter(|r| r.exists || r.listed_in.is_some())
                .collect()
        })
    }

    fn lines(&self) -> usize {
        match self.step {
            Step::Proposal => self.groups().len(),
            Step::Repositories => self.rows().len(),
            _ => 0,
        }
    }

    /// The lines of the proposal as the person sees and moves over them: one
    /// per repository, where listing it in `config.lua` and writing its hooks
    /// share the line. Each group holds the indexes of its items.
    pub(crate) fn groups(&self) -> Vec<Vec<usize>> {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for (index, (item, _)) in self.items.iter().enumerate() {
            let partner = match item {
                Item::Hooks(at) => self
                    .items
                    .iter()
                    .position(|(other, _)| *other == Item::Repository(*at)),
                _ => None,
            };
            match partner.and_then(|p| groups.iter_mut().find(|g| g.contains(&p))) {
                Some(group) => group.push(index),
                None => groups.push(vec![index]),
            }
        }
        groups
    }

    /// The repositories a new `config.lua` would list.
    pub(crate) fn listed(&self) -> Vec<(String, PathBuf)> {
        self.found.as_deref().map_or_else(Vec::new, |found| {
            self.items
                .iter()
                .filter_map(|(item, ticked)| match item {
                    Item::Repository(at) if *ticked => found.repositories.get(*at),
                    _ => None,
                })
                .map(|r| (r.name.clone(), r.path.clone()))
                .collect()
        })
    }

    /// Whether the review of every finished work is ticked.
    pub(crate) fn review(&self) -> bool {
        self.items.contains(&(Item::Review, true))
    }

    /// What `y` writes. The review is a line of `config.lua`, not a task of
    /// its own.
    pub(crate) fn tasks(&self) -> Vec<Task> {
        let Some(found) = &self.found else {
            return Vec::new();
        };
        self.items
            .iter()
            .filter(|(_, ticked)| *ticked)
            .filter_map(|(item, _)| match item {
                Item::Config => Some(Task::Config {
                    repositories: self.listed(),
                    auto_review: self.review(),
                }),
                // Lines of `config.lua`, not tasks of their own.
                Item::Repository(_) | Item::Review => None,
                Item::Hooks(at) => found.repositories.get(*at).map(|r| Task::Hooks {
                    name: r.name.clone(),
                    path: r.path.clone(),
                }),
                Item::Theme => self.chosen_theme().cloned().map(Task::Theme),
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
            return self.prompt_key(key, host);
        }
        match key {
            KeyCode::Char('q') => return Outcome::Quit,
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
            KeyCode::Char('s')
                if matches!(self.step, Step::Found | Step::Repositories)
                    && self.found.as_ref().is_some_and(|f| f.claude.supported) =>
            {
                return self.ask(Ask::Claude);
            }
            KeyCode::Char('c') if self.step != Step::Done => {
                return self.ask(Ask::Detect(self.typed.clone()));
            }
            _ => return self.step_key(key, host),
        }
        Outcome::Stay
    }

    fn step_key(&mut self, key: KeyCode, host: &dyn SetupHost) -> Outcome {
        match (self.step, key) {
            (Step::Found, KeyCode::Enter) => self.go_on(),
            (Step::Theme, KeyCode::Left) => {
                self.step = Step::Found;
                self.cursor = 0;
            }
            (Step::Found, KeyCode::Char('+')) => self.type_path(String::new(), &host.home()),
            (Step::Proposal, KeyCode::Char(' ')) => {
                // One key for the whole line: all off when all are on, else all on.
                if let Some(group) = self.groups().get(self.cursor) {
                    let on = !group.iter().all(|i| self.items[*i].1);
                    for i in group {
                        self.items[*i].1 = on;
                    }
                }
            }
            (Step::Proposal, KeyCode::Left) => {
                self.step = Step::Theme;
                self.cursor = 0;
            }
            (Step::Proposal, KeyCode::Char('o')) => self.read_whole(host),
            (Step::Proposal, KeyCode::Enter) => {
                if self.tasks().is_empty() {
                    self.note = Some("Nothing is ticked: nothing to write.".to_owned());
                } else {
                    self.prompt = Some(Prompt::Write);
                }
            }
            (Step::Done, KeyCode::Enter) => return Outcome::Close,
            (Step::Repositories, KeyCode::Char('+')) => {
                // The seen repository under the arrows is offered to add.
                let start = self
                    .rows()
                    .get(self.cursor)
                    .filter(|r| r.listed_in.is_none())
                    .map(|r| volee_config::with_tilde(&r.path, &host.home()))
                    .unwrap_or_default();
                self.type_path(start, &host.home());
            }
            (Step::Repositories, KeyCode::Char(' ')) => self.ask_hooks(),
            (Step::Repositories, KeyCode::Char('x')) => self.ask_forget(),
            _ => {}
        }
        Outcome::Stay
    }

    fn go_on(&mut self) {
        let Some(found) = &self.found else {
            return;
        };
        if !found.claude.supported {
            self.note = Some(format!(
                "volee needs Claude Code {} or later: nothing is proposed.",
                found.claude.minimum
            ));
        } else if self.items.is_empty() {
            self.note = Some("Nothing to write: esc closes.".to_owned());
        } else {
            self.step = self.after_found();
            self.cursor = 0;
        }
    }

    fn type_path(&mut self, text: String, home: &Path) {
        let suggestions = paths::suggest(&text, home);
        self.prompt = Some(Prompt::Path {
            text,
            suggestions,
            at: 0,
            refused: None,
        });
    }

    /// `o`: the whole of what the line under the arrows would write.
    fn read_whole(&mut self, host: &dyn SetupHost) {
        let Some(found) = &self.found else {
            return;
        };
        // On a repository line, the hooks are what has a file to show.
        let at = self.groups().get(self.cursor).and_then(|group| {
            group
                .iter()
                .find(|i| matches!(self.items[**i].0, Item::Hooks(_)))
                .or(group.first())
                .copied()
        });
        let lines = match at.and_then(|i| self.items.get(i)) {
            Some((Item::Config | Item::Repository(_) | Item::Review, _)) => {
                view::config_text(self, &host.home(), host.command())
                    .lines()
                    .map(str::to_owned)
                    .collect()
            }
            Some((Item::Theme, _)) => {
                let Some(chosen) = self.chosen_theme() else {
                    return;
                };
                let name = chosen.theme.as_deref().unwrap_or_default();
                vec![format!(
                    "{}: theme = \"{name}\"",
                    crate::theme::settings::FILE
                )]
            }
            Some((Item::Hooks(at), _)) => {
                let Some(repository) = found.repositories.get(*at) else {
                    return;
                };
                match host.hooks_preview(&repository.path) {
                    Ok(text) => text.lines().map(str::to_owned).collect(),
                    Err(why) => vec![why],
                }
            }
            None => return,
        };
        self.prompt = Some(Prompt::Whole(lines));
    }

    fn ask_hooks(&mut self) {
        let Some(found) = &self.found else {
            return;
        };
        let Some(repository) = self.rows().get(self.cursor).copied() else {
            return;
        };
        if !repository.exists {
            self.note = Some(format!("{} is not there.", repository.path.display()));
            return;
        }
        let on = match hooks_of(found, repository) {
            Hooks::Here => false,
            Hooks::No | Hooks::OtherPort => true,
            Hooks::Elsewhere(file) => {
                self.note = Some(format!(
                    "volee's hooks come from {file}, which this screen does not write."
                ));
                return;
            }
        };
        self.prompt = Some(Prompt::Hooks {
            name: repository.name.clone(),
            path: repository.path.clone(),
            on,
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

    fn prompt_key(&mut self, key: KeyCode, host: &dyn SetupHost) -> Outcome {
        let Some(prompt) = self.prompt.take() else {
            return Outcome::Stay;
        };
        match prompt {
            Prompt::Path {
                mut text,
                mut suggestions,
                mut at,
                mut refused,
            } => {
                let home = host.home();
                let mut typed = false;
                match key {
                    KeyCode::Esc => return Outcome::Stay,
                    KeyCode::Char(c) => {
                        text.push(c);
                        typed = true;
                    }
                    KeyCode::Backspace => {
                        text.pop();
                        typed = true;
                    }
                    KeyCode::Up => at = at.saturating_sub(1),
                    KeyCode::Down => at = (at + 1).min(suggestions.len().saturating_sub(1)),
                    KeyCode::Tab => {
                        if let Some(completed) = paths::complete(&text, &suggestions, at, &home) {
                            text = completed;
                            typed = true;
                        }
                    }
                    KeyCode::Enter => match host.main_checkout(&paths::expand(&text, &home)) {
                        Ok(path) => return self.add(path),
                        Err(why) => refused = Some(why),
                    },
                    _ => {}
                }
                if typed {
                    suggestions = paths::suggest(&text, &home);
                    at = 0;
                    refused = None;
                }
                self.prompt = Some(Prompt::Path {
                    text,
                    suggestions,
                    at,
                    refused,
                });
                Outcome::Stay
            }
            Prompt::Write if key == KeyCode::Char('y') => {
                let tasks = self.tasks();
                self.ask(Ask::Write(tasks))
            }
            Prompt::Hooks { path, on, .. } if key == KeyCode::Char('y') => {
                self.ask(Ask::Hooks(path, on))
            }
            Prompt::Forget(name) if key == KeyCode::Char('y') => self.ask(Ask::Forget(name)),
            Prompt::Write | Prompt::Hooks { .. } | Prompt::Forget(_) | Prompt::Whole(_) => {
                Outcome::Stay
            }
        }
    }

    /// A typed repository: on the first screens it joins what was found and
    /// is written with the rest; later it goes in `repos.json`.
    fn add(&mut self, path: PathBuf) -> Outcome {
        if self.step == Step::Repositories {
            return self.ask(Ask::Add(path));
        }
        // What the person changed so far, judged against the proposal they
        // saw: the typed path ticks its line, which is not a change of theirs.
        self.kept = Some(self.chosen());
        self.typed.push(path);
        let typed = self.typed.clone();
        self.ask(Ask::Detect(typed))
    }

    /// Text pasted while a path is typed.
    pub(crate) fn paste(&mut self, pasted: &str, host: &dyn SetupHost) {
        if matches!(self.prompt, Some(Prompt::Path { .. })) {
            for c in pasted.trim_end_matches(['\r', '\n']).chars() {
                let c = if c.is_control() { ' ' } else { c };
                self.prompt_key(KeyCode::Char(c), host);
            }
        }
    }
}
