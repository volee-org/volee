//! The fresh lead, for real: the facts are read, `claude` is run, and what the
//! person asked is served when its moment comes (ADR 0080).
//!
//! The daemon looks at each lead every few seconds. A heavy one gets one quiet
//! line; a yes is written down ([`kept::Asked`]) and served by the same look, so
//! that a daemon that starts again finishes what the one before it began.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::watch;
use volee_core::practice::{self, HEAVY_SESSION, Part, Scope, Subject, Verdict as Stand};
use volee_mux::{exec, process};
use volee_proto::act::Acted;
use volee_proto::fresh::{Fresh, LeadParams, NoteParams, State};
use volee_proto::records::LaunchRecord;
use volee_proto::tune::{Busy, Temporary};
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_store::{LetterState, NewJournalEntry};

use super::count::{self, Count};
use super::handover::{self, Named, Paths};
use super::kept::{self, Asked, Lead, Making, Went};
use super::steps::{self, End, Hands, Plan, Stage};
use super::values::{ONLY_ON_A_YES, Values};
use super::when::{self, Facts, Moment, Notes, Refusal, Rest, Verdict};
use crate::actions::Actions;
use crate::actions::fix::PATIENCE;
use crate::acts::{caller_of, now_ms};
use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::follow::Via;
use crate::server::Shared;
use crate::support::blocking;
use crate::tune::change::{Answer, NotStarted, Row};
use crate::tune::claude;
use crate::tune::plan::{self, Ground};
use crate::ui::LaunchStore;

/// Between two looks at the leads.
const LOOK: Duration = Duration::from_secs(5);
/// Between two tries of a step nobody could see the end of.
const AGAIN_MS: i64 = 20_000;
/// How long a yes waits for its moment.
const YES_WAITS_MS: i64 = 30 * 60 * 1_000;
/// How long what failed stays on the line.
const SAID_MS: i64 = 10 * 60 * 1_000;
/// How often the handover of a lead in a terminal is written again.
const PREPARED_MS: i64 = 10 * 60 * 1_000;
/// How long a lead that was asked for its notes is given to write them before
/// its line says that it wrote none.
const NOTE_WAITS_MS: i64 = 5 * 60 * 1_000;
/// The kind of its entries in the Journal.
const KIND: &str = "fresh";
/// The longest note, and the size from which the notes take no more.
const NOTE_LIMIT: usize = 4_000;
const NOTES_LIMIT: u64 = 256 * 1024;
/// The option that names the brief of an agent, as volee writes it.
const BRIEF: &str = "--append-system-prompt-file";
/// Where `claude` answers a start.
const ANSWERS: &str = "fresh-answers";
/// How much of what the person wrote is kept beside a handover.
const SAID: usize = 200;

fn file(shared: &Shared) -> Result<PathBuf, DaemonError> {
    let notices = shared.services.get().and_then(|s| s.notices_file.as_ref());
    notices
        .map(|file| file.with_file_name(kept::FILE))
        .ok_or_else(|| DaemonError::Unavailable("this daemon replaces no lead".to_owned()))
}

/// A date as a person reads it.
fn date(at: i64) -> String {
    chrono::DateTime::from_timestamp_millis(at).map_or_else(
        || at.to_string(),
        |date| date.format("%Y-%m-%d %H:%M UTC").to_string(),
    )
}

/// What a look at a lead comes to.
enum Line {
    /// The steps ran: they wrote what became of it.
    Ran,
    /// What its line says now, if anything.
    Says(Option<State>),
}

/// A lead as the snapshot and the launches show it.
struct Seen<'a> {
    /// The id of its launch; its session for one volee did not launch.
    key: String,
    agent: &'a UiAgent,
    record: Option<&'a LaunchRecord>,
}

impl Seen<'_> {
    fn name(&self) -> String {
        let named = self.agent.name.clone().or(self.agent.session_name.clone());
        named.unwrap_or_else(|| claude::short(&self.agent.session_id).to_owned())
    }

    fn subject(&self) -> Subject {
        Subject::Agent(self.agent.session_id.clone())
    }
}

/// The leads of `snapshot`.
fn leads<'a>(snapshot: &'a Snapshot, launches: &'a [LaunchRecord]) -> Vec<Seen<'a>> {
    let lead = |agent: &&UiAgent| agent.place == Place::Lead;
    let seen = |agent: &'a UiAgent| {
        let of = |record: &&LaunchRecord| {
            record.kind == Place::Lead
                && Some(&record.id) == agent.launch.as_ref()
                && record.is_of(&agent.session_id)
        };
        let record = launches.iter().find(of);
        Seen {
            key: record.map_or_else(|| agent.session_id.clone(), |record| record.id.clone()),
            agent,
            record,
        }
    };
    snapshot.agents.iter().filter(lead).map(seen).collect()
}

pub(crate) struct Service {
    shared: Arc<Shared>,
    actions: Arc<Actions>,
    /// `fresh.json`.
    path: PathBuf,
    values: Values,
    program: String,
    /// The sessions this daemon holds for a replacement.
    held: Mutex<HashSet<String>>,
    /// The last hook of a fresh lead that was looked at for its reading.
    looked: Mutex<HashMap<String, i64>>,
}

/// Looks after the leads until `stop`.
pub(crate) async fn watch(
    shared: Arc<Shared>,
    path: PathBuf,
    actions: Arc<Actions>,
    mut stop: watch::Receiver<bool>,
) {
    let Some(ui) = shared.ui.get().cloned() else {
        return;
    };
    let mut snapshots = ui.snapshots();
    let service = Arc::new(Service {
        program: shared.settings.claude.command.clone(),
        values: Values::read(|name| std::env::var(name).ok()),
        shared,
        actions,
        path,
        held: Mutex::default(),
        looked: Mutex::default(),
    });
    loop {
        let round = Arc::clone(&service);
        if let Err(error) = blocking(move || round.round()).await {
            tracing::warn!(%error, "a look at the leads failed");
        }
        tokio::select! {
            changed = snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(LOOK) => {}
            _ = stop.changed() => return,
        }
        // Snapshots come in bursts: one look serves them all.
        tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(500)) => {}
            _ = stop.changed() => return,
        }
    }
}

