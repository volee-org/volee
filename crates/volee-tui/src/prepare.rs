//! What prepares a worktree before its agent (ADR 0053), on screen: the project
//! window, where the person agrees to the exact commands, and the window of an
//! agent that did not start yet.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Color;
use volee_proto::act::Acted;
use volee_proto::blocking;
use volee_proto::prepare::{
    CARD_PREFIX, Choice, ChooseParams, LaunchRef, LookParams, MAY_RUN, NO_SCRIPTS, NOT_WATCHED,
    Phase, Preparation, PrepareAbandon, PrepareCancel, PrepareChoose, PrepareLook, Proposal,
    ScriptLine, TRUST, WithScripts,
};
use volee_proto::ui::UiAgent;

use crate::act::draw::{Line, blank, framed, honest, text_width, typed_box, wrapped};
use crate::act::{GUARD_MS, Mode, Reply};
use crate::app::{App, Connection, Effect, Report};
use crate::launch::{self, Setup};
use crate::theme::{self, bold, fg};

/// What is asked of the daemon, or of a launch that waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Read what would prepare a project.
    Look(LookParams),
    /// Keep what the person chose; the launch goes on after.
    Choose(Box<ChooseParams>),
    /// Try again, or start the agent without its preparation.
    GoOn {
        /// The launch.
        launch: String,
        /// Without its preparation.
        without: bool,
    },
    /// Stop what runs.
    Stop(String),
    /// Give the launch up.
    GiveUp(String),
}

impl Ask {
    /// Whether it does something, rather than read.
    pub(crate) fn changes(&self) -> bool {
        !matches!(self, Self::Look(_))
    }
}

/// What came of it.
#[derive(Clone, Debug)]
pub enum Said {
    /// What would prepare the project.
    Seen(Box<Proposal>),
    /// Something was done, or refused.
    Done(Acted),
}

/// Does what is asked. Off the loop: it waits for the daemon.
pub(crate) fn perform(setup: &Setup, ask: Ask) -> Result<Said, String> {
    let quick = Duration::from_secs(60);
    let socket = &setup.socket;
    let words = |error: blocking::BlockingError| error.to_string();
    let going = |launch: &str, without| {
        let (ok, message) = match launch::prepare::resume(setup, launch, without) {
            Ok(said) => (true, said),
            Err(why) => (false, why),
        };
        Acted { ok, message }
    };
    let acted = match ask {
        Ask::Look(params) => {
            return blocking::call::<PrepareLook>(socket, params, quick)
                .map(|seen| Said::Seen(Box::new(seen)))
                .map_err(words);
        }
        Ask::Choose(params) => {
            let launch = params.launch.clone();
            let mut acted =
                blocking::call::<PrepareChoose>(socket, *params, quick).map_err(words)?;
            if let (true, Some(launch)) = (acted.ok, launch) {
                let next = going(&launch, false);
                acted.ok = next.ok;
                acted.message = format!("{} {}", acted.message, next.message);
            }
            acted
        }
        Ask::GoOn { launch, without } => going(&launch, without),
        Ask::Stop(launch) => {
            blocking::call::<PrepareCancel>(socket, LaunchRef { launch }, quick).map_err(words)?
        }
        Ask::GiveUp(launch) => {
            let params = LaunchRef {
                launch: launch.clone(),
            };
            let acted = blocking::call::<PrepareAbandon>(socket, params, quick).map_err(words)?;
            if acted.ok {
                launch::prepare::forget(setup, &launch);
            }
            acted
        }
    };
    Ok(Said::Done(acted))
}

/// The window open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Window {
    /// An agent that did not start yet: its launch.
    Agent(String),
    /// What prepares a project.
    Project(Box<Project>),
}

