//! What came of an action, whole, and what can come next; the yes that
//! releases a version; and the words of one more action.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_proto::ui::MissionCard;
use volee_proto::work::{
    ActParams, Action, Answer, Asker, Change, LeadRenameParams, RenameParams, Step, check_name,
};

use super::choice::{NAMED_EFFORTS, named_models};
use super::doer::{Doer, Named, is_offered};
use super::facts::title_of;
use super::sheet::closed_list;
use crate::act::draw::{Line, blank, small, text_width, typed_box, wrapped};
use crate::act::{Call, Mode};
use crate::app::{App, Effect, Status};
use crate::can::Do;
use crate::draw::{Frame, boxed, put};
use crate::theme::{self, bold, fg};

/// What has a digit, at most.
const OFFERS: usize = 9;

/// An action that ended, and what an agent proposes next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Next {
    pub(crate) mission: String,
    /// The agent the letters act on.
    pub(crate) session: String,
    /// The number of the action.
    pub(crate) action: u32,
    /// The step a digit chose, by its action: another one that takes its line is
    /// not chosen.
    pick: Option<u32>,
    /// The model and the effort being changed: the action, and which of both.
    edit: Option<(u32, bool)>,
    /// Those the person changed.
    chosen: Vec<(u32, Named)>,
}

/// What a window with one box asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Typed {
    /// The words of one more action.
    #[default]
    Words,
    /// The number of the version.
    Number,
    /// The name of the mission.
    Name,
    /// The name of a lead: `mission` is its session.
    Lead,
}

/// The words of an action being asked, the number of a version, or the name of a
/// mission.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ask {
    pub(crate) mission: String,
    /// What is typed.
    typed: Typed,
    pub(crate) text: String,
    /// The line the keys are on: the words, the model, the effort; for a version,
    /// its number, then its release.
    on: usize,
    /// The model and the effort the person chose.
    named: Option<Named>,
    back: Box<Mode>,
}

impl Ask {
    /// Whether the keys are for its words, and not for a line under them.
    pub(crate) fn on_text(&self) -> bool {
        self.on == 0
    }
}

impl Next {
    fn chosen(&self, id: u32) -> Option<&Named> {
        let mut all = self.chosen.iter();
        all.find(|(of, _)| *of == id).map(|(_, named)| named)
    }
}

/// What a field says of a model or an effort nobody knows: that of the agent
/// there, which goes on with it.
const UNKNOWN: &str = "as it is";

/// The one after `now` in `all`, or before; from what is not in the list, its
/// first or its last.
fn turned(all: &[String], now: &str, right: bool) -> String {
    let at = match (all.iter().position(|one| one == now), right) {
        (Some(at), true) => at + 1,
        (Some(at), false) => at + all.len() - 1,
        (None, true) => 0,
        (None, false) => all.len() - 1,
    };
    all.get(at % all.len().max(1)).cloned().unwrap_or_default()
}

/// A version as it is asked for: `v1.2.0` is `1.2.0`.
fn number(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('v').unwrap_or(text)
}

/// All that is proposed in `card` and can start, in its order.
fn proposed(card: &MissionCard) -> impl Iterator<Item = &Action> {
    let frozen = card.version.as_ref().is_some_and(|v| v.frozen);
    let offered = card.actions.iter();
    offered.filter(move |a| !frozen && is_offered(a))
}

/// The actions of `card` a digit chooses.
fn offers(card: &MissionCard) -> Vec<&Action> {
    proposed(card).take(OFFERS).collect()
}

/// The line a digit is for, and its action.
fn on_line(c: char, ids: &[u32]) -> Option<(usize, u32)> {
    let at = usize::try_from(c.to_digit(10)?).ok()?.checked_sub(1)?;
    Some((at, *ids.get(at)?))
}

fn unseen(at: usize) -> String {
    format!("Line {} is not on screen: j goes down to it.", at + 1)
}

impl App {
    /// What the window of an action is about: with what each digit chooses, and
    /// who does it, so that no key answers a list that just changed.
    pub(crate) fn next_about(&self, next: &Next) -> String {
        let Some(card) = self.card(&next.mission) else {
            return next.mission.clone();
        };
        let found = offers(card);
        // Not what the person is changing: that is no news.
        let offers = found
            .iter()
            .map(|a| (a.id, self.doer_of(card, a, None).words()));
        let offers: Vec<_> = offers.collect();
        format!("{} {} {offers:?}", next.mission, next.action)
    }

    /// Opens what came of the newest action of the selected mission, when that
    /// is to read.
    pub(crate) fn open_newest_result(&mut self) -> bool {
        let Some(agent) = self.selected_agent().filter(|a| self.has_result(a)) else {
            return false;
        };
        let found = self
            .mission_of(agent)
            .and_then(|card| Some((card.name.clone(), self.result_to_read(card)?.id)));
        let Some((mission, id)) = found else {
            return false;
        };
        self.open_result(&mission, id);
        true
    }

    /// Opens all that came of an action.
    pub(crate) fn open_result(&mut self, mission: &str, id: u32) {
        let action = self
            .card(mission)
            .and_then(|card| card.actions.iter().find(|a| a.id == id));
        let agent = action
            .and_then(|a| self.agent_of(a))
            .or(self.selected_agent());
        let Some(session) = agent.map(|a| a.session_id.clone()) else {
            return;
        };
        let finished = self.agent(&session).map(|a| self.own_status(a)) == Some(Status::Finished);
        self.close();
        let newest = self.result_is_read(mission, id);
        if finished && newest {
            self.mark_read(&session);
        }
        self.act.mode = Mode::Next(Next {
            mission: mission.to_owned(),
            session,
            action: id,
            ..Next::default()
        });
    }

