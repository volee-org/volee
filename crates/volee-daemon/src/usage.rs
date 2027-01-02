//! What each agent and each mission used (ADR 0094, point 5), added up from their
//! transcripts.
//!
//! Now and then a round reads what was added to them, no more than [`ROUND`] bytes, and
//! the store keeps the place reached with the numbers of each request. So nothing is
//! read twice, no hook waits for it, and the numbers stay when an agent leaves, and when
//! Claude Code erases its transcript. Only numbers are kept.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use tokio::sync::watch;
use volee_core::choice::effort_rank;
use volee_core::price;
use volee_core::usage::{Key, Request, Requests, Sum, Tokens};
use volee_proto::records::LaunchRecord;
use volee_proto::roles::{Role, RolesFile};
use volee_proto::ui::Place;
use volee_proto::usage::{
    AgentUse, Estimate, Gone, MissionUse, ModelUse, Reading, TokensUsed, Usage, UsageParams, Used,
};
use volee_store::{OfEffort, Store, StoreError, UsageFile, UsageReached, UsageRequest, WentOn};

use crate::digest::Digests;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::transcript;

/// When the first round is, once the daemon is ready.
const FIRST: Duration = Duration::from_secs(10);
/// How long between two rounds when everything was read.
const EVERY: Duration = Duration::from_secs(30);
/// And when something is left.
const SOON: Duration = Duration::from_secs(2);
/// The most one round reads, in bytes.
const ROUND: u64 = 64 * 1024 * 1024;
/// The most one reading for a person catches up with first.
const ASKED: u64 = 2 * ROUND;
/// The agents of a mission that was closed are read for this long still: their last
/// lines may be written after. Older ones are read when somebody asks for their mission.
const AFTER_CLOSE_MS: i64 = 24 * 60 * 60 * 1000;

/// How long after a mission was closed its requests are kept one by one. They serve only to
/// count each once: then its sums take their place. A default, not measured.
const KEPT_AFTER_CLOSE_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// A launch, with when it was written and when it was taken back.
type Launched = (LaunchRecord, i64, Option<i64>);

/// What a reading needs.
#[derive(Clone)]
pub(crate) struct Reader {
    database: PathBuf,
    projects: PathBuf,
    ui: Option<Arc<crate::ui::Ui>>,
    digests: Option<Arc<Digests>>,
}

impl Reader {
    /// `None` when this daemon has no store or reads no transcript.
    pub(crate) fn of(shared: &Shared) -> Option<Self> {
        let services = shared.services.get()?;
        Some(Self {
            database: services.database.clone()?,
            projects: services.projects.clone()?,
            ui: shared.ui.get().cloned(),
            digests: shared
                .agents
                .as_ref()
                .map(|agents| Arc::clone(agents.digests())),
        })
    }

    fn known(&self, store: &Store) -> Result<Known, StoreError> {
        let launches = store.launch_times()?.into_iter();
        let closures = store.closed_missions(u32::MAX)?.into_iter();
        Ok(Known {
            launches: launches
                .filter_map(|(body, at, closed)| {
                    Some((serde_json::from_str(&body).ok()?, at, closed))
                })
                .collect(),
            closures: closures.map(|one| (one.name, one.closed_at)).collect(),
            roles: self.ui.as_ref().map(|ui| ui.roles()).unwrap_or_default(),
            went_on: store.went_on()?,
        })
    }