impl Service {
    fn dir(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    fn snapshot(&self) -> Option<Arc<Snapshot>> {
        let snapshot = self.shared.ui.get()?.with_roles()?;
        // Before the first listing, nobody knows who runs.
        snapshot.updated_at.is_some().then_some(snapshot)
    }

    fn store(&self) -> Result<LaunchStore, String> {
        crate::ui::launch_store(&self.shared).map_err(|error| error.to_string())
    }

    fn journal(&self, session: &str, name: &str, ok: bool, automatic: bool, message: &str) {
        self.actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: "",
            branch: name,
            tip: session,
            kind: KIND,
            ok,
            automatic,
            message,
        });
    }

    fn holds(&self, session: &str) -> bool {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.contains(session)
    }

    /// Holds `session`, or says who has it.
    fn hold(&self, session: &str) -> Result<(), String> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.contains(session) {
            return Ok(());
        }
        self.actions.claim_for_fresh(session)?;
        held.insert(session.to_owned());
        Ok(())
    }

    fn let_go(&self, session: &str) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.remove(session) {
            self.actions.fresh_is_over(session);
        }
    }

    fn round(&self) {
        let (Some(snapshot), Ok(store)) = (self.snapshot(), self.store()) else {
            return;
        };
        let Ok(launches) = store.open() else {
            return;
        };
        let all = match kept::read(&self.path) {
            Ok(all) => all,
            Err(error) => {
                // Nothing is replaced while what was begun cannot be read.
                tracing::warn!(error, "the file of the fresh leads cannot be read");
                return;
            }
        };
        let seen = leads(&snapshot, &launches);
        for lead in &seen {
            let was = all.leads.get(&lead.key).cloned().unwrap_or_default();
            self.look(&snapshot, &store, lead, was);
        }
        // A lead between two conversations may be seen in neither for a moment.
        for (key, was) in &all.leads {
            if seen.iter().all(|lead| lead.key != *key)
                && let Some(making) = &was.making
            {
                self.go_on_making(key, making);
            }
        }
    }

    /// One lead: what was begun is finished, then it is judged.
    fn look(&self, snapshot: &Snapshot, store: &LaunchStore, lead: &Seen<'_>, mut was: Lead) {
        let now = now_ms();
        let session = lead.agent.session_id.clone();
        if let Some(making) = &was.making {
            self.go_on_making(&lead.key, making);
            return;
        }
        // It was cleared in its terminal: its handover is handed to what follows.
        if let Some(handover) = was.prepared.clone()
            && !was.session.is_empty()
            && was.session != session
        {
            let text = handover::brief_line(&handover).trim().to_owned();
            crate::asides::put(
                &self.dir().join(crate::asides::FILE),
                crate::asides::Aside {
                    session: session.clone(),
                    text,
                    at: now,
                    about: Some(KIND.to_owned()),
                },
            );
            was.prepared = None;
        }
        let stand = self.stand(lead);
        // The snapshot is of before the move: the next one is judged.
        if was.went.as_ref().is_some_and(|went| went.from == session) {
            return;
        }
        let shown = if let Some(went) = was.went.clone().filter(|went| went.into == session) {
            self.look_at_fresh(snapshot, store, lead, &mut was, went)
        } else {
            was.went = None;
            self.judge(snapshot, store, lead, &mut was, stand)
        };
        let Line::Says(shown) = shown else {
            // The steps ran: they wrote what became of it.
            return;
        };
        let since = |state: &State| match &was.shown {
            Some(old) if old.state == *state => old.since,
            _ => now,
        };
        let shown = shown.map(|state| Fresh {
            since: since(&state),
            state,
        });
        let (asked, went, prepared) = (was.asked, was.went.clone(), was.prepared.clone());
        let note_asked_at = was.note_asked_at;
        let written = kept::update(&self.path, |all| {
            let empty = shown.is_none() && asked.is_none() && went.is_none() && prepared.is_none();
            let known = all.leads.get(&lead.key);
            let noted = |lead: &Lead| lead.noted_at.is_some() || note_asked_at.is_some();
            if empty && !known.is_some_and(noted) && note_asked_at.is_none() {
                all.leads.remove(&lead.key);
                return Ok(());
            }
            let entry = all.leads.entry(lead.key.clone()).or_default();
            entry.session.clone_from(&session);
            entry.shown = shown;
            entry.asked = asked;
            entry.went = went;
            entry.prepared = prepared;
            entry.note_asked_at = note_asked_at;
            Ok(())
        });
        if let Err(error) = written {
            tracing::warn!(error, "what a lead shows was not written");
        }
    }

    /// What the person chose for this practice, for this lead.
    fn stand(&self, lead: &Seen<'_>) -> Stand {
        let Some(known) = practice::find(HEAVY_SESSION) else {
            return Stand::Nothing;
        };
        // Until a trial proved a fresh lead as good as the old one, it is an
        // advice under every position but "never".
        let part = if ONLY_ON_A_YES {
            Part::Advice
        } else {
            Part::Act
        };
        // A lead is in no project, and what is asked is about its conversation:
        // only what the person said for everything holds.
        let place = practice::Place {
            project: practice::Project::Everything,
            mission: None,
        };
        let stance = (self.shared.practice).stance(known, part, &place, Some(&lead.subject()));
        stance.verdict
    }

    /// A lead in its fresh conversation: whether it read its handover, and the
    /// key back when it was pressed.
    fn look_at_fresh(
        &self,
        snapshot: &Snapshot,
        store: &LaunchStore,
        lead: &Seen<'_>,
        was: &mut Lead,
        mut went: Went,
    ) -> Line {
        let now = now_ms();
        // A message stored for the earlier session right after the step goes on
        // with the lead: nothing stays behind (ADR 0063).
        if let Err(error) = store.with(volee_store::Store::carry_on) {
            tracing::warn!(error, "what waits for a fresh lead was not carried");
        }
        if went.read_at.is_none() {
            went.read_at = self.read_at(store, &went);
        }
        was.went = Some(went.clone());
        let fresh = State::Fresh {
            earlier: went.from.clone(),
            tokens: went.tokens,
            read: went.read_at.is_some(),
            gone: went.gone,
        };
        let Some(asked) = was.asked.filter(|asked| asked.back) else {
            was.asked = None;
            return Line::Says(Some(fresh));
        };
        if went.gone || now - asked.at > YES_WAITS_MS {
            was.asked = None;
            return Line::Says(Some(fresh));
        }
        let session = &lead.agent.session_id;
        if let Some(busy) = Busy::of(snapshot, lead.agent) {
            tracing::debug!(why = busy.why(), "the way back waits");
            return Line::Says(Some(State::Making));
        }
        if self.is_shown(session) != Some(false) {
            return Line::Says(Some(State::Making));
        }
        let listed = RealHands::listing(&self.program);
        if listed.is_ok_and(|rows| rows.iter().all(|row| row.session != went.from)) {
            went.gone = true;
            was.went = Some(went);
            was.asked = None;
            return Line::Says(was.went.as_ref().map(|went| State::Fresh {
                earlier: went.from.clone(),
                tokens: went.tokens,
                read: went.read_at.is_some(),
                gone: true,
            }));
        }
        let plan = Plan {
            session: session.clone(),
            name: lead.name(),
            launch: lead.key.clone(),
            folder: lead
                .record
                .map_or_else(|| lead.agent.cwd.clone(), |r| r.cwd.clone()),
            earlier: Some(went.from.clone()),
            record_options: went.options_before.clone(),
            handover: Paths::new(self.dir(), &lead.key).handover(now),
            at: now,
            ..Plan::default()
        };
        self.begin(&lead.key, plan);
        Line::Ran
    }

    /// When the fresh lead read its handover, once a hook shows it.
    fn read_at(&self, store: &LaunchStore, went: &Went) -> Option<i64> {
        let mut looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        let after = looked.get(&went.into).copied().unwrap_or(0);
        let (mut last, mut read) = (after, None);
        let scan = store.with(|store| {
            store.each_hook_event(&went.into, after, |event| {
                last = last.max(event.seq);
                let payload = serde_json::from_str::<Value>(&event.payload).unwrap_or_default();
                if read.is_none() && handover::is_read_of(&event.event, &payload, &went.handover) {
                    read = Some(event.received_at);
                }
            })
        });
        if scan.is_ok() {
            looked.insert(went.into.clone(), last);
        }
        read
    }

    /// Whether a terminal shows `session`; `None` when the system does not say.
    fn is_shown(&self, session: &str) -> Option<bool> {
        if !self.shared.views.of(session).is_empty() {
            return Some(true);
        }
        let commands = process::commands()?;
        Some(crate::tune::is_open(
            commands.values().map(String::as_str),
            session,
        ))
    }

    /// The facts of section 1, each read where it is kept.
    fn facts(
        &self,
        snapshot: &Snapshot,
        store: &LaunchStore,
        lead: &Seen<'_>,
        was: &Lead,
    ) -> Facts {
        let now = now_ms();
        let agent = lead.agent;
        let session = agent.session_id.as_str();
        let digest = store.digest(session);
        let rest = match Busy::of(snapshot, agent) {
            Some(Busy::Answer) => Rest::Asks,
            Some(Busy::Subagent | Busy::Turn) => Rest::Works,
            None => {
                // The hooks know a turn that starts before the list does.
                let ended = digest.ended.as_ref().map_or(0, |turn| turn.at);
                if digest.active.is_some_and(|(_, at)| at > ended) {
                    Rest::Works
                } else {
                    Rest::Rests
                }
            }
        };
        let ended = |id: &String| {
            let drone = agent.drones.iter().find(|drone| drone.id == *id);
            drone.is_some_and(|drone| drone.ended_at.is_some())
        };
        let tasks = digest.left_running().map(|ids| {
            let runs = ids.iter().filter(|id| !ended(id));
            runs.cloned().collect::<Vec<_>>()
        });
        let below = handover::under(snapshot, session);
        let asks = |one: &&&UiAgent| {
            let card = |card: &volee_proto::ui::DecisionCard| card.session_id == one.session_id;
            one.asks_above.as_ref().is_some_and(|asks| !asks.offer)
                || snapshot.decisions.iter().any(card)
        };
        let asked_by = below.iter().find(asks).map(|one| {
            let named = one.name.clone();
            named.unwrap_or_else(|| claude::short(&one.session_id).to_owned())
        });
        let tuned = crate::tune::kept::read(&self.dir().join(crate::tune::FILE));
        let letters = store
            .with(|store| store.open_letters(now))
            .unwrap_or_default();
        let mine = || letters.iter().filter(|letter| letter.session_id == session);
        let open = |state: LetterState| matches!(state, LetterState::Waiting | LetterState::Sent);
        let written = store.with(|store| store.letters(Some(session), 50));
        let last_letter = written.ok().and_then(|letters| {
            let persons = letters.iter().filter(|letter| letter.sender.is_none());
            persons.map(|letter| letter.created_at).max()
        });
        let notes = match handover::written_at(&Paths::new(self.dir(), &lead.key).notes()) {
            Ok(None) => Notes::Missing,
            Err(_) => Notes::Unreadable,
            Ok(Some(file)) => Notes::Written {
                file,
                hook: was.noted_at,
            },
        };
        let given = tuned.as_ref().ok().and_then(|kept| kept.given.get(session));
        let mode_moved = lead.record.and_then(|record| {
            let runs = plan::current(record, &digest.runs_with, given);
            plan::moved(record, &runs, given)
        });
        let temporary = crate::tune::temporary::of(session, digest.job_dir.as_deref());
        let facts = Facts {
            now,
            ours: lead.record.is_some(),
            background: agent.background,
            tokens: agent.context_tokens,
            window: agent.context_window.map(|window| window.tokens),
            model: agent.model.clone(),
            cache: agent.cache.map(|cache| cache.at(now)),
            answered_at: agent.cache.and_then(|cache| cache.last_answer_at),
            lifetime_ms: agent
                .cache
                .and_then(|cache| cache.lifetime_secs)
                .map(|s| i64::from(s) * 1_000),
            cold_at: agent.cache.and_then(|cache| cache.cold_at),
            rest,
            waits_in_words: agent.waits_for_person.is_some(),
            tasks,
            crons: (digest.weight.crons).map(|crons| u32::try_from(crons).unwrap_or(u32::MAX)),
            programs: Some(
                (crate::tune::ends_with(agent).into_iter())
                    .map(|ends| ends.what)
                    .collect(),
            ),
            asked_by,
            change_waits: tuned
                .as_ref()
                .is_ok_and(|kept| kept.changes.contains_key(session)),
            shown: None,
            view_open: !self.shared.views.of(session).is_empty(),
            draft: draft(self.dir(), session),
            letter_on_its_way: mine().any(|l| l.sender.is_none() && open(l.state)),
            prompted_at: digest.person_at,
            last_word_at: digest.person_at.max(last_letter),
            notes,
            in_flight: mine().any(|l| l.sender.is_some() && l.state == LetterState::Sent),
            claimed: self.actions.claimed(session) && !self.holds(session),
            mode_moved,
            temporary_known: !matches!(temporary, Temporary::Unknown) && tuned.is_ok(),
        };
        self.with_shown(facts, session)
    }

    /// `facts` with whether a terminal shows the lead, read last and only when it
    /// decides: the list of every program of the machine tells it, and it is asked
    /// only of a lead that nothing else holds back.
    fn with_shown(&self, mut facts: Facts, session: &str) -> Facts {
        if when::needs_shown(&facts, &self.values, self.values.quiet_on_a_yes_ms) {
            facts.shown = process::commands()
                .map(|all| crate::tune::is_open(all.values().map(String::as_str), session));
        }
        facts
    }

    /// A lead in the conversation it always had: heavy or not, and what the
    /// person asked of it.
    fn judge(
        &self,
        snapshot: &Snapshot,
        store: &LaunchStore,
        lead: &Seen<'_>,
        was: &mut Lead,
        stand: Stand,
    ) -> Line {
        let now = now_ms();
        let subject = lead.subject();
        let asked = was.asked.filter(|asked| !asked.back);
        was.asked = asked;
        let facts = self.facts(snapshot, store, lead, was);
        let verdict = when::judge(&facts, &self.values, self.values.quiet_on_a_yes_ms);
        let failed = |why: String| Line::Says(Some(State::Failed { why }));
        // What failed stays said for a while, unless something is asked again.
        let said = was.shown.as_ref().filter(|shown| {
            matches!(shown.state, State::Failed { .. }) && now - shown.since < SAID_MS
        });
        let keep = said.map(|shown| shown.state.clone());
        if let Some(line) = self.for_its_notes(lead, was, &facts, &verdict, stand, keep.clone()) {
            return line;
        }
        let (tokens, moment) = match verdict {
            Verdict::Unmeasured | Verdict::Light => {
                self.shared.practice.withdraw(HEAVY_SESSION, &subject);
                was.prepared = None;
                if asked.is_some() {
                    was.asked = None;
                    return failed("not replaced: its conversation is not heavy".to_owned());
                }
                return Line::Says(keep);
            }
            Verdict::Refused { tokens, why } => {
                self.shared.practice.withdraw(HEAVY_SESSION, &subject);
                if matches!(why, Refusal::Terminal | Refusal::NotOurs) {
                    was.asked = None;
                    if facts.background || stand == Stand::Nothing {
                        return Line::Says(keep);
                    }
                    return Line::Says(self.prepare(snapshot, lead, was, tokens, stand));
                }
                if asked.is_some_and(|asked| now - asked.at > YES_WAITS_MS) {
                    was.asked = None;
                    return failed(why.said(date));
                }
                if asked.is_some() && !why.passes() {
                    return Line::Says(Some(State::Refused {
                        why: why.said(date),
                    }));
                }
                if asked.is_some() {
                    return Line::Says(Some(State::Making));
                }
                if stand == Stand::Nothing || why.passes() {
                    return Line::Says(keep);
                }
                return Line::Says(keep.or(Some(State::Refused {
                    why: why.said(date),
                })));
            }
            Verdict::Now { tokens, moment } => (tokens, moment),
        };
        let by_itself = stand == Stand::Do && !ONLY_ON_A_YES && moment == Moment::Cold;
        if asked.is_none() && !by_itself {
            if stand == Stand::Nothing {
                return Line::Says(keep);
            }
            self.offer(lead, tokens, moment, false);
            let cold = moment == Moment::Cold;
            let note = false;
            return Line::Says(keep.or(Some(State::Ready { tokens, cold, note })));
        }
        self.shared.practice.withdraw(HEAVY_SESSION, &subject);
        let plan = match self.plan(store, lead) {
            Ok(plan) => plan,
            Err(why) => {
                was.asked = None;
                return failed(format!("not replaced: {why}"));
            }
        };
        if by_itself {
            let message = format!(
                "{} is heavy ({}): volee gives it a fresh conversation, as you chose",
                lead.name(),
                when::heavy_words(tokens, moment)
            );
            self.journal(&lead.agent.session_id, &lead.name(), true, true, &message);
        }
        self.begin(&lead.key, plan);
        Line::Ran
    }

    /// Says it as an advice: one key gives the lead a fresh conversation.
    /// A lead that only its notes hold back (ADR 0080, section 2). They are asked
    /// of it once, by a message of volee: on the person's yes, or by itself late
    /// in a rest when the person chose that volee looks after it; only while its
    /// cache is warm, and never when it is cold. `None`: the notes are not what
    /// holds it, and the rest of the judgement says its line.
    fn for_its_notes(
        &self,
        lead: &Seen<'_>,
        was: &mut Lead,
        facts: &Facts,
        verdict: &Verdict,
        stand: Stand,
        keep: Option<State>,
    ) -> Option<Line> {
        let size = when::only_notes(facts, &self.values, self.values.quiet_on_a_yes_ms)?;
        let now = facts.now;
        let heavy = matches!(verdict, Verdict::Refused { .. });
        let word = facts.last_word_at;
        let warm = when::is_warm(facts);
        let notes = Refusal::Notes(word).said(date);
        let cold = || {
            let cache = if facts.cache == Some(volee_proto::weight::CacheState::Cold) {
                "its cache is cold"
            } else {
                "volee cannot read whether its cache is warm"
            };
            format!(
                "{notes}. And {cache}: to ask it for them now would make it write its whole \
                 conversation again ({}). Write to it, and volee offers again after that turn",
                volee_proto::weight::tokens(size)
            )
        };
        if let Some(asked) = was.asked {
            if !heavy || now - asked.at > YES_WAITS_MS {
                return None;
            }
            self.shared
                .practice
                .withdraw(HEAVY_SESSION, &lead.subject());
            if let Some(at) = was.note_asked_at.filter(|at| *at >= asked.at) {
                if now - at < NOTE_WAITS_MS {
                    return Some(Line::Says(Some(State::Making)));
                }
                let why = format!(
                    "{notes}. volee asked it for them ({}), and it wrote none since",
                    date(at)
                );
                return Some(Line::Says(Some(State::Refused { why })));
            }
            if !warm {
                was.asked = None;
                return Some(Line::Says(Some(State::Failed { why: cold() })));
            }
            return Some(match self.ask_note(lead, was, size, true) {
                Ok(()) => Line::Says(Some(State::Making)),
                Err(why) => {
                    was.asked = None;
                    let why = format!("not replaced: {why}");
                    Line::Says(Some(State::Failed { why }))
                }
            });
        }
        if stand == Stand::Nothing {
            return None;
        }
        // By itself: once per rest, and only for what the person said since.
        let since = was
            .note_asked_at
            .is_none_or(|at| word.is_some_and(|word| at < word));
        if stand == Stand::Do && since && when::late_and_warm(facts, &self.values) {
            if let Err(error) = self.ask_note(lead, was, size, false) {
                tracing::warn!(error, "a lead was not asked for its notes");
            }
            return Some(Line::Says(keep));
        }
        if !heavy {
            return None;
        }
        if !warm {
            self.shared
                .practice
                .withdraw(HEAVY_SESSION, &lead.subject());
            return Some(Line::Says(keep.or(Some(State::Refused { why: cold() }))));
        }
        self.offer(lead, size, Moment::Warm, true);
        let ready = State::Ready {
            tokens: size,
            cold: false,
            note: true,
        };
        Some(Line::Says(keep.or(Some(ready))))
    }

    /// Asks `lead` for its notes: one message of volee, stored first and handed
    /// over once as the others are (ADR 0051). `yes`: the person asked for the
    /// fresh conversation.
    fn ask_note(
        &self,
        lead: &Seen<'_>,
        was: &mut Lead,
        size: u64,
        yes: bool,
    ) -> Result<(), String> {
        let services = self.shared.services.get();
        let post = services.and_then(|services| services.post.clone());
        let post = post.ok_or("messages to agents are unavailable")?;
        let now = now_ms();
        let volee = crate::reports::program();
        let why = if yes {
            "the person asked for a fresh conversation for you"
        } else {
            "your conversation has grown heavy, and may go on in a fresh one"
        };
        let text = format!(
            "From volee: {why}. It starts from your notes. Write now what the person decided \
             and each lasting rule they gave since your last note, in their words: `{volee} \
             note \"<what they decided>\"`, or `{volee} note \"nothing to keep\"`. Do nothing \
             else, and end your turn."
        );
        let from = crate::letters::VOLEE.to_owned();
        post.leave(volee_store::NewLetter {
            key: format!("fresh-note:{}:{now}", lead.key),
            session_id: lead.agent.session_id.clone(),
            name: lead.name(),
            sender: Some((from.clone(), from)),
            text,
            nonce: String::new(),
            at: now,
        })?;
        was.note_asked_at = Some(now);
        let message = format!(
            "{} is asked for its notes, {}: one turn at its size ({}), its cache warm",
            lead.name(),
            if yes {
                "on your yes"
            } else {
                "late in its rest"
            },
            volee_proto::weight::tokens(size)
        );
        self.journal(&lead.agent.session_id, &lead.name(), true, !yes, &message);
        Ok(())
    }

    fn offer(&self, lead: &Seen<'_>, tokens: u64, moment: Moment, note: bool) {
        let (path, key) = (self.path.clone(), lead.key.clone());
        let name = lead.name();
        let yes: Arc<dyn Fn() -> Result<String, String> + Send + Sync> = Arc::new(move || {
            let asked = Asked {
                at: now_ms(),
                back: false,
            };
            kept::lead(&path, &key, |lead| lead.asked = Some(asked))?;
            Ok("it gets a fresh conversation as soon as it rests".to_owned())
        });
        self.shared.practice.offer(crate::practice::Offer {
            practice: HEAVY_SESSION,
            part: Part::Advice,
            subject: lead.subject(),
            about: name,
            event: format!("fresh:{}", lead.agent.session_id),
            agent: Some(lead.agent.session_id.clone()),
            project: None,
            mission: None,
            projects: None,
            seen: when::heavy_words(tokens, moment),
            why: format!(
                "a fresh conversation starts from a handover volee writes and from its own \
                 notes; the earlier one stays readable and one key goes back to it{}",
                if note {
                    ". Its notes are older than your last word to it: on your yes volee asks \
                     it for them first, one more turn at this size"
                } else {
                    ""
                }
            ),
            cost: tokens,
            yes: Some(("give it a fresh conversation".to_owned(), yes)),
            always: Scope::All,
        });
    }

    /// A lead in a terminal of the person: its handover is written, and the
    /// advice says what to type there.
    fn prepare(
        &self,
        snapshot: &Snapshot,
        lead: &Seen<'_>,
        was: &mut Lead,
        tokens: u64,
        stand: Stand,
    ) -> Option<State> {
        let now = now_ms();
        let old = was.shown.as_ref().map_or(0, |shown| shown.since);
        let fresh = was.prepared.as_ref().is_some_and(|file| file.is_file());
        if !fresh || now - old > PREPARED_MS {
            let paths = Paths::new(self.dir(), &lead.key);
            let plan = Plan {
                session: lead.agent.session_id.clone(),
                launch: lead.key.clone(),
                handover: paths.handover(0),
                said: paths.said(0),
                ..Plan::default()
            };
            match self.write_handover(snapshot, &plan) {
                Ok(()) => was.prepared = Some(plan.handover),
                Err(error) => {
                    tracing::warn!(
                        error,
                        "the handover of a lead in a terminal was not written"
                    );
                    return None;
                }
            }
        }
        let why = format!(
            "it is heavy ({}): its handover is ready, type `/clear` in its terminal",
            volee_proto::weight::tokens(tokens)
        );
        if stand == Stand::Propose {
            self.shared.practice.offer(crate::practice::Offer {
                practice: HEAVY_SESSION,
                part: Part::Advice,
                subject: lead.subject(),
                about: lead.name(),
                event: format!("clear:{}", lead.agent.session_id),
                agent: Some(lead.agent.session_id.clone()),
                project: None,
                mission: None,
                projects: None,
                seen: when::heavy_words(tokens, Moment::Warm),
                why: "its handover is ready, type `/clear` in its terminal: volee cannot start \
                      a conversation there, and what follows is told where its handover is"
                    .to_owned(),
                cost: tokens,
                yes: None,
                always: Scope::All,
            });
        }
        Some(State::Refused { why })
    }

    /// How the fresh conversation of `lead` is started.
    fn plan(&self, store: &LaunchStore, lead: &Seen<'_>) -> Result<Plan, String> {
        let now = now_ms();
        let record = lead.record.ok_or("volee did not start it")?;
        let session = &lead.agent.session_id;
        let digest = store.digest(session);
        let tuned = crate::tune::kept::read(&self.dir().join(crate::tune::FILE))?;
        let given = tuned.given.get(session);
        let runs = plan::current(record, &digest.runs_with, given);
        let now_given = plan::granted(record, &runs, given);
        let own = format!("{}-{}.json", record.name, record.id);
        let settings = self.dir().join("briefs").join(own);
        let ground = Ground {
            main_checkout: None,
            settings: settings.is_file().then_some(settings),
            job_dir: digest.job_dir.clone(),
        };
        let tuned = plan::plan(lead.agent, record, &ground, &now_given, &now_given)?;
        let paths = Paths::new(self.dir(), &lead.key);
        let brief = paths.brief(now);
        let with = |options: &[String]| {
            let mut options = options.to_vec();
            let at = options.iter().position(|word| word == BRIEF);
            match at.and_then(|at| options.get_mut(at + 1)) {
                Some(value) => *value = brief.display().to_string(),
                None => options.extend([BRIEF.to_owned(), brief.display().to_string()]),
            }
            options
        };
        Ok(Plan {
            session: session.clone(),
            name: tuned.renamed.clone().unwrap_or_else(|| tuned.name.clone()),
            launch: record.id.clone(),
            folder: tuned.folder.clone(),
            earlier: None,
            options: with(&tuned.with),
            record_options: with(&record.options),
            options_before: record.options.clone(),
            handover: paths.handover(now),
            said: paths.said(now),
            brief,
            at: now,
            ..Plan::default()
        })
    }

    /// Holds the session and makes the steps from the first.
    fn begin(&self, key: &str, plan: Plan) {
        if let Err(why) = self.hold(&plan.session) {
            let why = format!("not replaced: {why}");
            self.ended(key, &plan, &End::Untouched(why));
            return;
        }
        let making = Making {
            stage: Stage::Held,
            plan,
            tried_at: now_ms(),
        };
        let noted = kept::lead(&self.path, key, |lead| lead.making = Some(making.clone()));
        if let Err(why) = noted {
            self.let_go(&making.plan.session);
            tracing::warn!(why, "a replacement was not written down, and not begun");
            return;
        }
        self.make(key, making);
    }

    /// Takes up what was begun, by this daemon or by the one before it.
    fn go_on_making(&self, key: &str, making: &Making) {
        if now_ms() - making.tried_at < AGAIN_MS {
            return;
        }
        // The daemon before this one held them: this one holds them again.
        let both = [Some(&making.plan.session), making.plan.into.as_ref()];
        for session in both.into_iter().flatten() {
            if self.hold(session).is_err() {
                return;
            }
        }
        self.make(key, making.clone());
    }

    fn make(&self, key: &str, making: Making) {
        let hands = RealHands { service: self };
        let Making {
            stage, mut plan, ..
        } = making;
        let (path, lead) = (self.path.clone(), key.to_owned());
        let mut note = |stage: Stage, plan: &Plan| {
            let making = Making {
                stage,
                plan: plan.clone(),
                tried_at: now_ms(),
            };
            kept::lead(&path, &lead, |lead| lead.making = Some(making))
        };
        let end = steps::make(&hands, &mut plan, stage, &mut note);
        self.ended(key, &plan, &end);
    }

    /// Writes what became of it, says it, and lets go.
    fn ended(&self, key: &str, plan: &Plan, end: &End) {
        let now = now_ms();
        let name = plan.name.as_str();
        let back = plan.earlier.is_some();
        let sessions = [
            Some(&plan.session),
            plan.into.as_ref(),
            plan.earlier.as_ref(),
        ];
        let let_go = || {
            for session in sessions.iter().flatten() {
                self.let_go(session);
            }
        };
        let written = match end {
            End::NotYet(why) => {
                tracing::warn!(why, name, "a replacement waits for what nobody can see yet");
                kept::lead(&self.path, key, |lead| {
                    if let Some(making) = &mut lead.making {
                        making.tried_at = now;
                    }
                    lead.shown = Some(Fresh {
                        state: State::Making,
                        since: now,
                    });
                })
            }
            End::Done { into, temporary } => {
                let said = if back {
                    format!(
                        "{name} goes on in its earlier conversation again; the fresh one ({}) is \
                         stopped and stays readable",
                        claude::short(&plan.session)
                    )
                } else {
                    format!(
                        "{name} goes on in a fresh conversation; its earlier one ({}) is stopped \
                         and stays readable, and `{} fresh {} --back` goes back to it",
                        claude::short(&plan.session),
                        crate::reports::program(),
                        volee_mux::shell::quote(name)
                    )
                };
                self.journal(into, name, true, false, &said);
                if let Some((before, after)) = temporary {
                    let count =
                        |n: &Option<usize>| n.map_or("unknown".to_owned(), |n| n.to_string());
                    let lost = format!(
                        "the temporary files of the conversation {name} left: {} before, {} after",
                        count(before),
                        count(after)
                    );
                    self.journal(&plan.session, name, false, false, &lost);
                }
                let tokens = (self.snapshot()).and_then(|s| {
                    s.agents
                        .iter()
                        .find(|a| a.session_id == plan.session)?
                        .context_tokens
                });
                let went = (!back).then(|| Went {
                    from: plan.session.clone(),
                    into: into.clone(),
                    at: now,
                    handover: plan.handover.clone(),
                    tokens,
                    options_before: plan.options_before.clone(),
                    // It is in the brief it starts with.
                    read_at: Some(now),
                    gone: false,
                });
                kept::lead(&self.path, key, |lead| {
                    lead.asked = None;
                    lead.session.clone_from(into);
                    lead.making = None;
                    lead.went = went;
                    lead.shown = None;
                })
            }
            End::Untouched(why) | End::PutBack(why) => {
                self.journal(&plan.session, name, false, false, &format!("{name}: {why}"));
                kept::lead(&self.path, key, |lead| {
                    lead.making = None;
                    lead.asked = None;
                    let state = State::Failed { why: why.clone() };
                    lead.shown = Some(Fresh { state, since: now });
                })
            }
        };
        if let Err(error) = written {
            tracing::warn!(error, "what became of a replacement was not written");
        }
        if !matches!(end, End::NotYet(_)) {
            let_go();
        }
        crate::ui::launches_changed(&self.shared);
    }

    /// Writes the handover of `plan`, and for a fresh lead what the person wrote
    /// to it and its brief.
    fn write_handover(&self, snapshot: &Snapshot, plan: &Plan) -> Result<(), String> {
        let failed = |error: std::io::Error| error.to_string();
        let store = self.store()?;
        let paths = Paths::new(self.dir(), &plan.launch);
        let digest = store.digest(&plan.session);
        let temporary = crate::tune::temporary::of(&plan.session, digest.job_dir.as_deref());
        let volee = crate::reports::program();
        let named = Named {
            volee: &volee,
            notes: &paths.notes(),
            said: &plan.said,
            temporary: match &temporary {
                Temporary::Holds { count, folder } => Some((folder.as_path(), *count)),
                _ => None,
            },
            when: &date,
            now: now_ms(),
        };
        let journal = self.actions.journal(200);
        let text = handover::text(snapshot, &plan.session, &journal, &named);
        handover::write(&plan.handover, &text).map_err(failed)?;
        if plan.said.as_os_str().is_empty() {
            return Ok(());
        }
        handover::write(&plan.said, &Self::said(&store, &plan.session)?).map_err(failed)?;
        if plan.brief.as_os_str().is_empty() {
            return Ok(());
        }
        let launches = store.open()?;
        let record = launches.iter().find(|record| record.id == plan.launch);
        let options = record
            .map(|record| record.options.as_slice())
            .unwrap_or_default();
        let old = options.windows(2).find(|pair| pair[0] == BRIEF);
        let old = old.ok_or("its launch names no brief")?;
        let brief = std::fs::read_to_string(&old[1])
            .map_err(|error| format!("cannot read its brief {}: {error}", old[1]))?;
        // A lead that was replaced before has the line of that time: only one is kept.
        let brief = brief.split(handover::GOES_ON).next().unwrap_or_default();
        let brief = brief.trim_end().to_owned();
        // Its notes may be missing only on the way back, which writes no brief.
        let notes = std::fs::read_to_string(paths.notes()).unwrap_or_default();
        let brief = brief + &handover::brief_end(&plan.handover, &text, &paths.notes(), &notes);
        handover::write(&plan.brief, &brief).map_err(failed)
    }

    /// What the person wrote to `session`, from volee and in its terminal, the
    /// oldest first.
    fn said(store: &LaunchStore, session: &str) -> Result<String, String> {
        let mut all: Vec<(i64, String)> = Vec::new();
        let letters = store.with(|store| store.letters(Some(session), 500))?;
        let persons = letters.into_iter().filter(|letter| letter.sender.is_none());
        all.extend(persons.map(|letter| (letter.created_at, letter.text)));
        store.with(|store| {
            store.each_hook_event(session, 0, |event| {
                if event.event != "UserPromptSubmit" {
                    return;
                }
                let payload = serde_json::from_str::<Value>(&event.payload).unwrap_or_default();
                let Some(prompt) = payload.get("prompt").and_then(Value::as_str) else {
                    return;
                };
                // What volee relayed is in the letters; what agents and volee
                // wrote is not the person's.
                if crate::describe::request_text(prompt).is_some()
                    && crate::actions::fix::typed_by_the_person(prompt).is_none()
                {
                    all.push((event.received_at, prompt.to_owned()));
                }
            })
        })?;
        all.sort_by_key(|(at, _)| *at);
        let skip = all.len().saturating_sub(SAID);
        let mut text = String::from("# What the person wrote to this lead\n\n");
        for (at, words) in all.into_iter().skip(skip) {
            let _ = write!(text, "## {}\n{}\n\n", date(at), words.trim());
        }
        Ok(text)
    }
}