/// The project window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Project {
    dir: PathBuf,
    /// The launch that waits for the answer.
    launch: Option<String>,
    seen: Option<Proposal>,
    /// The commands, one a line, as the person wrote them.
    pub(crate) commands: String,
    ticked: BTreeSet<String>,
    /// The local file the cursor is on: `1` to `9` reach only the first ones.
    file: Option<usize>,
    /// The cursor moved: the next drawing shows it.
    follow: bool,
    pub(crate) typing: bool,
    /// Since when it is read.
    since: i64,
    /// Whether its end was on screen: nobody agrees to what they did not see.
    whole: bool,
}

impl Project {
    /// The commands with the install scripts, when that is another thing.
    fn full(&self) -> Option<&WithScripts> {
        self.seen.as_ref()?.full.as_ref()
    }

    /// Whether the person added the install scripts.
    fn adds_scripts(&self) -> bool {
        self.full()
            .is_some_and(|full| self.commands == full.commands.join("\n"))
    }

    /// Whether the commands are those volee read, not some the person wrote since.
    fn as_read(&self) -> bool {
        self.seen
            .as_ref()
            .is_some_and(|seen| self.commands == seen.commands.join("\n"))
    }

    /// Adds them, or takes them away.
    fn turn_scripts(&mut self) {
        let Some(seen) = &self.seen else { return };
        let Some(full) = &seen.full else { return };
        let to = if self.adds_scripts() {
            &seen.commands
        } else {
            &full.commands
        };
        self.commands = to.join("\n");
        self.whole = false;
    }

    /// Moves the cursor over the local files, around the ends.
    fn go_to_file(&mut self, back: bool) {
        let many = self.seen.as_ref().map_or(0, |seen| files(seen).len());
        if many == 0 {
            return;
        }
        self.file = Some(match (self.file, back) {
            (None, false) => 0,
            (None | Some(0), true) => many - 1,
            (Some(at), true) => at - 1,
            (Some(at), false) => (at + 1) % many,
        });
        self.follow = true;
    }

    /// Copies the local file at `at`, or not.
    fn turn_file(&mut self, at: usize) {
        let name = self
            .seen
            .as_ref()
            .and_then(|seen| files(seen).into_iter().nth(at));
        if let Some(name) = name
            && !self.ticked.remove(&name)
        {
            self.ticked.insert(name);
        }
    }

    /// Whether what is written runs no script of the project.
    fn is_quiet(&self) -> bool {
        self.as_read() && self.seen.as_ref().is_some_and(|seen| seen.quiet)
    }
}

impl Window {
    /// What it is about, for the guard of the keys.
    pub(crate) fn about(&self) -> String {
        match self {
            Self::Agent(launch) => launch.clone(),
            Self::Project(project) => format!("{}{}", project.dir.display(), project.since),
        }
    }

    pub(crate) fn typing(&self) -> bool {
        matches!(self, Self::Project(project) if project.typing)
    }
}

/// How long something runs, to the second: an install is watched.
fn lasted(millis: i64) -> String {
    let seconds = millis.max(0) / 1000;
    match seconds {
        0..=59 => format!("{seconds} s"),
        60..=3599 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h", seconds / 3600),
    }
}

/// A command as a card has room for: without its options.
pub(crate) fn step(view: &Preparation) -> String {
    let words = view.step.split_whitespace();
    let kept: Vec<&str> = words.take_while(|word| !word.starts_with('-')).collect();
    kept.join(" ")
}

impl App {
    /// The state of `agent` while it did not start yet, in the few columns a
    /// card or a row has.
    pub(crate) fn preparing_short(&self, agent: &UiAgent) -> Option<String> {
        let view = agent.preparation.as_ref()?;
        Some(match view.phase {
            Phase::Queued => "in the queue".to_owned(),
            Phase::Running => format!("preparing {}", lasted(self.now - view.since)),
            Phase::Ready => "starting".to_owned(),
            Phase::Asks => "needs your yes".to_owned(),
            Phase::Failed => "did not start".to_owned(),
            Phase::Cancelled => "stopped by you".to_owned(),
        })
    }

