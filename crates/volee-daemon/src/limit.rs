//! The limit of the subscription (ADR 0094, point 6): how near it is, as the status line of
//! the agents volee starts says it, and what is next waits while it is near.
//!
//! What waits is only volee's own to give: the next action of a mission, the fresh agent
//! that would do it, and a launch that an agent asks for. Nobody at work is stopped, and
//! the launch of a person never waits: they are told. The rule is pure ([`state`]).

use std::sync::{Arc, Mutex, PoisonError};

use volee_core::practice::{Part, Place, Project, QUOTA_STOP, Subject, Verdict, find};
use volee_proto::act::Acted;
use volee_proto::limit::{HeldStart, Limit, Near, Seen, StartParams, StartSaid};
use volee_proto::methods::Empty;
use volee_proto::records::LaunchRecord;
use volee_proto::share::LetGo;
use volee_proto::ui::Snapshot;
use volee_proto::weight::QuotaState;
use volee_proto::work::{Asker, one_line};
use volee_store::Store;

use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::practice::Practices;
use crate::server::Shared;
use crate::support::blocking;

mod state;

use state::{Keep, Kept, Start, State, Why};

/// Under what name the store keeps the last reading.
const KEPT: &str = "limit";

/// What makes what waits go on, said wherever something waits.
pub(crate) const LET_GO: &str = "`volee usage --let-go` lets it go now";

/// The state of the daemon, and its lock.
#[derive(Debug)]
pub(crate) struct Service {
    state: Mutex<State>,
    reads: bool,
}

/// At what time a window starts again, for a person: `15:10`, with the day when it is not
/// within a day.
pub(crate) fn clock(at: i64, now: i64) -> String {
    use chrono::TimeZone as _;
    let form = if (at - now).abs() < 20 * 60 * 60 * 1000 {
        "%H:%M"
    } else {
        "%Y-%m-%d %H:%M"
    };
    let time = chrono::Local.timestamp_millis_opt(at).earliest();
    time.map_or_else(|| at.to_string(), |time| time.format(form).to_string())
}

/// `82 % of the 5 hours is used, near the limit; it starts again at 15:10`.
fn near_says(near: &Near, now: i64) -> String {
    let until = clock(near.until, now);
    if near.seen.starts_with(|c: char| c.is_ascii_digit()) {
        format!("{}, near the limit; it starts again at {until}", near.seen)
    } else {
        near.seen.clone()
    }
}

