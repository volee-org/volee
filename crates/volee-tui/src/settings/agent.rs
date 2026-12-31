//! The window of the settings of one agent (ADR 0067): what it runs with today,
//! what it would run with, and what changing it does to its conversation, said
//! before the yes.
//!
//! Nothing changes while the arrows move: `↵` asks the daemon, which decides
//! whether it may and when. The change that waits, or how it ended, comes with
//! each snapshot.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;
use volee_proto::act::Acted;
use volee_proto::mission::display_name;
use volee_proto::tune::{
    Answers, AskParams, Busy, Change, EFFORTS, Ends, Field, MODE_ASKS, MODES, Progress, Setting,
    Source, Tuning, Wanted, Way, asks_before_a_command,
};
use volee_proto::ui::UiAgent;

use super::draw::{frame, paragraph};
use crate::act::Call;
use crate::app::{App, Effect, Overlay};
use crate::can::Do;
use crate::draw::{color, put, windows};
use crate::live::LiveView;
use crate::theme::{self, bold, fg};

/// The models proposed. Claude Code calls each the newest of its family; the
/// command line takes the others.
const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
/// What [`Answers`] reads as, in the same order.
const ANSWERS: [Answers; 3] = [Answers::General, Answers::Yes, Answers::No];

/// Where the two columns of values start, from the names.
const TODAY: u16 = 24;
const THEN: u16 = 45;

/// What the line `name` of the window names.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Names {
    /// The mission the agent coordinates.
    Mission(String),
    /// The agent itself, a lead.
    Lead,
}

/// The settings of one agent on screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
    /// The agent, and its launch, which stays the same when its conversation
    /// goes on in a copy.
    session: String,
    launch: Option<String>,
    /// What the daemon said of it; `None` while it is asked.
    read: Option<Result<Tuning, String>>,
    /// The line the arrows are on.
    at: usize,
    /// The arrows are on the line of the name, above the settings.
    on_name: bool,
    /// What is chosen on each line, by its place among the choices; `None`
    /// leaves it as it is.
    chosen: [Option<usize>; 4],
    /// What became of the last key, and whether it was done.
    said: Option<(bool, String)>,
    /// A yes or a cancel is on its way to the daemon: nothing else is asked, or
    /// chosen, until it answers.
    asking: bool,
}

/// What `field` can be, in the order the arrows go through.
fn choices(field: Field) -> &'static [&'static str] {
    match field {
        Field::Model => &MODELS,
        Field::Effort => &EFFORTS,
        Field::PermissionMode => &MODES,
        Field::LeadAnswers => &["as for all", "yes", "no"],
    }
}

fn name(field: Field) -> &'static str {
    match field {
        Field::Model => "model",
        Field::Effort => "effort",
        Field::PermissionMode => "permissions",
        Field::LeadAnswers => "the lead answers",
    }
}

/// What the choice `word` of `field` means.
fn hint(field: Field, word: &str) -> &'static str {
    match (field, word) {
        (Field::Model, "opus") => "the best one: to think, and to write code",
        (Field::Model, "sonnet") => "everyday work, well described",
        (Field::Model, "haiku") => "to prepare, to tidy, to check",
        (Field::Model, _) => "the model it runs with",
        (Field::Effort, _) => "higher, it thinks longer and uses more",
        (_, "manual") => "it asks before each command and each file",
        (_, "acceptEdits") => "it writes files without asking, and asks before commands",
        (_, "auto") => "Claude Code judges each action, and stops the risky ones",
        (_, "plan") => "it reads and proposes, it changes nothing",
        (_, "as for all") => "as the settings of volee say for every agent",
        (_, "yes") => "the lead's yes counts as yours, even to publish or to install",
        (_, "no") => "its questions always wait for you",
        _ => "chosen outside volee, which does not offer it",
    }
}

/// The place of today's value among the choices.
fn today(setting: &Setting) -> Option<usize> {
    let value = setting.value.as_deref()?;
    let place = |word: &str| choices(setting.field).iter().position(|one| *one == word);
    match setting.field {
        Field::LeadAnswers if setting.source == Source::General => Some(0),
        // `Opus 5.5` is what `opus` runs.
        Field::Model => place(&value.split([' ', '[']).next()?.to_lowercase()),
        _ => place(value),
    }
}

