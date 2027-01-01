//! One card of the trunk, and what its agent runs under it. `trunk::lines` says
//! which lines there are and in which order; here is what each one says.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use unicode_width::UnicodeWidthStr;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::tune::Change;
use volee_proto::ui::{Drone, Place, UiAgent};

use super::coat::{bright, coat, pale};
use super::role::Role;
use super::{Window, gauge, leads_what, offer, subagent_mark};
use crate::app::{App, Status};
use crate::draw::windows::wrap;
use crate::draw::{age, color, fit, glyph, place_of, put, sentences, since, weighs, weight};
use crate::launched;
use crate::select::map;
use crate::theme::{self, bold, fg};
use crate::tree;
use crate::trunk::Slot;
use crate::trunk::lines::{self, Known, Said, What};

/// The columns of a frame and of its margins.
const FRAME: i32 = 4;
/// The most of a text that is read: two lines of the widest card.
const READ: usize = 400;
/// The least columns a name keeps beside the word of an agent that waits for the
/// person: under that nobody reads it, and the sign is left alone. Every card of a
/// terminal of 80 columns or more has the room for both.
const NAME: usize = 6;
/// The columns of an age at most, beside the name of what runs.
const AGE: usize = 6;

pub(super) struct Face<'a> {
    pub(super) agent: &'a UiAgent,
    status: Status,
    said: Said,
    texts: Texts,
    programs: Vec<&'a Drone>,
    /// The agents its team is made of, when it stands for them.
    hides: usize,
    /// On the lineage of the selected agent.
    lit: bool,
}

/// What each line would say; empty when there is nothing to say.
#[derive(Default)]
struct Texts {
    question: String,
    opinion: String,
    doing: String,
    purpose: String,
    counts: String,
    diff: String,
    /// What its work added and removed, when `diff` says it.
    counts_of_diff: Option<crate::draw::Counts>,
    branch: String,
    model: String,
    curve: String,
}

/// `text` on `lines` lines of `width` columns at most; the last one says that it
/// was cut.
fn cut(text: &str, width: usize, lines: usize) -> Vec<String> {
    let mut all = wrap(text, width);
    if all.len() > lines && lines > 0 {
        let rest: Vec<&str> = all[lines - 1..]
            .iter()
            .map(|line| map::unmarked(line).0)
            .collect();
        let last = fit(&rest.join(" "), width);
        all.truncate(lines - 1);
        all.push(last);
    }
    all
}

/// Words of an agent on one line, as long as a card can say.
pub(in crate::draw) fn plain(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(READ).collect()
}

/// The question that waits for the person. Without its words, the frame has said
/// all volee knows of it: what the agent does is worth more.
pub(in crate::draw) fn question(app: &App, agent: &UiAgent) -> Option<String> {
    let own = app.own_status(agent);
    if !own.waits_for_you() || own == Status::Failed {
        return None;
    }
    let said = matches!(
        &agent.state,
        Some(AgentState::NeedsInput {
            request: InputRequest::Question | InputRequest::Permission { tool: None },
        })
    );
    let held = app.decision(&agent.session_id).map(|d| d.summary.clone());
    held.or_else(|| agent.waits_for_person.as_ref().map(|w| w.why.clone()))
        .or_else(|| agent.waiting_for.clone().filter(|_| !said))
        .or_else(|| {
            let lost = agent.change.as_ref().is_some_and(Change::is_lost);
            lost.then(|| crate::draw::panel::OUT_OF_SIGHT.to_owned())
        })
}

/// What it does now; at rest, the last thing it said, else the last it did.
pub(in crate::draw) fn doing(app: &App, agent: &UiAgent) -> Option<String> {
    if let Some(view) = &agent.preparation {
        // It did not start: what it waits for is known.
        return Some(crate::prepare::step(view));
    }
    let now = || launched::now(agent);
    let before = || sentences::last_said(agent).or_else(|| launched::last(agent));
    let asked = agent.asks_above.as_ref().map(|asked| asked.why.clone());
    if app.own_status(agent) == Status::AsksAbove && asked.is_some() {
        // The question the agent above it has first.
        asked
    } else if app.own_status(agent) == Status::Working {
        now().or_else(before)
    } else {
        before().or_else(now)
    }
}

