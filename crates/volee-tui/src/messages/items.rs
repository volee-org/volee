//! The lines of « For you » and what each one asks, as data, with what the person
//! chose already: nothing here draws, and nothing here decides.
//!
//! Only facts are said (ADR 0071): the words of the agent, what volee read, and
//! what an answer does in volee itself. Not what the agent will do next.

use serde_json::Value;
use volee_proto::act::Decision;
use volee_proto::prepare::CARD_PREFIX;
use volee_proto::questions::FeedbackCard;
use volee_proto::subject::Waiting;
use volee_proto::tune::Change;
use volee_proto::ui::{DecisionCard, DecisionKind, MissionCard, Place, UiAgent};
use volee_proto::work::{Action, one_line};

use super::effect::{self, Effect};
use super::pick::Pick;
use crate::act::draw::{honest, request_text};
use crate::act::{Asked, asked};
use crate::app::{App, Status};
use crate::draw::panel;
use crate::draw::panel::INTERRUPTED;
use crate::missions::doer::runs;

/// How the line of an opinion starts: its agent may ask something else too, so
/// it has a line of its own, by its number.
const OPINION: &str = "\u{1}opinion ";

/// How the line of an action nobody has starts. The mission and the number follow.
const ACTION: &str = "\u{1}action ";

/// How the line of a launch that waits for the person starts (ADR 0093), by its number.
const BESIDE: &str = "\u{1}beside ";

/// The missions a launch can join from its card, a digit each: the others are
/// counted, and `volee mission beside` names them all.
const JOINS: usize = 3;

/// The line of the launch that waits as `id`.
pub(crate) fn beside_line(id: u32) -> String {
    format!("{BESIDE}{id}")
}

/// What was found in both, without where it was found when it is only words.
pub(crate) fn in_common(fact: &str) -> String {
    const WHOLE: &str = "the same words";
    if fact.ends_with(WHOLE) {
        return WHOLE.to_owned();
    }
    let mut said = ["words in common (", "same subject ("].into_iter();
    let words = said.find_map(|start| fact.split_once(start));
    let words = words.and_then(|(_, rest)| rest.strip_suffix(')'));
    honest(words.unwrap_or(fact))
}

/// The line of the action `id` of `mission`, which nobody has.
pub(crate) fn action_line(mission: &str, id: u32) -> String {
    format!("{ACTION}{id} {mission}")
}

/// The line of an opinion.
pub(crate) fn opinion_line(card: &FeedbackCard) -> String {
    opinion_numbered(card.id)
}

/// The line of the opinion that has this number.
pub(crate) fn opinion_numbered(id: i64) -> String {
    format!("{OPINION}{id}")
}

/// What is asked of a launch that waits.
pub(crate) const ANOTHER: &str = "Another subject, or the same one?";

/// Why a line is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Permission,
    Question,
    /// A question volee held, whose time ran out unanswered.
    Lapsed,
    /// It says that it waits, or volee thinks so.
    InWords {
        declared: bool,
    },
    /// The agent above has its question first.
    AsksAbove,
    /// Its turn was cut after the person told it something.
    Interrupted,
    /// Its own terminal asks, and only it can take the answer.
    Elsewhere,
    Failed,
    /// What prepares its worktree asks, or failed: it did not start.
    Unstarted,
    ToRead,
    /// It would like an opinion, and goes on without it (ADR 0072).
    Opinion,
    /// An action whose agent never came: nobody does it before somebody gives it
    /// again (ADR 0061).
    Unassigned,
    /// A launch that waits for the person to say whether it is another subject than
    /// an open mission (ADR 0093).
    Beside,
}

/// A named thing that a request is about, on a line of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fact {
    pub(crate) label: &'static str,
    /// The mission it is of; empty when the line names none.
    pub(crate) name: String,
    pub(crate) words: String,
    /// What the question comes from.
    pub(crate) strong: bool,
}

/// What a choice does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Go {
    Allow,
    Always,
    Deny,
    /// Its own terminal asks, now.
    Terminal,
    /// An option of the question on screen.
    Option(usize),
    Read,
    Open,
    /// Finished work stays in the list, for later.
    Later,
    /// The person saw finished work: it leaves the list and the counts.
    Seen,
    /// It does not wait for the person: the wait that began then.
    NotWaiting(i64),
    /// Its turn was cut: it is told to go on.
    Resume,
    /// A new agent is launched for the action.
    Launch,
    /// The action goes to an agent that is free.
    Give,
    /// The action leaves the list of its mission, or the launch is not made.
    Drop,
    /// The launch is an action of the mission at this place.
    Join(usize),
    /// The launch opens its own mission.
    Beside,
    /// The release of a version starts from its own window.
    Release,
}

