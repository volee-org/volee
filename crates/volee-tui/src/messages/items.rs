//! The lines of « For you » and what each one asks, as data: nothing here
//! draws, and nothing here decides.

use serde_json::Value;
use volee_proto::prepare::CARD_PREFIX;
use volee_proto::tune::Change;
use volee_proto::ui::{DecisionCard, DecisionKind, Place, UiAgent};

use super::effect::{self, Effect};
use crate::act::asked;
use crate::act::draw::{honest, request_text};
use crate::app::{App, Status};
use crate::draw::panel;

/// The line that folds what was settled.
pub(crate) const SETTLED: &str = "\u{1}settled";
/// How far back what was settled goes.
const SETTLED_MS: i64 = 24 * 3_600_000;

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
    /// Its own terminal asks, and only it can take the answer.
    Elsewhere,
    Failed,
    /// What prepares its worktree asks, or failed: it did not start.
    Unstarted,
    ToRead,
}

/// What a choice does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Go {
    Allow,
    Always,
    Deny,
    /// An option of the question on screen.
    Option(usize),
    Merge,
    Read,
    Fix,
    Open,
    /// It does not wait for the person: the wait that began then.
    NotWaiting(i64),
}

/// An answer that can be given with a digit.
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

/// One line of « For you », and the whole of what it asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) session: String,
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) title: String,
    /// What is asked, whole.
    pub(crate) ask: String,
    /// What was said around it; empty when nothing was.
    pub(crate) why: String,
    pub(crate) command: Option<String>,
    pub(crate) effect: Option<Effect>,
    pub(crate) choices: Vec<Choice>,
    /// The digit of the first choice: the others keep theirs when one is gone.
    pub(crate) first: usize,
    pub(crate) since: Option<i64>,
    /// When its terminal asks instead.
    pub(crate) ends: Option<i64>,
    /// Lines added, lines removed, and the rest in words.
    pub(crate) delta: Option<(String, String, String)>,
    /// Which question of how many.
    pub(crate) step: Option<(usize, usize)>,
    /// The request, when a digit answers it.
    pub(crate) card: Option<String>,
}