/// What an agent asks the person, else what it does or said last, on one line, and
/// whether it asks. What it does is left out when it is one of `listed`, said beside it.
pub(crate) fn does_or_asks<'a>(
    app: &App,
    agent: &UiAgent,
    mut listed: impl Iterator<Item = &'a Drone>,
) -> Option<(String, bool)> {
    if let Some(asked) = question(app, agent) {
        return Some((plain(&asked), true));
    }
    let does = doing(app, agent).filter(|does| {
        app.own_status(agent) != Status::Working
            || !listed.any(|drone| launched::repeats(does, drone))
    });
    let does = does.or_else(|| sentences::last_said(agent))?;
    Some((plain(&does), false))
}

/// What it works for: the goal of the mission, or its own task. Nothing when that is
/// only its name, which is on the frame: a session linked by hand, that was given none.
pub(crate) fn purpose(app: &App, agent: &UiAgent) -> Option<String> {
    let goal = app.card_of(agent).and_then(|card| card.objective.clone());
    let goal = goal.or_else(|| agent.objective.clone());
    let goal = goal.map(|goal| sentences::first_sentence(&goal));
    goal.filter(|goal| !goal.is_empty())
        .or_else(|| agent.description.as_ref().map(|d| d.text.clone()))
        .filter(|goal| *goal != app.title(agent) && *goal != App::name(agent))
}

/// How many agents work, wait or rest under it; for a mission with one agent, how
/// far its actions are.
pub(in crate::draw) fn counts(app: &App, agent: &UiAgent, width: usize) -> String {
    if agent.place == Place::Lead {
        return leads_what(app, agent);
    }
    // The line above the agents of a mission says it on its frame.
    let has_a_team = !tree::children(app, agent).is_empty();
    if has_a_team && !crate::missions::facts::is_node(agent) {
        return app.summary_within(agent, width);
    }
    app.counts_of(agent, width)
}

/// Its branch, unless it is that of its mission; else where it works, unless who
/// is above it works there too.
fn branch(app: &App, agent: &UiAgent) -> Option<String> {
    // The other coordinator of a mission is one of its agents: its own branch.
    if agent.place == Place::Mission && !app.second(agent) {
        let under = app.under(&agent.session_id);
        let mut repos: Vec<&str> = under.iter().filter_map(|a| a.repo.as_deref()).collect();
        repos.sort_unstable();
        repos.dedup();
        return Some(if repos.is_empty() {
            place_of(agent)
        } else {
            repos.join(", ")
        });
    }
    let of_the_mission = |branch: &str| {
        let mission = agent.mission.as_deref();
        let mut cards = app.snapshot.missions.iter();
        mission.is_some() && branch.strip_prefix("mission/") == mission
            || cards.any(|card| {
                Some(card.name.as_str()) == mission && card.trees.iter().any(|t| t.branch == branch)
            })
    };
    let own = app.branch_of(agent).filter(|_| agent.place != Place::Lead);
    if let Some(branch) = own.filter(|branch| !of_the_mission(branch)) {
        return Some(branch.to_owned());
    }
    let above = tree::parent_of(app, agent);
    let there_too = above.is_some_and(|a| a.repo.is_some() && a.repo == agent.repo);
    (!there_too).then(|| place_of(agent))
}