/// An answer that a digit chooses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) label: String,
    /// What it does; empty when nobody said it.
    pub(crate) effect: String,
    pub(crate) go: Go,
    /// The agent advises it.
    pub(crate) advised: bool,
    /// Whether it is ticked, where several can be.
    pub(crate) ticked: Option<bool>,
}

fn choice(label: &str, effect: impl Into<String>, go: Go) -> Choice {
    Choice {
        label: label.to_owned(),
        effect: effect.into(),
        go,
        advised: false,
        ticked: None,
    }
}

/// One of several questions asked together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tab {
    pub(crate) title: String,
    pub(crate) question: String,
    /// The answer that was kept for it.
    pub(crate) answer: Option<String>,
}

/// One line of « For you », and the whole of what it asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    /// Its line in the list: the session, but for an opinion.
    pub(crate) line: String,
    /// Its agent; empty when an opinion does not say which one asks.
    pub(crate) session: String,
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) title: String,
    /// What is asked, whole.
    pub(crate) ask: String,
    /// What was said around it; empty when nothing was.
    pub(crate) why: String,
    /// What it is about, a line each, under what is asked.
    pub(crate) facts: Vec<Fact>,
    pub(crate) command: Option<String>,
    pub(crate) effect: Option<Effect>,
    pub(crate) choices: Vec<Choice>,
    /// The digit of the first choice: the others keep theirs when one is gone.
    pub(crate) first: usize,
    pub(crate) since: Option<i64>,
    /// When volee holds it no more: only its terminal asks then.
    pub(crate) ends: Option<i64>,
    /// Lines added, lines removed, and the rest in words.
    pub(crate) delta: Option<(crate::draw::Counts, String)>,
    /// Why finished work is in the list, in a few words; empty for the rest.
    pub(crate) there: String,
    /// What to look at, for an opinion.
    pub(crate) look: Option<String>,
    /// The questions, when there are several, and the one on screen: past the
    /// last one, all the answers are read again.
    pub(crate) tabs: Vec<Tab>,
    pub(crate) step: usize,
    /// The request, when volee sends the answer.
    pub(crate) card: Option<String>,
    /// The choice under the cursor.
    pub(crate) at: Option<usize>,
    /// What the person wrote, and whether it is their answer.
    pub(crate) words: String,
    pub(crate) own: bool,
    /// The words were left behind with the window: no answer beside the ticks.
    pub(crate) aside: bool,
}

/// What `Enter` does now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Chosen {
    /// Nothing is chosen: it sends nothing.
    Nothing,
    /// The choice at this place.
    One(usize),
    /// What is ticked, with what the person wrote beside.
    Several(Vec<usize>),
    /// The person's own words.
    Words(String),
    /// All the answers, read again.
    All,
}

impl Item {
    /// Whether an answer goes to an agent that is held by it.
    pub(crate) fn waits(&self) -> bool {
        !matches!(
            self.kind,
            Kind::ToRead | Kind::Opinion | Kind::AsksAbove | Kind::Unassigned
        )
    }

    /// Whether volee holds it, and sends the answer.
    pub(crate) fn held(&self) -> bool {
        self.card.is_some() || self.kind == Kind::Opinion
    }