impl Window {
    fn tuning(&self) -> Option<&Tuning> {
        self.read.as_ref()?.as_ref().ok()
    }

    fn field(&self) -> Field {
        Field::ALL[self.at.min(Field::ALL.len() - 1)]
    }

    /// What is chosen on the line `at`, when it is not what is there today.
    fn moved(&self, at: usize) -> Option<usize> {
        let setting = self.tuning()?.setting(Field::ALL[at])?;
        self.chosen[at].filter(|chosen| Some(*chosen) != today(setting))
    }

    /// The same window on its settings, when the arrows were on the name of a
    /// mission that was closed since.
    fn off_a_name_that_is_gone(&self, named: bool) -> Option<Self> {
        (self.on_name && !named).then(|| Self {
            on_name: false,
            ..self.clone()
        })
    }

    /// The line under, or the one above: the name first, when the window has that
    /// line, and around at the ends.
    fn walk(&mut self, down: bool, named: bool) {
        let first = usize::from(named);
        let count = Field::ALL.len() + first;
        let at = if self.on_name { 0 } else { self.at + first };
        let to = if down { at + 1 } else { at + count - 1 } % count;
        self.on_name = named && to == 0;
        if !self.on_name {
            self.at = to - first;
        }
    }

    /// The next choice of the line, or the one before.
    fn step(&mut self, forward: bool) {
        let field = self.field();
        let Some(setting) = self.tuning().and_then(|tuning| tuning.setting(field)) else {
            return;
        };
        if let Some(why) = &setting.fixed {
            self.said = Some((false, format!("the {} stays: {why}", field.word())));
            return;
        }
        let count = choices(field).len();
        let to = match (self.chosen[self.at].or(today(setting)), forward) {
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        };
        self.chosen[self.at] = Some(to);
    }

    /// What `↵` asks for.
    fn wanted(&self) -> Wanted {
        let word = |at: usize| Some(choices(Field::ALL[at])[self.moved(at)?].to_owned());
        Wanted {
            model: word(0),
            effort: word(1),
            permission_mode: word(2),
            lead_answers: self.moved(3).map(|at| ANSWERS[at]),
        }
    }

    /// The request for `wanted`, agreed on what is shown to end with the agent.
    fn ask(&self, wanted: Wanted) -> Option<Effect> {
        let seen = self.tuning()?.ends_with_it.iter();
        Some(Effect::Call(Call::Tune(Box::new(AskParams {
            session_id: self.session.clone(),
            wanted,
            seen: seen.map(|ends| ends.id.clone()).collect(),
            by: None,
        }))))
    }
}

impl App {
    /// `S`: the settings of the selected agent, or why not.
    pub(crate) fn tune_key(&mut self) -> Option<Effect> {
        match self.can_press(Do::Tune) {
            Ok(()) => self.open_agent_settings(),
            Err(why) => {
                self.say(why);
                None
            }
        }
    }

    /// Where the settings of an agent went, for who looks for them behind `tab`
    /// as in 0.32: said in 0.33 only.
    pub(crate) fn settings_moved(&self) -> Option<String> {
        let front = self.live.as_ref().map(LiveView::agent_session);
        let agent = front.map_or_else(|| self.acted_on(), |id| self.agent(id))?;
        let key = crate::gestures::TUNE.label();
        // The name last: a narrow window cuts it, never the key.
        Some(format!(
            "The settings of an agent moved: esc, then {key} opens those of {}.",
            display_name(agent)
        ))
    }

    /// What the line `name` of the window of `session` names, and what it is
    /// called now: a lead itself, or the mission a coordinator has, while it is
    /// open. Nobody else has that line.
    fn named_from(&self, session: &str) -> Option<(Names, String)> {
        use volee_proto::ui::Place;
        let agent = self.agent(session)?;
        if agent.place == Place::Lead {
            return Some((Names::Lead, Self::name(agent)));
        }
        let mission = agent.mission.as_deref()?;
        let open = agent.place == Place::Mission && self.card(mission).is_some();
        let called = || self.mission_called(mission).to_owned();
        open.then(|| (Names::Mission(mission.to_owned()), called()))
    }