impl<'a> Face<'a> {
    /// What the card of a slot says in its rows.
    pub(super) fn of(app: &'a App, slot: &Slot<'a>) -> Option<Self> {
        let agent = app.agent(slot.id)?;
        let width = usize::try_from(slot.width - FRAME).unwrap_or(0).max(1);
        let text = |text: Option<String>| plain(&text.unwrap_or_default());
        let mut texts = Texts {
            question: text(question(app, agent)),
            opinion: text(app.opinion_of(agent).map(|card| {
                let about = card.about.as_deref().unwrap_or(&card.text);
                format!("◐ {about}")
            })),
            purpose: text(purpose(app, agent)),
            counts: counts(app, agent, width),
            branch: text(branch(app, agent)),
            model: text(agent.model.clone()),
            ..Texts::default()
        };
        // The line above the agents of a mission does nothing itself.
        if !crate::missions::facts::is_node(agent) {
            texts.doing = text(doing(app, agent));
        }
        let diff = app.changes_of(agent, u16::try_from(width).unwrap_or(u16::MAX));
        if diff.text != "no commit" {
            texts.counts_of_diff = diff.counts;
            texts.diff = diff.text;
        }
        if app.animates() {
            texts.curve = app.activity(&agent.session_id);
        }
        let programs = tree::programs(app, agent);
        let lines = |text: &str| cut(text, width, 2).len();
        let mut known = Known {
            mission: app.is_mission(agent),
            question: lines(&texts.question),
            feedback: !texts.opinion.is_empty(),
            doing: lines(&texts.doing),
            purpose: lines(&texts.purpose),
            counts: !texts.counts.is_empty(),
            diff: !texts.diff.is_empty(),
            percent: weighs(agent),
            branch: !texts.branch.is_empty(),
            model: !texts.model.is_empty(),
            curve: !texts.curve.is_empty(),
            programs: programs.len(),
        };
        let hides = slot.hides.len();
        let rows = usize::try_from(slot.height).unwrap_or(0);
        let rows = rows.saturating_sub(usize::from(slot.reduced()));
        let mut said = lines::said(&known, rows);
        // What it does is what it runs, said right under the card: its line says more
        // with what the agent wrote last. When there is no row for both, or no room
        // for the whole name down there, it stays.
        let shown = programs.iter().take(said.under);
        let shown = shown.filter(|d| launched::name(d).width() + AGE + 3 <= width);
        if let Some(before) = sentences::last_said(agent).filter(|_| {
            app.own_status(agent) == Status::Working
                && shown.clone().any(|d| launched::repeats(&texts.doing, d))
        }) {
            let before = plain(&before);
            let other = Known {
                doing: lines(&before),
                ..known
            };
            let instead = lines::said(&other, rows);
            if instead.under >= said.under {
                (texts.doing, known, said) = (before, other, instead);
            }
        }
        if said.inside.is_empty() && hides == 0 {
            // Its link reaches the row under its name: there is always one.
            texts.doing = place_of(agent);
            known.doing = 1;
            said = lines::said(&known, rows);
        }
        Some(Self {
            agent,
            status: app.status(agent),
            said,
            texts,
            programs,
            hides,
            lit: false,
        })
    }

    /// Its frame has the whole color of its agent: it is on the lineage of the
    /// selected one.
    pub(super) fn light(&mut self) {
        self.lit = true;
    }

    /// The rows of the card, its frame included.
    pub(super) fn height(&self) -> i32 {
        let rows = self.said.height() + usize::from(self.hides > 0);
        i32::try_from(rows).unwrap_or(0)
    }

    /// The rows of the card and of what is listed under it.
    pub(super) fn taken(&self) -> i32 {
        self.height() + i32::try_from(self.said.under).unwrap_or(0)
    }