    /// Why `x` does not put it away.
    pub(crate) fn not_aside(&self) -> &'static str {
        if self.kind == Kind::AsksAbove {
            "Another agent has it first: it leaves this list once that one answers."
        } else if self.kind == Kind::Unassigned {
            "Nobody does this action: give it again, or drop it."
        } else if self.kind == Kind::Beside {
            "Nothing starts before you answer: join it, open it beside, or drop it."
        } else if self.waits() {
            "It is stopped until you answer: a question is not set aside."
        } else {
            "It does not wait for you: it leaves this list once it is read."
        }
    }

    /// Whether several answers can be given to the question on screen.
    pub(crate) fn several(&self) -> bool {
        self.choices.iter().any(|choice| choice.ticked.is_some())
    }

    /// Whether all the answers are on screen, to be read again.
    pub(crate) fn recap(&self) -> bool {
        self.tabs.len() > 1 && self.step >= self.tabs.len()
    }

    /// What is chosen.
    pub(crate) fn chosen(&self) -> Chosen {
        if self.recap() {
            return Chosen::All;
        }
        let words = self.words.trim();
        if self.own && !words.is_empty() && !self.several() {
            return Chosen::Words(words.to_owned());
        }
        if self.several() {
            let ticked = self.choices.iter().enumerate();
            let ticked = ticked.filter(|(_, choice)| choice.ticked == Some(true));
            let ticked: Vec<usize> = ticked.map(|(at, _)| at).collect();
            return if ticked.is_empty() && self.beside().is_none() {
                Chosen::Nothing
            } else {
                Chosen::Several(ticked)
            };
        }
        match self.at.filter(|at| *at < self.choices.len()) {
            Some(at) => Chosen::One(at),
            None => Chosen::Nothing,
        }
    }

    /// The words that are one more answer, beside what is ticked.
    pub(crate) fn beside(&self) -> Option<&str> {
        let words = self.words.trim();
        (self.several() && !self.aside && !words.is_empty()).then_some(words)
    }

    /// The answer in words, as the screen repeats it.
    pub(crate) fn said(&self) -> String {
        match self.chosen() {
            Chosen::Nothing => String::new(),
            Chosen::One(at) => self.choices[at].label.clone(),
            Chosen::Several(ticked) => {
                let labels = ticked.iter().map(|at| self.choices[*at].label.as_str());
                labels.chain(self.beside()).collect::<Vec<_>>().join(", ")
            }
            Chosen::Words(words) if self.kind == Kind::Permission => {
                format!("Deny: {words}")
            }
            Chosen::Words(words) => words,
            Chosen::All => {
                let answers = self.tabs.iter().filter_map(|tab| tab.answer.as_deref());
                answers.collect::<Vec<_>>().join(" · ")
            }
        }
    }

    /// Whether `i` writes: here, or in the conversation when only its own
    /// terminal takes the answer.
    pub(crate) fn takes_words(&self) -> bool {
        // The daemon takes only a yes or a no to a change of settings.
        let of_settings = |id: &String| id.starts_with(volee_proto::tune::CARD_PREFIX);
        if self.card.as_ref().is_some_and(of_settings) {
            return false;
        }
        match self.kind {
            Kind::Unstarted | Kind::Unassigned | Kind::Beside => false,
            Kind::Elsewhere | Kind::Failed => self.choices.iter().any(|c| c.go == Go::Open),
            _ => true,
        }
    }

    /// What is on screen: another request, or another question of the same one,
    /// is read before it takes an answer.
    pub(crate) fn page(&self) -> String {
        format!("{} {}", self.subject(), self.step)
    }

    /// What this line asks: another request on the same line is another one.
    pub(crate) fn subject(&self) -> String {
        if matches!(self.kind, Kind::Opinion | Kind::Beside) {
            return self.line.clone();
        }
        // The same request while who is free changes: its answers keep their digits.
        if self.kind == Kind::Unassigned {
            return format!("{} {}", self.line, self.since.unwrap_or_default());
        }
        self.card.clone().unwrap_or_else(|| {
            let since = self.since.unwrap_or_default();
            let does: Vec<Go> = self.choices.iter().map(|choice| choice.go).collect();
            format!("{} {:?} {since} {does:?}", self.session, self.kind)
        })
    }
}

/// The sentences of `text`: the question itself, and what was said around it.
fn split_ask(text: &str) -> (String, String) {
    let text = text.trim();
    let Some((first, rest)) = text.split_once('\n') else {
        return (text.to_owned(), String::new());
    };
    (first.trim().to_owned(), rest.trim().to_owned())
}

/// What is said of a question `who`, the agent above, did not answer: it is the
/// person's, and `long` when it has waited longer than a guess may grow old.
pub(crate) fn unanswered_above(who: &str, long: bool) -> String {
    let stays = format!(
        "It asked {who}, with no answer: it is yours now. A question is never set aside by \
         itself."
    );
    if long {
        format!("It has waited too long. {stays}")
    } else {
        stays
    }
}

/// The first sentence of `text`.
pub(crate) fn sentence(text: &str) -> &str {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let end = line
        .char_indices()
        .zip(line.chars().skip(1).map(Some).chain([None]))
        .find(|((_, c), next)| {
            matches!(c, '.' | '?' | '!') && next.is_none_or(char::is_whitespace)
        });
    match end {
        Some(((at, '.'), _)) => &line[..at],
        Some(((at, c), _)) => &line[..at + c.len_utf8()],
        None => line,
    }
}

/// The question itself, among what is said before it.
fn asks(text: &str) -> &str {
    let Some(end) = text.rfind('?') else {
        return text;
    };
    let before = &text[..end];
    let start = [". ", "? ", "! "]
        .iter()
        .filter_map(|mark| before.rfind(mark).map(|at| at + mark.len()))
        .max()
        .unwrap_or(0);
    // Too short alone, such as « OK? ».
    if end - start < 12 {
        text
    } else {
        &text[start..=end]
    }
}

impl App {
    /// The card a digit answers for `session`: held by volee, or whose time ran
    /// out while volee can still hand the answer over.
    pub(crate) fn inbox_card(&self, session: &str) -> Option<&DecisionCard> {
        // Over a conversation, not a question its lead has first (ADR 0031).
        let lead_has = |card: &&DecisionCard| {
            let until = self.snapshot.lead_first.get(&card.id);
            self.asks.is_some() && until.is_some_and(|until| *until > self.now)
        };
        let held = self
            .snapshot
            .decisions
            .iter()
            .filter(|card| !lead_has(card));
        let late = self.snapshot.lapsed.iter();
        held.chain(
            late.filter(|late| late.only_there.is_none())
                .map(|late| &late.card),
        )
        .find(|card| card.session_id == session && !self.inbox.out.answered(&card.id))
    }