    /// The settings of the agent in front in its conversation, else of the one
    /// selected.
    pub(crate) fn open_agent_settings(&mut self) -> Option<Effect> {
        let front = self.live.as_ref().map(LiveView::agent_session);
        let Some(agent) = front.map_or_else(|| self.acted_on(), |id| self.agent(id)) else {
            let why = if self.live.is_some() {
                "The daemon does not know this session yet."
            } else {
                "select an agent to see its settings"
            };
            self.tell(why.to_owned());
            return None;
        };
        let window = Window {
            session: agent.session_id.clone(),
            launch: agent.launch.clone(),
            ..Window::default()
        };
        let read = Call::Tuning(window.session.clone());
        self.overlay = Some(Overlay::AgentSettings(Box::new(window)));
        Some(Effect::Call(read))
    }

    pub(crate) fn agent_settings_key(
        &mut self,
        mut window: Window,
        code: KeyCode,
    ) -> Option<Effect> {
        window.said = None;
        let named = self.named_from(&window.session).map(|(names, _)| names);
        // The mission was closed, or the agent is no coordinator any more.
        window.on_name &= named.is_some();
        let change = self.agent(&window.session).and_then(|a| a.change.clone());
        let open = change.as_ref().filter(|change| change.progress.open());
        let mut effect = None;
        match code {
            // The key that opened it closes it.
            KeyCode::Esc | KeyCode::Char('S' | 'q') => {
                self.overlay = None;
                return None;
            }
            _ if window.asking => {}
            // Nothing else is there to put back.
            KeyCode::Char('r') if matches!(window.read, Some(Err(_))) => {
                window.read = None;
                effect = Some(Effect::Call(Call::Tuning(window.session.clone())));
            }
            KeyCode::Char('x') if open.is_some_and(Change::can_be_let_go) => {
                effect = Some(Effect::Call(Call::TuneCancel(window.session.clone())));
            }
            // The same change, agreed on what runs now.
            KeyCode::Enter if open.is_some() => {
                let again = open.filter(|c| matches!(c.progress, Progress::AskAgain { .. }));
                effect = again.and_then(|change| window.ask(change.wanted.clone()));
            }
            // One change at a time.
            _ if open.is_some() => {}
            KeyCode::Up | KeyCode::Char('k') => window.walk(false, named.is_some()),
            KeyCode::Down | KeyCode::Char('j') => window.walk(true, named.is_some()),
            // The field of `space a n`, which says what a name may be.
            KeyCode::Enter if window.on_name => {
                if let Some(names) = named {
                    self.overlay = None;
                    match names {
                        Names::Mission(mission) => self.ask_name(&mission),
                        Names::Lead => self.ask_lead_name(&window.session),
                    }
                    return None;
                }
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l' | ' ') if window.on_name => {
                window.said = Some((false, "↵ gives it another name.".to_owned()));
            }
            KeyCode::Left | KeyCode::Char('h') => window.step(false),
            KeyCode::Right | KeyCode::Char('l' | ' ') => window.step(true),
            KeyCode::Char('r') => window.chosen = [None; 4],
            KeyCode::Enter => {
                let wanted = window.wanted();
                if !wanted.fields().is_empty() {
                    effect = window.ask(wanted);
                }
            }
            _ => {}
        }
        window.asking |= matches!(
            effect,
            Some(Effect::Call(Call::Tune(_) | Call::TuneCancel(_)))
        );
        self.overlay = Some(Overlay::AgentSettings(Box::new(window)));
        effect
    }

    /// The settings of `session`, as the daemon read them.
    pub(crate) fn tuning_read(&mut self, session: &str, read: Result<Tuning, String>) {
        if let Some(Overlay::AgentSettings(window)) = &mut self.overlay
            && window.session == session
        {
            window.read = Some(read);
        }
    }