    /// The text of a line and its style.
    fn line(&self, what: What) -> (&str, Style) {
        let texts = &self.texts;
        let mission = self.said.has(What::Goal);
        match what {
            What::Question => (&texts.question, fg(theme::TEXT)),
            What::Feedback => (&texts.opinion, fg(theme::YELLOW)),
            What::Goal => (&texts.purpose, fg(theme::TEXT)),
            What::Doing if mission => (&texts.doing, fg(theme::DIM)),
            What::Doing => (&texts.doing, fg(theme::TEXT)),
            What::Diff => (&texts.diff, fg(theme::TEXT)),
            What::Counts => (&texts.counts, fg(theme::DIM)),
            What::Purpose => (&texts.purpose, fg(theme::DIM)),
            What::Branch => (&texts.branch, fg(theme::DIM)),
            What::Model => (&texts.model, fg(theme::DIM)),
            // Live while the agent works, faded as soon as it stops.
            What::Curve if self.status == Status::Working => (&texts.curve, fg(theme::BLUE)),
            What::Curve => (&texts.curve, fg(theme::FAINT)),
            // Drawn from its number.
            What::Gauge => ("", fg(theme::DIM)),
        }
    }

    /// What is on the frame before the state: the opinion it asked for, and what
    /// it runs that has no line.
    fn marks(&self) -> Vec<(String, Style)> {
        let counted = self.programs.iter().skip(self.said.under);
        let counted = counted.take(self.said.counted).copied();
        let (failed, running): (Vec<&Drone>, Vec<&Drone>) =
            counted.partition(|drone| launched::failed(drone));
        let mut marks = Vec::new();
        if !self.texts.opinion.is_empty() {
            marks.push(("◐ ".to_owned(), bold(theme::YELLOW)));
        }
        if !failed.is_empty() {
            marks.push((format!("✗{} ", failed.len()), bold(theme::RED)));
        }
        if !running.is_empty() {
            marks.push((format!("▷{} ", running.len()), fg(theme::BLUE)));
        }
        marks
    }

    /// Draws the card at the top of its slot, and under it what the agent runs.
    /// `drop` is the column of a link that goes down from the card: nothing is
    /// written over it.
    pub(super) fn draw(
        &self,
        app: &App,
        window: &Window,
        buffer: &mut Buffer,
        slot: &Slot,
        drop: Option<i32>,
    ) {
        let size = |of: i32| u16::try_from(of).unwrap_or(0);
        let (width, height) = (size(slot.width), size(self.height()));
        let mut own = Buffer::empty(Rect::new(0, 0, width, height));
        let marks = self.marks();
        framed(app, &mut own, self.agent, &marks, self.lit);
        let text = width.saturating_sub(4);
        let mut y = 1;
        let mut joints = Vec::new();
        // The head of its bird, before the first words of the card.
        let headed = super::head::shown(app, text);
        let shift = |y: u16| {
            if headed && y == 1 {
                super::head::WIDE
            } else {
                0
            }
        };
        if headed {
            super::head::draw(app, &mut own, (2, 1), self.agent);
        }
        if self.hides > 0 {
            let rest = match self.hides {
                1 => "1 agent at rest".to_owned(),
                n => format!("{n} agents at rest"),
            };
            put(
                &mut own,
                2 + shift(y),
                y,
                text - shift(y),
                &rest,
                fg(theme::DIM),
            );
            y += 1;
        }
        let known = weighs(self.agent);
        let beside = self.said.beside_percent().filter(|_| known);
        for &(what, lines) in &self.said.inside {
            let (words, style) = self.line(what);
            let text = text.saturating_sub(shift(y));
            let mut room = text;
            let share = weight(app, self.agent);
            let long = size(i32::try_from(share.width()).unwrap_or(0));
            // It is worth less than the line it is on: it never cuts it.
            if beside == Some(what) && words.width() + share.width() < usize::from(text) {
                let x = width.saturating_sub(2 + long);
                put(&mut own, x, y, long, &share, fg(theme::DIM));
                room = room.saturating_sub(long + 1);
            }
            let words = match what {
                // A gauge is of a window that is known: without it, the tokens alone.
                What::Gauge if self.agent.context_percent.is_none() => {
                    vec![format!("ctx {share}")]
                }
                What::Gauge => vec![format!(
                    "ctx {} {share}",
                    gauge(self.agent.context_percent, if width > 44 { 12 } else { 8 }),
                )],
                What::Curve => {
                    // The newest is at the right.
                    let over = words.chars().count().saturating_sub(usize::from(text));
                    vec![words.chars().skip(over).collect()]
                }
                _ => cut(words, usize::from(room), lines),
            };
            for line in &words {
                // Drawn aside: where the line goes on is noted on the screen itself.
                let (line, joint) = map::unmarked(line);
                let from = 2 + shift(y);
                let room = if from > 2 {
                    room.min(width.saturating_sub(4 + shift(y)))
                } else {
                    room
                };
                let end = put(&mut own, from, y, room, line, style);
                joints.extend(joint.map(|joint| (i32::from(end) - 1, i32::from(y), joint)));
                y += 1;
            }
        }
        // What its work added and removed, in their colors.
        let area = own.area;
        crate::draw::counts::mark(&mut own, area, self.texts.counts_of_diff.as_slice());
        if Some(&self.agent.session_id) == app.selected.as_ref() {
            offer(app, &mut own);
        }
        window.blit(buffer, &own, slot.x, slot.y);
        for (x, y, joint) in joints {
            if let Some(cell) = window.on_screen(slot.x + x, slot.y + y, 1, 1) {
                map::joint(cell.x, cell.y, joint);
            }
        }
        window.noted((slot.x, slot.y), (slot.width, self.height()));
        self.under(app, window, buffer, slot, drop);
    }