    /// The opinion on the line `line`.
    pub(crate) fn opinion_on(&self, line: &str) -> Option<&FeedbackCard> {
        let id: i64 = line.strip_prefix(OPINION)?.parse().ok()?;
        self.opinions.iter().find(|card| card.id == id)
    }

    /// What the line `line` is about, with what was chosen for it; `None` when it
    /// asks nothing.
    pub(crate) fn item(&self, line: &str) -> Option<Item> {
        let mut item = if let Some(card) = self.opinion_on(line) {
            self.opinion_item(card)
        } else if line.starts_with(ACTION) {
            let (card, action) = self.action_on(line)?;
            self.action_item(card, action)?
        } else if line.starts_with(BESIDE) {
            self.beside_item(self.waiting_on(line)?)
        } else {
            self.asked_on(line)?
        };
        if let Some(pick) = self.inbox.picks.get(&item.subject())
            && let Some(part) = pick.part(item.step)
        {
            item.at = part.at.filter(|at| *at < item.choices.len());
            item.words.clone_from(&part.words);
            item.own = part.own;
            item.aside = part.aside;
        }
        Some(item)
    }

    /// The lines of the actions that nobody has and that are for the person, in the
    /// order of the missions.
    pub(crate) fn unassigned(&self) -> impl Iterator<Item = String> {
        let open = self.snapshot.missions.iter();
        open.filter(|card| card.closed_on.is_none())
            .flat_map(|card| {
                let lost = self.unassigned_in(card).into_iter();
                lost.map(|id| action_line(&card.name, id))
            })
    }

    /// The lines of the launches that wait for the person, the oldest first.
    pub(crate) fn besides(&self) -> impl Iterator<Item = String> {
        let waiting = self.snapshot.beside.iter();
        waiting.map(|waiting| beside_line(waiting.id))
    }

    /// The launch that waits on the line `line`.
    pub(crate) fn waiting_on(&self, line: &str) -> Option<&Waiting> {
        let id: u32 = line.strip_prefix(BESIDE)?.parse().ok()?;
        self.snapshot.beside.iter().find(|one| one.id == id)
    }

    /// What was launched, the missions it may have the subject of, and why whoever
    /// launched it says that it has another one. To join comes first: one subject is
    /// one mission.
    fn beside_item(&self, waiting: &Waiting) -> Item {
        let called = |name: &str| honest(name).replace('\n', " ");
        let line = |text: &str| one_line(&honest(text));
        let session = waiting.by.session.clone().unwrap_or_default();
        let name = self.agent(&session);
        let name = name.map_or_else(|| called(&waiting.by.spoken()), |agent| self.title(agent));
        let fact = |label, name: &str, words: String, strong| Fact {
            label,
            name: called(name),
            words,
            strong,
        };
        let task = waiting.record.task.as_deref().unwrap_or_default();
        let mut facts = vec![fact("It wants", &waiting.record.name, line(task), false)];
        for one in waiting.beside.iter().take(JOINS) {
            facts.push(fact("Open now", &one.name, line(&one.objective), false));
            facts.push(fact("In common", "", in_common(&one.fact), true));
        }
        let more = waiting.beside.len().saturating_sub(JOINS);
        if more > 0 {
            let words = format!("{more} more: volee mission beside {}", waiting.id);
            facts.push(fact("And", "", words, false));
        }
        let because = format!("\"{}\"", line(&waiting.because));
        facts.push(fact("It says", "", because, false));
        let joins = waiting.beside.iter().take(JOINS).enumerate();
        let mut choices: Vec<Choice> = joins
            .map(|(at, one)| {
                let label = format!("Join {}", called(&one.name));
                choice(&label, "one more action there", Go::Join(at))
            })
            .collect();
        let beside = match waiting.beside.as_slice() {
            [only] => format!("Open it beside {}", called(&only.name)),
            _ => "Open it beside them".to_owned(),
        };
        let opens = "its own mission: its agent starts";
        choices.push(choice(&beside, opens, Go::Beside));
        choices.push(choice("Drop it", "nobody does it", Go::Drop));
        let than = waiting.beside.first().map(|one| called(&one.name));
        Item {
            title: format!(
                "{}: another subject than {}?",
                called(&waiting.record.name),
                than.unwrap_or_default()
            ),
            ask: ANOTHER.to_owned(),
            facts,
            choices,
            since: Some(waiting.at),
            ..Item::on(beside_line(waiting.id), session, name, Kind::Beside)
        }
    }

