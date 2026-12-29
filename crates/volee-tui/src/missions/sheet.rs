//! The zoom on a mission: what was asked of it, one action under the other,
//! with who does it and what came of it.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr as _;
use volee_proto::ui::{MissionCard, Place, UiAgent};
use volee_proto::waits::{Unanswered, unanswered};
use volee_proto::work::{Action, Asker, Change, Origin, Step, VersionCard};

use super::facts::{is_node, title_of};
use crate::act::Mode;
use crate::act::draw::{honest, wrapped};
use crate::app::{App, Effect};
use crate::can::Do;
use crate::draw::{age, fit, put, sentences};
use crate::drawer::Shape;
use crate::theme::{self, bold, fg};
use crate::zoom::Level;

/// What the zoom on a mission remembers.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sheet {
    /// The number of the action under the cursor, once the person moved it.
    pub(crate) at: Option<u32>,
    /// The first line shown.
    top: usize,
    /// The rows it took over the cards of the agents.
    pub(crate) rows: u16,
    /// Seconds to add to UTC, for the clock of this machine.
    pub(crate) shift: i32,
    /// How many of the actions a digit starts were whole on screen, in the
    /// window of a result.
    pub(crate) seen: usize,
}

/// The rows a mission with several agents leaves to their cards, at least.
const CARDS: u16 = 8;

/// Where the lines under a goal start: under the goal.
const UNDER: usize = 7;

type Words = Vec<(String, Style)>;

/// One line: what is at the left, and at the right edge.
#[derive(Default)]
struct Row {
    left: Words,
    right: Words,
    of: Option<u32>,
}

fn width(words: &Words) -> usize {
    words.iter().map(|(text, _)| text.width()).sum()
}

/// What an action is marked with.
pub(crate) fn mark(action: &Action) -> (&'static str, Style) {
    match (action.state, action.origin) {
        // Not done: its agent said that it is stuck.
        (Step::Done, _) if action.stuck => ("!", fg(theme::YELLOW)),
        (Step::Done, _) => ("✓", fg(theme::GREEN)),
        (Step::Doing, _) => ("●", fg(theme::GREEN)),
        (Step::Next, Origin::Asked) => ("○", fg(theme::TEXT)),
        (Step::Next, Origin::Proposed) if action.started_by.is_some() => ("○", fg(theme::TEXT)),
        (Step::Next, Origin::Proposed) => ("?", fg(theme::YELLOW)),
    }
}

/// The actions there are to read: the release of a version is said apart.
fn listed(card: &MissionCard) -> impl DoubleEndedIterator<Item = &Action> {
    card.actions.iter().filter(|a| !a.release)
}

/// That nobody knows whether the tests of a version pass, and why: said in the
/// place of `ready`, and again before the yes.
pub(crate) fn untested(version: &VersionCard) -> Option<String> {
    let why = version.tests_unknown.as_ref()?;
    Some(format!("tests not known: {why}"))
}

/// Why nothing joins a version any more, once its release started.
pub(super) fn closed_list(card: &MissionCard) -> Option<String> {
    let version = card.version.as_ref().filter(|v| v.frozen)?;
    Some(format!(
        "The release of {} started: its list is closed. volee fix opens the next version.",
        version.version.number
    ))
}

/// The release that was started and that no agent got: it can start again.
pub(super) fn missed_release(card: &MissionCard) -> Option<&Action> {
    release_of(card).filter(|a| a.state == Step::Next && a.missed.is_some())
}

pub(crate) fn release_of(card: &MissionCard) -> Option<&Action> {
    card.version.as_ref()?;
    card.actions.iter().find(|a| a.release)
}

/// Why the agent of an action did not get it, for its line.
fn not_received(action: &Action) -> String {
    let why = action.missed.as_deref().unwrap_or_default();
    format!("not received: {why}")
}

/// Whether an action is to be done, by somebody's choice: a release has its own rules.
fn is_chosen(action: &Action) -> bool {
    action.state == Step::Next
        && !action.release
        && (action.origin == Origin::Asked || action.started_by.is_some())
}

impl App {
    /// The open mission this line is, when it has actions to show: with a
    /// coordinator too.
    fn sheet_card(&self, agent: &UiAgent) -> Option<&MissionCard> {
        let card = self.card_of(agent)?;
        (!card.actions.is_empty()).then_some(card)
    }

    /// The mission whose actions are on screen.
    pub(crate) fn sheet(&self) -> Option<&MissionCard> {
        if !self.uncovered(Shape::Tree) || self.level() != Level::Zoom {
            return None;
        }
        self.sheet_card(self.agent(self.zoom.on.last()?)?)
    }