    /// What the daemon said of a change or of a cancel. What it knows of the
    /// agent is read again: it may refuse because something moved.
    pub(crate) fn tuned(&mut self, session: &str, said: &Acted) -> Option<Effect> {
        let Some(Overlay::AgentSettings(window)) = &mut self.overlay else {
            self.tell(said.message.clone());
            return None;
        };
        if window.session != session {
            self.tell(said.message.clone());
            return None;
        }
        window.asking = false;
        if said.ok {
            window.chosen = [None; 4];
        }
        window.said = Some((said.ok, said.message.clone()));
        Some(Effect::Call(Call::Tuning(session.to_owned())))
    }

    /// After a snapshot: the window stays on its agent when its conversation
    /// went on in a copy, and reads it again when its change moved.
    pub(crate) fn follow_agent_settings(&mut self) -> Option<Effect> {
        let Some(Overlay::AgentSettings(window)) = &self.overlay else {
            return None;
        };
        let mut agents = self.snapshot.agents.iter();
        let agent = match &window.launch {
            // The session it left may still be listed for a moment, stopped.
            Some(launch) => agents
                .filter(|a| a.launch.as_ref() == Some(launch))
                .max_by_key(|a| (a.alive, a.session_id == window.session)),
            None => agents.find(|a| a.session_id == window.session),
        }?;
        let (session, change) = (agent.session_id.clone(), agent.change.clone());
        let same = session == window.session;
        let known = window.tuning().map(|tuning| &tuning.change);
        // What is over leaves the agent before it leaves the daemon.
        if same && (known.is_none() || change.is_none() || known == Some(&change)) {
            return None;
        }
        if let Some(Overlay::AgentSettings(window)) = &mut self.overlay {
            // What was answered to the key says less than where the change is.
            window.said = None;
            if !same {
                // Neither the values nor what ends with it are those of the other
                // session, and an answer that comes for that one is not for this.
                window.session.clone_from(&session);
                window.read = None;
                window.asking = false;
            } else if let Some(Ok(tuning)) = &mut window.read {
                tuning.change = change;
            }
        }
        Some(Effect::Call(Call::Tuning(session)))
    }
}

/// Writes one paragraph after another, down to the keys.
struct Text<'a> {
    buffer: &'a mut Buffer,
    room: Rect,
}

impl Text<'_> {
    fn say(&mut self, mark: (&str, Style), text: &str, style: Style) {
        let Rect { x, y, width, .. } = self.room;
        let from = if mark.0.is_empty() { 0 } else { 2 };
        if self.room.height == 0 {
            return;
        }
        put(self.buffer, x, y, 1, mark.0, mark.1);
        let at = Rect {
            x: x + from,
            width: width.saturating_sub(from),
            ..self.room
        };
        let took = paragraph(self.buffer, at, text, usize::MAX, style);
        self.down(took);
    }

    fn down(&mut self, lines: u16) {
        let lines = lines.min(self.room.height);
        self.room.y += lines;
        self.room.height -= lines;
    }
}