    /// The action on the line `line`, with its mission.
    pub(crate) fn action_on(&self, line: &str) -> Option<(&MissionCard, &Action)> {
        let (id, mission) = line.strip_prefix(ACTION)?.split_once(' ')?;
        let id: u32 = id.parse().ok()?;
        let card = self.card(mission)?;
        Some((card, card.actions.iter().find(|action| action.id == id)?))
    }

    /// What was asked, why nobody has it, and who can get it now. « Give it » comes
    /// last: it is there only while an agent is free, and the others keep their digits.
    fn action_item(&self, card: &MissionCard, action: &Action) -> Option<Item> {
        let why = action.nobody_has_it()?;
        let session = self
            .line_or_coordinator_of(&card.name)
            .map(|agent| agent.session_id.clone())
            .unwrap_or_default();
        let line = action_line(&card.name, action.id);
        let name = honest(self.mission_called(&card.name));
        let goal = honest(&action.goal);
        let mut item = Item {
            title: format!("nobody does: {goal}"),
            since: Some(action.started_at.unwrap_or(action.at)),
            ..Item::on(line, session, name, Kind::Unassigned)
        };
        if action.release {
            item.ask = format!("The release did not start: {}.", honest(why));
            item.choices = vec![choice(
                "Look at the release again",
                "Its window opens, and asks before it starts.",
                Go::Release,
            )];
            return Some(item);
        }
        item.ask = format!("Action {} did not start: {}.", action.id, honest(why));
        let asked = action.words.as_deref().map_or(goal, honest);
        item.why =
            format!("It waits, and volee gives it to nobody by itself. What was asked:\n{asked}");
        let runs = runs(action.model.as_deref(), action.effort.as_deref());
        item.choices = vec![
            choice(
                "Launch a new agent for it",
                if runs.is_empty() {
                    "It starts now.".to_owned()
                } else {
                    format!("It starts now, on {runs}.")
                },
                Go::Launch,
            ),
            choice(
                "Drop it",
                "It leaves the list of the mission: nobody does it.",
                Go::Drop,
            ),
        ];
        let to = match self.free_for(card, action)[..] {
            [] => return Some(item),
            [agent] => format!("Give it to {}, which is free", self.title(agent)),
            _ => "Give it to an agent that is free".to_owned(),
        };
        let does = "It reads it now, and does it.";
        item.choices.push(choice(&to, does, Go::Give));
        Some(item)
    }

    fn opinion_item(&self, card: &FeedbackCard) -> Item {
        let session = card.session_id.clone().unwrap_or_default();
        let name = match self.agent(&session) {
            Some(agent) => self.title(agent),
            None => honest(&card.asked_by),
        };
        let (ask, mut why) = split_ask(&honest(&card.text));
        if let Some(lost) = &card.lost {
            // Without the words of an answer, it was a message to its agent.
            let what = match &card.typed {
                Some(_) => "answer",
                None => "message",
            };
            if !why.is_empty() {
                why.push('\n');
            }
            let lost = honest(&lost.why);
            why.extend(["Your ", what, " did not arrive: ", &lost]);
        }
        let about = card.about.as_deref().map(honest);
        let answers = card.answers.iter().enumerate();
        Item {
            title: about.unwrap_or_else(|| asks(&ask).to_owned()),
            ask,
            why,
            choices: answers
                .map(|(at, label)| choice(&honest(label).replace('\n', " "), "", Go::Option(at)))
                .collect(),
            since: Some(card.since),
            look: card.look.as_deref().map(honest),
            ..Item::on(opinion_line(card), session, name, Kind::Opinion)
        }
    }

