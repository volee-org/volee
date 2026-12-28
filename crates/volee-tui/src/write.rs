//! Writing to an agent without opening its conversation (ADR 0051).
//!
//! What is being written lives here, one draft per agent, and not in the
//! window that shows it: whatever closes the window, the text stays. A draft
//! leaves only when the daemon says that it holds the message, and it is kept
//! in `drafts.json` meanwhile. A text sent again unchanged after no answer came
//! goes with the key of the first time, so that it is still one message.

use std::collections::BTreeMap;
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use volee_core::state::AgentState;
use volee_proto::act::Acted;
use volee_proto::letters::{Letter, LetterSent, LetterState};
use volee_proto::ui::{Snapshot, UiAgent};

use crate::act::{Call, Mode};
use crate::app::{App, Effect, Report};
use crate::can::Do;
use crate::theme;

/// The name of the file inside volee's state directory.
pub(crate) const FILE: &str = "drafts.json";

/// What is being written to one agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Draft {
    text: String,
    /// The key and the text of the last try, until the daemon answers it.
    #[serde(default)]
    tried: Option<(String, String)>,
}

/// What is being written, by session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Drafts(BTreeMap<String, Draft>);

/// What the file holds; nothing when it is missing or cannot be read.
pub(crate) fn load(path: &Path) -> Drafts {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Drafts::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!("{}: {error}", path.display());
        Drafts::default()
    })
}

/// Writes what changed from `before` to `after`, and leaves what another
/// window wrote. The file is the person's alone.
pub(crate) fn save(path: &Path, before: &Drafts, after: &Drafts) -> io::Result<()> {
    let mut all = load(path);
    for session in before.0.keys().chain(after.0.keys()) {
        let (old, new) = (before.0.get(session), after.0.get(session));
        if old == new {
            continue;
        }
        match new.filter(|draft| !draft.text.trim().is_empty()) {
            Some(draft) => all.0.insert(session.clone(), draft.clone()),
            None => all.0.remove(session),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let half = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&half)?;
    file.write_all(&serde_json::to_vec_pretty(&all)?)?;
    std::fs::rename(&half, path)
}

impl Drafts {
    pub(crate) fn text(&self, session: &str) -> &str {
        self.0.get(session).map_or("", |draft| &draft.text)
    }

    pub(crate) fn text_mut(&mut self, session: &str) -> &mut String {
        &mut self.0.entry(session.to_owned()).or_default().text
    }

    /// The key `session`'s text goes with: that of the last try when it is the
    /// same text, `fresh` otherwise.
    fn try_with(&mut self, session: &str, fresh: String) -> Option<(String, String)> {
        let draft = self.0.get_mut(session)?;
        if draft.text.trim().is_empty() {
            return None;
        }
        let tried = match draft.tried.take() {
            Some(tried) if tried.1 == draft.text => tried,
            _ => (fresh, draft.text.clone()),
        };
        draft.tried = Some(tried.clone());
        Some(tried)
    }

    /// The daemon answered for `key`. When it holds the message, its text goes,
    /// unless the person wrote on meanwhile.
    fn answered(&mut self, session: &str, key: &str, taken: bool) {
        let Some(draft) = self.0.get_mut(session) else {
            return;
        };
        let Some((_, text)) = draft.tried.take_if(|(tried, _)| tried == key) else {
            return;
        };
        if taken && draft.text == text {
            self.0.remove(session);
        }
    }

    /// Puts back a text that did not go, before what was written since.
    fn put_back(&mut self, session: &str, text: &str) {
        let now = self.text_mut(session);
        if now.trim().is_empty() {
            text.clone_into(now);
        } else if !now.contains(text) {
            *now = format!("{text}\n\n{now}");
        }
    }
}

/// What will happen to a message for `agent` sent now.
pub(crate) fn fate(snapshot: &Snapshot, agent: &UiAgent) -> &'static str {
    let asks = snapshot
        .decisions
        .iter()
        .any(|card| card.session_id == agent.session_id && !card.is_about_settings());
    if asks || matches!(agent.state, Some(AgentState::NeedsInput { .. })) {
        return "It asks something: volee keeps your message, and hands it over once that is \
                answered.";
    }
    if !agent.alive {
        return "It is stopped: volee starts it again, in the background, with your message.";
    }
    match agent.state {
        Some(AgentState::Working) => {
            "It works: it reads your message at its next step, without being interrupted."
        }
        Some(AgentState::Launching) | None => {
            "It is starting: volee keeps your message until it is ready."
        }
        _ => "It rests: your message starts a turn. What is typed at its own prompt stays there.",
    }
}