/// Whether a draft is kept for `session` in the interface; `None` when the file
/// cannot be read. Only the presence of its entry is read.
fn draft(dir: &Path, session: &str) -> Option<bool> {
    let text = match std::fs::read_to_string(dir.join("drafts.json")) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    let drafts = serde_json::from_str::<Value>(&text).ok()?;
    Some(drafts.get(session).is_some() || drafts.pointer("/drafts")?.get(session).is_some())
}

/// The hands of the steps: Claude Code, the stores and the claims.
struct RealHands<'a> {
    service: &'a Service,
}

impl RealHands<'_> {
    fn run(program: &str, args: &[&str]) -> Result<String, String> {
        let mut command = Command::new(program);
        command.args(args).current_dir("/");
        let output = exec::output(command, "", PATIENCE)?;
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(said);
        }
        let error = String::from_utf8_lossy(&output.stderr);
        Err(format!("{} {}", said.trim(), error.trim())
            .trim()
            .to_owned())
    }

    fn listing(program: &str) -> Result<Vec<Row>, String> {
        let said = Self::run(program, &["agents", "--json", "--all"])?;
        claude::rows(&said).ok_or_else(|| "Claude Code did not say which sessions run".to_owned())
    }

    /// Moves the role from `from` to `into`, and writes `options` on the launch.
    fn carry(
        &self,
        plan: &Plan,
        from: &str,
        into: &str,
        via: Via,
        options: &[String],
    ) -> Result<(), String> {
        let service = self.service;
        service.hold(into)?;
        let store = service.store()?;
        let dir = service.dir();
        let moved =
            store.with(|store| Ok(crate::follow::go_on(store, dir, from, into, via, now_ms())))?;
        moved?;
        if !options.is_empty() {
            store.with(|store| {
                crate::launches::change_all(store, |record| {
                    let mine = record.id == plan.launch && record.options != options;
                    if mine {
                        record.options = options.to_vec();
                    }
                    mine
                })
            })?;
        }
        crate::ui::launches_changed(&service.shared);
        Ok(())
    }
}