    /// Reads what was added to the transcripts of `sessions`, no more than `budget`
    /// bytes; how many are left. What is the least behind goes first: one long
    /// transcript keeps nobody waiting.
    fn round(
        &self,
        store: &Store,
        known: &Known,
        listed: &[(String, PathBuf)],
        sessions: &BTreeSet<String>,
        mut budget: u64,
    ) -> Result<u64, StoreError> {
        let mut files = Vec::new();
        for (session, path) in listed {
            if !sessions.contains(session) {
                continue;
            }
            for path in std::iter::once(path.clone()).chain(transcript::of_subagents(path)) {
                let read = store.usage_file(&path.to_string_lossy())?;
                let Some(now) = size_and_time(&path) else {
                    continue;
                };
                let before = read.map(|file| file.reached);
                if before.is_some_and(|it| (it.size, it.changed_at) == now && it.behind == 0) {
                    continue;
                }
                let behind = now.0 - before.map_or(0, |it| it.upto);
                files.push((behind, session, path, before, now));
            }
        }
        // One that shrank is read again whole: it is no less behind than its size.
        files.sort_by_key(|(behind, .., now)| if *behind < 0 { now.0 } else { *behind });
        let mut left = 0;
        for (behind, session, path, before, (size, changed_at)) in files {
            if budget == 0 {
                left += unsigned(behind);
                continue;
            }
            let place = before.map(|it| transcript::Place {
                upto: unsigned(it.upto),
                print: it.print,
            });
            let piece = match transcript::used(&path, place, budget) {
                Ok(piece) => piece,
                Err(error) => {
                    tracing::debug!(%error, session, "a transcript could not be read for its use");
                    continue;
                }
            };
            let from = if piece.anew {
                0
            } else {
                place.map_or(0, |it| it.upto)
            };
            budget = budget.saturating_sub((piece.place.upto - from).max(1));
            left += piece.behind;
            let effort = self.effort(store, known, session);
            let read = UsageFile {
                path: path.to_string_lossy().into_owned(),
                session_id: session.clone(),
                reached: UsageReached {
                    upto: signed(piece.place.upto),
                    print: piece.place.print,
                    size,
                    changed_at,
                    behind: signed(piece.behind),
                },
            };
            let requests: Vec<_> = piece.used.iter().map(|one| stored(one, effort)).collect();
            store.put_usage(&read, before, piece.anew, &requests)?;
        }
        Ok(left)
    }

    /// The effort of the last turn of `session`, else the one it was launched with.
    fn effort(&self, store: &Store, known: &Known, session: &str) -> u8 {
        let said = self.digests.as_ref().map(|all| all.of(store, session));
        let said = said.and_then(|digest| Some(effort_rank(digest.effort.as_ref()?)));
        said.unwrap_or_else(|| {
            let of = |launch: &&Launched| launch.0.is_of(session);
            let launch = known.launches.iter().rev().find(of);
            launch
                .and_then(|launch| crate::missions::effort_of(&launch.0))
                .map_or(0, effort_rank)
        })
    }

    fn everyone(&self, now: i64) -> Result<u64, StoreError> {
        let store = Store::open(&self.database)?;
        let known = self.known(&store)?;
        let listed = transcript::all(&self.projects);
        let recent = |launch: &&Launched| launch.2.is_none_or(|at| now - at < AFTER_CLOSE_MS);
        let launched = known.launches.iter().filter(recent);
        let roles = known.roles.roles.iter().map(|role| role.session_id.clone());
        let sessions = launched
            .filter_map(|launch| session_of(&launch.0, &listed))
            .chain(roles)
            .flat_map(|session| known.conversations(&session))
            .collect();
        let left = self.round(&store, &known, &listed, &sessions, ROUND)?;
        if left > 0 {
            return Ok(left);
        }
        self.add_up_closed(&store, &known, &listed, &sessions, now)
    }