    /// What it runs, a line each.
    fn under(
        &self,
        app: &App,
        window: &Window,
        buffer: &mut Buffer,
        slot: &Slot,
        drop: Option<i32>,
    ) {
        let (x, width) = beside(slot, drop);
        let width = u16::try_from(width).unwrap_or(0);
        for (line, drone) in self.programs.iter().take(self.said.under).enumerate() {
            let mut own = Buffer::empty(Rect::new(0, 0, width, 1));
            let failed = launched::failed(drone);
            let name = plain(&launched::name(drone));
            // The mark says that it runs, or that it failed.
            let (when, hue) = match launched::end(drone) {
                None => (age(app.now - drone.started_at), theme::BLUE.into()),
                // The code is worth less than the name.
                Some((how, hue)) if name.width() + how.width() + 3 <= usize::from(width) => {
                    (how, hue)
                }
                Some((how, hue)) => {
                    let short = how.split(',').next().unwrap_or_default();
                    (short.to_owned(), hue)
                }
            };
            put(&mut own, 0, 0, 1, subagent_mark(app, drone, line), fg(hue));
            let long = u16::try_from(when.width()).unwrap_or(0);
            let room = width.saturating_sub(long + 3);
            let style = if failed {
                fg(theme::RED)
            } else {
                fg(theme::DIM)
            };
            put(&mut own, 2, 0, room, &name, style);
            put(
                &mut own,
                width.saturating_sub(long),
                0,
                long,
                &when,
                fg(hue),
            );
            let y = slot.y + self.height() + i32::try_from(line).unwrap_or(0);
            window.blit(buffer, &own, x, y);
        }
    }
}

/// The columns under a card, from the first one: those on the wider side of the
/// link that goes down there.
fn beside(slot: &Slot, drop: Option<i32>) -> (i32, i32) {
    let (from, to) = (slot.x + 2, slot.right() - 1);
    let (from, to) = match drop {
        Some(x) if x - from > to - x => (from, (x - 1).min(to)),
        Some(x) => ((x + 2).max(from), to),
        None => (from, to),
    };
    (from, (to - from).max(0))
}

