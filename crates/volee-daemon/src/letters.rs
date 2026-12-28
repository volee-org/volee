//! Messages written in volee for an agent (ADR 0051), from the moment the
//! person sends one to the fact that proves it arrived, or did not.
//!
//! - A message is stored before anything else happens, and leaves `waiting`
//!   once, in the database, before a byte reaches the session. Whatever dies
//!   after that, nothing hands it over again.
//! - It is never typed. A running session gets it on its own socket, a stopped
//!   one is resumed with it ([`crate::actions::fix`]). Neither touches what the
//!   person is typing in that session: measured on Claude Code 2.1.358, a
//!   draft stays in the prompt while the message starts a turn.
//! - A session that asks something (a permission, a question, a dialog) gets
//!   nothing until it is answered.
//! - What the person ended is started again by a message of theirs only, and
//!   nothing by a message while its mission is being closed (ADR 0030).
//! - It arrived when Claude Code's `UserPromptSubmit` hook shows it, which
//!   fires at rest and in the middle of a turn, or when the transcript shows it
//!   in a turn. An agent that turns to work proves nothing.
//! - Who writes is read from the machine ([`crate::delegation::caller`]). An
//!   agent writes in its own name, and only to agents under it.
//!
//! Everything that decides is pure: [`step`], [`doubt`], [`may_write`].

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::{Notify, watch};
use volee_core::state::{AgentState, InputRequest};
use volee_proto::act::Acted;
use volee_proto::letters::{self, Letter, LetterRef, LetterSent, ListLetters, SendLetter};
use volee_proto::mission::{display_name, meant};
use volee_proto::ui::{Ended, Place, Snapshot, UiAgent};
use volee_store::{LetterState, NewJournalEntry, NewLetter, Store, StoreError, StoredLetter};

use crate::actions::Actions;
use crate::actions::fix::{self, Handed};
use crate::acts::{caller_of, now_ms};
use crate::delegation::{self, Caller};
use crate::error::DaemonError;
use crate::places;
use crate::server::Shared;
use crate::support::blocking;
use crate::transcript::Search;

/// A message that waited this long will not leave; one handed over this long
/// ago without a proof did not arrive.
const WAITS_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a session may be missing from the listing before volee says that
/// it is gone.
const MISSING_MS: i64 = 60_000;
/// How long after it was handed over a message may show no sign before volee
/// says so, or, when the session does not run, before it is lost.
const SIGN_MS: i64 = 60_000;
/// How long the hook is waited for before the transcript is read.
const HOOK_FIRST_MS: i64 = 3_000;
/// How often messages are looked at while one was just handed over, and
/// otherwise.
const SOON: Duration = Duration::from_secs(1);
const LATER: Duration = Duration::from_secs(10);

/// Who writes what volee itself says: no session has this id.
pub(crate) const VOLEE: &str = "volee";
/// Who writes a reminder of volee's, which holds nobody back: an agent may be
/// released without having read it, and none is started again for it.
pub(crate) const REMINDER: &str = "volee-reminder";

/// What proves that a message arrived.
const BY_HOOK: &str = "its prompt hook";
const BY_TRANSCRIPT: &str = "its transcript";

/// What to do with a message that waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Hand it over now.
    Hand,
    /// Keep it, and why.
    Hold(String),
    /// It cannot arrive, and why.
    GiveUp(String),
}

/// Whether the mission of `agent` was closed.
fn mission_closed(snapshot: &Snapshot, name: Option<&str>) -> bool {
    name.is_some_and(|name| {
        let mut called = snapshot.missions.iter().filter(|m| m.name == name);
        called.clone().any(|m| m.closed_on.is_some()) && called.all(|m| m.closed_on.is_some())
    })
}

/// What a session asks the person now, in words, when it asks something.
fn asks(snapshot: &Snapshot, agent: &UiAgent) -> Option<&'static str> {
    if let Some(AgentState::NeedsInput { request }) = &agent.state {
        return Some(match request {
            InputRequest::Permission { .. } => "it waits for your permission",
            InputRequest::Question => "it asks you a question",
            InputRequest::Dialog | InputRequest::Other { .. } => "a dialog is open in it",
        });
    }
    snapshot
        .decisions
        .iter()
        .any(|card| card.session_id == agent.session_id && !card.is_about_settings())
        .then_some("it asks you something")
}