    /// A key of the window of an action; `None` for one the rest of the
    /// interface takes.
    #[allow(clippy::option_option)] // As every key handler here.
    #[allow(clippy::too_many_lines)] // One key per line.
    pub(crate) fn next_key(&mut self, code: KeyCode, mut next: Next) -> Option<Option<Effect>> {
        let Some(card) = self.card(&next.mission) else {
            // Closed meanwhile: nothing here can be done any more.
            self.close();
            return Some(None);
        };
        let ids: Vec<u32> = offers(card).iter().map(|a| a.id).collect();
        // What is no longer proposed is not chosen any more.
        next.pick = next.pick.filter(|id| ids.contains(id));
        if let Some((id, effort)) = next.edit {
            let at = ids.iter().position(|one| *one == id);
            match (code, at) {
                (_, None) | (KeyCode::Esc, _) => next.edit = None,
                // Its line stays chosen, and says who would do it now.
                (KeyCode::Enter | KeyCode::Char('e'), _) => {
                    next.edit = None;
                    next.pick = Some(id);
                }
                (KeyCode::Tab | KeyCode::BackTab, _) => next.edit = Some((id, !effort)),
                (KeyCode::Up | KeyCode::Char('k'), Some(at)) => {
                    next.edit = Some((ids[at.saturating_sub(1)], effort));
                }
                (KeyCode::Down | KeyCode::Char('j'), Some(at)) => {
                    next.edit = Some((ids[(at + 1).min(ids.len() - 1)], effort));
                }
                (KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l'), _) => {
                    let right = matches!(code, KeyCode::Right | KeyCode::Char('l'));
                    let named = self.turn(&next, id, effort, right);
                    next.chosen.retain(|(of, _)| *of != id);
                    next.chosen.extend(named.map(|named| (id, named)));
                }
                (KeyCode::Char(c @ '1'..='9'), _) => match on_line(c, &ids) {
                    Some((_, id)) => next.edit = Some((id, effort)),
                    None => self.say(format!("No line {c} here.")),
                },
                _ => {}
            }
            self.act.mode = Mode::Next(next);
            return Some(None);
        }
        match code {
            KeyCode::Esc | KeyCode::Char('q') => self.close(),
            KeyCode::Up | KeyCode::Char('k') => {
                self.act.scroll = self.act.scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.act.scroll = self.act.scroll.saturating_add(1);
            }
            KeyCode::Char(c @ '1'..='9') => match on_line(c, &ids) {
                None => self.say(format!("No line {c} here.")),
                Some((at, _)) if at >= self.zoom.sheet.seen => self.say(unseen(at)),
                Some((_, id)) => {
                    next.pick = Some(id);
                    self.act.mode = Mode::Next(next);
                }
            },
            KeyCode::Enter => return Some(self.start_pick(&next, &ids)),
            KeyCode::Char('o') => {
                return Some(self.view_agent(next.session, crate::live::ViewMode::Normal));
            }
            KeyCode::Char('e') => match next.pick.or(ids.first().copied()) {
                Some(id) => {
                    next.edit = Some((id, false));
                    self.act.mode = Mode::Next(next);
                }
                None => self.say("Nothing is proposed here: a asks for something else.".to_owned()),
            },
            KeyCode::Char('a') => match self.can(Do::NewAction) {
                Ok(()) => self.ask_for_more(&next.mission),
                Err(why) => self.say(why),
            },
            // As from a work: this window goes, who waits next comes.
            KeyCode::Char('n' | 'N') => {
                self.close();
                return self.everywhere(KeyEvent::new(code, KeyModifiers::NONE));
            }
            KeyCode::Char('c') => {
                let shown = card.trees.iter().any(|tree| tree.shown);
                return Some(self.close_named(&next.mission, !shown));
            }
            KeyCode::Char('i') => return Some(self.write_to(next.session)),
            KeyCode::Char('d' | 'r' | 'm' | 'f' | 'w' | '?') => return None,
            _ => {}
        }
        Some(None)
    }

    /// Starts the step that is chosen, and only while it can be read.
    fn start_pick(&mut self, next: &Next, ids: &[u32]) -> Option<Effect> {
        let at = next
            .pick
            .and_then(|id| ids.iter().position(|one| *one == id));
        let Some(at) = at else {
            self.say(if ids.is_empty() {
                "Nothing is proposed here: o opens its conversation.".to_owned()
            } else {
                "Nothing is chosen: a digit chooses, o opens its conversation.".to_owned()
            });
            return None;
        };
        if at >= self.zoom.sheet.seen {
            self.say(unseen(at));
            return None;
        }
        if matches!(self.connection, crate::app::Connection::Offline(_)) {
            self.say(crate::can::UNREACHABLE.to_owned());
            return None;
        }
        let effect = self.start_action(&next.mission, ids[at], next.chosen(ids[at]))?;
        self.close();
        Some(effect)
    }

    /// The model or the effort of a line, turned once.
    fn turn(&self, next: &Next, id: u32, effort: bool, right: bool) -> Option<Named> {
        let card = self.card(&next.mission)?;
        let action = card.actions.iter().find(|a| a.id == id)?;
        let doer = self.doer_of(card, action, next.chosen(id));
        Some(self.turned(&doer, effort, right))
    }