/// How the state is said on a frame, from the longest to a sign alone. It is
/// never said by a color only.
fn states(app: &App, agent: &UiAgent, status: Status) -> [String; 4] {
    if let Some(words) = app.at_work(agent) {
        let sign = glyph(app, Status::Working);
        let long = format!("{sign} {words}");
        // What its coordinator left to read is not hidden by who works.
        let both = if status.is_to_read() {
            format!("{sign} {} · {words}", Status::Result.words())
        } else {
            long.clone()
        };
        // Both come before the word of what it is: `both` is asked of the frame twice.
        return [both.clone(), both, long, sign.to_owned()];
    }
    let sign = glyph(app, status);
    let words = app.words(agent, status);
    let short = format!("{sign} {words}");
    let over = app.to_close(agent);
    let age = match agent.preparation {
        // It counts by the second.
        Some(_) => String::new(),
        None => since(app, agent),
    };
    let long = if crate::missions::facts::is_node(agent) && !over {
        format!("{sign} {}", app.summary(agent))
    } else {
        match status {
            Status::Waits(1) => format!("{sign} 1 worker waits"),
            Status::Waits(n) => format!("{sign} {n} workers wait"),
            Status::Result if app.next_of(agent).is_some() => {
                let next = app.next_of(agent).unwrap_or_default();
                format!("{sign} {} · {next}", status.said())
            }
            _ if over || age.is_empty() => short.clone(),
            // With the name of who has the question.
            Status::AsksAbove => format!("{short} · {age}"),
            _ => format!("{sign} {} · {age}", status.said()),
        }
    };
    let brief = if let Some(words) = app.preparing_least(agent) {
        format!("{sign} {words}")
    } else if let (Status::Waiting | Status::InWords { declared: true }, false) = (status, over) {
        format!("{sign} waits")
    } else if let (Status::InWords { declared: false }, false) = (status, over) {
        // Still said to be a guess.
        format!("{sign} may wait")
    } else if (status, over) == (Status::AsksAbove, false) {
        // The sign is that of one that waits for the person: only the word tells.
        format!("{sign} asked")
    } else if (status, over) == (Status::Quota, false) {
        // Its sign is its own, and new: the word says what holds it.
        format!("{sign} quota")
    } else if age.is_empty() || over || status.waits_for_you() {
        sign.to_owned()
    } else {
        format!("{sign} {age}")
    };
    [long, short, brief, sign.to_owned()]
}

/// The color of the frame: what the agent wants from the person, else that it is
/// selected, else its own, fainter unless it is `lit`.
fn edge(app: &App, agent: &UiAgent, status: Status, lit: bool) -> Color {
    let call = app.call_on_frame(agent, status);
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    // A selected lead keeps its double frame: only the color says it is chosen, and
    // the word on the frame still says what it wants.
    if selected && agent.place == Place::Lead {
        return theme::LAVENDER.into();
    }
    match call {
        Some(call) if status.waits_for_you() => call,
        _ if app.opinion_of(agent).is_some() => theme::YELLOW.into(),
        Some(call) => call,
        // Green says that a work is finished: not while somebody works in the mission.
        None if status.is_to_read()
            && app.at_work(agent).is_none()
            && !app.was_opened(&agent.session_id) =>
        {
            theme::GREEN.into()
        }
        None if Some(&agent.session_id) == app.selected.as_ref() => theme::LAVENDER.into(),
        None if lit => bright(agent),
        None => pale(agent),
    }
}