impl Item {
    /// Whether an answer goes to an agent that is held by it.
    pub(crate) fn waits(&self) -> bool {
        self.kind != Kind::ToRead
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
            Kind::Unstarted => false,
            Kind::Elsewhere | Kind::Failed => self.choices.iter().any(|c| c.go == Go::Open),
            _ => true,
        }
    }

    /// What a key answers on this line: another one starts the wait again.
    pub(crate) fn subject(&self) -> String {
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
        let held = self.snapshot.decisions.iter();
        let late = self.snapshot.lapsed.iter();
        held.chain(
            late.filter(|late| late.only_there.is_none())
                .map(|late| &late.card),
        )
        .find(|card| card.session_id == session && !self.inbox.answered(&card.id))
    }

    /// What the line of `session` is about; `None` when it asks nothing.
    #[allow(clippy::too_many_lines)] // One block per kind.
    pub(crate) fn item(&self, session: &str) -> Option<Item> {
        let agent = self.agent(session);
        let late = self
            .snapshot
            .lapsed
            .iter()
            .find(|late| late.card.session_id == session);
        let mut item = Item {
            session: session.to_owned(),
            name: agent.map(|a| self.title(a)).unwrap_or_default(),
            kind: Kind::Elsewhere,
            title: String::new(),
            ask: String::new(),
            why: String::new(),
            command: None,
            effect: None,
            choices: Vec::new(),
            first: 1,
            since: agent.and_then(|a| a.since),
            ends: None,
            delta: None,
            step: None,
            card: None,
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
                let does = "You see why, and choose what becomes of it.";
                item.choices = vec![choice("Open it", does, Go::Open)];
                return Some(item);
            }
            item.card = Some(card.id.clone());
            let held = self.snapshot.decisions.iter().any(|d| d.id == card.id);
            item.ends = (held && card.expires_at > 0).then_some(card.expires_at);
            match card.kind {
                DecisionKind::Permission => permission(&mut item, card),
                DecisionKind::Question => {
                    self.question_item(&mut item, card);
                    if !held {
                        item.kind = Kind::Lapsed;
                        let mut late = self.snapshot.lapsed.iter();
                        let late = late.find(|late| late.card.id == card.id);
                        if let Some(lost) = late.and_then(|late| late.lost.as_ref()) {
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
        if let Some(late) = late.filter(|late| !self.inbox.answered(&late.card.id)) {
            self.question_item(&mut item, &late.card);
            item.kind = Kind::Elsewhere;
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
                let does = "You read what it did, and you answer there.";
                item.choices = open("Open its conversation", does);
                // One that may go on elsewhere says itself that nothing proves it.
                if agent.doubt.is_some() {
                    item.ask = commands_alone(&item.ask);
                } else if !declared {
                    "volee thinks so from its last message: it did not say it."
                        .clone_into(&mut item.why);
                }
                self.aside(&mut item, agent);
            }
            Status::Failed => {
                item.kind = Kind::Failed;
                "It stopped on an error".clone_into(&mut item.title);
                "It stopped on an error.".clone_into(&mut item.ask);
                item.why = honest(&agent.waiting_for.clone().unwrap_or_default());
                item.choices = open("Open it", "You see what happened.");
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
                item.choices = open("Open it", "You answer there.");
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
            item.choices.push(choice(
                "It does not wait for me",
                "This line goes, until its next turn ends.",
                Go::NotWaiting(since),
            ));
        }
    }

    fn question_item(&self, item: &mut Item, card: &DecisionCard) {
        let questions = asked(card);
        let form = self.act.form.as_ref().filter(|form| form.id == card.id);
        let step = form.map_or(0, |form| form.step);
        let ticked = form.map(|form| form.ticked.clone()).unwrap_or_default();
        item.kind = Kind::Question;
        let Some(question) = questions.get(step) else {
            item.title = honest(&card.summary);
            item.ask = honest(&card.summary);
            return;
        };
        let (ask, why) = split_ask(&honest(&question.question));
        item.title = if questions.len() > 1 || question.question.trim().is_empty() {
            honest(&card.summary)
        } else {
            asks(&ask).to_owned()
        };
        item.ask = ask;
        item.why = why;
        item.step = (questions.len() > 1).then_some((step + 1, questions.len()));
        item.choices = question
            .options
            .iter()
            .enumerate()
            .map(|(at, (label, effect))| {
                let label = honest(label).replace('\n', " ");
                let plain = label.trim_end().strip_suffix("(Recommended)");
                Choice {
                    label: plain.unwrap_or(&label).trim_end().to_owned(),
                    effect: honest(effect),
                    go: Go::Option(at),
                    advised: plain.is_some(),
                    ticked: question.multi.then(|| ticked.contains(&at)),
                }
            })
            .collect();
    }

    fn finished_item(&self, item: &mut Item, agent: &UiAgent) {
        item.kind = Kind::ToRead;
        let about = agent.description.as_ref().map(|d| honest(&d.text));
        if !agent.finished || agent.place == Place::Mission {
            let left = honest(&self.left_to_read(agent));
            item.title = about.unwrap_or_else(|| left.clone());
            item.ask = left;
            item.choices = vec![choice("Read the result", "It opens here.", Go::Read)];
            return;
        }
        let base = agent.base.clone().unwrap_or_else(|| "its base".to_owned());
        item.title = about
            .clone()
            .unwrap_or_else(|| "Its work is to read".to_owned());
        item.ask = about.map_or_else(
            || "It has finished. Its work is to read.".to_owned(),
            |about| format!("It has finished: {about}"),
        );
        let changes = agent.changes;
        if let Some(changes) = changes {
            let n = |n: u32, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
            item.delta = Some((
                format!("+{}", changes.insertions),
                format!("−{}", changes.deletions),
                format!(
                    "{} · {}",
                    n(changes.files, "file"),
                    n(changes.ahead, "commit")
                ),
            ));
        }
        item.choices = vec![
            choice(
                "Merge it",
                format!("Its commits go into {base}. You confirm it on the next screen."),
                Go::Merge,
            ),
            choice(
                "Read the change",
                "It opens here. Nothing changes.",
                Go::Read,
            ),
            choice(
                "Ask for a correction",
                "You write what is wrong, and it goes on from where it was.",
                Go::Fix,
            ),
        ];
    }

    /// What the person settled in the last day, the newest first.
    pub(crate) fn settled(&self) -> Vec<&volee_proto::act::JournalLine> {
        let journal = self.act.journal.iter();
        journal
            .filter(|line| {
                matches!(line.kind.as_str(), "allow" | "deny" | "answer" | "merge")
                    && line.ok
                    && !line.automatic
                    && self.now - line.at < SETTLED_MS
            })
            .collect()
    }
}

fn permission(item: &mut Item, card: &DecisionCard) {
    let runs = card.tool_name == "Bash";
    item.kind = Kind::Permission;
    item.title = honest(&card.summary).replace('\n', " ");
    item.ask = if runs {
        "It wants to run a command.".to_owned()
    } else {
        format!("It wants to use {}.", honest(&card.tool_name))
    };
    let why = card.tool_input.get("description").and_then(Value::as_str);
    item.why = honest(why.unwrap_or_default());
    item.command = Some(honest(&request_text(card)));
    item.effect = effect::of(card);
    let at_once = if runs {
        "The command runs at once, then it goes on."
    } else {
        "It does this at once, then it goes on."
    };
    item.choices = vec![
        choice("Allow, this time only", at_once, Go::Allow),
        choice(
            "Deny",
            "Nothing runs. It is told no, and goes on without it.",
            Go::Deny,
        ),
    ];
    if let Some(rule) = card.suggestions.first() {
        item.choices.push(choice(
            "Allow, and do not ask again",
            honest(&rule.label),
            Go::Always,
        ));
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