    /// The same in the ten columns a narrow list has for it.
    pub(crate) fn preparing_least(&self, agent: &UiAgent) -> Option<String> {
        let view = agent.preparation.as_ref()?;
        let seconds = (self.now - view.since).max(0) / 1000;
        Some(match view.phase {
            Phase::Queued => "queued".to_owned(),
            Phase::Running => match seconds {
                0..=59 => format!("prep {seconds} s"),
                60..=3599 => format!("prep {} m", seconds / 60),
                _ => format!("prep {} h", seconds / 3600),
            },
            Phase::Ready => "starting".to_owned(),
            Phase::Asks => "your yes?".to_owned(),
            Phase::Failed => "no start".to_owned(),
            Phase::Cancelled => "stopped".to_owned(),
        })
    }

    /// The same where there is room: what runs, and for how long.
    pub(crate) fn preparing(&self, agent: &UiAgent) -> Option<String> {
        let view = agent.preparation.as_ref()?;
        let since = lasted(self.now - view.since);
        match view.phase {
            Phase::Queued => Some(format!("preparing · waits its turn · {since}")),
            Phase::Running => Some(format!("preparing · {} · {since}", step(view))),
            _ => self.preparing_short(agent),
        }
    }

    /// The agent whose launch is `launch`, while it did not start.
    fn prepared(&self, launch: &str) -> Option<(&UiAgent, &Preparation)> {
        self.snapshot.agents.iter().find_map(|agent| {
            let view = agent.preparation.as_ref()?;
            (view.launch == launch).then_some((agent, view))
        })
    }

    /// Opens the window of the agent `session` when it did not start yet.
    pub(crate) fn open_preparation(&mut self, session: &str) -> bool {
        let launch = self
            .agent(session)
            .and_then(|agent| agent.preparation.as_ref())
            .map(|view| view.launch.clone());
        let Some(launch) = launch else {
            return false;
        };
        self.overlay = None;
        self.act.scroll = 0;
        self.act.mode = Mode::Prepare(Window::Agent(launch));
        true
    }

    /// Opens the window a request `id` of a preparation is about.
    pub(crate) fn open_prepare_card(&mut self, id: &str) -> bool {
        if !id.starts_with(CARD_PREFIX) {
            return false;
        }
        let card = self.snapshot.decisions.iter().find(|card| card.id == id);
        let session = card.map(|card| card.session_id.clone());
        session.is_some_and(|session| self.open_preparation(&session))
    }

    /// Opens what prepares the project of `dir`.
    pub(crate) fn open_project(&mut self, dir: PathBuf, launch: Option<String>) -> Effect {
        self.act.scroll = 0;
        self.act.mode = Mode::Prepare(Window::Project(Box::new(Project {
            dir: dir.clone(),
            launch: launch.clone(),
            since: self.now,
            ..Project::default()
        })));
        Effect::Prepare(Ask::Look(LookParams { repo: dir, launch }))
    }