impl Service {
    /// What `config` says, and what was kept before the daemon started again.
    pub(crate) fn new(config: volee_config::Limit, store: Option<&Store>) -> Self {
        let account = volee_harness::status_line::account(|name| std::env::var_os(name));
        let kept = store.and_then(|store| store.kept(KEPT).ok().flatten());
        let kept: Kept = kept
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            state: Mutex::new(State::new(config.near, account, kept)),
            reads: config.read,
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // Plain values, never left half-written.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes what the status line of an agent said. Whether it changed what is near.
    fn seen(&self, seen: &Seen, now: i64) -> bool {
        let mut state = self.state();
        let before = state.crossing();
        state.seen(seen, now) && state.crossing() != before
    }

    /// Notes who is stopped by the limit in a picture that was just built, and says what
    /// it shows: nothing when the limit is unknown and nothing waits.
    pub(crate) fn look(&self, snapshot: &Snapshot, now: i64) -> Option<Box<Limit>> {
        let mut state = self.state();
        state.stopped(stopped(snapshot), now);
        let limit = state.view(now);
        let any = limit.read.is_some() || limit.near.is_some() || !limit.held.is_empty();
        any.then(|| Box::new(limit))
    }

    /// The limit as a person asks for it: when it is unknown, why.
    pub(crate) fn view(&self, now: i64) -> Limit {
        let mut limit = self.state().view(now);
        if limit.read.is_none() {
            let why = if self.reads {
                "no agent that volee started said it (subscribers only, after an answer)"
            } else {
                "`limit.read` is false in config.lua"
            };
            limit.unknown = Some(why.to_owned());
        }
        limit
    }

    /// Whether the keeper leaves the action `id` of `mission` where it is, and what the
    /// Journal says the first time. One the person started themselves never waits.
    pub(crate) fn holds(
        &self,
        practices: &Practices,
        snapshot: &Snapshot,
        mission: &LaunchRecord,
        id: u32,
        now: i64,
    ) -> (bool, Option<String>) {
        let action = mission.actions.iter().find(|action| action.id == id);
        let (Some(name), Some(action)) = (mission.mission.as_deref(), action) else {
            return (false, None);
        };
        if action.started_by.as_ref().is_some_and(Asker::is_person) {
            return (false, None);
        }
        let projects = match snapshot.missions.iter().find(|card| card.name == name) {
            Some(card) => crate::missions::finished::projects_of(card, snapshot),
            None => (Vec::new(), false),
        };
        let verdict = stance(practices, (&projects.0, projects.1), Some(name));
        let goal = one_line(&action.goal);
        let shown = HeldStart {
            mission: Some(name.to_owned()),
            action: Some(id),
            what: goal.clone(),
            ..HeldStart::default()
        };
        let mut state = self.state();
        match state.keep(Start::Action(name.to_owned(), id), verdict, shown, now) {
            Keep::Go => (false, None),
            Keep::Held => (true, None),
            Keep::New => {
                let why = waits_says(&mut state, now);
                let said = format!("its next action (#{id}, {goal}) waits: {why}");
                (true, Some(said))
            }
        }
    }

    /// Whether the launch `record`, which an agent asks for, waits: why, and whether it is
    /// said for the first time.
    fn holds_launch(
        &self,
        record: &LaunchRecord,
        verdict: Verdict,
        now: i64,
    ) -> Option<(String, bool)> {
        let shown = HeldStart {
            mission: record.mission.clone(),
            launch: Some(record.id.clone()),
            what: record.name.clone(),
            ..HeldStart::default()
        };
        let mut state = self.state();
        let keep = state.keep(Start::Launch(record.id.clone()), verdict, shown, now);
        (keep != Keep::Go).then(|| (waits_says(&mut state, now), keep == Keep::New))
    }

    /// What the person who launches now is told, when the limit is near.
    fn tells(&self, now: i64) -> Option<String> {
        let near = self.state().view(now).near?;
        Some(format!("{}. Yours never waits", near_says(&near, now)))
    }

    /// What went on since the last call, for the Journal.
    pub(crate) fn gone(&self, now: i64) -> Vec<(HeldStart, &'static str)> {
        let mut state = self.state();
        state.settle(now);
        let gone = state.gone().into_iter();
        // What the person lets go is written when they do.
        gone.filter(|(_, why)| *why != Why::Person)
            .map(|(held, why)| (held, why.says()))
            .collect()
    }

    /// What is near and nobody let go, for the advice: what names it, what it is, until
    /// when, and whether the person agreed to the pause already.
    pub(crate) fn near(&self, now: i64) -> Option<(String, String, String, bool)> {
        let mut state = self.state();
        state.settle(now);
        let one = state.crossing()?;
        let near = state.view(now).near?;
        let event = format!("{:?}:{}", one.cause, one.resets_at);
        let (seen, until) = (near_says(&near, now), clock(near.until, now));
        Some((event, seen, until, state.agreed()))
    }

    /// The yes of the person to the advice: what is next waits until the reset.
    pub(crate) fn say_yes(&self, now: i64) -> Result<String, String> {
        if !self.state().say_yes(now) {
            return Err("the limit is not near any more: nothing waits".to_owned());
        }
        Ok(format!(
            "what is next waits for the reset; nobody at work is stopped, and {LET_GO}"
        ))
    }

    pub(crate) fn set_near(&self, near: u8) {
        self.state().set_near(near);
    }

    /// Writes what stays over a restart, when it changed.
    pub(crate) fn keep(&self, store: &Store) {
        let Some(kept) = self.state().take_changed() else {
            return;
        };
        let text = serde_json::to_string(&kept).unwrap_or_default();
        if let Err(error) = store.keep(KEPT, &text) {
            tracing::warn!(%error, "what is known of the limit cannot be kept");
        }
    }
}

/// Why something waits and until when, as the Journal and whoever asked read it.
fn waits_says(state: &mut State, now: i64) -> String {
    match state.view(now).near {
        Some(near) => format!(
            "{}. It goes on after that, one at a time; {LET_GO}. Nobody at work is stopped",
            near_says(&near, now)
        ),
        None => format!("the limit was near, and what waited goes on one at a time; {LET_GO}"),
    }
}

/// Since when an agent is stopped by the limit and waits, the last of them: the one that
/// says the most of now.
fn stopped(snapshot: &Snapshot) -> Option<i64> {
    let agents = snapshot.agents.iter().filter(|agent| agent.alive);
    agents
        .filter_map(|agent| agent.quota)
        .filter(|quota| quota.state != QuotaState::Back)
        .map(|quota| quota.since)
        .max()
}

/// What the setting says of a start in `projects` and `mission`.
fn stance(
    practices: &Practices,
    (names, sure): (&[String], bool),
    mission: Option<&str>,
) -> Verdict {
    let Some(practice) = find(QUOTA_STOP) else {
        return Verdict::Nothing;
    };
    let project = if sure {
        Project::among(names)
    } else {
        Project::NotSure(names)
    };
    let place = Place { project, mission };
    practices
        .stance(practice, Part::Act, &place, Some(&Subject::Account))
        .verdict
}

/// `limit.seen`: said by the status line of an agent. Nobody waits for the answer.
pub(crate) fn seen(shared: &Shared, params: &Seen) -> Empty {
    if shared.limit.seen(params, shared.now())
        && let Some(ui) = shared.ui.get()
    {
        ui.look_again();
    }
    Empty {}
}

/// `limit.start`: whether the agent of a launch starts now. The launch of the person does,
/// whatever is used, and they are told.
pub(crate) async fn start(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: StartParams,
) -> Result<StartSaid, DaemonError> {
    let (caller, _) = crate::acts::caller_of(shared, peer, None).await;
    let store = crate::ui::launch_store(shared)?;
    let all = Arc::clone(shared);
    let said = blocking(move || {
        let launches = store.open()?;
        let record = launches.iter().find(|launch| launch.id == params.launch);
        let Some(record) = record.filter(|launch| launch.done_at.is_none()) else {
            return Err("it was given up, or its mission was closed".to_owned());
        };
        let now = all.now();
        let table = all.practice.table();
        let dirs = [record.cwd.clone()];
        let projects = crate::missions::above::projects(&table, &dirs, true);
        let of = (&*projects.names, projects.sure);
        let verdict = stance(&all.practice, of, record.mission.as_deref());
        // What waits already is asked about by the small program that waits for it, which
        // runs under nobody.
        let waits = all.limit.waits(&record.id);
        if caller == Caller::Person && !waits {
            let told = all.limit.tells(now).filter(|_| verdict != Verdict::Nothing);
            return Ok((StartSaid { waits: None, told }, None));
        }
        let held = all.limit.holds_launch(record, verdict, now);
        let first = held.as_ref().is_some_and(|(_, first)| *first);
        let note = held.as_ref().filter(|_| first).map(|(why, _)| {
            let of = record.mission.as_ref().unwrap_or(&record.name);
            (
                of.clone(),
                format!("the launch of {} waits: {why}", record.name),
            )
        });
        let waits = held.map(|(why, _)| why);
        Ok((StartSaid { waits, told: None }, note))
    });
    let (said, note) = said.await?.map_err(DaemonError::InvalidParams)?;
    if let Some((of, text)) = note {
        noted(shared, &of, &text);
        look_again(shared);
    }
    Ok(said)
}

impl Service {
    fn waits(&self, launch: &str) -> bool {
        let now = crate::acts::now_ms();
        self.state().view(now).holds_launch(launch)
    }
}

/// `limit.let_go`: the person lets what waits go on. Never an agent.
pub(crate) async fn let_go(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LetGo,
) -> Result<Acted, DaemonError> {
    if let Err(message) = crate::practice::by(shared, peer).await {
        return Ok(Acted { ok: false, message });
    }
    let (went, ended) = {
        let mut state = shared.limit.state();
        let (_, ended) = state.let_go(params.mission.as_deref(), shared.now());
        let went = state.gone().into_iter();
        (went.collect::<Vec<_>>(), ended)
    };
    if went.is_empty() && !ended {
        let message = "nothing waits for the limit there".to_owned();
        return Ok(Acted { ok: false, message });
    }
    for (held, why) in &went {
        noted(shared, &of(held), &goes_says(held, why.says()));
    }
    look_again(shared);
    let went = match went.len() {
        0 => "nothing waited".to_owned(),
        1 => "let go: 1 start".to_owned(),
        many => format!("let go: {many} starts"),
    };
    let more = if ended {
        "; nothing waits for the limit before another window comes near"
    } else {
        ""
    };
    Ok(Acted {
        ok: true,
        message: format!("{went}{more}"),
    })
}

/// What the Journal files a start under.
pub(crate) fn of(held: &HeldStart) -> String {
    held.mission.clone().unwrap_or_else(|| held.what.clone())
}

/// What the Journal says of a start that goes on.
pub(crate) fn goes_says(held: &HeldStart, why: &str) -> String {
    match held.action {
        Some(id) => format!("its action #{id} goes on: {why}"),
        None => format!("the launch of {} goes on: {why}", held.what),
    }
}

fn noted(shared: &Shared, of: &str, text: &str) {
    let actions = shared.services.get().and_then(|all| all.actions.as_ref());
    if let Some(actions) = actions {
        actions.note(&crate::share::note(of, text, shared.now()));
    }
}

fn look_again(shared: &Shared) {
    if let Some(ui) = shared.ui.get() {
        ui.look_again();
    }
}