    fn turned(&self, doer: &Doer, effort: bool, right: bool) -> Named {
        // One that is not known is not named.
        let or = |name: &Option<String>| name.clone().unwrap_or_default();
        let (mut model, mut level) = (or(&doer.model), or(&doer.effort));
        if effort {
            level = turned(&NAMED_EFFORTS.map(str::to_owned), &level, right);
        } else {
            let (best, light) = &self.launching.models;
            model = turned(&named_models(best, light), &model, right);
        }
        (model, level)
    }

    // ---- one more action, another number -----------------------------------

    pub(crate) fn ask_for_more(&mut self, mission: &str) {
        self.act.mode = Mode::Ask(Ask {
            mission: mission.to_owned(),
            back: Box::new(std::mem::take(&mut self.act.mode)),
            ..Ask::default()
        });
    }

    pub(crate) fn ask_number(&mut self, mission: &str) {
        let version = self.card(mission).and_then(|card| card.version.as_ref());
        let text = version
            .map(|v| v.version.number.clone())
            .unwrap_or_default();
        self.act.mode = Mode::Ask(Ask {
            mission: mission.to_owned(),
            typed: Typed::Number,
            text,
            back: Box::new(std::mem::take(&mut self.act.mode)),
            ..Ask::default()
        });
    }

    /// `space a n`: another name for this mission.
    pub(crate) fn ask_name(&mut self, mission: &str) {
        let called = self.card(mission).map(|card| card.called().to_owned());
        self.act.mode = Mode::Ask(Ask {
            mission: mission.to_owned(),
            typed: Typed::Name,
            text: called.unwrap_or_default(),
            back: Box::new(std::mem::take(&mut self.act.mode)),
            ..Ask::default()
        });
    }

    /// `space a n` on a lead, or `↵` on the line `name` of its settings: another
    /// name for it.
    pub(crate) fn ask_lead_name(&mut self, session: &str) {
        let called = self.agent(session).map(Self::name);
        self.act.mode = Mode::Ask(Ask {
            mission: session.to_owned(),
            typed: Typed::Lead,
            text: called.unwrap_or_default(),
            back: Box::new(std::mem::take(&mut self.act.mode)),
            ..Ask::default()
        });
    }

    /// What came of another name for a lead: said in a line, or given back with
    /// why, and what was typed is kept.
    pub(crate) fn lead_name_answered(&mut self, asked: &LeadRenameParams, answer: Answer) {
        self.act.busy = None;
        self.act.asking = false;
        if answer.ok {
            self.mention(answer.message);
            return;
        }
        let lead = self.agent(&asked.session_id);
        let called = lead.map_or_else(|| asked.session_id.clone(), Self::name);
        self.give_back(
            format!("name {called}"),
            vec![answer.message],
            asked.name.clone(),
        );
    }

    /// What came of another name.
    pub(crate) fn name_answered(&mut self, asked: &RenameParams, answer: Answer) {
        self.act.busy = None;
        self.act.asking = false;
        if answer.ok {
            self.mention(answer.message);
            return;
        }
        let title = format!("name {}", self.mission_called(&asked.mission));
        self.give_back(title, vec![answer.message], asked.name.clone());
    }

    fn asked_doer(&self, ask: &Ask) -> Option<Doer> {
        let card = self.card(&ask.mission)?;
        let by_hand = ask.named.is_some();
        Some(self.doer(card, &ask.text, ask.named.as_ref(), by_hand))
    }

    /// What the words of one more action are about: with who would do it, so that
    /// no key asks for what is not what was read.
    pub(crate) fn ask_about(&self, ask: &Ask) -> String {
        let doer = self.asked_doer(ask).filter(|_| ask.typed == Typed::Words);
        let doer = doer.map(|doer| doer.words());
        // On its release, what can leave is what was read.
        let release =
            (ask.typed == Typed::Number && ask.on == 1).then(|| self.release_about(&ask.mission));
        format!("{} {doer:?} {release:?}", ask.mission)
    }

    /// Asks the daemon to change a mission, one request at a time: what is typed
    /// twice is asked once.
    pub(crate) fn act_on(
        &mut self,
        mission: &str,
        what: Change,
        busy: &'static str,
    ) -> Option<Effect> {
        if self.act.asking {
            self.say("Your last request is on its way: its answer comes first.".to_owned());
            return None;
        }
        self.act.asking = true;
        self.act.busy = Some(busy);
        Some(Effect::Call(Call::Act(Box::new(ActParams {
            mission: mission.to_owned(),
            what,
            by: None,
            key: String::new(),
        }))))
    }