    /// What the agent of `session` asks, or left to read.
    #[allow(clippy::too_many_lines)] // One block per kind.
    fn asked_on(&self, session: &str) -> Option<Item> {
        let agent = self.agent(session);
        let late = self
            .snapshot
            .lapsed
            .iter()
            .find(|late| late.card.session_id == session);
        let name = agent.map(|a| self.title(a)).unwrap_or_default();
        let mut item = Item {
            since: agent.and_then(|a| a.since),
            ..Item::on(
                session.to_owned(),
                session.to_owned(),
                name,
                Kind::Elsewhere,
            )
        };
        if let Some(card) = self.inbox_card(session) {
            if agent.is_none() {
                item.name = card.asked_by.clone().unwrap_or_default();
            }
            item.since = Some(card.created_at);
            if card.id.starts_with(CARD_PREFIX) {
                // No answer goes to it: its window says what can be done.
                item.kind = Kind::Unstarted;
                item.title = honest(&card.summary);
                item.ask = honest(&card.summary);
                let does = "Its window says why, and what can be done.";
                item.choices = vec![choice("Open it", does, Go::Open)];
                return Some(item);
            }
            item.card = Some(card.id.clone());
            let held = self.snapshot.decisions.iter().any(|d| d.id == card.id);
            item.ends = (held && card.expires_at > 0).then_some(card.expires_at);
            match card.kind {
                DecisionKind::Permission => permission(&mut item, card, held),
                DecisionKind::Question => {
                    self.question_item(&mut item, card);
                    if !held {
                        item.kind = Kind::Lapsed;
                        let mut late = self.snapshot.lapsed.iter();
                        let late = late.find(|late| late.card.id == card.id);
                        if let Some(lost) = late.and_then(|late| late.lost.as_ref())
                            && !item.recap()
                        {
                            if !item.why.is_empty() {
                                item.why.push('\n');
                            }
                            item.why.push_str("Your answer did not arrive: ");
                            item.why.push_str(&honest(&lost.why));
                        }
                    }
                }
            }
            return Some(item);
        }
        // One that ended has no screen to open.
        let screen = agent.is_some_and(Self::has_a_screen);
        let open = |label: &str, does: &str| -> Vec<Choice> {
            let open = choice(label, does, Go::Open);
            screen.then_some(open).into_iter().collect()
        };
        if let Some(late) = late.filter(|late| !self.inbox.out.answered(&late.card.id)) {
            self.question_item(&mut item, &late.card);
            item.kind = Kind::Elsewhere;
            item.tabs.clear();
            item.step = 0;
            item.since = Some(late.card.created_at);
            item.why = late.only_there.clone().unwrap_or_default();
            let does = "Its own terminal takes the answer.";
            item.choices = open("Open its conversation", does);
            if let Some(agent) = agent {
                self.aside(&mut item, agent);
            }
            return Some(item);
        }
        let agent = agent?;
        match self.status(agent) {
            Status::InWords { declared } => {
                let wait = agent.waits_for_person.as_ref()?;
                item.kind = Kind::InWords { declared };
                item.since = Some(wait.since);
                item.title = honest(sentence(&wait.why));
                item.ask = honest(&wait.why);
                item.choices = open("Open its conversation", "");
                // One that may go on elsewhere says itself that nothing proves it.
                if agent.doubt.is_some() {
                    item.ask = commands_alone(&item.ask);
                } else if let Some(asked) = agent.unanswered_above {
                    // A question, not a guess: it stays until the person's word.
                    item.why = unanswered_above(&self.above_it(agent), asked.long);
                } else if !declared {
                    "volee thinks so from its last message: it did not say it."
                        .clone_into(&mut item.why);
                }
                self.aside(&mut item, agent);
            }
            Status::Interrupted => {
                item.kind = Kind::Interrupted;
                item.since = agent.interrupted;
                "interrupted: tell it to go on?".clone_into(&mut item.title);
                INTERRUPTED.clone_into(&mut item.ask);
                "Its turn was cut (esc in its terminal), and nothing came after. volee does not \
                 start it by itself."
                    .clone_into(&mut item.why);
                item.choices = vec![choice(
                    "Tell it to go on",
                    "A message of yours starts its turn again.",
                    Go::Resume,
                )];
                self.aside(&mut item, agent);
            }
            _ if self.own_status(agent) == Status::AsksAbove => {
                let asked = agent.asks_above.as_ref()?;
                let who = self.above_it(agent);
                item.kind = Kind::AsksAbove;
                item.since = Some(asked.since);
                item.title = format!("asked {who}: {}", honest(sentence(&asked.why)));
                item.ask = honest(&asked.why);
                item.why = format!(
                    "{who} has it first. Without an answer in five minutes, it waits for you."
                );
                if asked.offer {
                    item.why = format!("{who} has it first. Its work is done: it offers more.");
                }
                item.choices = open("Open its conversation", "");
                self.aside(&mut item, agent);
            }
            Status::Failed => {
                item.kind = Kind::Failed;
                "It stopped on an error".clone_into(&mut item.title);
                "It stopped on an error.".clone_into(&mut item.ask);
                item.why = honest(&agent.waiting_for.clone().unwrap_or_default());
                item.choices = open("Open it", "");
            }
            Status::Finished | Status::Result => self.finished_item(&mut item, agent),
            Status::Waiting if agent.change.as_ref().is_some_and(Change::is_lost) => {
                panel::OUT_OF_SIGHT.clone_into(&mut item.title);
                panel::OUT_OF_SIGHT.clone_into(&mut item.ask);
                panel::OUT_OF_SIGHT_DOES.clone_into(&mut item.why);
            }
            status if status.waits_for_you() => {
                let what = agent.waiting_for.clone().unwrap_or_else(|| status.words());
                item.title = honest(&what);
                item.ask = format!("It waits for {}.", honest(&what));
                "Its own terminal asks, and only it can take the answer.".clone_into(&mut item.why);
                // Why volee cannot hold this one, when it knows.
                if let Some(lead) = &agent.hooks_lead {
                    item.why = format!("{} {}", item.why, honest(lead));
                }
                item.choices = open("Open it", "");
            }
            _ if self.own_status(agent).is_to_read() => self.finished_item(&mut item, agent),
            _ => return None,
        }
        Some(item)
    }