/// What becomes of a message that waits, given everything volee sees now.
pub(crate) fn step(snapshot: &Snapshot, letter: &StoredLetter, now: i64) -> Step {
    if now - letter.created_at >= WAITS_MS {
        return Step::GiveUp(match &letter.why {
            Some(why) => format!("24 hours went by: {why}"),
            None => "24 hours went by".to_owned(),
        });
    }
    let Some(agent) = snapshot
        .agents
        .iter()
        .find(|a| a.session_id == letter.session_id)
    else {
        if snapshot.error.is_some() || snapshot.updated_at.is_none() {
            return Step::Hold("Claude Code does not list its sessions now".to_owned());
        }
        if now - letter.created_at < MISSING_MS {
            return Step::Hold("volee does not see its session now".to_owned());
        }
        return Step::GiveUp("volee no longer sees its session".to_owned());
    };
    // What waited while it was looked for: another message opens it again.
    let gone = |change: &volee_proto::tune::Change| {
        change.gone && !change.progress.open() && letter.created_at <= change.since
    };
    if agent.change.as_ref().is_some_and(gone) {
        return Step::GiveUp("you said that the agent is gone".to_owned());
    }
    if mission_closed(snapshot, agent.mission.as_deref()) {
        return Step::GiveUp("its mission is closed".to_owned());
    }
    // What Claude Code said before a daemon started, or while it does not
    // answer, may be over: a dialog may be open since.
    if snapshot.error.is_some() || snapshot.updated_at.is_none() {
        return Step::Hold("Claude Code does not list its sessions now".to_owned());
    }
    // Started again, there would be two of it (ADR 0063).
    if let Some(why) = volee_proto::mission::doubt_of(agent) {
        return Step::Hold(format!("{why}. Your message is kept until then"));
    }
    match &agent.ended {
        Some(Ended::WithItsMission) => {
            return Step::Hold("its mission is being closed".to_owned());
        }
        // A message of theirs opens it again.
        Some(Ended::ByThePerson) if letter.sender.is_some() => {
            return Step::Hold(
                "the person ended it, and it gets this once they open it again".to_owned(),
            );
        }
        // So does one of the agent that ended it.
        Some(Ended::ByAnAgent { session, name })
            if letter.sender.as_ref().is_some_and(|(id, _)| id != session) =>
        {
            return Step::Hold(format!(
                "{name} ended it, and it gets this once they or the person open it again"
            ));
        }
        // Its program quits: what it is handed now would go with it.
        Some(_) if agent.alive => return Step::Hold("it is being ended".to_owned()),
        _ => {}
    }
    if let Some(what) = asks(snapshot, agent) {
        return Step::Hold(format!("{what}, and gets your message once that is over"));
    }
    match agent.state {
        Some(AgentState::Launching) | None => Step::Hold("it is starting".to_owned()),
        _ => Step::Hand,
    }
}

/// What to say of a message handed over that nothing proved yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Doubt {
    /// Too early to say anything.
    None,
    /// Still unknown, and what to do about it.
    Say(&'static str),
    /// It did not arrive.
    Lost(&'static str),
}

/// What the silence after a message means.
pub(crate) fn doubt(snapshot: &Snapshot, letter: &StoredLetter, now: i64) -> Doubt {
    let since = now - letter.sent_at.unwrap_or(letter.created_at);
    if since >= WAITS_MS {
        return Doubt::Lost("24 hours went by without a sign of it in the session");
    }
    if since < SIGN_MS || snapshot.error.is_some() || snapshot.updated_at.is_none() {
        return Doubt::None;
    }
    let agent = snapshot
        .agents
        .iter()
        .find(|a| a.session_id == letter.session_id);
    match agent {
        // What a session had only queued went with its process.
        None => Doubt::Lost("its session ended before it read it"),
        Some(agent) if !agent.alive => Doubt::Lost("its session ended before it read it"),
        Some(agent) if matches!(agent.state, Some(AgentState::Idle | AgentState::Done)) => {
            Doubt::Say("it rests and shows no sign of it: look at its conversation")
        }
        Some(_) => Doubt::None,
    }
}

/// Who writes: the person, or an agent, by its session and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Writer {
    Person,
    Agent { session: String, name: String },
}