/// The color of what is known of a message.
pub(crate) fn color(letter: &Letter) -> Color {
    match letter.state {
        LetterState::Waiting | LetterState::Sent => theme::YELLOW.into(),
        LetterState::Arrived => theme::DIM.into(),
        LetterState::NotArrived => theme::RED.into(),
    }
}

/// How long an arrival is news.
const NEWS_MS: i64 = 10 * 60_000;

/// The last message to `agent`, while the person may wait to hear of it: until
/// it arrives, and a moment after.
pub(crate) fn news(agent: &UiAgent, now: i64) -> Option<&Letter> {
    agent.letter.as_ref().filter(|letter| {
        letter.state != LetterState::Arrived
            || letter.settled_at.is_some_and(|at| now - at < NEWS_MS)
    })
}

/// Whether `ctrl+r` gives the text of the last message back: volee still holds
/// it, or it did not arrive.
pub(crate) fn takeable(agent: &UiAgent) -> Option<&Letter> {
    agent.letter.as_ref().filter(|letter| {
        letter.from.is_none()
            && matches!(letter.state, LetterState::Waiting | LetterState::NotArrived)
    })
}

impl App {
    /// Whether the selected agent can be written to.
    pub(crate) fn can_write(&self, agent: &UiAgent) -> Result<(), String> {
        let closed = agent.mission.as_deref().is_some_and(|name| {
            let mut named = self.snapshot.missions.iter().filter(|m| m.name == name);
            named.clone().any(|m| m.closed_on.is_some()) && named.all(|m| m.closed_on.is_some())
        });
        if agent.preparation.is_some() {
            return Err(format!(
                "{} did not start yet: ↵ says why.",
                Self::name(agent)
            ));
        }
        if closed {
            return Err(format!(
                "The mission of {} is closed: volee does not start it again.",
                Self::name(agent)
            ));
        }
        Ok(())
    }

    /// Opens the window that writes to the agent on screen.
    pub(crate) fn open_write(&mut self) {
        if let Err(why) = self.can(Do::Write) {
            self.say(why);
            return;
        }
        let Some(agent) = self.acted_on() else {
            return;
        };
        let session = agent.session_id.clone();
        let back = Box::new(std::mem::take(&mut self.act.mode));
        self.act.mode = Mode::Write { session, back };
    }