    /// A key of these windows; they take every key.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn prepare_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let Mode::Prepare(window) = &self.act.mode else {
            return None;
        };
        let offline = matches!(self.connection, Connection::Offline(_));
        Some(match window.clone() {
            Window::Project(project) if project.typing => self.type_command(*project, key),
            _ if !(key.modifiers - KeyModifiers::SHIFT).is_empty() => None,
            _ if self.scrolled(key.code) => None,
            _ if matches!(key.code, KeyCode::Esc | KeyCode::Char('q')) => {
                self.act.mode = Mode::None;
                None
            }
            _ if offline => {
                self.say(crate::can::UNREACHABLE.to_owned());
                None
            }
            Window::Agent(launch) => self.agent_window_key(&launch, key.code),
            Window::Project(project) => self.project_key(*project, key.code),
        })
    }

    pub(crate) fn scrolled(&mut self, code: KeyCode) -> bool {
        let scroll = &mut self.act.scroll;
        *scroll = match code {
            KeyCode::Up | KeyCode::Char('k') => scroll.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => scroll.saturating_add(1),
            KeyCode::Char('g') => 0,
            KeyCode::Char('G') => u16::MAX,
            _ => return false,
        };
        true
    }

    fn agent_window_key(&mut self, launch: &str, code: KeyCode) -> Option<Effect> {
        let (_, view) = self.prepared(launch)?;
        let (phase, dir) = (view.phase, view.repo.clone());
        let launch = launch.to_owned();
        let ask = match code {
            KeyCode::Enter | KeyCode::Char('y') if phase == Phase::Asks => {
                return Some(self.open_project(dir, Some(launch)));
            }
            KeyCode::Char('c') if phase.goes_on() => {
                self.act.busy = Some("stopping it…");
                return Some(Effect::Prepare(Ask::Stop(launch)));
            }
            KeyCode::Char('r') if matches!(phase, Phase::Failed | Phase::Cancelled) => Ask::GoOn {
                launch,
                without: false,
            },
            KeyCode::Char('s') if phase.needs_the_person() => Ask::GoOn {
                launch,
                without: true,
            },
            KeyCode::Char('x') if phase.needs_the_person() => Ask::GiveUp(launch),
            _ => return None,
        };
        self.act.mode = Mode::None;
        self.act.busy = Some("working…");
        Some(Effect::Prepare(ask))
    }

    fn put_project(&mut self, project: Project) {
        self.act.mode = Mode::Prepare(Window::Project(Box::new(project)));
    }

    /// A key while the commands are written, one a line.
    fn type_command(&mut self, mut project: Project, key: KeyEvent) -> Option<Effect> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc | KeyCode::Enter => {
                project.typing = false;
                self.act.scroll = 0;
                project.whole = false;
            }
            KeyCode::Char('j') if control => project.commands.push('\n'),
            KeyCode::Char('u') if control => project.commands.clear(),
            KeyCode::Backspace => {
                project.commands.pop();
            }
            KeyCode::Char(c) if !control => project.commands.push(c),
            _ => {}
        }
        self.put_project(project);
        None
    }

    fn project_key(&mut self, mut project: Project, code: KeyCode) -> Option<Effect> {
        let seen = project.seen.clone()?;
        let choose = |app: &mut Self, never| {
            app.act.mode = Mode::None;
            app.act.busy = Some("keeping what you chose…");
            Some(Effect::Prepare(Ask::Choose(Box::new(ChooseParams {
                repo: seen.repo.clone(),
                launch: project.launch.clone(),
                token: seen.token.clone(),
                never,
                commands: project.commands.lines().map(str::to_owned).collect(),
                copies: project.ticked.iter().cloned().collect(),
            }))))
        };
        match code {
            KeyCode::Char('y') if self.now - project.since < GUARD_MS => {
                self.dropped("key");
                None
            }
            KeyCode::Char('y') if !project.whole => {
                self.say("There is more to read first: j goes down.".to_owned());
                None
            }
            KeyCode::Char('y') => choose(self, false),
            KeyCode::Char('N') if project.launch.is_none() => choose(self, true),
            KeyCode::Char('e') => {
                project.typing = true;
                self.put_project(project);
                None
            }
            KeyCode::Char('i') if project.full().is_none() => None,
            KeyCode::Char('i') if !project.adds_scripts() && !project.as_read() => {
                self.say("What you wrote stays: e changes it.".to_owned());
                None
            }
            KeyCode::Char('i') => {
                project.turn_scripts();
                // Other commands: they are read from the first line.
                self.act.scroll = 0;
                self.put_project(project);
                None
            }
            KeyCode::Char(c @ '1'..='9') => {
                project.turn_file(usize::from(c as u8 - b'1'));
                self.put_project(project);
                None
            }
            KeyCode::Tab | KeyCode::BackTab => {
                project.go_to_file(code == KeyCode::BackTab);
                self.put_project(project);
                None
            }
            KeyCode::Char(' ') => {
                project.turn_file(project.file?);
                project.follow = true;
                self.put_project(project);
                None
            }
            _ => None,
        }
    }

    /// What came of [`perform`].
    pub(crate) fn prepare_said(&mut self, said: Result<Said, String>) {
        self.act.busy = None;
        let told = |line: String| Report {
            title: "prepare a worktree".to_owned(),
            lines: vec![line],
        };
        match said {
            Ok(Said::Seen(seen)) => {
                let now = self.now;
                if let Mode::Prepare(window) = &mut self.act.mode
                    && let Window::Project(project) = window
                    && project.seen.is_none()
                {
                    project.commands = seen.commands.join("\n");
                    project.ticked = seen.copies.iter().cloned().collect();
                    project.since = now;
                    project.seen = Some(*seen);
                }
            }
            Ok(Said::Done(acted)) if acted.ok => self.mention(acted.message),
            Ok(Said::Done(acted)) => self.hear(told(acted.message)),
            Err(why) => {
                if matches!(&self.act.mode, Mode::Prepare(_)) {
                    self.act.mode = Mode::None;
                }
                self.hear(told(why));
            }
        }
    }

    /// Closes the window of an agent that started or was given up meanwhile.
    pub(crate) fn settle_preparation(&mut self) {
        let Mode::Prepare(window) = &self.act.mode else {
            return;
        };
        let Window::Agent(launch) = window else {
            return;
        };
        if self.prepared(launch).is_none() {
            self.act.mode = Mode::None;
        }
    }
}

