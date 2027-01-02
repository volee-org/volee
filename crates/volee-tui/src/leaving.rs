//! What the person did and nobody confirmed yet, and the wait for it when the
//! interface closes.
//!
//! Everything the loop asks for runs on a thread of its own, and those threads
//! end with the program: a `y` followed at once by `q` could leave before the
//! request did. The daemon drops the requests of a connection that closes, so an
//! action is only safe once it is answered. Each one is therefore noted here
//! when it starts ([`Way::carry`]) until the loop shows its answer; on the way
//! out the interface waits a little for those that are left ([`last_word`]), and
//! says which ones it knows nothing of ([`Closed::words`]).
//!
//! A read is not an action: nothing waits for it.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use volee_proto::act::{Acted, Decision};

use crate::act::{Call, Reply};
use crate::app::App;
use crate::prepare::Said;
use crate::run::{Message, RunError};
use crate::setup::Reply as SetupReply;

/// How long the last actions may take to be answered.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Patience {
    /// Most of what the daemon is asked.
    pub(crate) short: Duration,
    /// What is better slow than cut halfway: what this program does itself, a
    /// merge, the removal of a worktree or of its builds.
    pub(crate) long: Duration,
}

pub(crate) const PATIENCE: Patience = Patience {
    short: Duration::from_secs(5),
    long: Duration::from_secs(60),
};
/// An answer that comes this fast is not worth a word on screen.
const UNSAID: Duration = Duration::from_millis(150);

/// Who does what was asked, which decides what can be said of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doer {
    /// Claude Code asks, and goes on asking until it has an answer.
    Asked,
    /// The daemon.
    Daemon,
    /// This program: it stops with it.
    Here,
}

/// Something the person did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Deed {
    /// What it is, in a few words: `your answer to api-orders`.
    what: String,
    /// What the person typed for it, given back when nobody confirms it.
    text: Option<String>,
    doer: Doer,
    /// It takes its time, and is not to be cut.
    long: bool,
}

impl Deed {
    /// Something the daemon is asked to do.
    pub(crate) fn asked(what: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            text: None,
            doer: Doer::Daemon,
            long: false,
        }
    }

    /// Something long the daemon is asked to do.
    fn asked_long(what: impl Into<String>) -> Self {
        Self {
            long: true,
            ..Self::asked(what)
        }
    }

    fn patience(&self, patience: Patience) -> Duration {
        if self.long {
            patience.long
        } else {
            patience.short
        }
    }

    /// Something this program does by itself.
    pub(crate) fn here(what: impl Into<String>) -> Self {
        Self {
            doer: Doer::Here,
            ..Self::asked_long(what)
        }
    }

    /// With the words the person typed, if they typed some.
    pub(crate) fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into()).filter(|text| !text.trim().is_empty());
        self
    }
}

#[derive(Debug)]
struct Entry {
    id: u64,
    deed: Deed,
    state: State,
}

#[derive(Debug)]
enum State {
    Going,
    /// Answered, and why it was not done when it was not. `heard` once the
    /// loop has the answer: the next drawing shows it.
    Answered {
        not_done: Option<String>,
        heard: bool,
    },
}

#[derive(Debug, Default)]
struct Entries {
    last: u64,
    list: Vec<Entry>,
}

/// What the person did and did not see the answer of yet.
#[derive(Clone, Debug, Default)]
pub(crate) struct Way(Arc<Mutex<Entries>>);

impl Way {
    fn entries(&self) -> MutexGuard<'_, Entries> {
        // A list is whole between two statements, whoever panicked.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The sender for the thread that does `deed`; `None` for a read.
    pub(crate) fn carry(&self, deed: Option<Deed>, sender: &Sender<Message>) -> Carrier {
        let carried = deed.map(|deed| {
            let mut entries = self.entries();
            entries.last += 1;
            let id = entries.last;
            entries.list.push(Entry {
                id,
                deed,
                state: State::Going,
            });
            (self.clone(), id)
        });
        Carrier {
            sender: sender.clone(),
            carried,
        }
    }

    fn answer(&self, id: u64, why: Option<String>) -> bool {
        let mut entries = self.entries();
        let entry = entries.list.iter_mut().find(|entry| entry.id == id);
        let Some(entry) = entry.filter(|entry| matches!(entry.state, State::Going)) else {
            return false;
        };
        entry.state = State::Answered {
            not_done: why,
            heard: false,
        };
        true
    }