impl Hands for RealHands<'_> {
    fn count(&self, session: &str) -> Result<Count, String> {
        let store = self.service.store()?;
        let dir = self.service.dir();
        store.with(|store| Ok(count::read(store, dir, session)))?
    }

    fn temporary(&self, plan: &Plan) -> Option<usize> {
        let store = self.service.store().ok()?;
        let digest = store.digest(&plan.session);
        match crate::tune::temporary::of(&plan.session, digest.job_dir.as_deref()) {
            Temporary::Empty => Some(0),
            Temporary::Holds { count, .. } => Some(count),
            Temporary::Unknown => None,
        }
    }

    fn write(&self, plan: &Plan) -> Result<(), String> {
        let snapshot = self
            .service
            .snapshot()
            .ok_or("volee does not see the agents")?;
        self.service.write_handover(&snapshot, plan)
    }

    fn still(&self, plan: &Plan) -> Result<(), String> {
        let service = self.service;
        let snapshot = service.snapshot().ok_or("volee does not see the agents")?;
        let store = service.store()?;
        let launches = store.open()?;
        let seen = leads(&snapshot, &launches);
        let lead = seen
            .iter()
            .find(|lead| lead.agent.session_id == plan.session);
        let lead = lead.ok_or("not replaced: volee no longer sees it as a lead")?;
        if plan.earlier.is_some() {
            return match Busy::of(&snapshot, lead.agent) {
                Some(busy) => Err(format!("it did not go back: {}", busy.why())),
                None if service.is_shown(&plan.session) != Some(false) => {
                    Err("it did not go back: you have it open".to_owned())
                }
                None => Ok(()),
            };
        }
        let was = kept::read(&service.path)?;
        let was = was.leads.get(&lead.key).cloned().unwrap_or_default();
        let facts = service.facts(&snapshot, &store, lead, &was);
        match when::judge(&facts, &service.values, service.values.quiet_on_a_yes_ms) {
            Verdict::Now { .. } => Ok(()),
            Verdict::Refused { why, .. } => Err(why.said(date)),
            Verdict::Light | Verdict::Unmeasured => {
                Err("not replaced: its conversation is no longer heavy".to_owned())
            }
        }
    }

    fn listed(&self) -> Result<Vec<Row>, String> {
        Self::listing(&self.service.program)
    }

    fn answer_file(&self, plan: &Plan) -> PathBuf {
        let name = format!("{}-{}", plan.session, now_ms());
        self.service.dir().join(ANSWERS).join(name)
    }

    fn start(&self, plan: &Plan) -> Result<String, NotStarted> {
        let refused = |why: String| NotStarted::Refused(why);
        let file = plan.answer.as_deref();
        let file = file.ok_or_else(|| refused("its answer has no place".to_owned()))?;
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|error| refused(error.to_string()))?;
        }
        let program = &self.service.program;
        let mut command = Command::new(program);
        command.arg("--bg");
        match &plan.earlier {
            // The way back: Claude Code gives the options it saved.
            Some(earlier) => command.args(["--resume", earlier.as_str()]),
            // A fresh one: the options of its launch, and no conversation.
            None => command.args(&plan.options),
        };
        command.current_dir(&plan.folder);
        command.env(volee_proto::records::LAUNCH_VARIABLE, &plan.launch);
        let ended = claude::run_apart(command, file, PATIENCE)
            .map_err(|error| refused(format!("cannot run {program}: {error}")))?;
        let said = std::fs::read(file).unwrap_or_default();
        let said = String::from_utf8_lossy(&said);
        match (claude::started(&said), ended) {
            (Some(short), _) => Ok(short),
            (None, Some(status)) if !status.success() => Err(refused(said.trim().to_owned())),
            (None, Some(_)) => Err(NotStarted::NoAnswer(format!(
                "claude did not say what it started: {}",
                said.trim()
            ))),
            (None, None) => Err(NotStarted::NoAnswer(format!(
                "claude did not answer within {} s",
                PATIENCE.as_secs()
            ))),
        }
    }

    fn answered(&self, file: &Path) -> Answer {
        match std::fs::read(file) {
            Ok(said) => {
                let short = claude::started(&String::from_utf8_lossy(&said));
                short.map_or(Answer::Silent, Answer::Started)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Answer::NeverRan,
            Err(_) => Answer::Silent,
        }
    }

    fn works_there(&self, row: &Row, plan: &Plan) -> Option<bool> {
        let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
        Some(real(row.cwd.as_deref()?) == real(&plan.folder))
    }

    fn is_of_another(&self, session: &str, plan: &Plan) -> Result<bool, String> {
        let launches = self.service.store()?.open()?;
        let holds =
            |r: &LaunchRecord| r.id != plan.launch && r.session_id.as_deref() == Some(session);
        Ok(launches.iter().any(holds))
    }

    fn move_to(&self, plan: &Plan, into: &str) -> Result<(), String> {
        let via = if plan.earlier.is_some() {
            Via::Resume
        } else {
            Via::Fresh
        };
        self.carry(plan, &plan.session, into, via, &plan.record_options)?;
        if plan.earlier.is_some() {
            // The earlier conversation knows nothing of what happened since.
            let text = format!(
                "The person came back to this conversation after you went on in a fresh one for \
                 a while. What happened since is in the file {}: read it first, with the Read \
                 tool.",
                plan.handover.display()
            );
            crate::asides::put(
                &self.service.dir().join(crate::asides::FILE),
                crate::asides::Aside {
                    session: into.to_owned(),
                    text,
                    at: now_ms(),
                    about: Some(KIND.to_owned()),
                },
            );
        }
        Ok(())
    }

    fn move_back(&self, plan: &Plan, into: &str) -> Result<(), String> {
        self.carry(plan, into, &plan.session, Via::Resume, &plan.options_before)
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        // `claude stop`, and never `claude rm`: the conversation stays.
        Self::run(&self.service.program, &["stop", claude::short(session)]).map(|_| ())
    }

    fn pause(&self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}

/// Puts on the leads what their line says.
pub(crate) fn show(path: &Path, agents: &mut [UiAgent]) {
    let Ok(all) = kept::read(path) else {
        return;
    };
    for (key, lead) in &all.leads {
        let Some(shown) = &lead.shown else {
            continue;
        };
        let is = |agent: &&mut UiAgent| {
            agent.session_id == lead.session
                || agent.launch.as_deref() == Some(key.as_str()) && agent.place == Place::Lead
        };
        if let Some(agent) = agents.iter_mut().find(is) {
            agent.fresh = Some(Box::new(shown.clone()));
        }
    }
}

/// The lead `session` as the daemon knows it: its key and its name.
fn known(shared: &Shared, snapshot: &Snapshot, session: &str) -> Result<(String, String), String> {
    let store = crate::ui::launch_store(shared).map_err(|error| error.to_string())?;
    let launches = store.open()?;
    let seen = leads(snapshot, &launches);
    let lead = seen.iter().find(|lead| lead.agent.session_id == session);
    let lead = lead.ok_or("refused: this is not a lead that volee sees")?;
    Ok((lead.key.clone(), lead.name()))
}

fn acted(done: Result<String, String>) -> Acted {
    match done {
        Ok(message) => Acted { ok: true, message },
        Err(message) => Acted { ok: false, message },
    }
}

/// `fresh.replace` and `fresh.back`: the person's yes, written down for the
/// next look.
async fn ask(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LeadParams,
    back: bool,
) -> Result<Acted, DaemonError> {
    let path = file(shared)?;
    let (caller, snapshot) = caller_of(shared, peer, params.by).await;
    let shared = Arc::clone(shared);
    blocking(move || {
        let what = if back {
            "sends a lead back to its earlier conversation"
        } else {
            "gives a lead a fresh conversation"
        };
        acted((|| {
            person_only(&caller, what)?;
            let (key, name) = known(&shared, &snapshot, &params.session_id)?;
            let asked = Asked { at: now_ms(), back };
            let went = kept::lead(&path, &key, |lead| {
                let went = lead.went.as_ref().is_some_and(|went| !went.gone);
                if went == back {
                    lead.asked = Some(asked);
                }
                went
            })?;
            match (back, went) {
                (true, false) => Err(format!("{name} has no earlier conversation to go back to")),
                (false, true) => Err(format!("{name} already goes on in a fresh conversation")),
                (true, true) => Ok(format!(
                    "{name} goes back to its earlier conversation as soon as it rests"
                )),
                (false, false) => Ok(format!(
                    "{name} gets a fresh conversation as soon as every condition holds: its line \
                     says what it waits for"
                )),
            }
        })())
    })
    .await
}

/// `fresh.note`: a lead adds to its own notes. The words go in its file and
/// nowhere else.
async fn note(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: NoteParams,
) -> Result<Acted, DaemonError> {
    let path = file(shared)?;
    let (caller, snapshot) = caller_of(shared, peer, params.by).await;
    let shared = Arc::clone(shared);
    let actions = shared.services.get().and_then(|s| s.actions.clone());
    blocking(move || {
        acted((|| {
            let Caller::Agent(session) = &caller else {
                return Err(
                    "refused: only a lead writes its own notes, from its session".to_owned(),
                );
            };
            let (key, name) = known(&shared, &snapshot, session)?;
            let words = params.words.trim();
            if words.is_empty() {
                return Err("refused: a note says something, or \"nothing to keep\"".to_owned());
            }
            if words.len() > NOTE_LIMIT {
                return Err(format!(
                    "refused: a note is {NOTE_LIMIT} bytes at most, and this one is {}: keep \
                     what was decided, in fewer words",
                    words.len()
                ));
            }
            let dir = path.parent().unwrap_or(Path::new("."));
            let notes = Paths::new(dir, &key).notes();
            let size = std::fs::metadata(&notes).map_or(0, |meta| meta.len());
            if size > NOTES_LIMIT {
                return Err(format!(
                    "refused: your notes are {size} bytes, over the limit of {NOTES_LIMIT}: tell \
                     the person, who can shorten the file {}",
                    notes.display()
                ));
            }
            let now = now_ms();
            handover::note(&notes, words, &date(now)).map_err(|error| error.to_string())?;
            kept::lead(&path, &key, |lead| lead.noted_at = Some(now))?;
            if let Some(actions) = &actions {
                // That it wrote, and how much: never what.
                actions.note(&NewJournalEntry {
                    at: now,
                    repo: "",
                    branch: &name,
                    tip: session,
                    kind: KIND,
                    ok: true,
                    automatic: false,
                    message: &format!("{name} wrote a note of {} bytes", words.len()),
                });
            }
            Ok("noted".to_owned())
        })())
    })
    .await
}

/// The methods of [`volee_proto::fresh`].
pub(crate) async fn dispatch(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    method: &str,
    params: Value,
) -> Result<Value, volee_proto::rpc::RpcError> {
    use crate::handlers::{parse, respond};
    use volee_proto::fresh::{FreshBack, FreshNote, FreshReplace};
    use volee_proto::methods::Method;
    match method {
        FreshNote::NAME => respond(note(shared, peer, parse::<FreshNote>(params)?).await),
        FreshReplace::NAME => {
            respond(ask(shared, peer, parse::<FreshReplace>(params)?, false).await)
        }
        FreshBack::NAME => respond(ask(shared, peer, parse::<FreshBack>(params)?, true).await),
        other => Err(volee_proto::rpc::RpcError::new(
            volee_proto::rpc::METHOD_NOT_FOUND,
            format!("unknown method `{other}`"),
        )),
    }
}