/// Whether `caller` may write `text` to `target`, and in whose name.
pub(crate) fn may_write(
    snapshot: &Snapshot,
    caller: &Caller,
    target: &UiAgent,
    text: &str,
) -> Result<Writer, String> {
    let id = match caller {
        Caller::Person => return Ok(Writer::Person),
        Caller::Unknown(doubt) => {
            return Err(format!(
                "refused: volee never signs a message as the person's without knowing, and \
                 cannot tell who writes: {doubt}"
            ));
        }
        Caller::Agent(id) => id,
    };
    let name = display_name(target);
    if *id == target.session_id {
        return Err("refused: that is you".to_owned());
    }
    if !delegation::above(snapshot, &target.session_id)
        .iter()
        .any(|a| a.session_id == *id)
    {
        let doubt = target.may_be.as_ref();
        let why = doubt.map_or_else(String::new, |launch| format!(": {}", launch.why()));
        return Err(format!(
            "refused: {name} is not under you{why}. The person writes to any agent from volee, an \
             agent only to those under it. Between running agents, use SendMessage"
        ));
    }
    let writer = snapshot.agents.iter().find(|a| a.session_id == *id);
    let from = writer.map_or_else(|| id.clone(), display_name);
    // Its name is in the first line of what the agent reads.
    if fix::signs_as_the_person(text) || fix::signs_as_the_person(&from) {
        return Err(
            "refused: these words sign the message as the person's, and you are not the person"
                .to_owned(),
        );
    }
    Ok(Writer::Agent {
        session: id.clone(),
        name: from,
    })
}

/// The agent `to` names: an agent, or a mission, which is its coordinator or,
/// without one, its only agent (ADR 0061).
pub(crate) fn addressee<'a>(snapshot: &'a Snapshot, to: &str) -> Result<&'a UiAgent, String> {
    let to = to.trim();
    let (mission, only) = match to.strip_prefix("mission:") {
        Some(name) => (name.trim(), true),
        None => (to, false),
    };
    // Whoever was told another name of it goes on with that one (ADR 0068).
    let said = mission;
    let meant = meant(&snapshot.missions, said);
    let known = meant.is_some();
    let mission = meant.map_or(said, |card| card.name.as_str());
    let coordinator = || {
        if mission_closed(snapshot, Some(mission)) {
            return Err(format!("the mission {said} is closed"));
        }
        let mut of_it = snapshot
            .agents
            .iter()
            .filter(|a| a.mission.as_deref() == Some(mission));
        if let Some(coordinator) = of_it.clone().find(|a| a.place == Place::Mission) {
            return Ok(coordinator);
        }
        // Without one, its only agent; those that were released are gone.
        let agents: Vec<&UiAgent> = of_it.clone().filter(|a| a.place == Place::Worker).collect();
        let at_work: Vec<&UiAgent> = agents.iter().filter(|a| a.alive).copied().collect();
        match (agents.as_slice(), at_work.as_slice()) {
            ([only], _) | (_, [only]) => Ok(only),
            ([], _) => Err(format!("the mission {said} has no agent volee can see")),
            _ => Err(format!(
                "the mission {said} has no coordinator, and several agents. Name one: {}",
                of_it
                    .by_ref()
                    .map(display_name)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    };
    if only {
        return if known {
            coordinator()
        } else {
            Err(format!("no mission is called {said}"))
        };
    }
    match crate::ui::session_named(to, snapshot) {
        Ok(session) => snapshot
            .agents
            .iter()
            .find(|a| a.session_id == session)
            .ok_or_else(|| format!("no listed session is named or numbered {to}")),
        Err(_) if known => coordinator(),
        Err(why) => Err(why),
    }
}

/// The message as the interface shows it.
pub(crate) fn view(stored: StoredLetter) -> Letter {
    Letter {
        id: stored.id,
        session_id: stored.session_id,
        to: stored.name,
        from: stored.sender.map(|(_, name)| name),
        text: stored.text,
        state: match stored.state {
            LetterState::Waiting => letters::LetterState::Waiting,
            LetterState::Sent => letters::LetterState::Sent,
            LetterState::Arrived => letters::LetterState::Arrived,
            LetterState::NotArrived => letters::LetterState::NotArrived,
        },
        created_at: stored.created_at,
        settled_at: stored.settled_at,
        via: stored.via,
        why: stored.why,
    }
}

/// Puts on each agent the newest message written to it in the last day.
pub(crate) fn show(store: &Store, agents: &mut [UiAgent], now: i64) {
    let newest = store
        .newest_letters(now - WAITS_MS)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the messages");
            Vec::new()
        });
    for stored in newest {
        if let Some(agent) = agents
            .iter_mut()
            .find(|a| a.session_id == stored.session_id)
        {
            agent.letter = Some(view(stored));
        }
    }
}