    /// The line that sets a wait aside, when the person may. It is `2`, with a
    /// conversation to open or not.
    fn aside(&self, item: &mut Item, agent: &UiAgent) {
        if let Some(since) = self.may_set_aside(agent) {
            item.first = 2 - item.choices.len();
            let words = match item.kind {
                Kind::AsksAbove | Kind::Interrupted => "Set it aside",
                _ => "It does not wait for me",
            };
            item.choices.push(choice(
                words,
                "This line goes, until its next turn ends.",
                Go::NotWaiting(since),
            ));
        }
    }

    fn question_item(&self, item: &mut Item, card: &DecisionCard) {
        let questions = asked(card);
        let pick = self.inbox.picks.get(&card.id);
        let step = pick.map_or(0, |pick| pick.step.min(questions.len()));
        item.kind = Kind::Question;
        item.step = step;
        if questions.len() > 1 {
            let title = |asked: &Asked| {
                let header = honest(&asked.header).replace('\n', " ");
                if header.trim().is_empty() {
                    sentence(&honest(&asked.question)).to_owned()
                } else {
                    header
                }
            };
            let tabs = questions.iter().enumerate();
            item.tabs = tabs
                .map(|(at, asked)| Tab {
                    title: title(asked),
                    question: split_ask(&honest(&asked.question)).0,
                    answer: pick
                        .filter(|pick| pick.kept(at))
                        .and_then(|pick| answer_to(asked, pick, at))
                        .map(|answer| honest(&answer)),
                })
                .collect();
        }
        if item.recap() {
            item.title = honest(&card.summary);
            "Read your answers again, then send them together.".clone_into(&mut item.ask);
            return;
        }
        let Some(question) = questions.get(step) else {
            item.title = honest(&card.summary);
            item.ask = honest(&card.summary);
            return;
        };
        let part = pick.and_then(|pick| pick.part(step));
        let (ask, why) = split_ask(&honest(&question.question));
        item.title = if questions.len() > 1 || question.question.trim().is_empty() {
            honest(&card.summary)
        } else {
            asks(&ask).to_owned()
        };
        item.ask = ask;
        item.why = why;
        item.choices = question
            .options
            .iter()
            .enumerate()
            .map(|(at, (label, effect))| {
                let label = honest(label).replace('\n', " ");
                let plain = label.trim_end().strip_suffix("(Recommended)");
                let ticked = || part.is_some_and(|part| part.ticked.contains(&at));
                Choice {
                    label: plain.unwrap_or(&label).trim_end().to_owned(),
                    effect: honest(effect),
                    go: Go::Option(at),
                    advised: plain.is_some(),
                    ticked: question.multi.then(ticked),
                }
            })
            .collect();
        // One question with one answer: beside ticks, it would be another kind
        // of line.
        if card.expires_at > self.now && questions.len() == 1 && !question.multi {
            item.choices.push(terminal());
        }
    }

    fn finished_item(&self, item: &mut Item, agent: &UiAgent) {
        item.kind = Kind::ToRead;
        let about = agent.description.as_ref().map(|d| honest(&d.text));
        let later = || choice("Keep it for later", "It stays in this list.", Go::Later);
        if !agent.finished || agent.place == Place::Mission {
            let left = honest(&self.left_to_read(agent));
            item.title = about.unwrap_or_else(|| left.clone());
            item.there = String::from("said what came of an action");
            item.ask = format!(
                "Finished, nobody waits for an answer: it said what came of « {left} ». Read it, \
                 keep it for later, or say you saw it."
            );
            item.choices = vec![
                choice("Read the result", "It opens here.", Go::Read),
                later(),
                choice(
                    "Seen: put it away",
                    "It leaves this list and the counts. The mission keeps the result.",
                    Go::Seen,
                ),
            ];
            return;
        }
        let base = agent.base.clone().unwrap_or_else(|| "its base".to_owned());
        item.title = about.unwrap_or_else(|| "Its work is finished".to_owned());
        let ahead = agent.changes.map_or(0, |changes| changes.ahead);
        item.there = match ahead {
            0 => format!("wrote, nothing committed for {base}"),
            1 => format!("1 commit is not in {base}"),
            n => format!("{n} commits are not in {base}"),
        };
        item.ask = format!(
            "Finished, nobody waits for an answer: {}. Merge it, ask for a correction, keep it \
             for later, or say you saw it.",
            item.there
        );
        let changes = agent.changes;
        if let Some(changes) = changes {
            let n = |n: u32, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
            item.delta = Some((
                crate::draw::Counts::of(&changes),
                format!(
                    "{} · {}",
                    n(changes.files, "file"),
                    n(changes.ahead, "commit")
                ),
            ));
        }
        // No list of choices: the three parts say what it is, and one line of
        // keys what can be done (ADR 0090).
        item.ask = String::new();
        item.choices = Vec::new();
    }
}