    /// Keeps only the sums of the first mission that was closed for long and whose
    /// requests are still here. `at_work`: the sessions every round reads. What is left
    /// to read before, in bytes.
    fn add_up_closed(
        &self,
        store: &Store,
        known: &Known,
        listed: &[(String, PathBuf)],
        at_work: &BTreeSet<String>,
        now: i64,
    ) -> Result<u64, StoreError> {
        let groups = known.groups(listed);
        let sessions = |group: &Group| -> BTreeSet<String> {
            let of = group.members.iter().filter_map(|it| it.session.as_deref());
            of.flat_map(|it| known.conversations(it)).collect()
        };
        // What another mission still counts by its requests.
        let mut needed = at_work.clone();
        let mut due = None;
        for group in &groups {
            let kept = match (&group.mission, group.closed_at()) {
                (Some(name), Some(at)) => {
                    if store.usage_kept(name, at)?.is_some() {
                        continue;
                    }
                    (now - at >= KEPT_AFTER_CLOSE_MS).then_some((name, at))
                }
                _ => None,
            };
            let own = sessions(group);
            if let Some((name, at)) = kept.filter(|_| due.is_none()) {
                let mut read = false;
                for session in &own {
                    read |= !store.usage_files(session)?.is_empty();
                }
                // One nobody read has nothing to drop.
                if read {
                    due = Some((name, at, group, own));
                    continue;
                }
            }
            needed.extend(own);
        }
        let Some((name, at, group, own)) = due else {
            return Ok(0);
        };
        let left = self.round(store, known, listed, &own, ROUND)?;
        if left > 0 {
            return Ok(left);
        }
        let body = serde_json::to_string(&known.mission(store, name, group)?);
        let Ok(body) = body else {
            return Ok(0);
        };
        let gone: Vec<_> = own.difference(&needed).cloned().collect();
        store.keep_usage(name, at, &body, &gone)?;
        tracing::debug!(mission = %name, "kept the sums of a closed mission, and dropped its requests");
        Ok(0)
    }

    /// The sessions that used something since `at`, what weighs the most first.
    pub(crate) fn since(&self, at: i64) -> Result<Vec<String>, StoreError> {
        let store = Store::open(&self.database)?;
        let mut all: HashMap<String, Requests> = HashMap::new();
        for (session, one) in store.usage_since(at)? {
            all.entry(session).or_default().put(request(one));
        }
        let mut all: Vec<_> = (all.into_iter())
            .map(|(session, used)| {
                let sum = used.sum();
                (sum.weight().unwrap_or(0), sum.tokens().all(), session)
            })
            .collect();
        all.sort_unstable_by(|one, other| other.cmp(one));
        Ok(all.into_iter().map(|(.., session)| session).collect())
    }

    fn usage(&self, mission: Option<&str>) -> Result<Option<Usage>, StoreError> {
        let store = Store::open(&self.database)?;
        let known = self.known(&store)?;
        let listed = transcript::all(&self.projects);
        let mut groups = known.groups(&listed);
        if let Some(name) = mission {
            // The open one, else the last one of that name.
            groups.retain(|group| group.mission.as_deref() == Some(name));
            groups.sort_by_key(|group| !group.closed);
            let Some(last) = groups.pop() else {
                return Ok(None);
            };
            let kept = match last.closed_at() {
                Some(at) => store.usage_kept(name, at)?,
                None => None,
            };
            if let Some(mission) = kept.and_then(|body| serde_json::from_str(&body).ok()) {
                return Ok(Some(Usage {
                    missions: vec![mission],
                    ..Usage::default()
                }));
            }
            groups = vec![last];
        } else {
            groups.retain(|group| !group.closed);
        }
        let members = groups.iter().flat_map(|group| &group.members);
        let sessions = members
            .filter_map(|member| member.session.as_deref())
            .flat_map(|session| known.conversations(session))
            .collect();
        self.round(&store, &known, &listed, &sessions, ASKED)?;
        let mut usage = Usage::default();
        for group in &groups {
            match &group.mission {
                None => usage.others = known.add_up(&store, group)?.0,
                Some(name) => usage.missions.push(known.mission(&store, name, group)?),
            }
        }
        Ok(Some(usage))
    }
}