/// The window, over `area`.
pub(crate) fn draw(app: &App, window: &Window, buffer: &mut Buffer, area: Rect) {
    let agent = app.agent(&window.session);
    let called = match (agent, window.tuning()) {
        (Some(agent), _) => display_name(agent),
        (None, Some(tuning)) => tuning.name.clone(),
        (None, None) => window.session.chars().take(8).collect(),
    };
    let wide = area.width >= 110;
    let size = if wide { (104, 26) } else { (78, 22) };
    // A window of its own: its title is the agent.
    let title = format!("{called} · settings");
    let called = format!("settings of {called}");
    let whole = frame(buffer, area, size, &[title.as_str()], 0);
    if whole.width < 24 || whole.height < 8 {
        return;
    }
    let mut text = Text {
        room: Rect::new(
            whole.x + 3,
            whole.y + 1 + u16::from(wide),
            whole.width - 6,
            // The frame, and the keys under a blank line.
            whole.height - 4 - u16::from(wide),
        ),
        buffer,
    };
    let foot = Rect::new(whole.x + 1, whole.y + 1, whole.width - 2, whole.height - 2);
    let close = "esc close";
    let named = app.named_from(&window.session);
    let lead = matches!(named, Some((Names::Lead, _)));
    let named = named.map(|(_, called)| called);
    let settled = window.off_a_name_that_is_gone(named.is_some());
    let window = settled.as_ref().unwrap_or(window);
    let tuning = match &window.read {
        Some(Ok(tuning)) => tuning,
        Some(Err(why)) => {
            let why = format!("What it runs with could not be read: {why}");
            text.say(("", Style::new()), &why, fg(theme::PEACH));
            text.down(1);
            answered(&mut text, window);
            windows::foot(buffer, foot, &format!("r read again   {close}"));
            return;
        }
        None => {
            let reading = "Reading what it runs with...";
            text.say(("", Style::new()), reading, fg(theme::DIM));
            windows::foot(buffer, foot, close);
            return;
        }
    };
    if let Some(agent) = agent {
        header(&mut text, app, agent);
        if let Some(other) = windows::session_name(agent) {
            text.say(("", Style::new()), &other, fg(theme::DIM));
            text.down(1);
        }
    }
    let change = agent.and_then(|agent| agent.change.as_ref());
    let open = change.filter(|change| change.progress.open());
    let chooses = (open.is_none(), named.as_deref());
    lines(&mut text, window, (tuning, agent), chooses);
    if open.is_none() {
        let field = window.field();
        let at = window.chosen[window.at];
        let at = at.or_else(|| tuning.setting(field).and_then(today));
        let word = at.map_or("", |at| choices(field)[at]);
        let hint = if window.on_name && lead {
            "name: what you and the commands call it. The old one still finds it.".to_owned()
        } else if window.on_name {
            "name: what you and the commands call its mission. Its branch keeps the old one."
                .to_owned()
        } else {
            format!("{}: {}", name(field), hint(field, word))
        };
        text.say(("", Style::new()), &hint, fg(theme::DIM));
        text.down(1);
    }
    // Before what is long: a refusal is read in the smallest window too.
    answered(&mut text, window);
    let wanted = window.wanted();
    match open {
        Some(change) => waits(&mut text, change, tuning),
        None => {
            if let Some(change) = change
                && wanted.fields().is_empty()
            {
                over(&mut text, change, &called);
            } else {
                what_happens(&mut text, app, agent, tuning, &wanted);
            }
        }
    }
    let does = match open.map(|change| &change.progress) {
        // On the last line: it is there in the smallest window.
        _ if window.asking => "asking volee...   ",
        Some(Progress::AskAgain { .. }) => "↵ yes, even so   x let it go   ",
        Some(Progress::Waiting { .. }) => "x cancel the change   ",
        Some(_) if open.is_some_and(Change::is_lost) => "x it is gone, let it go   ",
        Some(_) => "",
        None if window.on_name => "↑↓ line   ↵ another name   ",
        None if wanted.fields().is_empty() => "↑↓ line   ←→ choose   ",
        None => "↑↓ line   ←→ choose   ↵ apply   r put back   ",
    };
    windows::foot(buffer, foot, &format!("{does}{close}"));
}

/// What became of the last key.
fn answered(text: &mut Text<'_>, window: &Window) {
    let (color, said) = match &window.said {
        Some((true, said)) => (theme::GREEN, said.as_str()),
        Some((false, said)) => (theme::YELLOW, said.as_str()),
        None => return,
    };
    text.say(("", Style::new()), said, fg(color));
    text.down(1);
}

/// What the agent does now, and how long its conversation is.
fn header(text: &mut Text<'_>, app: &App, agent: &UiAgent) {
    let Rect { x, y, width, .. } = text.room;
    let status = app.status(agent);
    let words = format!("{} {}", status.glyph(), status.words());
    let end = put(text.buffer, x, y, width, &words, bold(color(status)));
    if agent.mission.is_some() {
        let of = format!("  ·  mission {}", app.mission_named(agent));
        put(text.buffer, end, y, width / 2, &of, fg(theme::DIM));
    }
    let context = agent
        .context_percent
        .map_or_else(|| "context ?".to_owned(), |used| format!("context {used}%"));
    let long = u16::try_from(context.len()).unwrap_or(width).min(width);
    put(
        text.buffer,
        x + width - long,
        y,
        long,
        &context,
        fg(theme::DIM),
    );
    text.down(2);
}