/// The messages, and who carries them.
pub(crate) struct Post {
    store: Mutex<Store>,
    actions: Arc<Actions>,
    ui: Arc<crate::ui::Ui>,
    /// Told when a message was written.
    knock: Notify,
    /// The sessions messages are being handed to.
    busy: Mutex<HashSet<String>>,
    /// How far the transcript was searched for each message with no proof.
    searches: Mutex<HashMap<i64, Search>>,
}

impl std::fmt::Debug for Post {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Post").finish_non_exhaustive()
    }
}

impl Post {
    pub(crate) fn open(
        database: &Path,
        actions: Arc<Actions>,
        ui: Arc<crate::ui::Ui>,
    ) -> Result<Self, StoreError> {
        Ok(Self {
            store: Mutex::new(Store::open(database)?),
            actions,
            ui,
            knock: Notify::new(),
            busy: Mutex::default(),
            searches: Mutex::default(),
        })
    }

    /// Leaves a message of volee's own, which goes as the others do: once.
    /// Whether it was not there yet.
    pub(crate) fn leave(&self, letter: NewLetter) -> Result<bool, String> {
        let at = letter.at;
        let new = NewLetter {
            nonce: self.actions.nonce(),
            ..letter
        };
        let kept = self.store().put_letter(&new).map_err(|e| e.to_string())?;
        if kept.nonce != new.nonce || kept.created_at != at {
            return Ok(false);
        }
        self.knock.notify_one();
        self.ui.look_again();
        Ok(true)
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says in the Journal how a message ended, without its words: the
    /// Journal is kept for ever.
    fn note(&self, letter: &StoredLetter, ok: bool, said: &str) {
        let from = letter
            .sender
            .as_ref()
            .map_or_else(String::new, |(_, name)| format!(" from {name}"));
        self.actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: "",
            branch: &letter.name,
            tip: "",
            kind: "message",
            ok,
            automatic: false,
            message: &format!("message to {}{from}: {said}", letter.name),
        });
        self.ui.look_again();
    }

    /// Says in the Journal what volee did by itself with an action of `mission`.
    pub(crate) fn note_action(&self, mission: &str, said: &str) {
        self.actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: "",
            branch: mission,
            tip: "",
            kind: "action",
            ok: true,
            automatic: true,
            message: said,
        });
    }

    fn lost(&self, letter: &StoredLetter, why: &str) -> Result<(), StoreError> {
        let session = &letter.session_id;
        if self
            .store()
            .letter_lost(letter.id, session, why, now_ms())?
        {
            self.note(letter, false, &format!("NOT arrived: {why}"));
        }
        Ok(())
    }

    /// Looks for the proof that a message arrived.
    fn prove(&self, letter: &StoredLetter, now: i64) -> Result<bool, StoreError> {
        let Some(sent_at) = letter.sent_at else {
            return Ok(false);
        };
        let via = if self
            .store()
            .prompt_seen(&letter.session_id, &letter.nonce, sent_at)?
        {
            BY_HOOK
        } else if now - sent_at >= HOOK_FIRST_MS
            && self.actions.transcript_took(
                self.searches
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .entry(letter.id)
                    .or_default(),
                &letter.session_id,
                &letter.nonce,
            )
        {
            BY_TRANSCRIPT
        } else {
            return Ok(false);
        };
        if self.store().letter_arrived(letter.id, via, now)? {
            self.note(letter, true, &format!("arrived ({via})"));
        }
        Ok(true)
    }

    /// Hands one message over, if it still can be.
    fn carry(&self, letter: &StoredLetter) -> Result<Carried, StoreError> {
        // Looked at right before: the messages before this one took time, and its
        // agent may have gone on in another session with it (ADR 0063).
        let Some(letter) = &self
            .store()
            .letter(letter.id)?
            .filter(|now| now.state == LetterState::Waiting && now.session_id == letter.session_id)
        else {
            return Ok(Carried::Next);
        };
        let Some(snapshot) = self.ui.with_roles() else {
            return Ok(Carried::Later);
        };
        match step(&snapshot, letter, now_ms()) {
            Step::Hand => {}
            Step::Hold(why) => {
                if self.store().explain_letter(letter.id, None, Some(&why))? {
                    self.ui.look_again();
                }
                return Ok(Carried::Held(why));
            }
            Step::GiveUp(why) => {
                self.lost(letter, &why)?;
                return Ok(Carried::Next);
            }
        }
        let Some(agent) = snapshot
            .agents
            .iter()
            .find(|a| a.session_id == letter.session_id)
        else {
            return Ok(Carried::Later);
        };
        // A client starts it, or ends it: what is read of it now will not hold.
        if self.actions.claimed(&letter.session_id) {
            return Ok(Carried::Later);
        }
        // Started again, it needs its place: another worker may have it.
        let launches = self.ui.launch_store();
        let mut subject = fix::Subject {
            session_id: agent.session_id.clone(),
            cwd: agent.cwd.clone(),
            pid: agent.pid,
            alive: agent.alive,
        };
        let is_reminder = letter.sender.as_ref().is_some_and(|(id, _)| id == REMINDER);
        // Nobody is started again to be reminded.
        if is_reminder && !self.actions.runs(&subject) {
            self.lost(letter, "its session is stopped")?;
            return Ok(Carried::Next);
        }
        let runs = || self.actions.runs(&subject);
        let taken = match places::take_back(&launches, &snapshot, &subject, runs) {
            Ok(taken) => taken,
            Err(why) => {
                self.lost(letter, &why)?;
                return Ok(Carried::Next);
            }
        };
        if let Some(folder) = &taken.folder {
            subject.cwd.clone_from(folder);
        }
        let taken = self.store().taken_for(letter.id)?;
        let taken = taken.map(|(one, others)| crate::questions::feedback::taken_text(&one, others));
        let text = words_of(&snapshot, letter, taken.as_deref());
        let mut failed = None;
        // The mark first: a daemon that dies after it hands nothing twice.
        let handed = self.actions.hand(&subject, (&text, !is_reminder), || {
            let session = &letter.session_id;
            match self.store().claim_letter(letter.id, session, now_ms()) {
                Ok(mine) => mine,
                Err(error) => {
                    failed = Some(error);
                    false
                }
            }
        });
        if matches!(handed, None | Some(Handed::Nothing(_))) {
            taken.give_back(&launches);
        }
        if let Some(error) = failed {
            return Err(error);
        }
        let said = |via: Option<&str>, why: Option<&str>| {
            let changed = self.store().explain_letter(letter.id, via, why);
            self.ui.look_again();
            changed
        };
        match handed {
            // Taken back, another hand's, or a client starts or ends the session:
            // looked at again later, after those before it.
            None => return Ok(Carried::Later),
            Some(Handed::Written) => {
                said(Some("its socket"), None)?;
            }
            Some(Handed::Resumed) => {
                said(Some("its stopped session, resumed"), None)?;
            }
            Some(Handed::Unsure(why)) => {
                said(None, Some(&why))?;
            }
            Some(Handed::Nothing(why)) => self.lost(letter, &why)?,
        }
        Ok(Carried::Next)
    }

    /// Says why a message waits.
    fn waits(&self, letter: &StoredLetter, why: &str) {
        match self.store().explain_letter(letter.id, None, Some(why)) {
            Ok(true) => self.ui.look_again(),
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "cannot say why a message waits"),
        }
    }

    /// Looks at every message that may still move. Whether one was handed over
    /// so lately that its proof is about to come.
    fn round(self: &Arc<Self>) -> Result<bool, StoreError> {
        let Some(snapshot) = self.ui.with_roles() else {
            return Ok(true);
        };
        let now = now_ms();
        let open = self.store().open_letters(now - WAITS_MS)?;
        self.searches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|id, _| open.iter().any(|letter| letter.id == *id));
        let mut soon = false;
        let mut waiting: BTreeMap<String, Vec<StoredLetter>> = BTreeMap::new();
        for letter in open {
            if letter.state == LetterState::Waiting {
                soon = true;
                waiting
                    .entry(letter.session_id.clone())
                    .or_default()
                    .push(letter);
                continue;
            }
            if self.prove(&letter, now)? {
                continue;
            }
            soon |= letter.sent_at.is_some_and(|at| now - at < SIGN_MS);
            if letter.state != LetterState::Sent {
                continue;
            }
            match doubt(&snapshot, &letter, now) {
                Doubt::None => {}
                Doubt::Say(why) => {
                    if self.store().explain_letter(letter.id, None, Some(why))? {
                        self.ui.look_again();
                    }
                }
                Doubt::Lost(why) => self.lost(&letter, why)?,
            }
        }
        for (session, letters) in waiting {
            let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
            if !busy.insert(session.clone()) {
                continue;
            }
            drop(busy);
            // A resume takes seconds: the other sessions do not wait for it.
            let post = Arc::clone(self);
            std::thread::spawn(move || {
                let mut letters = letters.iter();
                while let Some(letter) = letters.next() {
                    match post.carry(letter) {
                        Ok(Carried::Next) => {}
                        Ok(Carried::Later) => break,
                        // Those behind it wait for the same reason.
                        Ok(Carried::Held(why)) => {
                            for behind in letters.by_ref() {
                                post.waits(behind, &why);
                            }
                        }
                        Err(error) => {
                            tracing::warn!(%error, "a message stays where it is");
                            break;
                        }
                    }
                }
                post.busy
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&session);
            });
        }
        Ok(soon)
    }
}