/// Reads what agents use, now and then, until told to stop.
pub(crate) async fn watch(reader: Reader, mut stop: watch::Receiver<bool>) {
    let mut wait = FIRST;
    loop {
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            _ = stop.changed() => return,
        }
        let reading = reader.clone();
        wait = match blocking(move || reading.everyone(crate::acts::now_ms())).await {
            Ok(Ok(0)) => EVERY,
            Ok(Ok(left)) => {
                tracing::debug!(left, "transcripts are still to be read for their use");
                SOON
            }
            Ok(Err(error)) => {
                tracing::warn!(%error, "cannot keep what agents used, will retry");
                EVERY
            }
            Err(error) => {
                tracing::warn!(%error, "cannot keep what agents used, will retry");
                EVERY
            }
        };
    }
}

/// Answers `usage.read`.
pub(crate) async fn read(shared: &Shared, params: UsageParams) -> Result<Usage, DaemonError> {
    let reader = Reader::of(shared)
        .ok_or_else(|| DaemonError::Unavailable("no transcript is read here".to_owned()))?;
    let wanted = params.mission.clone();
    let usage = blocking(move || reader.usage(wanted.as_deref()))
        .await?
        .map_err(|error| DaemonError::Unavailable(format!("cannot read the use: {error}")))?;
    let mut usage = usage.ok_or_else(|| {
        let name = params.mission.unwrap_or_default();
        DaemonError::NotFound(format!("volee knows no mission called {name}"))
    })?;
    usage.limit = Some(Box::new(shared.limit.view(shared.now())));
    if let Some(now) = shared.ui.get().and_then(|ui| ui.newest()) {
        for mission in &mut usage.missions {
            let called = volee_proto::mission::called(&now.missions, &mission.name);
            mission.shown = (called != mission.name).then(|| called.to_owned());
        }
        let agents = usage.missions.iter_mut().flat_map(|one| &mut one.agents);
        for agent in agents.chain(&mut usage.others) {
            let of = |one: &&volee_proto::ui::UiAgent| {
                Some(&one.session_id) == agent.session_id.as_ref()
            };
            if let Some(called) = now.agents.iter().find(of).and_then(|one| one.called()) {
                called.clone_into(&mut agent.name);
            }
        }
    }
    Ok(usage)
}

/// The fewest agents that say something of an effort: fewer are an anecdote.
const MEASURED: usize = 3;

/// What agents at effort `max` wrote here for each request, against the others, for who
/// chooses it. `None` when too few were measured on either side: nobody can tell.
pub(crate) fn at_max(store: &Store) -> Option<String> {
    let read = || Ok::<_, StoreError>((store.usage_by_effort()?, store.went_on()?));
    match read() {
        Ok((rows, steps)) => compared(&rows, &steps),
        Err(error) => {
            tracing::warn!(%error, "cannot read what agents at max used");
            None
        }
    }
}

fn compared(rows: &[OfEffort], steps: &[WentOn]) -> Option<String> {
    // An agent that went on in other sessions is one.
    let agent = |session: &str| {
        let mut at = session.to_owned();
        for _ in 0..steps.len() {
            match steps.iter().find(|step| step.session_id == at) {
                Some(step) => at.clone_from(&step.into),
                None => break,
            }
        }
        at
    };
    let side = |max: bool| {
        let of: Vec<&OfEffort> = rows
            .iter()
            .filter(|row| (row.effort == effort_rank("max")) == max)
            .collect();
        let agents: BTreeSet<String> = of.iter().map(|row| agent(&row.session_id)).collect();
        let requests: i64 = of.iter().map(|row| row.requests).sum();
        let output: i64 = of.iter().map(|row| row.output).sum();
        (agents.len() >= MEASURED && requests > 0).then(|| (output / requests, agents.len()))
    };
    let ((max, of_max), (below, of_below)) = (side(true)?, side(false)?);
    Some(format!(
        "here {max} tokens written a request at max, {below} below it ({of_max} and {of_below} \
         agents)"
    ))
}