    /// The loop has the answer to this one.
    pub(crate) fn heard(&self, id: u64) {
        for entry in &mut self.entries().list {
            if let State::Answered { heard, .. } = &mut entry.state
                && entry.id == id
            {
                *heard = true;
            }
        }
    }

    /// What was heard is on screen now.
    pub(crate) fn shown(&self) {
        let seen = |entry: &Entry| matches!(entry.state, State::Answered { heard: true, .. });
        self.entries().list.retain(|entry| !seen(entry));
    }

    /// How long an answer that is still to come, or to be heard, is waited for:
    /// another action may wait for it to leave. `None` when none is.
    fn waits(&self, patience: Patience) -> Option<Duration> {
        let entries = self.entries();
        let left = (entries.list.iter())
            .filter(|entry| !matches!(entry.state, State::Answered { heard: true, .. }));
        left.map(|entry| entry.deed.patience(patience)).max()
    }

    /// What the bottom line says during the wait.
    fn sending(&self) -> String {
        let entries = self.entries();
        let mut going = (entries.list.iter())
            .filter(|entry| matches!(entry.state, State::Going))
            .map(|entry| entry.deed.what.as_str());
        let what = match (going.next(), going.count()) {
            (Some(one), 0) => one.to_owned(),
            (Some(one), others) => format!("{one}, and {others} more"),
            (None, _) => "what you did last".to_owned(),
        };
        format!("closing (q leaves at once) · still on its way: {what}")
    }

    /// What nobody confirmed; `early` when the person did not wait.
    fn unconfirmed(&self, early: bool, patience: Patience) -> Vec<Unconfirmed> {
        let entries = std::mem::take(&mut self.entries().list);
        entries
            .into_iter()
            .filter_map(|Entry { deed, state, .. }| {
                let (why, known) = match state {
                    State::Going if early => ("you left before the answer came".to_owned(), false),
                    State::Going => (
                        format!(
                            "no answer after {} seconds",
                            deed.patience(patience).as_secs()
                        ),
                        false,
                    ),
                    State::Answered { not_done, .. } => (not_done?, true),
                };
                Some(Unconfirmed { deed, why, known })
            })
            .collect()
    }
}

/// Brings the answer to one action back to the loop. Dropped without one, it
/// says that nobody knows.
#[derive(Debug)]
pub(crate) struct Carrier {
    sender: Sender<Message>,
    carried: Option<(Way, u64)>,
}

/// The interface is gone.
#[derive(Debug)]
pub(crate) struct Gone;

impl Carrier {
    /// Sends the answer.
    pub(crate) fn send(&self, message: Message) -> Result<(), Gone> {
        let why = why_not(&message);
        self.answer(message, why)
    }

    /// Sends the answer; `why` when it was not done.
    pub(crate) fn answer(&self, message: Message, why: Option<String>) -> Result<(), Gone> {
        let message = match &self.carried {
            Some((way, id)) => {
                way.answer(*id, why);
                Message::Came(*id, Some(Box::new(message)))
            }
            None => message,
        };
        self.sender.send(message).map_err(|_| Gone)
    }

    /// Sends something else on the way: the answer is still to come.
    pub(crate) fn aside(&self, message: Message) {
        let _ = self.sender.send(message);
    }
}

impl Drop for Carrier {
    fn drop(&mut self) {
        if let Some((way, id)) = &self.carried
            && way.answer(*id, Some("it stopped without an answer".to_owned()))
        {
            let _ = self.sender.send(Message::Came(*id, None));
        }
    }
}