    /// A key of the words being typed.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn ask_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let Mode::Ask(ask) = &self.act.mode else {
            return None;
        };
        let mut ask = ask.clone();
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let card = self.card(&ask.mission);
        let versioned = card.is_some_and(|card| card.version.is_some());
        let lines = match ask.typed {
            Typed::Words => 3,
            Typed::Number if versioned => 2,
            Typed::Number | Typed::Name | Typed::Lead => 1,
        };
        // The number of a version whose list is closed does not change.
        let locked = ask.typed == Typed::Number && card.is_some_and(|c| closed_list(c).is_some());
        let typing = ask.on == 0 && !locked;
        match key.code {
            KeyCode::Esc => {
                self.act.mode = *ask.back;
                return Some(None);
            }
            KeyCode::Enter => return Some(self.send_ask(&ask)),
            KeyCode::Tab | KeyCode::Down => ask.on = (ask.on + 1) % lines,
            KeyCode::BackTab | KeyCode::Up => ask.on = (ask.on + lines - 1) % lines,
            KeyCode::Left | KeyCode::Right if ask.on > 0 && ask.typed == Typed::Words => {
                let right = key.code == KeyCode::Right;
                let doer = self.asked_doer(&ask);
                ask.named = doer.map(|doer| self.turned(&doer, ask.on == 2, right));
            }
            KeyCode::Char('u') if control && typing => ask.text.clear(),
            KeyCode::Backspace if typing => {
                ask.text.pop();
            }
            KeyCode::Char(c) if !control && typing => ask.text.push(c),
            _ => {}
        }
        self.act.mode = Mode::Ask(ask);
        Some(None)
    }

    /// Why the release cannot be asked from the window of the number.
    fn why_not_from(&self, card: &MissionCard, ask: &Ask) -> Option<String> {
        let saved = card.version.as_ref().map(|v| v.version.number.as_str());
        if closed_list(card).is_none() && saved != Some(number(&ask.text)) {
            return Some("Save the number first: ↑ goes back to it.".to_owned());
        }
        self.why_no_release(card)
    }

    fn send_ask(&mut self, ask: &Ask) -> Option<Effect> {
        if ask.typed == Typed::Number {
            let card = self.card(&ask.mission)?;
            if ask.on == 1 {
                // The window says why not.
                if self.why_not_from(card, ask).is_none() {
                    self.confirm_release(&ask.mission);
                }
                return None;
            }
            if closed_list(card).is_some() {
                return None;
            }
        }
        let text = ask.text.trim().to_owned();
        if text.is_empty() {
            return None;
        }
        if matches!(self.connection, crate::app::Connection::Offline(_)) {
            self.say(crate::can::UNREACHABLE.to_owned());
            return None;
        }
        if matches!(ask.typed, Typed::Name | Typed::Lead) {
            // The window says what is wrong with it.
            if check_name(&text).is_err() {
                return None;
            }
            if self.act.asking {
                self.say("Your last request is on its way: its answer comes first.".to_owned());
                return None;
            }
            self.act.asking = true;
            self.act.busy = Some("naming it…");
            self.act.mode = Mode::None;
            return Some(Effect::Call(name_call(ask, text)));
        }
        let what = if ask.typed == Typed::Number {
            Change::Version {
                number: number(&text).to_owned(),
            }
        } else {
            let (model, effort) = self.asked_doer(ask)?.named();
            Change::Ask {
                words: text,
                model,
                effort,
                now: false,
            }
        };
        // Refused, the words stay where they are.
        let effect = self.act_on(&ask.mission, what, "asking…")?;
        self.act.mode = Mode::None;
        Some(effect)
    }

    /// What was said of a mission goes once another one is selected.
    pub(crate) fn leave_words(&mut self) {
        let Some((mission, words)) = &self.act.said_of else {
            return;
        };
        let there = self.selected_agent().and_then(|a| a.mission.as_ref()) == Some(mission);
        // `it gets it now` is over once it has it.
        let card = self.snapshot.missions.iter().find(|c| &c.name == mission);
        let of = card.and_then(|c| c.actions.iter().find(|a| Some(a.id) == self.act.said_at));
        let waits = of.is_none_or(|a| a.state == Step::Next && a.missed.is_none());
        if there && waits && self.note.as_ref() == Some(words) {
            return;
        }
        if self.note.as_ref() == Some(words) {
            self.note = None;
        }
        self.act.said_of = None;
    }

    /// What came of a change to a mission: the agent it needs is launched.
    pub(crate) fn change_answered(&mut self, asked: &ActParams, answer: Answer) -> Option<Effect> {
        self.act.busy = None;
        self.act.asking = false;
        if answer.ok {
            // It is started, whatever is read before the daemon says so.
            if let Change::Start { id, .. } = asked.what {
                let mut cards = self.snapshot.missions.iter_mut();
                let card = cards.find(|card| card.name == asked.mission);
                let action = card.and_then(|c| c.actions.iter_mut().find(|a| a.id == id));
                if let Some(action) = action.filter(|a| a.state == Step::Next) {
                    action.missed = None;
                    action.started_by.get_or_insert_with(Asker::person);
                }
            }
            self.act.said_at = answer.action.as_ref().map(|action| action.id);
            self.mention(answer.message.clone());
            self.act.said_of = Some((asked.mission.clone(), answer.message));
            return answer.launch.map(Effect::ForAction);
        }
        let title = format!("mission {}", self.mission_called(&asked.mission));
        let text = match &asked.what {
            Change::Ask { words, .. } => Some(words.clone()),
            _ => None,
        };
        match text {
            Some(text) => self.give_back(title, vec![answer.message], text),
            None => self.told(&title, &answer.message),
        }
        None
    }

    // ---- the release -------------------------------------------------------

    pub(crate) fn confirm_release(&mut self, mission: &str) {
        self.act.mode = Mode::Release(mission.to_owned());
    }

    /// What the yes to a release answers.
    pub(crate) fn release_about(&self, mission: &str) -> String {
        let version = self.card(mission).and_then(|card| card.version.as_ref());
        let facts = version.map(|v| (&v.version.number, &v.waits_for, &v.tests_unknown, v.frozen));
        let card = self.card(mission);
        let release = card.and_then(|c| Some((c, super::sheet::release_of(c)?)));
        let missed = release.and_then(|(_, release)| release.missed.as_ref());
        let doer = release.map(|(card, release)| self.releaser(card, release).words());
        format!("{mission} {facts:?} {missed:?} {doer:?}")
    }

    pub(crate) fn release_key(&mut self, code: KeyCode, mission: &str) -> Option<Effect> {
        match code {
            KeyCode::Esc | KeyCode::Char('q') => self.close(),
            KeyCode::Char('y') => {
                // Judged on what is there now, not when the window opened.
                self.act.mode = Mode::None;
                if let Err(why) = self.can(Do::Release) {
                    self.say(why);
                    return None;
                }
                let card = self.card(mission)?;
                let id = super::sheet::release_of(card)?.id;
                // What the window just said: a change of it holds the keys.
                let untested = card.version.as_ref()?.tests_unknown.is_some();
                let what = Change::Start {
                    id,
                    model: None,
                    effort: None,
                    now: false,
                    untested,
                };
                return self.act_on(mission, what, "starting the release…");
            }
            _ => {}
        }
        None
    }
}