/// What says who was in which mission.
struct Known {
    /// The oldest first.
    launches: Vec<Launched>,
    /// The name of each mission that was closed, and when.
    closures: Vec<(String, i64)>,
    roles: RolesFile,
    went_on: Vec<WentOn>,
}

/// An agent of a mission, for a time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Member {
    session: Option<String>,
    name: String,
    place: Place,
    gone: Option<Gone>,
    /// What it used before this is of another one.
    from: Option<i64>,
    /// What it used from then on is of another one.
    until: Option<i64>,
    /// Its launch was taken back: with no transcript, it never ran.
    taken_back: bool,
}

/// A mission, from its opening to its closing; a later one of the same name is another.
/// With no mission: the agents that are in none.
#[derive(Debug, Default)]
struct Group {
    mission: Option<String>,
    closed: bool,
    /// When it was closed last, even when it was opened again.
    was_closed: Option<i64>,
    members: Vec<Member>,
}

impl Group {
    /// When it was closed, when it is.
    fn closed_at(&self) -> Option<i64> {
        self.was_closed.filter(|_| self.closed)
    }

    /// The same with each session once, as the last launch of it says, and without the
    /// launches that were taken back before any session was known.
    fn each_once(mut self) -> Self {
        let mut seen = BTreeSet::new();
        self.members.reverse();
        self.members.retain(|member| {
            let Some(session) = &member.session else {
                return !member.taken_back;
            };
            seen.insert(session.clone())
        });
        self.members.reverse();
        self
    }
}

impl Known {
    /// How many times a mission called `name` was closed before `at`, and when the one
    /// that was open then was.
    fn closing(&self, name: &str, at: i64) -> (usize, Option<i64>) {
        let mut times: Vec<i64> = self
            .closures
            .iter()
            .filter(|(closed, _)| closed == name)
            .map(|(_, at)| *at)
            .collect();
        times.sort_unstable();
        let before = times.partition_point(|time| *time < at);
        (before, times.get(before).copied())
    }

    /// Every mission with who works or worked for it, in the order they were opened, then
    /// the agents in none.
    fn groups(&self, listed: &[(String, PathBuf)]) -> Vec<Group> {
        let mut order: Vec<(String, usize)> = Vec::new();
        let mut groups: HashMap<(String, usize), Group> = HashMap::new();
        let mut none = Group::default();
        // Opened again after it was closed: it is the same one, and it is open.
        let mut open: BTreeSet<(String, usize)> = BTreeSet::new();
        let mut of = |name: &str, at: i64, member: Option<Member>| {
            let (number, closed) = self.closing(name, at);
            let key = (name.to_owned(), number);
            let group = groups.entry(key.clone()).or_insert_with(|| {
                order.push(key.clone());
                Group {
                    mission: Some(name.to_owned()),
                    closed: closed.is_some(),
                    was_closed: closed,
                    members: Vec::new(),
                }
            });
            group.members.extend(member);
            key
        };
        for (launch, opened, closed) in &self.launches {
            let member = Member {
                session: session_of(launch, listed),
                name: launch.name.clone(),
                place: launch.kind,
                gone: launch.done_at.map(|_| Gone::Released),
                taken_back: closed.is_some(),
                ..Member::default()
            };
            let mut from = None;
            if let Some(handed) = &launch.handed {
                from = Some(handed.at);
                let before = Member {
                    gone: Some(Gone::Moved),
                    until: from,
                    ..member.clone()
                };
                of(&handed.from, *opened, Some(before));
            }
            if let Some(left) = &launch.left_by
                && launch.mission.as_ref() != Some(left)
                && let (_, Some(until)) = self.closing(left, *opened)
            {
                from = Some(until);
                let before = Member {
                    gone: Some(Gone::Moved),
                    until: from,
                    ..member.clone()
                };
                of(left, *opened, Some(before));
            }
            let member = Member { from, ..member };
            match &launch.mission {
                Some(name) => {
                    let member = (!launch.no_session).then_some(member);
                    let key = of(name, from.unwrap_or(*opened), member);
                    if launch.kind == Place::Mission && closed.is_none() {
                        open.insert(key);
                    }
                }
                None if closed.is_none() && !launch.no_session => none.members.push(member),
                None => {}
            }
        }
        for (mission, at, member) in self.linked() {
            match mission {
                Some(name) => drop(of(name, at, Some(member))),
                None => none.members.push(member),
            }
        }
        for key in open {
            if let Some(group) = groups.get_mut(&key) {
                group.closed = false;
            }
        }
        order
            .iter()
            .filter_map(|key| groups.remove(key))
            .chain(std::iter::once(none))
            .map(Group::each_once)
            .collect()
    }