/// The text the agent reads, which says who writes to it.
fn words_of(snapshot: &Snapshot, letter: &StoredLetter, note: Option<&str>) -> String {
    let (session, name) = match &letter.sender {
        None => {
            return match note {
                Some(note) => fix::noted_text(&letter.text, note, &letter.nonce),
                None => fix::message_text(&letter.text, &letter.nonce),
            };
        }
        Some((session, _)) if session == VOLEE || session == REMINDER => {
            return fix::volee_text(&letter.text, &letter.nonce);
        }
        Some(sender) => sender,
    };
    let place = snapshot.agents.iter().find(|a| a.session_id == *session);
    let role = place.map_or("agent", |a| match a.place {
        Place::Lead => "lead",
        Place::Mission => "coordinator",
        Place::Worker => "worker",
        Place::Own => "agent",
    });
    let from = format!("the {role} \"{name}\"");
    fix::agent_text(&from, &letter.text, &letter.nonce)
}

/// What became of one message that was to be handed over. Those of a session
/// go in order.
enum Carried {
    /// It is settled: the one after it may go.
    Next,
    /// It waits, with those after it, and why.
    Held(String),
    /// Looked at again soon, with those after it.
    Later,
}

/// Carries the messages until told to stop.
pub(crate) async fn watch(post: Arc<Post>, mut stop: watch::Receiver<bool>) {
    let mut snapshots = post.ui.snapshots();
    loop {
        if *stop.borrow() {
            return;
        }
        snapshots.borrow_and_update();
        let working = Arc::clone(&post);
        let soon = match blocking(move || working.round()).await {
            Ok(Ok(soon)) => soon,
            Ok(Err(error)) => {
                tracing::warn!(%error, "cannot look at the messages, will retry");
                false
            }
            Err(error) => {
                tracing::warn!(%error, "cannot look at the messages, will retry");
                false
            }
        };
        tokio::select! {
            () = post.knock.notified() => {}
            changed = snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(if soon { SOON } else { LATER }) => {}
            _ = stop.changed() => return,
        }
    }
}