/// The line of the name of its mission, above the settings: `↵` opens its field.
fn name_line(text: &mut Text<'_>, here: bool, called: &str) {
    let Rect { x, y, width, .. } = text.room;
    let style = if here {
        bold(theme::LAVENDER)
    } else {
        fg(theme::TEXT)
    };
    if here {
        put(text.buffer, x, y, 1, "▸", bold(theme::LAVENDER));
    }
    put(text.buffer, x + 2, y, TODAY - 3, "name", style);
    put(
        text.buffer,
        x + TODAY,
        y,
        THEN - TODAY - 2,
        called,
        fg(theme::DIM),
    );
    let key = if here { style } else { fg(theme::FAINT) };
    let room = width.saturating_sub(THEN);
    put(text.buffer, x + THEN, y, room, "↵ another name", key);
    text.down(1);
}

/// The name of its mission, on a coordinator, then the four settings: today, and
/// what is chosen.
fn lines(
    text: &mut Text<'_>,
    window: &Window,
    (tuning, agent): (&Tuning, Option<&UiAgent>),
    (chooses, named): (bool, Option<&str>),
) {
    let Rect { x, y, width, .. } = text.room;
    put(text.buffer, x + TODAY, y, 16, "today", fg(theme::FAINT));
    let title = if chooses { "to apply" } else { "asked" };
    put(text.buffer, x + THEN, y, 16, title, fg(theme::FAINT));
    text.down(1);
    if let Some(called) = named {
        name_line(text, chooses && window.on_name, called);
    }
    for (at, field) in Field::ALL.into_iter().enumerate() {
        let Some(setting) = tuning.setting(field) else {
            continue;
        };
        let here = chooses && at == window.at && !window.on_name;
        let y = text.room.y;
        let free = setting.fixed.is_none();
        let style = match (free, here) {
            (false, _) => fg(theme::FAINT),
            (_, true) => bold(theme::LAVENDER),
            _ => fg(theme::TEXT),
        };
        if here {
            put(text.buffer, x, y, 1, "▸", bold(theme::LAVENDER));
        }
        put(text.buffer, x + 2, y, TODAY - 3, name(field), style);
        // Never guessed: what its card says of its model, else nothing is known.
        let seen = agent.filter(|_| field == Field::Model);
        let seen = seen.and_then(|agent| agent.model.as_deref());
        let value = setting.value.as_deref().or(seen).unwrap_or("unknown");
        let from = match setting.source {
            Source::General => " (for all)",
            // No turn said it yet.
            Source::Launch => " (at launch)",
            Source::Change => " (just set)",
            _ => "",
        };
        let room = usize::from(THEN - TODAY - 2);
        let whole = value.len() + from.len() <= room;
        let value = format!("{value}{}", if whole { from } else { "" });
        let color = if free { theme::DIM } else { theme::FAINT };
        put(
            text.buffer,
            x + TODAY,
            y,
            THEN - TODAY - 2,
            &value,
            fg(color),
        );
        let from = x + THEN;
        let room = width.saturating_sub(THEN);
        let asked = tuning.change.as_ref().map(|change| &change.wanted);
        if !free {
            put(
                text.buffer,
                from,
                y,
                room,
                "not from here",
                fg(theme::FAINT),
            );
        } else if !chooses {
            let asked = asked.and_then(|wanted| asked_for(wanted, field));
            put(
                text.buffer,
                from,
                y,
                room,
                asked.unwrap_or("·"),
                bold(theme::YELLOW),
            );
        } else {
            let new = window.moved(at);
            let word = new.or(today(setting)).map(|at| choices(field)[at]);
            let style = if new.is_some() {
                bold(theme::YELLOW)
            } else {
                fg(theme::TEXT)
            };
            let end = put(text.buffer, from, y, room, word.unwrap_or(&value), style);
            if here {
                put(text.buffer, from - 2, y, 1, "‹", bold(theme::LAVENDER));
                put(text.buffer, end + 1, y, 1, "›", bold(theme::LAVENDER));
            }
        }
        text.down(1);
    }
    text.down(1);
}