    /// A key of the window, that is not one of any line of text; `None` for
    /// another.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn write_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let Mode::Write { session, .. } = &self.act.mode else {
            return None;
        };
        let session = session.clone();
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let another_line = (control && key.code == KeyCode::Char('j'))
            || (key.code == KeyCode::Enter
                && key
                    .modifiers
                    .intersects(KeyModifiers::SHIFT | KeyModifiers::ALT));
        if another_line {
            self.drafts.text_mut(&session).push('\n');
            return Some(None);
        }
        if control && key.code == KeyCode::Char('r') {
            let last = self.agent(&session).and_then(takeable).cloned();
            return Some(match last {
                Some(letter) if letter.state == LetterState::Waiting => Some(Effect::Call(
                    Call::TakeBack(session, letter.id, letter.text),
                )),
                Some(letter) => {
                    self.drafts.put_back(&session, &letter.text);
                    None
                }
                None => {
                    self.note = Some("No message of yours can be taken back.".to_owned());
                    None
                }
            });
        }
        None
    }

    /// Sends the draft of `session`, and closes its window. The draft stays
    /// until the daemon holds the message.
    pub(crate) fn send_letter(&mut self, session: String, back: Mode) -> Option<Effect> {
        if matches!(self.connection, crate::app::Connection::Offline(_)) {
            self.note = Some("The daemon does not answer: your text is kept.".to_owned());
            return None;
        }
        self.keys += 1;
        let fresh = format!("tui-{}-{}-{}", std::process::id(), self.now, self.keys);
        let (key, text) = self.drafts.try_with(&session, fresh)?;
        self.act.mode = back;
        self.act.busy = Some("handing the message to volee…");
        Some(Effect::Call(Call::Write(session, text, key)))
    }

    /// The message that starts again an agent whose turn was cut. The draft for it stays.
    pub(crate) fn tell_to_go_on(&mut self, session: &str) -> Option<Effect> {
        if matches!(self.connection, crate::app::Connection::Offline(_)) {
            self.note = Some("The daemon does not answer: nothing is sent.".to_owned());
            return None;
        }
        self.keys += 1;
        let key = format!("tui-{}-{}-{}", std::process::id(), self.now, self.keys);
        self.act.busy = Some("handing the message to volee…");
        let words = "You were interrupted. Go on with what I last told you.".to_owned();
        Some(Effect::Call(Call::Write(session.to_owned(), words, key)))
    }

    /// What the daemon said of the message `key` for `session`.
    pub(crate) fn letter_said(
        &mut self,
        session: &str,
        key: &str,
        said: Result<LetterSent, String>,
    ) {
        self.act.busy = None;
        let name = self
            .agent(session)
            .map_or_else(|| session.to_owned(), Self::name);
        let kept = "Your text is kept: w on the agent opens it again.".to_owned();
        let lines = match said {
            Ok(LetterSent {
                letter: Some(_), ..
            }) => {
                self.drafts.answered(session, key, true);
                self.mention(format!(
                    "volee has your message for {name}: the bottom line says when it arrives"
                ));
                return;
            }
            Ok(LetterSent { refused, .. }) => {
                self.drafts.answered(session, key, false);
                vec![refused.unwrap_or_default(), kept]
            }
            // It may hold it: the key stays with the text.
            Err(why) => vec![
                format!("volee did not say whether it has your message: {why}"),
                format!("{kept} Sent again as it is, it is still one message."),
            ],
        };
        self.hear(Report {
            title: format!("message to {name}"),
            lines,
        });
    }

    /// What came of taking a message back.
    pub(crate) fn letter_back(&mut self, session: &str, text: &str, acted: &Acted) {
        if acted.ok {
            self.drafts.put_back(session, text);
        }
        self.mention(acted.message.clone());
    }

    /// Gives the person their text back when a new snapshot says that it did
    /// not arrive.
    pub(crate) fn follow_letters(&mut self, next: &Snapshot) {
        // What was lost before this window opened is on the cards.
        if self.snapshot.updated_at.is_none() {
            return;
        }
        let lost: Vec<(String, String, Letter)> = next
            .agents
            .iter()
            .filter_map(|agent| {
                let letter = agent.letter.as_ref()?;
                let lost = letter.from.is_none() && letter.state == LetterState::NotArrived;
                let known = self.agent(&agent.session_id)?.letter.as_ref();
                let new = known.is_none_or(|old| {
                    old.id < letter.id || (old.id == letter.id && old.state != letter.state)
                });
                (lost && new).then(|| (agent.session_id.clone(), Self::name(agent), letter.clone()))
            })
            .collect();
        for (session, name, letter) in lost {
            self.drafts.put_back(&session, &letter.text);
            self.hear(Report {
                title: format!("message to {name}"),
                lines: vec![
                    format!("It did not arrive: {}", letter.why.unwrap_or_default()),
                    "Your text is kept: w on the agent opens it again.".to_owned(),
                ],
            });
        }
    }
}

#[cfg(test)]
mod tests;