/// The files that can be copied: those offered, then those chosen before.
fn files(seen: &Proposal) -> Vec<String> {
    let chosen = seen
        .copies
        .iter()
        .filter(|copy| !seen.offered.contains(*copy));
    seen.offered.iter().chain(chosen).cloned().collect()
}

/// What the panel of the selected agent says while it did not start.
pub(crate) fn panel(agent: &UiAgent) -> Option<Vec<(String, Color)>> {
    let view = agent.preparation.as_ref()?;
    let mut lines = Vec::new();
    let why = view.why.as_deref().unwrap_or_default();
    match view.phase {
        Phase::Asks => lines.push((
            format!("Changed since you agreed: {why}"),
            theme::RED.into(),
        )),
        Phase::Failed => {
            lines.push((format!("{} failed: {why}", view.step), theme::RED.into()));
        }
        Phase::Cancelled => {}
        _ => lines.push((
            "Its agent starts by itself once this is done.".to_owned(),
            theme::TEXT.into(),
        )),
    }
    lines.push(("↵ what can be done".to_owned(), theme::LAVENDER.into()));
    let shown = view.tail.len().saturating_sub(3);
    let tail = view.tail[shown..].iter();
    lines.extend(tail.map(|line| (honest(line), theme::DIM.into())));
    Some(lines)
}

fn head(lines: &mut Vec<Line>, title: &str) {
    if !lines.is_empty() {
        blank(lines);
    }
    lines.push((title.to_owned(), bold(theme::MAUVE)));
}

/// The window open, drawn over the screen.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect, open: &Window) {
    match open {
        Window::Agent(launch) => agent_window(app, buffer, area, launch),
        Window::Project(project) => project_window(app, buffer, area, project),
    }
}