/// What `wanted` says of `field`.
fn asked_for(wanted: &Wanted, field: Field) -> Option<&str> {
    match field {
        Field::Model => wanted.model.as_deref(),
        Field::Effort => wanted.effort.as_deref(),
        Field::PermissionMode => wanted.permission_mode.as_deref(),
        Field::LeadAnswers => {
            let asked = wanted.lead_answers?;
            let at = ANSWERS.iter().position(|one| *one == asked)?;
            choices(field).get(at).copied()
        }
    }
}

/// A change that is not over.
fn waits(text: &mut Text<'_>, change: &Change, tuning: &Tuning) {
    let mark = ("◷", fg(theme::YELLOW));
    let none = ("", Style::new());
    let by = change.by.as_ref().map(|by| format!(", asked by {by}"));
    let title = |words: &str| format!("{words}{}", by.clone().unwrap_or_default());
    match &change.progress {
        Progress::Waiting { why } => {
            text.say(mark, &title("The change waits"), bold(theme::YELLOW));
            text.say(("·", fg(theme::DIM)), why, fg(theme::TEXT));
            text.down(1);
            let calm = "Nothing interrupts it. As soon as it rests, with no question and no \
                        permission waiting, volee stops it and starts it again with these \
                        settings. You can close volee.";
            text.say(none, calm, fg(theme::DIM));
        }
        Progress::AskAgain { why } => {
            text.say(mark, &title("It needs a new yes"), bold(theme::YELLOW));
            text.say(("·", fg(theme::DIM)), why, fg(theme::TEXT));
            text.down(1);
            text.say(none, "Nothing was touched.", fg(theme::DIM));
            if change.wanted.permission_mode.is_none() {
                mode_moved(text, tuning);
            }
            ends(text, tuning);
        }
        _ if change.doubt.is_some() => {
            let doubt = change.doubt.as_deref().unwrap_or_default();
            text.say(
                mark,
                "volee cannot see what became of it",
                bold(theme::YELLOW),
            );
            text.say(("·", fg(theme::DIM)), doubt, fg(theme::TEXT));
            let gone = "If it is gone, x lets it go: the change fails, what waits for it is not \
                        delivered, and its mission can be closed.";
            text.say(none, gone, fg(theme::DIM));
        }
        _ => {
            text.say(mark, "Stopped for the change", bold(theme::YELLOW));
            let soon = "It is back in a few seconds. What is written to it meanwhile is kept, \
                        and handed to it then.";
            text.say(none, soon, fg(theme::DIM));
        }
    }
}

/// How the last change ended.
fn over(text: &mut Text<'_>, change: &Change, called: &str) {
    let none = ("", Style::new());
    let words = change.wanted.words();
    match &change.progress {
        Progress::Back {
            model_to_confirm, ..
        } => {
            let back = format!("It is back: {words}");
            text.say(("✓", bold(theme::GREEN)), &back, fg(theme::GREEN));
            if *model_to_confirm {
                let later = "Its model is certain once it has answered: if Claude Code does not \
                             know it, volee puts the one before back.";
                text.say(none, later, fg(theme::DIM));
            }
        }
        Progress::Failed { why, restored } => {
            let title = "The change did not take";
            text.say(("✗", bold(theme::RED)), title, bold(theme::RED));
            text.say(none, why, fg(theme::TEXT));
            let now = if *restored {
                "It runs as before, with its whole conversation.".to_owned()
            } else {
                format!("It does not run. Its conversation is kept: volee resume {called}")
            };
            text.say(none, &now, fg(theme::TEXT));
        }
        Progress::Dropped { why } => {
            let gone = format!("The change was let go: {why}");
            text.say(("·", fg(theme::DIM)), &gone, fg(theme::DIM));
        }
        _ => {}
    }
}