/// The frame of a card, drawn on all of `own`: the name at the left in the color
/// of the agent, then `marks` and the state at the right.
fn framed(app: &App, own: &mut Buffer, agent: &UiAgent, marks: &[(String, Style)], lit: bool) {
    let status = app.status(agent);
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    let area = own.area;
    let role = Role::of(app, agent);
    edged(own, role.edges(selected));
    super::border(own, edge(app, agent, status, lit));
    let title = app.title(agent);
    // The sign is there at any width; the word gives way to the name.
    let (short, long) = match (role.sign(), role.word()) {
        (Some(sign), Some(word)) => (format!("{sign} "), format!("{sign} {word} ")),
        _ => (String::new(), String::new()),
    };
    let room = usize::from(area.width.saturating_sub(4));
    // A space on both sides of each, and a cell of the frame between them.
    let taken = |marks: &[(String, Style)], state: &str| {
        let marked: usize = marks.iter().map(|(text, _)| text.width()).sum();
        marked + state.width() + 2
    };
    let fits = |marks: &[(String, Style)], state: &str, name: usize| {
        name + 3 + taken(marks, state) <= room
    };
    let ways = states(app, agent, status);
    let least = (short.width() + title.width()).min(NAME);
    // What it wants from the person is worth more than the end of its name. Else
    // the name has the room: two missions cut short look the same.
    let tells =
        status.waits_for_you() || status == Status::AsksAbove || agent.preparation.is_some();
    // Its word goes before the marks too: they give way from the last, and the
    // sign is there at any width.
    let word = ways[1..3].iter().find(|word| fits(&[], word, least));
    let must = word
        .filter(|_| tells)
        .map_or((&ways[3], 0), |word| (word, least));
    let mut marks = marks;
    while !fits(marks, must.0, must.1) {
        let Some((_, rest)) = marks.split_last() else {
            break;
        };
        marks = rest;
    }
    let leaves = |state: &str, name: usize| fits(marks, state, name);
    // What it is comes before how long it has been so: the word is there as soon
    // as the whole name and the word of its state leave it the room.
    let wordy = fits(marks, &ways[1], long.width() + title.width());
    let before = if wordy { &long } else { &short };
    let whole = before.width() + title.width();
    // Beside the whole name if it can be, else beside what is left of it; the sign
    // alone comes last.
    let cut = if tells { least } else { whole };
    // A preparation has a shorter word that says the same: it comes before a name
    // cut short, which then has all the room that is left.
    let brief = agent.preparation.as_ref().map(|_| &ways[2]);
    let state = (ways[..2].iter().find(|state| leaves(state, whole)))
        .or_else(|| brief.filter(|state| leaves(state, cut)))
        .or_else(|| ways[1..3].iter().find(|state| leaves(state, cut)))
        .unwrap_or(&ways[3]);
    let right = taken(marks, state).min(room);
    let columns = |of: usize| u16::try_from(of).unwrap_or(0);
    let left = columns(room.saturating_sub(right + 1));
    if left > 2 {
        let room = usize::from(left) - 2;
        let at = put(own, 2, 0, left, &format!(" {before}"), bold(theme::MAUVE));
        let name = fit(&title, room.saturating_sub(before.width()));
        put(
            own,
            at,
            0,
            left + 2 - at,
            &format!("{name} "),
            bold(coat(agent)),
        );
    }
    let mut x = columns(2 + room - right);
    let end = 2 + columns(room);
    let style = match status {
        _ if app.at_work(agent).is_some() => bold(color(Status::Working)),
        Status::Idle | Status::Merged | Status::Gone => fg(color(status)),
        _ => bold(color(status)),
    };
    x = put(own, x, 0, end.saturating_sub(x), " ", style);
    for (text, style) in marks {
        x = put(own, x, 0, end.saturating_sub(x), text, *style);
    }
    let state = format!("{state} ");
    put(own, x, 0, end.saturating_sub(x), &state, style);
}

/// The frame of what it is, on all of `own`.
fn edged(own: &mut Buffer, [tl, tr, bl, br, flat, upright]: super::role::Edges) {
    let area = own.area;
    if area.width < 2 || area.height < 2 {
        return;
    }
    let (right, bottom) = (area.right() - 1, area.bottom() - 1);
    for x in area.x + 1..right {
        own[(x, area.y)].set_symbol(flat);
        own[(x, bottom)].set_symbol(flat);
    }
    for y in area.y + 1..bottom {
        own[(area.x, y)].set_symbol(upright);
        own[(right, y)].set_symbol(upright);
    }
    own[(area.x, area.y)].set_symbol(tl);
    own[(right, area.y)].set_symbol(tr);
    own[(area.x, bottom)].set_symbol(bl);
    own[(right, bottom)].set_symbol(br);
}