impl Item {
    /// A line that asks nothing yet.
    fn on(line: String, session: String, name: String, kind: Kind) -> Self {
        Self {
            line,
            session,
            name,
            kind,
            title: String::new(),
            ask: String::new(),
            why: String::new(),
            facts: Vec::new(),
            command: None,
            effect: None,
            choices: Vec::new(),
            first: 1,
            since: None,
            ends: None,
            delta: None,
            there: String::new(),
            look: None,
            tabs: Vec::new(),
            step: 0,
            card: None,
            at: None,
            words: String::new(),
            own: false,
            aside: false,
        }
    }
}

/// The answer chosen for the question `asked`, the one at `step` of a request.
pub(super) fn answer_to(asked: &Asked, pick: &Pick, step: usize) -> Option<String> {
    let part = pick.part(step)?;
    let words = part.said(asked.multi).map(str::to_owned);
    let label = |at: &usize| asked.options.get(*at).map(|(label, _)| label.clone());
    if !asked.multi {
        return words.or_else(|| label(&part.at?));
    }
    let labels = part.ticked.iter().filter_map(label);
    let answers: Vec<String> = labels.chain(words).collect();
    (!answers.is_empty()).then(|| answers.join(", "))
}

/// What the answer `go` to a permission is, with the words of a refusal.
pub(super) fn verdict(go: Go, card: &DecisionCard) -> Option<Decision> {
    Some(match go {
        Go::Allow => Decision::Allow { suggestion: None },
        Go::Always => Decision::Allow {
            suggestion: Some(card.suggestions.first()?.index),
        },
        Go::Deny => Decision::Deny { message: None },
        Go::Terminal => Decision::Terminal,
        _ => return None,
    })
}

fn terminal() -> Choice {
    let does = "Its terminal asks it already. volee sends nothing, and holds it no more.";
    choice("Answer it in its own terminal", does, Go::Terminal)
}

fn permission(item: &mut Item, card: &DecisionCard, held: bool) {
    item.kind = Kind::Permission;
    item.title = honest(&card.summary).replace('\n', " ");
    item.ask = if card.tool_name == "Bash" {
        "It wants to run this command:".to_owned()
    } else {
        format!("It wants to use {}:", honest(&card.tool_name))
    };
    let why = card.tool_input.get("description").and_then(Value::as_str);
    item.why = honest(why.unwrap_or_default());
    item.command = Some(honest(&request_text(card)));
    item.effect = effect::of(card);
    item.choices = vec![
        choice("Allow, this time only", "", Go::Allow),
        choice("Deny", "", Go::Deny),
    ];
    if let Some(rule) = card.suggestions.first() {
        item.choices.push(choice(
            "Allow, and do not ask again",
            honest(&rule.label),
            Go::Always,
        ));
    }
    if held {
        item.choices.push(terminal());
    }
}

/// `text` with each of its commands, in backquotes there, on a line of its own:
/// copied from the middle of a paragraph, `volee` alone would run.
fn commands_alone(text: &str) -> String {
    let mut out = String::new();
    for (at, part) in text.split('`').enumerate() {
        if at % 2 == 1 {
            out.push('\n');
            out.push_str(part);
            out.push('\n');
        } else if at == 0 {
            out.push_str(part.trim_end());
        } else {
            out.push_str(part.trim_start_matches([';', ',', '.', ' ']).trim_end());
        }
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_common_is_its_words_or_the_whole_fact() {
        use volee_core::subject::Fact;
        let words = Fact::WordsInCommon(vec!["landing".to_owned(), "product".to_owned()]);
        assert_eq!(
            in_common(&format!("its objective: {words}")),
            "landing, product"
        );
        assert_eq!(in_common("its name: same subject (landing)"), "landing");
        assert_eq!(in_common("its objective: the same words"), "the same words");
        let path = format!("action 2: {}", Fact::Path("src/cart.rs".to_owned()));
        assert_eq!(in_common(&path), path);
    }

    #[test]
    fn a_sentence_ends_where_it_ends() {
        assert_eq!(sentence("Done. The rest later."), "Done");
        assert_eq!(sentence("Publish 0.25.0? Or wait."), "Publish 0.25.0?");
        assert_eq!(sentence("\n\n  No end here"), "No end here");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn the_question_is_found_after_what_leads_to_it() {
        let text = "All is green, but for 7 defects. Do I publish 0.25.0?";
        assert_eq!(asks(text), "Do I publish 0.25.0?");
        assert_eq!(asks("The tests pass. OK?"), "The tests pass. OK?");
        assert_eq!(asks("Tell me the name"), "Tell me the name");
    }
}