    /// The same, while the keys are for its actions: none of its agents is
    /// selected under them.
    fn sheet_keys(&self) -> Option<&MissionCard> {
        let own = self.selected == self.zoom.on.last().cloned();
        self.sheet()
            .filter(|_| own && matches!(self.act.mode, Mode::None))
    }

    /// The mission in the zoom while nothing was asked of it: `a` asks for its
    /// first action. A request of its agent goes first, with its own keys.
    fn bare(&self) -> Option<&MissionCard> {
        if !self.uncovered(Shape::Tree) || self.level() != Level::Zoom {
            return None;
        }
        let on = self.zoom.on.last()?;
        let card = self.card_of(self.agent(on)?)?;
        let own = self.selected.as_ref() == Some(on) && matches!(self.act.mode, Mode::None);
        (own && card.actions.is_empty() && self.request().is_none()).then_some(card)
    }

    /// The action under the cursor: the one the person went to, else what is
    /// being done, what came last, what comes next.
    pub(crate) fn action_here(&self) -> Option<&Action> {
        let card = self.sheet_keys()?;
        let at = self.zoom.sheet.at;
        listed(card)
            .find(|a| Some(a.id) == at)
            .or_else(|| listed(card).find(|a| a.state == Step::Doing))
            .or_else(|| listed(card).rfind(|a| a.state == Step::Done))
            .or_else(|| listed(card).next())
    }

    /// What the keys of a zoom on a mission act on, for the guard of the keys:
    /// the action under the cursor and where it is.
    pub(crate) fn sheet_row(&self) -> Option<String> {
        let action = self.action_here()?;
        Some(format!("{} {:?}", action.id, action.state))
    }

    /// An arrow in the actions. `false` when it leaves them.
    pub(crate) fn walk_actions(&mut self, down: bool) -> bool {
        let Some(card) = self.sheet_keys() else {
            return false;
        };
        let ids: Vec<u32> = listed(card).map(|a| a.id).collect();
        let Some(at) = self
            .action_here()
            .and_then(|here| ids.iter().position(|id| *id == here.id))
        else {
            return false;
        };
        let next = if down { at + 1 } else { at.wrapping_sub(1) };
        let Some(id) = ids.get(next) else {
            return !down;
        };
        self.zoom.sheet.at = Some(*id);
        true
    }

    // ---- the keys ----------------------------------------------------------

    /// Whether the keys of the actions can be used now, and on which mission.
    fn on_actions(&self) -> Result<&MissionCard, String> {
        if let Some(card) = self.sheet_keys().or_else(|| self.bare()) {
            return Ok(card);
        }
        Err("The actions are in the zoom on a mission: + opens it.".to_owned())
    }

    /// [`App::can`], for the actions of a mission.
    pub(crate) fn can_on_actions(&self, what: Do) -> Result<(), String> {
        let card = match &self.act.mode {
            Mode::Next(window) => self
                .card(&window.mission)
                .ok_or("This mission is closed.")?,
            _ => self.on_actions()?,
        };
        let version = card.version.as_ref();
        let closed = closed_list(card);
        match what {
            // Its window is the only way to start again a release no agent got.
            Do::Number if missed_release(card).is_some() => Ok(()),
            // Of a number, the daemon says whether its repository has versions.
            Do::NewAction | Do::Number => closed.map_or(Ok(()), Err),
            Do::StartAction => {
                let action = self.action_here().ok_or("No action is selected.")?;
                // One that its agent did not get is started again.
                match (
                    action.state,
                    action
                        .started_by
                        .as_ref()
                        .filter(|_| action.missed.is_none()),
                ) {
                    (Step::Done, _) if action.stuck => Err(format!(
                        "{} is stuck: its agent said so. A fresh agent takes it over through \
                         a proposed action.",
                        action.id
                    )),
                    (Step::Done, _) => Err(format!("{} is done already.", action.id)),
                    (Step::Doing, _) => Err(format!("{} is in progress already.", action.id)),
                    (Step::Next, Some(_)) => Err(format!(
                        "{} is started already: it waits for its agent.",
                        action.id
                    )),
                    (Step::Next, None) => closed.map_or(Ok(()), Err),
                }
            }
            Do::ReadResult => {
                let action = self.action_here().ok_or("No action is selected.")?;
                match (&action.result, action.state) {
                    (Some(_), _) => Ok(()),
                    (None, Step::Next) => Err(format!("{} did not start yet.", action.id)),
                    (None, _) => Err(format!("{} has no result yet.", action.id)),
                }
            }
            Do::Release => self.why_no_release(card).map_or(Ok(()), Err),
            Do::CloseReleased => {
                self.answer_first()?;
                if version.is_some_and(VersionCard::released) {
                    return Ok(());
                }
                Err("Nothing here waits for a yes.".to_owned())
            }
            _ => Ok(()),
        }
    }