fn post(shared: &Shared) -> Result<Arc<Post>, DaemonError> {
    shared
        .services
        .get()
        .and_then(|services| services.post.clone())
        .ok_or_else(|| DaemonError::Unavailable("this daemon carries no messages".to_owned()))
}

fn stored<T>(result: Result<T, StoreError>) -> Result<T, DaemonError> {
    result.map_err(|error| DaemonError::Unavailable(format!("cannot keep the message: {error}")))
}

/// The words as they are kept: without the control characters a terminal
/// would act on, but line ends and tabs. The two other marks of Unicode that end
/// a line become one: a quote would lose its mark on the line after.
pub(crate) fn cleaned(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace(['\u{2028}', '\u{2029}'], "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Why no message can reach `agent`, whoever writes it.
async fn unreachable(
    post: &Arc<Post>,
    snapshot: &Arc<Snapshot>,
    agent: &UiAgent,
    name: &str,
) -> Result<Option<String>, DaemonError> {
    if let Some(view) = &agent.preparation {
        let why = crate::prepare::cards::unstarted(view, name);
        return Ok(Some(format!("{name} {why}")));
    }
    if mission_closed(snapshot, agent.mission.as_deref()) {
        return Ok(Some(format!(
            "the mission of {name} is closed: volee does not start it again. Open its \
             conversation to go on with it"
        )));
    }
    if agent.alive {
        return Ok(None);
    }
    let (launches, session) = (post.ui.launch_store(), agent.session_id.clone());
    let now = Arc::clone(snapshot);
    let why = blocking(move || places::why_not(&launches, &now, &session)).await?;
    if why.is_none() && !agent.cwd.is_dir() {
        return Ok(Some(format!(
            "{name} is stopped, and its directory {} no longer exists: it cannot be started again",
            agent.cwd.display()
        )));
    }
    Ok(why)
}

/// The message of the person that answers what `session` asked, for the store to
/// write with the end of what it answers; or why it cannot reach its agent.
pub(crate) async fn answer_to(
    shared: &Arc<Shared>,
    snapshot: &Arc<Snapshot>,
    session: &str,
    text: String,
) -> Result<Result<NewLetter, String>, DaemonError> {
    let post = post(shared)?;
    let ways = crate::follow::Ways::read(&post.store());
    let agent = match addressee(snapshot, ways.end(session)) {
        Ok(agent) => agent,
        Err(why) => return Ok(Err(why)),
    };
    let name = display_name(agent);
    if let Some(why) = unreachable(&post, snapshot, agent, &name).await? {
        return Ok(Err(why));
    }
    Ok(Ok(NewLetter {
        key: post.actions.nonce(),
        session_id: agent.session_id.clone(),
        name,
        sender: None,
        text,
        nonce: post.actions.nonce(),
        at: now_ms(),
    }))
}

/// Says that a message was stored: it is handed over, and shown.
pub(crate) fn knock(shared: &Shared) -> Result<(), DaemonError> {
    let post = post(shared)?;
    post.knock.notify_one();
    post.ui.look_again();
    Ok(())
}

/// `letters.send`.
pub(crate) async fn send(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SendLetter,
) -> Result<LetterSent, DaemonError> {
    let post = post(shared)?;
    let refused = |why: String| LetterSent {
        letter: None,
        refused: Some(why),
    };
    let text = cleaned(&params.text);
    if text.is_empty() {
        return Ok(refused("there is nothing to send".to_owned()));
    }
    let long = text.chars().count();
    if long > letters::MAX_LETTER {
        return Ok(refused(format!(
            "the message has {long} characters, and {} at most go: write it in a file and name it",
            letters::MAX_LETTER
        )));
    }
    let (caller, snapshot) = caller_of(shared, peer, params.by).await;
    // An interface may still show the session it was in before (ADR 0063).
    let ways = crate::follow::Ways::read(&post.store());
    let agent = match addressee(&snapshot, ways.end(&params.to)) {
        Ok(agent) => agent,
        Err(why) => return Ok(refused(why)),
    };
    let writer = match may_write(&snapshot, &caller, agent, &text) {
        Ok(writer) => writer,
        Err(why) => {
            tracing::warn!(?caller, "a message was refused");
            return Ok(refused(why));
        }
    };
    let name = display_name(agent);
    if let Some(why) = unreachable(&post, &snapshot, agent, &name).await? {
        return Ok(refused(why));
    }
    let key = if params.key.trim().is_empty() {
        post.actions.nonce()
    } else {
        params.key
    };
    let new = NewLetter {
        key,
        session_id: agent.session_id.clone(),
        name,
        sender: match writer {
            Writer::Person => None,
            Writer::Agent { session, name } => Some((session, name)),
        },
        text,
        nonce: post.actions.nonce(),
        at: now_ms(),
    };
    // The answer to a question it waits on speaks of nothing else.
    let free = new.sender.is_none() && !new.key.starts_with(crate::waits::CARD_PREFIX);
    let kept = {
        let post = Arc::clone(&post);
        let put = move || {
            let store = post.store();
            if free {
                store.put_letter_of_the_person(&new)
            } else {
                store.put_letter(&new)
            }
        };
        blocking(put).await?
    };
    let letter = stored(kept)?;
    post.knock.notify_one();
    post.ui.look_again();
    Ok(LetterSent {
        letter: Some(view(letter)),
        refused: None,
    })
}

/// `letters.list`.
pub(crate) async fn list(
    shared: &Arc<Shared>,
    params: ListLetters,
) -> Result<Vec<Letter>, DaemonError> {
    let post = post(shared)?;
    let found = blocking(move || {
        let store = post.store();
        match params.id {
            Some(id) => store.letter(id).map(|found| found.into_iter().collect()),
            None => store.letters(
                params.session_id.as_deref(),
                params.limit.unwrap_or(50).min(1000),
            ),
        }
    })
    .await?;
    Ok(stored(found)?.into_iter().map(view).collect())
}

/// `letters.take_back`: only who wrote it, and only while volee holds it.
pub(crate) async fn take_back(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LetterRef,
) -> Result<Acted, DaemonError> {
    let post = post(shared)?;
    let caller = caller_of(shared, peer, params.by).await.0;
    let said = |ok, message: String| Acted { ok, message };
    let done = blocking(move || -> Result<Acted, StoreError> {
        let store = post.store();
        let Some(letter) = store.letter(params.id)? else {
            return Ok(said(false, format!("there is no message {}", params.id)));
        };
        let own = match (&caller, &letter.sender) {
            (Caller::Person, _) => true,
            (Caller::Agent(id), Some((sender, _))) => id == sender,
            _ => false,
        };
        if !own {
            return Ok(said(
                false,
                "refused: only who wrote a message takes it back".to_owned(),
            ));
        }
        let taken = store.take_letter_back(params.id)?;
        drop(store);
        if !taken {
            return Ok(said(
                false,
                "too late: volee no longer holds this message".to_owned(),
            ));
        }
        post.note(&letter, true, "taken back before it left");
        Ok(said(
            true,
            format!(
                "The message to {} was taken back: it never left.",
                letter.name
            ),
        ))
    })
    .await?;
    stored(done)
}

#[cfg(test)]
mod tests;