/// Why what `message` answers was not done; `None` when it was.
fn why_not(message: &Message) -> Option<String> {
    let refused = |acted: &Acted| (!acted.ok).then(|| acted.message.clone());
    match message {
        Message::Reply(reply) => match reply.as_ref() {
            Reply::Sent { acted, .. }
            | Reply::Acted { acted, .. }
            | Reply::Setting(acted)
            | Reply::Practice(acted)
            | Reply::Language(acted)
            | Reply::Tuned(_, acted)
            | Reply::LetterBack(_, _, acted)
            | Reply::Prepare(Ok(Said::Done(acted))) => refused(acted),
            Reply::Letter(_, _, Err(why)) | Reply::Prepare(Err(why)) | Reply::Failed(why) => {
                Some(why.clone())
            }
            Reply::Letter(_, _, Ok(sent)) => sent.refused.clone(),
            Reply::Changed(_, answer)
            | Reply::Beside(answer)
            | Reply::Renamed(_, answer)
            | Reply::LeadRenamed(_, answer) => (!answer.ok).then(|| answer.message.clone()),
            _ => None,
        },
        Message::Setup(reply) => match reply.as_ref() {
            SetupReply::Wrote(tasks) => {
                let why: Vec<&str> = tasks
                    .iter()
                    .filter_map(|(_, done)| done.as_ref().err().map(String::as_str))
                    .collect();
                (!why.is_empty()).then(|| why.join("\n"))
            }
            SetupReply::Changed(Err(why))
            | SetupReply::Claude(Err(why))
            | SetupReply::Lead(Err(why)) => Some(why.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Waits until everything the person did is answered, no longer than `patience`:
/// `q` and `ctrl+c` leave at once. `go_on` lets the keyboard be read again.
/// `heard` takes each answer, and does what waited for it; `show` puts a line on
/// screen when the wait lasts.
pub(crate) fn last_word(
    way: &Way,
    receiver: &Receiver<Message>,
    go_on: &Sender<()>,
    patience: Patience,
    mut heard: impl FnMut(Message),
    mut show: impl FnMut(&str),
) -> Vec<Unconfirmed> {
    let since = Instant::now();
    let mut said = false;
    let mut early = false;
    while let Some(longest) = way.waits(patience) {
        let spent = since.elapsed();
        if spent >= longest {
            break;
        }
        if !said && spent >= UNSAID {
            said = true;
            show(&way.sending());
        }
        let until = if said { longest } else { UNSAID };
        match receiver.recv_timeout(until.saturating_sub(spent)) {
            Ok(Message::Input(event)) => {
                if leaves(&event) {
                    early = true;
                    break;
                }
                if said && matches!(event, Event::Resize(..)) {
                    show(&way.sending());
                }
                let _ = go_on.send(());
            }
            Ok(Message::Came(id, answer)) => {
                way.heard(id);
                if let Some(answer) = answer {
                    heard(*answer);
                }
                if said && way.waits(patience).is_some() {
                    show(&way.sending());
                }
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    way.unconfirmed(early, patience)
}

/// The keys that do not wait. `ctrl+q` is not one: it stops writing to an agent.
fn leaves(event: &Event) -> bool {
    let Event::Key(key) = event else {
        return false;
    };
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    key.kind == KeyEventKind::Press
        && match key.code {
            KeyCode::Char('q') => key.modifiers.is_empty(),
            KeyCode::Char('c') => control,
            _ => false,
        }
}

/// Writes `words` over the last line of what is on screen.
pub(crate) fn draw(words: &str, buffer: &mut Buffer) {
    crate::guard::over_the_bottom(words, buffer);
}

/// An action nobody confirmed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unconfirmed {
    deed: Deed,
    why: String,
    /// Somebody answered: it was not done, and `why` says it.
    known: bool,
}

/// How the interface closed.
#[derive(Debug)]
#[must_use]
pub struct Closed {
    /// Whether the terminal failed.
    pub result: Result<(), RunError>,
    /// What the person did and nobody confirmed.
    pub unconfirmed: Vec<Unconfirmed>,
}

impl Closed {
    /// What to say in the terminal once the screen is closed. `command` is how
    /// the person calls this program.
    #[must_use]
    pub fn words(&self, command: &str) -> Option<String> {
        if self.unconfirmed.is_empty() {
            return None;
        }
        let mut lines = vec!["not confirmed when volee closed:".to_owned()];
        for one in &self.unconfirmed {
            lines.push(format!("  {}", one.deed.what));
            lines.extend(one.why.lines().map(|line| format!("    {line}")));
            if let Some(text) = &one.deed.text {
                lines.push("    your words:".to_owned());
                lines.extend(text.lines().map(|line| format!("      {line}")));
            }
        }
        let any = |doer, known| {
            let mut all = self.unconfirmed.iter();
            all.any(|one| one.deed.doer == doer && (known || !one.known))
        };
        if any(Doer::Asked, true) {
            lines.push(
                "Claude Code still shows its own question if the answer did not reach it.".into(),
            );
        }
        if any(Doer::Daemon, false) {
            lines.push(format!(
                "It may have been done or not: `{command}` shows what is there now."
            ));
        }
        if any(Doer::Here, false) {
            lines.push(format!(
                "What volee was doing itself stopped with it, maybe halfway: `{command}` shows \
                 what is there now."
            ));
        }
        Some(lines.join("\n"))
    }
}

impl App {
    /// What waits for the answer to another action, and never left: a setting after
    /// a setting, and the worktrees the person agreed to at once, one by one.
    pub(crate) fn never_left(&self) -> Vec<Unconfirmed> {
        let settings = self
            .settings_to_ask()
            .map(|key| format!("the setting {key}"));
        let act = &self.act;
        let trees = act
            .tidying
            .iter()
            .flat_map(crate::act::trees::Tidying::names);
        let trees = trees.map(|name| format!("the removal of the worktree {name}"));
        let builds = act
            .cleaning
            .iter()
            .flat_map(crate::act::builds::Cleaning::names);
        let builds = builds.map(|name| format!("the removal of the builds of {name}"));
        let all = settings.chain(trees).chain(builds);
        all.map(|what| Unconfirmed {
            deed: Deed::asked(what),
            why: "it did not leave: what you did before was not answered".to_owned(),
            known: true,
        })
        .collect()
    }

    /// Who asked for the opinion `id`.
    fn who_asks(&self, id: i64) -> String {
        let card = self.opinions.iter().find(|card| card.id == id);
        card.map_or_else(|| "an agent".to_owned(), |card| card.asked_by.clone())
    }

    fn whose(&self, session: &str) -> String {
        self.agent(session)
            .map_or_else(|| "an agent".to_owned(), Self::name)
    }

    /// The end of this session, which volee does itself.
    pub(crate) fn ending(&self, session: &str) -> Deed {
        Deed::here(format!("the end of {}", self.whose(session)))
    }

    /// An answer to the request `id`.
    fn answering(&self, id: &str, decision: &Decision) -> Deed {
        let late = self.snapshot.lapsed.iter().map(|late| &late.card);
        let card = self.snapshot.decisions.iter().chain(late);
        let card = card.into_iter().find(|card| card.id == id);
        let whose = card.map_or_else(
            || "an agent".to_owned(),
            |card| match (self.agent(&card.session_id), &card.asked_by) {
                (None, Some(by)) => by.clone(),
                _ => self.whose(&card.session_id),
            },
        );
        let (said, text) = match decision {
            Decision::Allow { .. } => ("allow", None),
            Decision::Deny { message } => ("deny", message.clone()),
            Decision::Terminal => ("ask in its terminal", None),
            Decision::Answer { answers } => {
                let given: Vec<&str> = answers.values().map(String::as_str).collect();
                ("", Some(given.join("\n")))
            }
        };
        let what = if said.is_empty() {
            format!("your answer to {whose}")
        } else {
            format!("your answer to {whose} ({said})")
        };
        Deed {
            doer: Doer::Asked,
            ..Deed::asked(what).with_text(text.unwrap_or_default())
        }
    }

    /// What is asked when a lead is given another name.
    fn naming_of(&self, session: &str) -> Deed {
        let lead = self.agent(session);
        let called = lead.map_or_else(|| session.to_owned(), Self::name);
        Deed::asked(format!("the new name of {called}"))
    }

    /// What the person did when they asked for this; `None` for a read. Every
    /// request is named, so that a new one has to say which it is.
    #[allow(clippy::too_many_lines)] // One arm per request.
    pub(crate) fn deed(&self, call: &Call) -> Option<Deed> {
        let folder = |path: &std::path::Path| {
            let name = path.file_name().unwrap_or(path.as_os_str());
            name.to_string_lossy().into_owned()
        };
        Some(match call {
            // Reads, and the time asked for while one types.
            Call::Extend(_)
            | Call::Judge(_)
            | Call::Work(_)
            | Call::MergeRead(_)
            | Call::Journal
            | Call::Past(..)
            | Call::Between(_)
            | Call::Output(_)
            | Call::ChangeTree(_)
            | Call::ChangeFile(_)
            | Call::Summary(_)
            | Call::Tails(_)
            | Call::Message(_)
            | Call::Film(_)
            | Call::Worktrees
            | Call::Disk
            | Call::Tuning(_)
            | Call::Explain(_)
            | Call::ExplainFollow(_)
            | Call::Parts(_)
            | Call::Projects => return None,
            Call::ExplainAsk(asked) => Deed::asked_long(format!(
                "the explanation of the work of {}",
                self.whose(&asked.session_id)
            )),
            Call::ExplainStop(session) => Deed::asked(format!(
                "the explanation of the work of {}, stopped",
                self.whose(session)
            )),
            Call::Approve(asked) => Deed::asked(format!(
                "your approval of the work of {}",
                self.whose(&asked.session_id)
            )),
            Call::ApproveBack(session) => Deed::asked(format!(
                "your approval of the work of {}, taken back",
                self.whose(session)
            )),
            Call::Aside(asked) => {
                asked.tip.as_ref()?;
                Deed::asked_long(format!("{} set aside", folder(&asked.path)))
            }
            Call::Decide(id, decision) => self.answering(id, decision),
            Call::Opinion(answer) => {
                Deed::asked(format!("your opinion for {}", self.who_asks(answer.id)))
                    .with_text(&answer.answer)
            }
            Call::OpinionAside(id) => Deed::asked(format!(
                "the opinion {} asked, set aside",
                self.who_asks(*id)
            )),
            Call::Review(session) => Deed::asked(format!("a review of {}", self.whose(session))),
            Call::Merge(session, ..) => {
                Deed::asked_long(format!("the merge of {}", self.whose(session)))
            }
            Call::Fix(session, text) => {
                Deed::asked(format!("your fix request to {}", self.whose(session))).with_text(text)
            }
            Call::Risk(session, _) => Deed::asked(format!("the risk of {}", self.whose(session))),
            Call::Remarks(asked) => match &**asked {
                crate::review::Asked::Send(send) if send.text.is_some() => Deed::asked(format!(
                    "your remarks to {}, as one fix request",
                    self.whose(&send.session_id)
                )),
                asked => Deed::asked(format!(
                    "a remark on the work of {}",
                    self.whose(asked.session())
                )),
            },
            Call::ChangeMark(asked) => Deed::asked(format!(
                "a file of {} marked read",
                self.whose(&asked.session_id)
            )),
            Call::Tidy(_, path, _) => {
                Deed::asked_long(format!("the removal of the worktree {}", folder(path)))
            }
            Call::Clean(one) => Deed::asked_long(format!(
                "the removal of the builds of {}",
                folder(&one.path)
            )),
            Call::Tune(params) => Deed::asked(format!(
                "the new settings of {}",
                self.whose(&params.session_id)
            )),
            Call::TuneCancel(session) => Deed::asked(format!(
                "the change of settings of {}, cancelled",
                self.whose(session)
            )),
            Call::Fresh(session, _) => {
                Deed::asked(format!("the fresh conversation of {}", self.whose(session)))
            }
            Call::Link(session, ..) => Deed::asked(format!("the role of {}", self.whose(session))),
            Call::SendReports(session) => {
                Deed::asked(format!("the held reports of {}, sent", self.whose(session)))
            }
            Call::TellRole(session) => {
                Deed::asked(format!("its role, told to {}", self.whose(session)))
            }
            Call::NotWaiting(session, _) => {
                Deed::asked(format!("{} does not wait for you", self.whose(session)))
            }
            Call::Write(session, text, _) => {
                Deed::asked(format!("your message to {}", self.whose(session))).with_text(text)
            }
            Call::Beside(asked) => {
                let of = self.snapshot.beside.iter().find(|one| one.id == asked.id);
                let name = of.map_or("a launch", |one| one.record.name.as_str());
                let what = if asked.join.is_some() {
                    "joined"
                } else {
                    "dropped"
                };
                Deed::asked(format!("{name}, {what}"))
            }
            Call::LeaveEnded(session) => Deed::asked(format!("{} left ended", self.whose(session))),
            Call::TakeBack(session, _, text) => Deed::asked(format!(
                "your message to {}, taken back",
                self.whose(session)
            ))
            .with_text(text),
            Call::Ignore(path) => Deed::asked(format!("{} ignored", folder(path))),
            Call::Restore(path) => Deed::asked(format!("{} taken back", folder(path))),
            Call::Act(asked) => {
                let text = match &asked.what {
                    volee_proto::work::Change::Ask { words, .. } => words.as_str(),
                    _ => "",
                };
                // The start of an action: the agent it needs is launched next.
                let starts = matches!(asked.what, volee_proto::work::Change::Start { .. });
                Deed {
                    long: starts,
                    ..Deed::asked(format!(
                        "what you asked of the mission {}",
                        self.mission_called(&asked.mission)
                    ))
                }
                .with_text(text)
            }
            Call::Rename(asked) => Deed::asked(format!(
                "the new name of {}",
                self.mission_called(&asked.mission)
            )),
            Call::RenameLead(asked) => self.naming_of(&asked.session_id),
        })
    }
}

#[cfg(test)]
mod tests;