fn agent_window(app: &mut App, buffer: &mut Buffer, area: Rect, launch: &str) {
    let width = text_width(area);
    let Some((agent, view)) = app.prepared(launch) else {
        return;
    };
    let mut lines: Vec<Line> = Vec::new();
    let color = match view.phase {
        Phase::Failed => theme::RED,
        Phase::Asks | Phase::Cancelled => theme::YELLOW,
        _ => theme::GREEN,
    };
    let state = app.preparing(agent).unwrap_or_default();
    wrapped(&mut lines, &state, width, bold(color));
    let path = view.folder.display().to_string();
    wrapped(&mut lines, &path, width, fg(theme::DIM));
    let why = view.why.as_deref().unwrap_or_default();
    let (said, keys) = match view.phase {
        Phase::Asks => (
            format!(
                "This changed since you agreed to what prepares its project: {why}. Nothing ran. \
                 The agent waits until you read it and say yes."
            ),
            "↵ read what changed   s start it without   x give it up   esc later",
        ),
        Phase::Failed => (
            format!("{} failed: {why}. The agent did not start.", view.step),
            "r try again   s start it without   x give it up   esc later",
        ),
        Phase::Cancelled => (
            "You stopped it. The agent did not start.".to_owned(),
            "r try again   s start it without   x give it up   esc later",
        ),
        _ => (
            "The agent starts by itself once this is done.".to_owned(),
            "c stop it   esc close",
        ),
    };
    blank(&mut lines);
    wrapped(&mut lines, &said, width, fg(theme::TEXT));
    if view.phase.needs_the_person() {
        let said = "Given up, its worktree goes only when nothing was done in it.";
        wrapped(&mut lines, said, width, fg(theme::DIM));
    }
    if !view.tail.is_empty() {
        head(&mut lines, "THE LAST LINES IT PRINTED");
        for line in &view.tail {
            wrapped(&mut lines, &format!("  {line}"), width, fg(theme::DIM));
        }
    }
    let title = format!("prepare {}", App::name(agent));
    let from = usize::from(app.act.scroll);
    let footer = keys_of(keys, width);
    let (_, from) = framed(buffer, area, &title, &lines, &shown(&footer), from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
}

fn shown(footer: &[String]) -> Vec<&str> {
    footer.iter().map(String::as_str).collect()
}

/// The keys, on as many lines as they need.
fn keys_of(keys: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for key in keys.split("   ") {
        let last = lines.last().map_or(0, |line| line.chars().count());
        if last > 0 && last + 3 + key.chars().count() > width {
            lines.push(key.to_owned());
        } else if let Some(line) = lines.last_mut() {
            if last > 0 {
                line.push_str("   ");
            }
            line.push_str(key);
        }
    }
    lines
}

/// What the commands run and obey in the project, and what is not known of it.
fn what_runs(lines: &mut Vec<Line>, project: &Project, seen: &Proposal, width: usize) {
    let quiet = project.is_quiet();
    let (scripts, settings) = match project.full() {
        Some(full) if project.adds_scripts() => (&full.scripts, &full.settings),
        _ => (&seen.scripts, &seen.settings),
    };
    let unread = !project.as_read() && !project.adds_scripts();
    let list = |lines: &mut Vec<Line>, of: &[ScriptLine], color: Color| {
        for script in of {
            let line = format!("  {} · {}: {}", script.file, script.name, script.command);
            wrapped(lines, &line, width, fg(color));
        }
    };
    if unread && !seen.installs.is_empty() && !project.commands.trim().is_empty() {
        head(lines, MAY_RUN);
        list(lines, &seen.installs, theme::GREEN.into());
    } else if !unread && !scripts.is_empty() {
        head(lines, "SCRIPTS OF THE PROJECT THAT RUN WITH THEM");
        list(lines, scripts, theme::GREEN.into());
    }
    if let Some(full) = project.full().filter(|_| quiet) {
        head(lines, "INSTALL SCRIPTS");
        let said = format!("  {NO_SCRIPTS} i adds them.");
        wrapped(lines, &said, width, fg(theme::TEXT));
        list(lines, &full.scripts, theme::DIM.into());
    }
    if !settings.is_empty() {
        head(lines, "FILES THAT CHANGE WHAT RUNS");
        let line = format!("  {}", settings.join(", "));
        wrapped(lines, &line, width, fg(theme::TEXT));
    }
    if !project.commands.trim().is_empty() {
        head(lines, "NOT WATCHED");
        wrapped(lines, &format!("  {NOT_WATCHED}"), width, fg(theme::DIM));
        if !quiet {
            wrapped(lines, &format!("  {TRUST}"), width, fg(theme::YELLOW));
        }
    }
}

#[allow(clippy::too_many_lines)] // One part after the other.
fn project_window(app: &mut App, buffer: &mut Buffer, area: Rect, project: &Project) {
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    let Some(seen) = &project.seen else {
        lines.push(("reading the project…".to_owned(), fg(theme::DIM)));
        let footer = keys_of("esc close", width);
        framed(
            buffer,
            area,
            "prepare a project",
            &lines,
            &shown(&footer),
            0,
        );
        return;
    };
    let said = match (&seen.choice, seen.commands.is_empty()) {
        (Choice::Unasked, false) => {
            "Say yes, and each new worktree gets this before its agent starts. Nothing runs until \
             then, and volee asks again as soon as any of it changes."
        }
        (Choice::Unasked, true) => {
            "volee knows no command for this project: e writes yours. Nothing runs without your \
             yes."
        }
        (Choice::Agreed, _) => "You agreed: each new worktree gets this before its agent starts.",
        (Choice::Changed(_), _) => "You agreed, and this changed since:",
        (Choice::Never, _) => "You said never: its agents start as they are.",
    };
    wrapped(&mut lines, said, width, fg(theme::TEXT));
    if let Choice::Changed(names) = &seen.choice {
        for name in names {
            wrapped(&mut lines, &format!("  {name}"), width, fg(theme::YELLOW));
        }
    }
    head(&mut lines, "COMMANDS");
    if project.typing {
        typed_box(&mut lines, &project.commands, width);
    } else if project.commands.trim().is_empty() {
        lines.push(("  (none)".to_owned(), fg(theme::DIM)));
    } else {
        for command in project.commands.lines() {
            wrapped(&mut lines, &format!("  {command}"), width, fg(theme::GREEN));
        }
    }
    what_runs(&mut lines, project, seen, width);
    let files = files(seen);
    let mut at_file = None;
    if !files.is_empty() {
        head(&mut lines, "LOCAL FILES TO COPY");
        let said = "Git ignores them, so a new worktree has none. volee never shows what they \
                    hold.";
        wrapped(&mut lines, said, width, fg(theme::DIM));
        for (at, name) in files.iter().enumerate() {
            let number = if at < 9 {
                (at + 1).to_string()
            } else {
                " ".to_owned()
            };
            let ticked = project.ticked.contains(name);
            let mark = if ticked { "x" } else { " " };
            let color = if ticked { theme::GREEN } else { theme::TEXT };
            let on = project.file == Some(at);
            if on {
                at_file = Some(lines.len());
            }
            let cursor = if on { "▸" } else { " " };
            let line = format!("{cursor} {number} [{mark}] {name}");
            wrapped(&mut lines, &line, width, fg(color));
        }
    }
    let keys = if project.typing {
        "↵ done   ^j new line   ^u clear".to_owned()
    } else {
        let mut keys = "y agree   e edit".to_owned();
        if project.adds_scripts() {
            keys.push_str("   i without the scripts");
        } else if project.full().is_some() && project.as_read() {
            keys.push_str("   i with the scripts");
        }
        if !files.is_empty() {
            keys.push_str("   1-9 copy or not");
        }
        if files.len() > 9 {
            keys.push_str("   ⇥ next file   space copy it or not");
        }
        if project.launch.is_none() {
            keys.push_str("   N never");
        }
        keys.push_str("   esc later");
        keys
    };
    let title = format!("prepare {}", honest(&seen.name));
    // What is typed stays in sight.
    let from = match at_file {
        _ if project.typing => 0,
        // With the files before it, when there are.
        Some(line) if project.follow => line.saturating_sub(3),
        _ => usize::from(app.act.scroll),
    };
    let footer = keys_of(&keys, width);
    let (whole, from) = framed(buffer, area, &title, &lines, &shown(&footer), from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
    if let Mode::Prepare(window) = &mut app.act.mode
        && let Window::Project(project) = window
    {
        project.whole |= whole;
        project.follow = false;
    }
}

/// The reply that carries what came of it.
pub(crate) fn reply(said: Result<Said, String>) -> Reply {
    Reply::Prepare(said)
}

#[cfg(test)]
mod tests;