// ---- the drawing -----------------------------------------------------------

/// What came of an action, over what can come next.
pub(crate) fn draw_next(app: &mut App, buffer: &mut Buffer, area: Rect, next: &Next) {
    let Some(card) = app.card(&next.mission).cloned() else {
        boxed(buffer, area, "▸ this mission is closed", Frame::Focused);
        return;
    };
    let title = format!("▸ {} · {}", title_of(&card), next.action);
    let inside = boxed(buffer, area, &title, Frame::Focused);
    let width = usize::from(inside.width.saturating_sub(4));
    if inside.height < 3 || width < 20 {
        return;
    }
    let mut lines: Vec<Line> = Vec::new();
    if let Some(action) = card.actions.iter().find(|a| a.id == next.action) {
        let (mark, style) = super::sheet::mark(action);
        let style = style.add_modifier(ratatui::style::Modifier::BOLD);
        wrapped(&mut lines, &format!("{mark} {}", action.goal), width, style);
        if let Some(by) = action.started_by.as_ref().filter(|by| !by.is_person()) {
            let by = by.spoken();
            let said = format!("started by {by}, proposed by {}", action.by.spoken());
            if action.origin == volee_proto::work::Origin::Proposed {
                wrapped(&mut lines, &said, width, fg(theme::PEACH));
            }
        }
        blank(&mut lines);
        let result = action.result.as_deref().unwrap_or("No result yet.");
        wrapped(&mut lines, result, width, fg(theme::TEXT));
        blank(&mut lines);
    }
    let known = branch_line(app, &card, next, &mut lines, width);
    let newest = card
        .actions
        .iter()
        .filter(|a| a.state == Step::Done && !a.release)
        .max_by_key(|a| (a.done_at, a.id));
    // Under an older result, what comes next is not what followed it.
    let size = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
    let rows = inside.height - 1;
    let (foot, ends) = if newest.is_some_and(|a| a.id == next.action) {
        let whole = what_next(app, &card, next, width, usize::MAX);
        // The result gives its place first, then the longest words.
        if size(whole.0.len() + 1 + LEAST) > rows {
            what_next(app, &card, next, width, 2)
        } else {
            whole
        }
    } else {
        (Vec::new(), Vec::new())
    };
    // The result scrolls over what comes next, or with it when that is long.
    let fixed = size(foot.len() + 1);
    let mut start = 0;
    let (over, under) = if rows >= fixed + size(LEAST) {
        (rows - fixed, foot)
    } else {
        blank(&mut lines);
        start = lines.len();
        lines.extend(foot);
        (rows, Vec::new())
    };
    let long = inside.width.saturating_sub(4);
    let mut at = |y: u16, (text, style): &Line| {
        put(buffer, inside.x + 2, y, long, text, *style);
    };
    let more = lines.len() > usize::from(over);
    let shown = usize::from(over - u16::from(more));
    let mut from = usize::from(app.act.scroll);
    if let Some((id, _)) = next.edit.filter(|_| under.is_empty()) {
        // The line being changed stays on screen, under the result or not.
        let at = offers(&card).iter().position(|a| a.id == id);
        let end = at.and_then(|at| ends.get(at)).map_or(0, |end| start + end);
        from = from.clamp(end.saturating_sub(shown), end.saturating_sub(2));
    }
    let from = from.min(lines.len().saturating_sub(shown));
    app.act.scroll = size(from);
    // A digit chooses nothing that is not on screen.
    let whole = |end: &&usize| !under.is_empty() || start + **end <= from + shown;
    app.zoom.sheet.seen = ends.iter().filter(whole).count();
    for (line, y) in lines.iter().skip(from).take(shown).zip(inside.y..) {
        at(y, line);
    }
    if more {
        let left = lines.len() - from - shown;
        let said = match (from, left) {
            (_, 0) => "↑ the beginning (k)".to_owned(),
            (_, left) => format!("↓ {left} more lines (j)"),
        };
        at(inside.y + over - 1, &(said, bold(theme::YELLOW)));
    }
    let keys = next_keys(app, next, long);
    let top = inside.bottom() - 1 - size(under.len());
    for (line, y) in under.iter().zip(top..) {
        at(y, line);
    }
    at(inside.bottom() - 1, &(keys, fg(theme::LAVENDER)));
    crate::draw::counts::mark(buffer, inside, known.as_slice());
}