    /// The sessions somebody linked that no launch says the same of: their mission, since
    /// when, and who they are.
    fn linked(&self) -> Vec<(Option<&str>, i64, Member)> {
        let mut all = Vec::new();
        for role in &self.roles.roles {
            let (mission, place) = match &role.role {
                Role::Coordinator { mission, .. } => (Some(mission.as_str()), Place::Mission),
                Role::Worker { mission, .. } => (mission.as_deref(), Place::Worker),
                Role::Lead => (None, Place::Lead),
                Role::Alone => continue,
            };
            let said = |launch: &Launched| {
                launch.0.is_of(&role.session_id) && launch.0.mission.as_deref() == mission
            };
            if self.launches.iter().any(said) {
                continue;
            }
            let short = || role.session_id.chars().take(8).collect();
            let member = Member {
                session: Some(role.session_id.clone()),
                name: role.name.clone().unwrap_or_else(short),
                place,
                ..Member::default()
            };
            all.push((mission, role.at, member));
        }
        all
    }

    /// `session` and those its work went through before, the oldest first.
    fn conversations(&self, session: &str) -> Vec<String> {
        let mut all = vec![session.to_owned()];
        let mut at = 0;
        while let Some(into) = all.get(at).cloned() {
            for step in self.went_on.iter().rev().filter(|step| step.into == into) {
                if !all.contains(&step.session_id) {
                    all.push(step.session_id.clone());
                }
            }
            at += 1;
        }
        all.reverse();
        all
    }

    /// What the mission `name` used.
    fn mission(&self, store: &Store, name: &str, group: &Group) -> Result<MissionUse, StoreError> {
        let (agents, used) = self.add_up(store, group)?;
        Ok(MissionUse {
            name: name.to_owned(),
            shown: None,
            closed: group.closed,
            read: count(agents.iter().filter(|one| one.reading == Reading::Whole)),
            used,
            agents,
        })
    }

    /// What each agent of `group` used, and what they used together.
    fn add_up(&self, store: &Store, group: &Group) -> Result<(Vec<AgentUse>, Used), StoreError> {
        let mut together = Requests::default();
        let mut agents = Vec::new();
        for member in &group.members {
            let mut own = Requests::default();
            let (mut found, mut whole) = (false, true);
            let sessions = member.session.as_deref();
            for session in sessions
                .map(|it| self.conversations(it))
                .unwrap_or_default()
            {
                let files = store.usage_files(&session)?;
                found |= !files.is_empty();
                whole &= !files.is_empty() && files.iter().all(|file| file.reached.behind == 0);
                for one in store.usage_requests(&session)? {
                    let after = member
                        .from
                        .is_none_or(|from| one.at.is_none_or(|at| at >= from));
                    let before = member
                        .until
                        .is_none_or(|until| one.at.is_some_and(|at| at < until));
                    if after && before {
                        let request = request(one);
                        together.put(request.clone());
                        own.put(request);
                    }
                }
            }
            if !found && member.taken_back && !group.closed {
                continue;
            }
            agents.push(AgentUse {
                session_id: member.session.clone(),
                name: member.name.clone(),
                place: member.place,
                gone: member.gone,
                reading: match (found, whole) {
                    (false, _) => Reading::Nothing,
                    (true, false) => Reading::Part,
                    (true, true) => Reading::Whole,
                },
                used: found.then(|| said(&own.sum())),
            });
        }
        Ok((agents, said(&together.sum())))
    }
}