    /// What nothing undoes comes after what its agent asks: a `y` meant for that
    /// request closes no mission.
    fn answer_first(&self) -> Result<(), String> {
        if self.request().is_some() {
            return Err("It waits for your answer first: M opens it.".to_owned());
        }
        Ok(())
    }

    /// Why the version of `card` cannot leave now, whatever window is open.
    pub(super) fn why_no_release(&self, card: &MissionCard) -> Option<String> {
        if let Err(why) = self.answer_first() {
            return Some(why);
        }
        let Some(version) = &card.version else {
            return Some("This mission prepares no version.".to_owned());
        };
        if version.released() {
            return Some(format!("{} is out already.", version.version.number));
        }
        if release_of(card).is_none() {
            return Some("This version has no release to start.".to_owned());
        }
        let closed = closed_list(card).filter(|_| missed_release(card).is_none());
        // Tests nobody saw run are said before the person confirms.
        let waits = || {
            let waits = version.waits_for.join(", ");
            (!waits.is_empty()).then(|| format!("Not released, not ready: {waits}."))
        };
        closed.or_else(waits)
    }

    /// A letter of the zoom on a mission; `None` when it is not one there.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn sheet_key(&mut self, c: char) -> Option<Option<Effect>> {
        let card = self.on_actions().ok()?;
        let name = card.name.clone();
        let out = card.version.as_ref().is_some_and(VersionCard::released);
        let what = match c {
            'a' => Do::NewAction,
            's' if !card.actions.is_empty() => Do::StartAction,
            'V' => Do::Number,
            'y' if out => Do::CloseReleased,
            _ => return None,
        };
        if let Err(why) = self.can_press(what) {
            self.say(why);
            return Some(None);
        }
        Some(match what {
            Do::NewAction => {
                self.ask_for_more(&name);
                None
            }
            Do::Number => {
                self.ask_number(&name);
                None
            }
            Do::CloseReleased => self.close_named(&name, false),
            _ => {
                let id = self.action_here().map(|a| a.id)?;
                self.start_action(&name, id, None)
            }
        })
    }

    /// `o` in the zoom on a mission: all that came of the action.
    pub(crate) fn open_action(&mut self) -> bool {
        if self.can(Do::ReadResult).is_err() {
            return false;
        }
        let Some((card, id)) = self
            .sheet_keys()
            .map(|card| card.name.clone())
            .zip(self.action_here().map(|a| a.id))
        else {
            return false;
        };
        self.open_result(&card, id);
        true
    }

    /// Starts an action of `mission`, with who the screen said would do it.
    pub(crate) fn start_action(
        &mut self,
        mission: &str,
        id: u32,
        chosen: Option<&super::doer::Named>,
    ) -> Option<Effect> {
        let card = self.card(mission)?;
        let action = card.actions.iter().find(|a| a.id == id)?;
        let (model, effort) = self.doer_of(card, action, chosen).named();
        let what = Change::Start {
            id,
            model,
            effort,
            now: false,
            untested: false,
        };
        self.act_on(mission, what, "starting the action…")
    }

    pub(crate) fn card(&self, mission: &str) -> Option<&MissionCard> {
        let mut open = self.snapshot.missions.iter();
        open.find(|card| card.name == mission && card.closed_on.is_none())
    }

    // ---- the words ---------------------------------------------------------

    /// `14:02`, or `24 Dec 14:02` for another day.
    pub(crate) fn clock(&self, at: i64) -> String {
        let shift = i64::from(self.zoom.sheet.shift) * 1000;
        let local = |at: i64| chrono::DateTime::from_timestamp_millis(at + shift);
        let (Some(then), Some(now)) = (local(at), local(self.now)) else {
            return String::new();
        };
        let day = if then.date_naive() == now.date_naive() {
            "%H:%M"
        } else {
            "%-d %b %H:%M"
        };
        then.format(day).to_string()
    }

    /// `asked by you, 14:02`.
    fn said_by(&self, word: &str, by: &Asker, at: i64) -> String {
        format!("{word} by {}, {}", by.spoken(), self.clock(at))
    }

    fn header(&self, agent: &UiAgent, card: &MissionCard, room: usize) -> Vec<Row> {
        let mut left = vec![(title_of(card), bold(theme::MAUVE))];
        let goal = card.objective.as_deref().and_then(|o| o.lines().next());
        let goal = goal.map(honest).filter(|goal| !goal.is_empty());
        let first = card.actions.iter().min_by_key(|a| a.id);
        let word = if card.version.is_some() {
            "opened"
        } else {
            "asked"
        };
        let asked = first.map_or_else(String::new, |a| self.said_by(word, &a.by, a.at));
        // The goal is whole: under the name when it is long.
        let mut under = Vec::new();
        if let Some(goal) = goal {
            if width(&left) + 3 + goal.width() + 2 + asked.width() <= room {
                left.push((format!(" · {goal}"), fg(theme::TEXT)));
            } else {
                wrapped(&mut under, &goal, room, fg(theme::TEXT));
            }
        }
        let worker = self.hand_of(card).filter(|_| is_node(agent));
        // Another one beside it only hands its work over there.
        let of = self.work_on(card).or(worker).unwrap_or(agent);
        let place = |repo: Option<String>, base: Option<&str>| {
            let place = match (repo, base) {
                (Some(repo), Some(base)) => format!("{repo} → {base}"),
                (Some(repo), None) => repo,
                (None, _) => String::new(),
            };
            vec![(place, fg(theme::DIM))]
        };
        // Each branch with its own state and its own repository.
        let mut branches: Vec<Row> = Vec::new();
        for tree in card.trees.iter().filter(|tree| tree.shown) {
            // How much was written is in the diff.
            let state = self.published_in(card, tree).unwrap_or_default();
            let base = match self.reads(card, tree) {
                Some(agent) => agent.base.as_deref(),
                None if card.trees.len() == 1 => of.base.as_deref(),
                None => None,
            };
            let base = base.filter(|base| *base != tree.branch);
            branches.push(Row {
                left: vec![
                    (tree.branch.clone(), fg(theme::LAVENDER)),
                    (format!("  {state}"), fg(theme::TEXT)),
                ],
                right: place(super::facts::folder_name(&tree.repo), base),
                of: None,
            });
        }
        if branches.is_empty() {
            let repo = card.trees.first();
            let repo = repo.and_then(|tree| super::facts::folder_name(&tree.repo));
            branches.push(Row {
                left: vec![("nothing written yet".to_owned(), fg(theme::DIM))],
                right: place(repo.or_else(|| of.repo.clone()), None),
                of: None,
            });
        }
        let mut rows = vec![Row {
            left,
            right: vec![(asked, fg(theme::DIM))],
            of: None,
        }];
        rows.extend(under.into_iter().map(|line| Row {
            left: vec![line],
            ..Row::default()
        }));
        rows.append(&mut branches);
        rows.push(Row::default());
        rows
    }

    /// What is at the right of an action.
    fn aside_of(&self, card: &MissionCard, action: &Action) -> String {
        let started = action.started_at.unwrap_or(action.at);
        match (action.state, action.origin) {
            // A version reads as a list of who asked for what.
            (Step::Done | Step::Doing, _) if card.version.is_none() => {
                let end = action.done_at.unwrap_or(self.now);
                let took = age(end - started);
                format!("{:<13} {took:>6}", self.ran_on(action))
            }
            (Step::Next, Origin::Proposed) => format!("proposed by {}", action.by.spoken()),
            (state, _) => {
                let asked = self.said_by("asked", &action.by, action.at);
                let before = listed(card)
                    .take_while(|a| a.id != action.id)
                    .filter(|a| a.state != Step::Done && !super::doer::is_offered(a))
                    .last()
                    .filter(|_| state == Step::Next && card.version.is_none());
                before.map_or_else(|| asked.clone(), |a| format!("{asked} · after {}", a.id))
            }
        }
    }

    #[allow(clippy::too_many_lines)] // One action, from its mark to what it launched.
    fn action_rows(&self, card: &MissionCard, action: &Action, room: usize) -> Vec<Row> {
        let here = self.action_here().is_some_and(|here| here.id == action.id);
        let (mark, color) = mark(action);
        let goal_style = if here {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        let of = Some(action.id);
        let line = |text: String, style| Row {
            left: vec![(" ".repeat(UNDER), style), (text, style)],
            right: Vec::new(),
            of,
        };
        let under = room.saturating_sub(UNDER);
        let right = self.aside_of(card, action);
        // The goal is whole: what goes beside it goes under it when it is long.
        let start = format!("{} {} {}  ", if here { "▸" } else { " " }, mark, action.id);
        let mut goal = Vec::new();
        wrapped(
            &mut goal,
            &action.goal,
            room.saturating_sub(start.width()),
            goal_style,
        );
        let beside = start.width() + action.goal.width() + 2 + right.width() <= room;
        let mut rows: Vec<Row> = goal
            .into_iter()
            .enumerate()
            .map(|(at, (text, style))| {
                let start = if at == 0 {
                    vec![
                        (if here { "▸ " } else { "  " }.to_owned(), goal_style),
                        (format!("{mark} "), color),
                        (format!("{}  ", action.id), fg(theme::DIM)),
                    ]
                } else {
                    vec![(" ".repeat(start.width()), style)]
                };
                Row {
                    left: start.into_iter().chain([(text, style)]).collect(),
                    right: Vec::new(),
                    of,
                }
            })
            .collect();
        if beside {
            rows[0].right = vec![(right, fg(theme::DIM))];
        } else {
            let right = right.split_whitespace().collect::<Vec<_>>().join(" ");
            rows.push(line(fit(&right, under), fg(theme::DIM)));
        }
        let told = |words: Option<String>| {
            let mut lines = Vec::new();
            wrapped(
                &mut lines,
                &words.unwrap_or_default(),
                under,
                fg(theme::DIM),
            );
            lines
        };
        let mut say = |text: &str, style| {
            let text = honest(
                text.lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or_default(),
            );
            rows.push(line(fit(text.trim(), under), style));
        };
        let waits_for = self.waits_for(action);
        // Somebody else than the person chose what an agent proposed.
        if let Some(by) = &action.started_by
            && action.origin == Origin::Proposed
        {
            let by = by.spoken();
            // Another one is in progress: said only while it is what it waits for.
            let busy = listed(card).any(|a| a.state == Step::Doing);
            let next = action.state == Step::Next && action.missed.is_none();
            let waits = if next && busy && waits_for.is_none() {
                ", once its agent is free"
            } else {
                ""
            };
            say(
                &format!("proposed by {}, started by {by}{waits}", action.by.spoken()),
                fg(theme::PEACH),
            );
        }
        let held = self.holds(card, action).filter(|_| is_chosen(action));
        match action.state {
            Step::Done => {
                if action.stuck {
                    say(
                        "stuck: its agent stopped after two tries",
                        fg(theme::YELLOW),
                    );
                }
                // Its beginning, on two lines at most: `o` has the rest.
                let result = action.result.as_deref().unwrap_or("no result");
                let mut said = result.lines().filter(|line| !line.trim().is_empty());
                let result = honest(said.next().unwrap_or_default().trim());
                let mut words = Vec::new();
                wrapped(&mut words, &result, under, fg(theme::TEXT));
                let more = words.len() > 2 || said.next().is_some();
                words.truncate(2);
                let end = words.len().saturating_sub(1);
                // The key is that of the action under the cursor.
                let sign = if here { " … (o)" } else { " …" };
                for (at, (text, style)) in words.into_iter().enumerate() {
                    // A row of its own: the mark of a wrapped line would be written out.
                    let text = text.trim_end_matches(crate::select::map::SPACE);
                    if at == 0 && end == 0 && more && text.width() + sign.width() > under {
                        // A line that is whole stays whole: the second one is free.
                        say(text, style);
                        say(sign.trim_start(), style);
                    } else if at == end && more {
                        let text = fit(text, under.saturating_sub(sign.width()));
                        say(&format!("{}{sign}", text.trim_end()), style);
                    } else {
                        say(text, style);
                    }
                }
            }
            Step::Doing if action.silent_at.is_some() => {
                say("no result yet: its agent rests", fg(theme::YELLOW));
                let said = self.agent_of(action).and_then(sentences::last_said);
                for (text, style) in told(said) {
                    say(text.trim_end_matches(crate::select::map::SPACE), style);
                }
            }
            Step::Doing => {
                let agent = self.agent_of(action);
                for (text, style) in told(agent.and_then(|agent| sentences::does(self, agent))) {
                    say(text.trim_end_matches(crate::select::map::SPACE), style);
                }
            }
            Step::Next if action.missed.is_some() => {
                say(&not_received(action), fg(theme::YELLOW));
            }
            Step::Next if action.on_its_way() => {
                say("on its way to its agent", fg(theme::DIM));
            }
            Step::Next if held.is_some() => say(held.unwrap_or_default(), fg(theme::YELLOW)),
            Step::Next if waits_for.is_some() => {
                let name = waits_for.as_deref().unwrap_or_default();
                say(&format!("waits for {name}"), fg(theme::DIM));
            }
            Step::Next if here && action.started_by.is_none() => {
                say(&self.doer_of(card, action, None).words(), fg(theme::DIM));
            }
            Step::Next => {}
        }
        rows.extend(self.drones_under(card, action));
        rows
    }

    /// Why the agent an action goes to gets nothing more yet, and how that ends.
    fn holds(&self, card: &MissionCard, action: &Action) -> Option<&'static str> {
        let named = action.waits_for().and_then(|launch| {
            let mut agents = self.snapshot.agents.iter();
            agents.find(|a| a.launch.as_deref() == Some(launch))
        });
        let agent = named.or_else(|| self.hand_of(card))?;
        Some(match unanswered(&self.snapshot, agent)? {
            Unanswered::Asked(_) => "held until its agent has an answer: o opens it",
            Unanswered::InWords(wait) if wait.declared => {
                "held: its agent waits for you · w write · x it does not"
            }
            Unanswered::InWords(_) => "held: it seems to wait for you · w write · x it does not",
        })
    }

    /// What the agent of an action launched, under the last action it has.
    fn drones_under(&self, card: &MissionCard, action: &Action) -> Vec<Row> {
        let last = |a: &&Action| a.agent.is_some() && a.agent == action.agent;
        let Some(agent) = self
            .agent_of(action)
            .filter(|_| listed(card).rfind(last).is_some_and(|a| a.id == action.id))
        else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for at in crate::tree::drones(self, agent) {
            let drone = &agent.drones[at];
            let (what, state, style) = crate::draw::cards::subagent_line(self, drone);
            rows.push(Row {
                left: vec![
                    (format!("{}◇ ", " ".repeat(UNDER)), fg(style)),
                    (honest(&what), fg(theme::DIM)),
                ],
                right: vec![(state, fg(style))],
                of: Some(action.id),
            });
            // Its last lines, while it runs and the daemon reads them (ADR 0074).
            let tail = self.tail_of(&agent.session_id, &drone.id);
            let tail = tail.filter(|_| drone.ended_at.is_none());
            for (line, said) in tail
                .into_iter()
                .flat_map(|tail| tail.lines.iter().enumerate())
            {
                let wrote = tail
                    .filter(|_| line == 0)
                    .and_then(|tail| crate::output::wrote(self.now, tail.wrote_at, true));
                rows.push(Row {
                    left: vec![(
                        format!("{}{}", " ".repeat(UNDER + 2), honest(&said.text)),
                        fg(theme::TEXT),
                    )],
                    right: wrote.into_iter().map(|w| (w, fg(theme::DIM))).collect(),
                    of: Some(action.id),
                });
            }
        }
        rows
    }

    /// What a version waits for, or what can be done now that it does not.
    fn version_rows(&self, card: &MissionCard, room: usize) -> Vec<Row> {
        let Some(version) = &card.version else {
            return Vec::new();
        };
        let number = &version.version.number;
        let title = title_of(card);
        let row = |text: String, style| Row {
            left: vec![(text, style)],
            ..Row::default()
        };
        let choice = |rows: &mut Vec<Row>, key: &str, what: &str, then: &str| {
            let then = (then.to_owned(), fg(theme::DIM));
            let beside = 5 + 24 + then.0.width() <= room;
            let mut left = vec![
                (format!("{key:<5}"), bold(theme::LAVENDER)),
                (format!("{what:<24}"), fg(theme::TEXT)),
            ];
            let mut under = None;
            if beside {
                left.push(then);
            } else {
                under = Some(vec![("     ".to_owned(), fg(theme::DIM)), then]);
            }
            rows.extend([Some(left), under].into_iter().flatten().map(|left| Row {
                left,
                ..Row::default()
            }));
        };
        if version.released() {
            let out = format!("{title} is out: y closes the mission");
            return vec![row(out, bold(theme::GREEN))];
        }
        if let Some(release) = missed_release(card) {
            let said = format!("{title}: its release was {}", not_received(release));
            let mut lines = Vec::new();
            wrapped(&mut lines, &said, room, fg(theme::YELLOW));
            let lines = lines.into_iter().map(|(text, style)| row(text, style));
            let mut rows: Vec<Row> = lines.collect();
            choice(
                &mut rows,
                "V",
                "Release it again...",
                "then ↓: it asks you first",
            );
            return rows;
        }
        if version.frozen {
            let state = release_of(card).map_or(Step::Doing, |a| a.state);
            let said = match state {
                Step::Done => format!("{title}: released, its tag is not on origin yet"),
                _ => format!("{title}: its release is in progress, its list is closed"),
            };
            return vec![row(said, bold(theme::PEACH))];
        }
        if version.can_release() {
            let fixes = listed(card).filter(|a| a.state == Step::Done).count();
            let tests = version.version.tests_at.map_or_else(String::new, |at| {
                format!(" · tests passed {} ago", age(self.now - at))
            });
            let s = if fixes == 1 { "" } else { "es" };
            let mut rows = Vec::new();
            if let Some(said) = untested(version) {
                let mut lines = Vec::new();
                let said = format!("{title} · {said} · {fixes} fix{s}");
                wrapped(&mut lines, &said, room, bold(theme::YELLOW));
                rows.extend(lines.into_iter().map(|(text, style)| row(text, style)));
            } else {
                let ready = format!("{title} · ready · {fixes} fix{s}{tests}");
                rows.push(row(ready, bold(theme::GREEN)));
            }
            let then = "freezes this list; it asks you before it pushes";
            choice(&mut rows, "V", &format!("Release {number}..."), then);
            choice(&mut rows, "a", "One more fix first...", "");
            choice(&mut rows, "esc", "Wait", "the next fix joins this version");
            return rows;
        }
        let mut lines = Vec::new();
        let waits = format!("not ready: {}", version.waits_for.join(", "));
        wrapped(&mut lines, &waits, room, fg(theme::YELLOW));
        lines
            .into_iter()
            .map(|(text, style)| row(text, style))
            .collect()
    }

    // ---- the drawing -------------------------------------------------------

    /// Who waits, and what the agents do when their cards do not all fit; on
    /// few lines, the room is for the actions, which say who does them. With no
    /// action left to start, whoever coordinates says what comes next.
    fn where_it_is(&self, on: &UiAgent, card: &MissionCard, width: u16, above: usize) -> Vec<Row> {
        let out = self.zoom.area.height >= crate::layout::SHORT
            && crate::layout::overflows(self, on, i32::from(width) - 2, above);
        let mut said = Vec::from_iter(sentences::crew(self, on, out));
        let to_start = card.actions.iter().any(|action| action.state == Step::Next);
        if !to_start && on.place == Place::Mission && !is_node(on) {
            said.extend(sentences::last_said(on).or_else(|| sentences::next(self, on)));
        }
        let mut lines = Vec::new();
        for sentence in said {
            let room = usize::from(width.saturating_sub(4));
            wrapped(&mut lines, &sentence, room, fg(theme::TEXT));
        }
        let row = |line| Row {
            left: vec![line],
            ..Row::default()
        };
        lines.into_iter().map(row).collect()
    }

    /// Draws the actions of the mission zoomed on, and returns the room left
    /// under them for the cards of its agents.
    pub(crate) fn draw_sheet(&mut self, buffer: &mut Buffer, inside: Rect) -> Option<Rect> {
        self.zoom.sheet.rows = 0;
        let on = self.agent(self.zoom.on.last()?)?.clone();
        let card = self.sheet()?.clone();
        let alone = crate::tree::subtree(self, &on).len() < 2;
        let room = usize::from(inside.width.saturating_sub(4));
        let mut header = self.header(&on, &card, room);
        let mut rows = Vec::new();
        for action in listed(&card) {
            rows.extend(self.action_rows(&card, action, room));
        }
        if !alone {
            let said = self.where_it_is(&on, &card, inside.width, header.len() + rows.len());
            let end = header.len() - 1;
            header.splice(end..end, said);
        }
        let mut foot = self.version_rows(&card, room);
        if self.request().is_some() && self.sheet_row().is_some() {
            foot.insert(
                0,
                Row {
                    left: vec![(
                        "◉ waits for your answer: o opens it".to_owned(),
                        bold(theme::RED),
                    )],
                    ..Row::default()
                },
            );
        }
        let keys = self.sheet_line(inside.width.saturating_sub(4));
        let all = if alone {
            inside.height
        } else {
            inside.height.saturating_sub(CARDS).max(inside.height / 2)
        };
        let size = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        // The keys, what is said of the version, a line above them.
        let fixed = size(foot.len() + usize::from(!foot.is_empty()) + 1);
        let high = size(rows.len()).min(
            all.saturating_sub(fixed + size(header.len()))
                .max(all.min(1)),
        );
        let lines = usize::from(high);
        let here = self.action_here().map(|a| a.id);
        let first = rows.iter().position(|r| r.of.is_some() && r.of == here);
        let last = rows.iter().rposition(|r| r.of.is_some() && r.of == here);
        let most = rows.len().saturating_sub(lines);
        let mut top = self.zoom.sheet.top.min(most);
        if let (Some(first), Some(last)) = (first, last) {
            top = top
                .max((last + 1).saturating_sub(lines))
                .min(first)
                .min(most);
        }
        self.zoom.sheet.top = top;
        let mut y = inside.y;
        for row in header.iter().chain(rows.iter().skip(top).take(lines)) {
            row.draw(buffer, inside, y);
            y += 1;
        }
        let (above, below) = (top, rows.len().saturating_sub(top + lines));
        let end = if alone { inside.bottom() } else { y + fixed };
        let mut at = end.saturating_sub(size(foot.len()) + 1);
        if above + below > 0 {
            let more = match (above, below) {
                (0, below) => format!("↓ {below} more"),
                (above, 0) => format!("↑ {above} more"),
                (above, below) => format!("↑ {above} · ↓ {below} more"),
            };
            let x = inside.right().saturating_sub(size(more.width()) + 2);
            put(
                buffer,
                x,
                inside.y + size(header.len()) - 1,
                inside.width,
                &more,
                bold(theme::YELLOW),
            );
        }
        for row in &foot {
            row.draw(buffer, inside, at);
            at += 1;
        }
        let long = inside.width.saturating_sub(4);
        put(buffer, inside.x + 2, at, long, &keys, fg(theme::LAVENDER));
        if alone {
            self.hits.push((inside, on.session_id));
            return None;
        }
        let taken = (at + 1).saturating_sub(inside.y).min(inside.height);
        self.zoom.sheet.rows = taken;
        Some(Rect::new(
            inside.x,
            inside.y + taken,
            inside.width,
            inside.height - taken,
        ))
    }

    /// The line over a mission nothing was asked of, and what is left under it.
    pub(crate) fn draw_no_action(&mut self, buffer: &mut Buffer, inside: Rect) -> Rect {
        self.zoom.sheet.rows = 0;
        if inside.height < 3 || self.bare().is_none() || self.can(Do::NewAction).is_err() {
            return inside;
        }
        let (x, room) = (inside.x + 2, inside.width.saturating_sub(4));
        let next = put(
            buffer,
            x,
            inside.y,
            room,
            "No action yet · ",
            fg(theme::DIM),
        );
        let left = (x + room).saturating_sub(next);
        put(
            buffer,
            next,
            inside.y,
            left,
            "a asks for one",
            fg(theme::LAVENDER),
        );
        self.zoom.sheet.rows = 1;
        Rect {
            y: inside.y + 1,
            height: inside.height - 1,
            ..inside
        }
    }

    /// The keys of the actions, each only when it does something now.
    fn sheet_line(&self, width: u16) -> String {
        let versioned = self.sheet().is_some_and(|card| card.version.is_some());
        let number = if versioned {
            "V change the number"
        } else {
            "V prepare a version"
        };
        let mut keys = [
            ("↵ view the agent", Do::View),
            ("o whole result", Do::ReadResult),
            ("a add an action", Do::NewAction),
            ("s start", Do::StartAction),
            (number, Do::Number),
            ("w write to it", Do::Write),
        ];
        if !versioned {
            // Rare: the first to go when there is no room.
            keys.swap(4, 5);
        }
        // Said just above, once the version can be released, or released again.
        let ready = |card: &MissionCard| {
            let version = card.version.as_ref();
            version.is_some_and(|v| v.can_release() && !v.released())
                || missed_release(card).is_some()
        };
        let said = self.sheet().is_some_and(ready);
        let keys: Vec<(&str, Do)> = keys
            .into_iter()
            .filter(|(_, what)| !said || !matches!(what, Do::NewAction | Do::Number))
            .collect();
        let line = self.key_line(&keys, "   ", width.saturating_sub(11));
        [line.as_str(), "esc back"]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("   ")
    }
}

impl Row {
    fn draw(&self, buffer: &mut Buffer, inside: Rect, y: u16) {
        let room = inside.width.saturating_sub(4);
        let long = u16::try_from(width(&self.right)).unwrap_or(0).min(room);
        let kept = if self.right.is_empty() { 0 } else { long + 2 };
        let end = inside.x + 2 + room;
        let mut x = inside.x + 2;
        for (text, style) in &self.left {
            x = put(buffer, x, y, (end - kept).saturating_sub(x), text, *style);
        }
        let mut x = end - long;
        for (text, style) in &self.right {
            x = put(buffer, x, y, end.saturating_sub(x), text, *style);
        }
    }
}