/// The branch of a mission and what git says of it; returns the counts that
/// are in it, to color once the lines are drawn.
fn branch_line(
    app: &App,
    card: &MissionCard,
    next: &Next,
    lines: &mut Vec<Line>,
    width: usize,
) -> Option<crate::draw::Counts> {
    let agent = app.agent(&next.session);
    let Some(tree) = card.trees.iter().find(|tree| tree.shown) else {
        wrapped(lines, "Nothing was changed.", width, fg(theme::DIM));
        return None;
    };
    let agent = app.reads(card, tree).or(agent);
    let changes = agent.map(|a| app.changes_of(a, 40)).unwrap_or_default();
    let said = format!("{}  {}", tree.branch, changes.text);
    wrapped(lines, said.trim_end(), width, fg(theme::LAVENDER));
    changes.counts
}

/// The lines the result keeps over what comes next.
const LEAST: usize = 3;

/// What comes next, each on `most` lines at most, and where each ends.
#[allow(clippy::too_many_lines)] // One list, read from top to bottom.
fn what_next(
    app: &App,
    card: &MissionCard,
    next: &Next,
    width: usize,
    most: usize,
) -> (Vec<Line>, Vec<usize>) {
    let offers = offers(card);
    let mut ends = Vec::new();
    let mut lines: Vec<Line> = vec![("NEXT".to_owned(), bold(theme::MAUVE))];
    let doers: Vec<Doer> = offers
        .iter()
        .map(|a| app.doer_of(card, a, next.chosen(a.id)))
        .collect();
    let said: Vec<String> = offers
        .iter()
        .zip(&doers)
        .map(|(action, doer)| match next.edit {
            Some((id, effort)) if id == action.id => {
                let or = |name: &Option<String>| name.clone().unwrap_or(UNKNOWN.to_owned());
                let field = |on: bool, value: String| {
                    if on {
                        format!("‹ {value} ›")
                    } else {
                        value
                    }
                };
                let who = if doer.new { "new agent" } else { "same agent" };
                format!(
                    "{who} · {} {}",
                    field(!effort, or(&doer.model)),
                    field(effort, or(&doer.effort))
                )
            }
            _ => doer.words(),
        })
        .collect();
    let longest = offers.iter().map(|a| a.goal.chars().count()).max();
    let column = longest.unwrap_or(0).max(20) + 3;
    let beside = said
        .iter()
        .all(|said| 3 + column + said.chars().count() <= width);
    for (at, (action, said)) in offers.iter().zip(&said).enumerate() {
        let on = next.edit.map_or(next.pick, |(id, _)| Some(id)) == Some(action.id);
        let mark = if on { "▸" } else { " " };
        let style = if on {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        if beside {
            let said = format!("{}{mark} {:<column$}{said}", at + 1, action.goal);
            lines.push((said, style));
        } else {
            let mut goal = Vec::new();
            wrapped(&mut goal, &action.goal, width.saturating_sub(5), style);
            if goal.len() > most {
                goal.truncate(most);
                if let Some((text, _)) = goal.last_mut() {
                    *text = format!("{} …", text.trim_end_matches(crate::select::map::SPACE));
                }
            }
            for (row, (text, style)) in goal.into_iter().enumerate() {
                let start = if row == 0 {
                    format!("{}{mark} ", at + 1)
                } else {
                    "   ".to_owned()
                };
                lines.push((format!("{start}{text}"), style));
            }
            lines.push((format!("   {said}"), fg(theme::DIM)));
        }
        ends.push(lines.len());
    }
    // No digit is left for them: the zoom starts any of them.
    let more = proposed(card).count().saturating_sub(offers.len());
    if more > 0 {
        let said = format!("?  {more} more proposed: esc, then + shows them all");
        lines.push((said, fg(theme::YELLOW)));
    }
    // What was asked starts without a key.
    let waits = card
        .actions
        .iter()
        .filter(|a| a.state == Step::Next && !a.release && !is_offered(a));
    let waits: Vec<&Action> = waits.collect();
    if waits.len() > 1 && most < usize::MAX {
        let said = format!("○  {} more start when the agent is free", waits.len());
        lines.push((said, fg(theme::DIM)));
    }
    for action in waits
        .iter()
        .filter(|_| waits.len() < 2 || most == usize::MAX)
    {
        let said = format!("○  {}: starts when its agent is free", action.goal);
        wrapped(&mut lines, &said, width, fg(theme::DIM));
    }
    let shown = card.trees.iter().any(|tree| tree.shown);
    let close = if shown {
        "says first what stays and what goes"
    } else {
        "nothing was written, nothing is lost"
    };
    let row = |key: &str, what: &str, then: &str| {
        if beside {
            format!("{key}  {what:<column$}{then}")
        } else if !then.is_empty() && 6 + what.len() + then.len() <= width {
            format!("{key}  {what} · {then}")
        } else {
            format!("{key}  {what}")
        }
    };
    if app.can(Do::NewAction).is_ok() {
        lines.push((
            row("a", "Something else...", "").trim_end().to_owned(),
            fg(theme::TEXT),
        ));
    }
    lines.push((row("c", "Close the mission", close), fg(theme::TEXT)));
    (lines, ends)
}

fn next_keys(app: &App, next: &Next, width: u16) -> String {
    if next.edit.is_some() {
        return "← → change   tab model or effort   ↑↓ line   ↵ done".to_owned();
    }
    let many = app.card(&next.mission).map_or(0, |card| offers(card).len());
    let digits = match app.zoom.sheet.seen.min(many) {
        // Under the result, further down.
        0 => "j what comes next".to_owned(),
        1 => "1 choose".to_owned(),
        n => format!("1-{n} choose"),
    };
    let card = app.card(&next.mission);
    let picked = next.pick.and_then(|pick| {
        let at = offers(card?).iter().position(|a| a.id == pick)?;
        (at < app.zoom.sheet.seen).then(|| format!("↵ start {}", at + 1))
    });
    let mut keys: Vec<&str> = Vec::new();
    keys.extend(picked.as_deref());
    if many > 0 {
        keys.push(&digits);
    }
    keys.push("o conversation");
    if many > 0 {
        keys.push("e model and effort");
    }
    keys.extend(app.offered(&[
        ("d diff", Do::Diff),
        ("m merge", Do::Merge),
        ("r review", Do::Review),
        ("w write to it", Do::Write),
    ]));
    while keys.len() > 1 && keys.join("   ").chars().count() + 12 > usize::from(width) {
        keys.pop();
    }
    keys.push("esc later");
    keys.join("   ")
}

/// The new name, what is wrong with it, and what does not move with it.
fn name_lines(card: Option<&MissionCard>, ask: &Ask, lines: &mut Vec<Line>, width: usize) {
    typed_box(lines, &ask.text, width);
    if let Err(why) = check_name(ask.text.trim())
        && !ask.text.is_empty()
    {
        wrapped(lines, &why, width, fg(theme::YELLOW));
    }
    let Some(card) = card else {
        return;
    };
    blank(lines);
    let branch = card.trees.iter().find(|tree| tree.shown);
    let branch = branch.map_or_else(String::new, |tree| format!(" {}", tree.branch));
    let said =
        format!("Its agents, its journal, its folder and its branch{branch} stay as they are.");
    wrapped(lines, &said, width, fg(theme::DIM));
    let mut known = vec![card.name.as_str()];
    known.extend(card.before.iter().map(String::as_str));
    known.extend(card.shown.as_deref());
    let known: Vec<&str> = known
        .into_iter()
        .filter(|n| *n != ask.text.trim())
        .collect();
    if !known.is_empty() {
        let mean = if known.len() == 1 { "means" } else { "mean" };
        let said = format!(
            "{} still {mean} it, in a command or for an agent.",
            known.join(", ")
        );
        wrapped(lines, &said, width, fg(theme::DIM));
    }
}

/// The number of a version, then its release: each line says why it cannot be
/// used. Returns the keys that do something there.
fn number_lines(
    app: &App,
    card: Option<&MissionCard>,
    ask: &Ask,
    lines: &mut Vec<Line>,
    width: usize,
) -> &'static str {
    let version = card.and_then(|card| Some((card, card.version.as_ref()?)));
    let Some((card, version)) = version else {
        typed_box(lines, &ask.text, width);
        let said = "The name and the branch of the mission stay as they are.";
        wrapped(lines, said, width, fg(theme::DIM));
        let said = "What volee fix finds wrong in the repository goes there from now on. Its \
                    release comes last, and waits for your yes.";
        wrapped(lines, said, width, fg(theme::DIM));
        return "↵ change   ^u clear   esc cancel";
    };
    let saved = &version.version.number;
    let closed = closed_list(card);
    let line = |at: usize, text: String| {
        let on = ask.on == at;
        let mark = if on { "▸" } else { " " };
        let style = if on {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        (format!("{mark} {text}"), style)
    };
    match (&closed, ask.on) {
        (Some(why), _) => {
            lines.push(line(0, format!("number {saved}")));
            wrapped(lines, why, width, fg(theme::YELLOW));
        }
        (None, 0) => {
            lines.push(line(0, "number".to_owned()));
            typed_box(lines, &ask.text, width);
            let said = "The name and the branch of the mission stay as they are.";
            wrapped(lines, said, width, fg(theme::DIM));
        }
        (None, _) => lines.push(line(0, format!("number {}", ask.text))),
    }
    blank(lines);
    let again = super::sheet::missed_release(card).is_some();
    let what = if again { "release again" } else { "release" };
    lines.push(line(1, format!("{what} {saved}")));
    let why = app.why_not_from(card, ask);
    if let Some(why) = &why {
        wrapped(lines, why, width, fg(theme::YELLOW));
    } else {
        let said = "It asks you to confirm first.";
        wrapped(lines, said, width, fg(theme::DIM));
    }
    match (ask.on, closed.is_some(), why.is_some()) {
        (0, false, _) => "↵ change   ↓ release   ^u clear   esc cancel",
        (0, true, _) => "↓ release   esc cancel",
        (_, _, false) => "↵ release...   ↑ number   esc cancel",
        (_, _, true) => "↑ number   esc cancel",
    }
}

/// The mode and the keys of the last line while `ask` is open: in the window of a
/// version, nothing is typed on its release, nor on a number that is closed.
/// The call that gives another name: to a lead, or to a mission.
fn name_call(ask: &Ask, name: String) -> Call {
    if ask.typed == Typed::Lead {
        return Call::RenameLead(Box::new(LeadRenameParams {
            session_id: ask.mission.clone(),
            name,
            by: None,
        }));
    }
    Call::Rename(Box::new(RenameParams {
        mission: ask.mission.clone(),
        name,
        by: None,
    }))
}

/// What the field of another name for a lead says under what is typed.
fn lead_lines(ask: &Ask, lines: &mut Vec<Line>, width: usize) {
    typed_box(lines, &ask.text, width);
    if let Err(why) = check_name(ask.text.trim())
        && !ask.text.is_empty()
    {
        wrapped(lines, &why, width, fg(theme::YELLOW));
    }
    blank(lines);
    let said = "Its session, its role, its missions and its messages stay. The old name still \
                finds it.";
    wrapped(lines, said, width, fg(theme::DIM));
}

pub(crate) fn ask_status(app: &App, ask: &Ask) -> (&'static str, &'static str) {
    let typing = ("INSERT", "↵ send   esc back");
    if ask.typed == Typed::Lead {
        return ("INSERT", "↵ rename   esc cancel");
    }
    let Some(card) = app.card(&ask.mission) else {
        return typing;
    };
    let keys = match ask.on {
        _ if ask.typed == Typed::Name => return ("INSERT", "↵ rename   esc cancel"),
        _ if ask.typed != Typed::Number => return ("INSERT", "↵ ask   esc cancel"),
        0 if closed_list(card).is_none() => return typing,
        0 => "↓ release   esc back",
        _ if app.why_not_from(card, ask).is_some() => "↑ number   esc back",
        _ => "↵ release...   esc back",
    };
    ("VERSION", keys)
}

pub(crate) fn draw_ask(app: &App, buffer: &mut Buffer, area: Rect, ask: &Ask) {
    let width = text_width(area);
    let mut lines = Vec::new();
    let title = app
        .card(&ask.mission)
        .map_or_else(|| ask.mission.clone(), title_of);
    if ask.typed == Typed::Lead {
        lead_lines(ask, &mut lines, width);
        let lead = app.agent(&ask.mission);
        let called = lead.map_or_else(|| ask.mission.clone(), App::name);
        let title = format!("another name for {called}");
        let keys = "↵ rename   ^u clear   esc cancel";
        small(buffer, area, &title, &lines, keys);
        return;
    }
    if ask.typed == Typed::Name {
        let card = app.card(&ask.mission);
        name_lines(card, ask, &mut lines, width);
        // The name the field starts with, and the one commands take.
        let called = card.map_or(ask.mission.as_str(), |card| card.called());
        let title = format!("another name for {called}");
        let keys = "↵ rename   ^u clear   esc cancel";
        small(buffer, area, &title, &lines, keys);
        return;
    }
    if ask.typed == Typed::Number {
        let card = app.card(&ask.mission);
        let versioned = card.is_some_and(|c| c.version.is_some());
        let keys = number_lines(app, card, ask, &mut lines, width);
        let title = if versioned {
            title
        } else {
            format!("the version {title} prepares")
        };
        small(buffer, area, &title, &lines, keys);
        return;
    }
    typed_box(&mut lines, &ask.text, width);
    blank(&mut lines);
    let doer = app.asked_doer(ask).unwrap_or_default();
    let fields = [("model", &doer.model), ("effort", &doer.effort)];
    for (at, (label, value)) in fields.into_iter().enumerate() {
        let on = ask.on == at + 1;
        let mark = if on { "▸" } else { " " };
        let style = if on {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        let value = value.as_deref().unwrap_or(UNKNOWN);
        lines.push((format!("{mark} {label:<8}‹ {value} ›"), style));
    }
    blank(&mut lines);
    wrapped(&mut lines, &doer.words(), width, fg(theme::TEXT));
    let busy = app.card(&ask.mission).is_some_and(|card| {
        card.actions
            .iter()
            .any(|a| !a.release && (a.state == Step::Doing))
    });
    let when = if busy {
        "It starts when what is in progress is done."
    } else {
        "It starts at once."
    };
    wrapped(&mut lines, when, width, fg(theme::DIM));
    let title = format!("one more action for {title}");
    let keys = "↵ ask   tab model and effort   ← → change   esc cancel";
    small(buffer, area, &title, &lines, keys);
}

pub(crate) fn draw_release(app: &App, buffer: &mut Buffer, area: Rect, mission: &str) {
    let width = text_width(area);
    let mut lines = Vec::new();
    let version = app.card(mission).and_then(|card| card.version.as_ref());
    let Some(version) = version else {
        return;
    };
    if !version.waits_for.is_empty() {
        let said = format!("Not ready: {}.", version.waits_for.join(", "));
        wrapped(&mut lines, &said, width, fg(theme::YELLOW));
    }
    if let Some(said) = super::sheet::untested(version) {
        let said = format!("{}{}.", said[..1].to_uppercase(), &said[1..]);
        wrapped(&mut lines, &said, width, fg(theme::YELLOW));
        blank(&mut lines);
    }
    let card = app.card(mission);
    let missed = card.and_then(super::sheet::missed_release);
    let said = if let Some(release) = missed {
        let why = release.missed.as_deref().unwrap_or_default();
        let said = format!("It was asked already, and its agent did not get it: {why}.");
        wrapped(&mut lines, &said, width, fg(theme::YELLOW));
        "Its list is closed already. The agent prepares the release, and asks you before it pushes."
    } else {
        "This freezes the list: a later fix opens the next version. The agent prepares \
         the release, and asks you before it pushes."
    };
    wrapped(&mut lines, said, width, fg(theme::TEXT));
    let release = card.and_then(|c| Some((c, super::sheet::release_of(c)?)));
    if let Some((card, release)) = release {
        let doer = app.releaser(card, release).words();
        wrapped(&mut lines, &doer, width, fg(theme::DIM));
    }
    let again = if missed.is_some() { " again" } else { "" };
    let title = format!("release {}{again}?", version.version.number);
    small(buffer, area, &title, &lines, "y release   esc wait");
}