/// The session of a launch: its id, else the one transcript whose name starts as Claude
/// Code said.
fn session_of(launch: &LaunchRecord, listed: &[(String, PathBuf)]) -> Option<String> {
    launch.session_id.clone().or_else(|| {
        let mut of = listed.iter().filter(|(session, _)| launch.is_of(session));
        let (first, _) = of.next()?;
        of.all(|(session, _)| session == first)
            .then(|| first.clone())
    })
}

fn size_and_time(path: &Path) -> Option<(i64, i64)> {
    let facts = path.metadata().ok()?;
    let changed = facts.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let changed = i64::try_from(changed.as_millis()).unwrap_or(i64::MAX);
    Some((signed(facts.len()), changed))
}

fn signed(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

fn unsigned(number: i64) -> u64 {
    u64::try_from(number).unwrap_or(0)
}

fn count<T>(all: impl Iterator<Item = T>) -> u32 {
    u32::try_from(all.count()).unwrap_or(u32::MAX)
}

fn stored(used: &transcript::Used, effort: u8) -> UsageRequest {
    let tokens = &used.tokens;
    UsageRequest {
        file: 0,
        named: used.key.is_ok(),
        key: used.key.unwrap_or_else(signed),
        at: used.at,
        model: used.model.clone(),
        effort,
        input: signed(tokens.input),
        read: signed(tokens.read),
        written_5m: signed(tokens.written_5m),
        written_1h: signed(tokens.written_1h),
        written_unknown: signed(tokens.written_unknown),
        output: signed(tokens.output),
    }
}

fn request(one: UsageRequest) -> Request {
    Request {
        key: if one.named {
            Key::Named(one.key)
        } else {
            Key::Alone(one.file, one.key)
        },
        model: one.model,
        tokens: Tokens {
            input: unsigned(one.input),
            read: unsigned(one.read),
            written_5m: unsigned(one.written_5m),
            written_1h: unsigned(one.written_1h),
            written_unknown: unsigned(one.written_unknown),
            output: unsigned(one.output),
        },
    }
}

fn tokens(of: &Tokens) -> TokensUsed {
    TokensUsed {
        input: of.input,
        read: of.read,
        written_5m: of.written_5m,
        written_1h: of.written_1h,
        written_unknown: of.written_unknown,
        output: of.output,
    }
}

/// A sum in the words of the protocol.
fn said(sum: &Sum) -> Used {
    let estimate = |weight: u64, tokens_left_out| Estimate {
        // The sum is in billionths: rounded once, here.
        micro_dollars: weight.saturating_add(500) / 1000,
        prices_read_on: price::READ_ON.to_owned(),
        tokens_left_out,
    };
    let unpriced = sum.models.values().filter(|one| one.weight.is_none());
    let left_out = unpriced.map(|one| one.tokens.all()).sum();
    let mut models: Vec<ModelUse> = sum
        .models
        .iter()
        .map(|(id, one)| ModelUse {
            id: id.clone(),
            name: transcript::model_label(id),
            requests: one.requests,
            tokens: tokens(&one.tokens),
            estimate: one.weight.map(|weight| estimate(weight, 0)),
        })
        .collect();
    models.sort_by_key(|one| std::cmp::Reverse(one.tokens.all()));
    Used {
        requests: sum.requests(),
        without_id: sum.without_id,
        tokens: tokens(&sum.tokens()),
        largest_context: sum.largest_context,
        estimate: sum.weight().map(|weight| estimate(weight, left_out)),
        models,
    }
}

#[cfg(test)]
mod tests;