/// What runs with the agent and would end with it.
fn ends(text: &mut Text<'_>, tuning: &Tuning) {
    for ends in Ends::sorted(&tuning.ends_with_it) {
        let mark = if ends.uncertain { "?" } else { "!" };
        text.say((mark, bold(theme::PEACH)), &ends.said(), fg(theme::PEACH));
    }
}

/// What `↵` does, before it is pressed.
fn what_happens(
    text: &mut Text<'_>,
    app: &App,
    agent: Option<&UiAgent>,
    tuning: &Tuning,
    wanted: &Wanted,
) {
    let none = ("", Style::new());
    if wanted.fields().is_empty() {
        // Said once when it is the same for the three that restart it.
        let fixed = tuning.setting(Field::Model).and_then(|s| s.fixed.as_ref());
        if let Some(why) = fixed {
            let why = format!("Its settings do not change from here: {why}.");
            text.say(none, &why, fg(theme::PEACH));
        } else {
            let how = "Nothing to apply: choose with ← and →. Nothing changes before ↵.";
            text.say(none, how, fg(theme::DIM));
        }
        return;
    }
    if !wanted.restarts() {
        let now = "Holds at once: its conversation is not touched.";
        text.say(none, now, fg(theme::TEXT));
        return;
    }
    text.say(none, "WHAT ↵ DOES", bold(theme::MAUVE));
    let busy = agent.and_then(|agent| Busy::of(&app.snapshot, agent));
    let when = match busy {
        None => "It stops, and starts again at once.",
        Some(Busy::Turn) => "It ends its turn, then stops, and starts again at once.",
        Some(Busy::Subagent) => "Its subagent and its turn end, then it stops, and starts again.",
        Some(Busy::Answer) => "It gets its answer, ends its turn, then stops, and starts again.",
    };
    text.say(("›", bold(theme::LAVENDER)), when, fg(theme::TEXT));
    // The yes is about this: in a small window the end is what is not read.
    ends(text, tuning);
    match &wanted.permission_mode {
        None => mode_moved(text, tuning),
        Some(mode) if asks_before_a_command(mode) => {
            let asks = format!("{MODE_ASKS}.");
            text.say(("!", bold(theme::PEACH)), &asks, fg(theme::PEACH));
        }
        Some(_) => {}
    }
    // Said whatever is open: volee does not see every terminal that shows it.
    let lost = "Lost: what is typed in its prompt and not sent.";
    text.say(("!", bold(theme::PEACH)), lost, fg(theme::PEACH));
    if let Some(files) = tuning.temporary.said(tuning.way) {
        text.say(
            ("!", bold(theme::PEACH)),
            &format!("{files}."),
            fg(theme::PEACH),
        );
    }
    if wanted.model.is_some() {
        let long = tuning.context_tokens.map_or_else(
            || "its whole conversation".to_owned(),
            |tokens| format!("about {} tokens", thousands(tokens)),
        );
        let cost = format!("Cost: another model reads {long} once without its cache.");
        text.say(("$", bold(theme::YELLOW)), &cost, fg(theme::TEXT));
    }
    if tuning.way == Way::Copy {
        let copy = "It goes on in a copy of its conversation; the old one stays, stopped.";
        text.say(("·", fg(theme::DIM)), copy, fg(theme::TEXT));
    }
    let kept = "Kept: its conversation, name, mission, branch and waiting messages.";
    text.say(("✓", bold(theme::GREEN)), kept, fg(theme::TEXT));
}

/// That its mode is not the one the person had chosen, and which it comes back
/// with.
fn mode_moved(text: &mut Text<'_>, tuning: &Tuning) {
    if let Some(moved) = &tuning.mode_moved {
        let said = format!("{}.", moved.said());
        text.say(("!", bold(theme::PEACH)), &said, fg(theme::PEACH));
    }
}

/// `270 000`, to the nearest thousand from ten thousand on.
fn thousands(tokens: u64) -> String {
    let tokens = if tokens < 10_000 {
        tokens
    } else {
        (tokens + 500) / 1_000 * 1_000
    };
    match (tokens / 1_000, tokens % 1_000) {
        (0, rest) => rest.to_string(),
        (more, rest) => format!("{more} {rest:03}"),
    }
}

#[cfg(test)]
mod tests;
