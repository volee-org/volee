//! An agent whose conversation goes on under another session id (ADR 0063).
//!
//! `/clear` ends the session and starts another one in the same program; the
//! left arrow moves the conversation to a background program under another id;
//! `/resume` may bring the person back to the one before. The agent is the same
//! for the person: what volee keeps for it goes with it, and the session it
//! left is never started again.
//!
//! [`go_on`] is the one way there; [`proof::Memory::look`] finds out, in what is
//! listed.

pub(crate) mod proof;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use volee_proto::notice::NoticeState;
use volee_proto::records::LaunchRecord;
use volee_proto::roles::Role;
use volee_proto::ui::{Ended, Place, Snapshot};
use volee_store::{NewJournalEntry, Store, WentOn};

use crate::missions::{Names, as_called};
use crate::ui::roles;

/// How a conversation came to have another session id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    /// The person cleared it: the new one remembers nothing.
    Clear,
    /// The person moved it to the background.
    Background,
    /// The person went back to an earlier one.
    Resume,
    /// Nothing proved it: the person linked the other one to the same role.
    Linked,
    /// It was started again with other settings: Claude Code makes a copy.
    Settings,
    /// Its conversation had grown heavy: volee gave it a fresh one (ADR 0080).
    Fresh,
}

impl Via {
    const fn word(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Background => "background",
            Self::Resume => "resume",
            Self::Linked => "linked",
            Self::Settings => "settings",
            Self::Fresh => "fresh",
        }
    }

    const fn said(self) -> &'static str {
        match self {
            Self::Clear => "you cleared its conversation",
            Self::Background => "you moved its conversation to the background",
            Self::Resume => "you went back to an earlier conversation of it",
            Self::Linked => "you linked the session it goes on in",
            Self::Settings => "it was started again with other settings",
            Self::Fresh => "its conversation had grown heavy and volee gave it a fresh one",
        }
    }
}

/// Where the work of each session went.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ways {
    next: HashMap<String, (String, i64)>,
}

impl Ways {
    pub(crate) fn of(rows: Vec<WentOn>) -> Self {
        let next = rows.into_iter();
        Self {
            next: next.map(|r| (r.session_id, (r.into, r.at))).collect(),
        }
    }

    /// As the store has them; none when it cannot be read.
    pub(crate) fn read(store: &Store) -> Self {
        Self::of(store.went_on().unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read which sessions went on in another one");
            Vec::new()
        }))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.next.is_empty()
    }

    /// The session that has the work of `session` now: itself, most often.
    pub(crate) fn end<'a>(&'a self, session: &'a str) -> &'a str {
        self.walk(session).0
    }

    /// That session, and when the last step to it was made.
    fn walk<'a>(&'a self, session: &'a str) -> (&'a str, i64) {
        let (mut at, mut last) = (session, i64::MIN);
        // One step for each row at most, should they turn round.
        for _ in 0..self.next.len() {
            let Some((into, when)) = self.next.get(at) else {
                break;
            };
            (at, last) = (into, last.max(*when));
        }
        (at, last)
    }

    /// Whether the work of `session` went elsewhere.
    pub(crate) fn left(&self, session: &str) -> bool {
        self.next.contains_key(session)
    }

    /// Takes out of `kept` what is there for the sessions whose work went
    /// elsewhere. (`BTreeMap::extract_if` is newer than the oldest Rust volee
    /// builds with.)
    pub(crate) fn take<V>(&self, kept: &mut BTreeMap<String, V>) -> Vec<(String, V)> {
        let gone = kept.keys().filter(|session| self.left(session));
        let gone: Vec<String> = gone.cloned().collect();
        gone.iter()
            .filter_map(|session| kept.remove_entry(session))
            .collect()
    }

    /// Whether `session` has the work of one before it.
    pub(crate) fn follows(&self, session: &str) -> bool {
        self.next.values().any(|(into, _)| into == session)
    }

    /// The sessions whose work `session` has now.
    pub(crate) fn before<'a>(&'a self, session: &'a str) -> impl Iterator<Item = &'a str> {
        let all = self.next.keys().map(String::as_str);
        all.filter(move |one| self.end(one) == session)
    }

    /// Puts in `session` the one that has its work now. Whether it changed.
    pub(crate) fn lead(&self, session: &mut String) -> bool {
        let end = self.end(session);
        let moved = end != session;
        if moved {
            *session = end.to_owned();
        }
        moved
    }

    /// [`Self::lead`], for a field that may be empty.
    pub(crate) fn lead_some(&self, session: &mut Option<String>) -> bool {
        session.as_mut().is_some_and(|session| self.lead(session))
    }

    /// A lead as a role names it: its id, the start of it, or its name.
    fn lead_reference(&self, lead: &mut Option<String>) -> bool {
        /// Shorter, it is a name.
        const PREFIX: usize = 8;
        let Some(named) = lead else {
            return false;
        };
        let known = self
            .next
            .keys()
            .find(|id| *id == named || named.len() >= PREFIX && id.starts_with(named.as_str()));
        let Some(id) = known else {
            return false;
        };
        self.end(id).clone_into(named);
        true
    }

    fn role(&self, role: &mut Role) -> bool {
        match role {
            Role::Coordinator { lead, .. } | Role::Worker { lead, .. } => self.lead_reference(lead),
            Role::Lead | Role::Alone => false,
        }
    }

    pub(crate) fn launch(&self, record: &mut LaunchRecord) -> bool {
        let mut moved = self.lead_some(&mut record.session_id);
        moved |= self.lead_some(&mut record.parent);
        moved |= self.lead_some(&mut record.launched_by);
        for action in &mut record.actions {
            for by in action.people() {
                moved |= self.lead_some(&mut by.session);
            }
        }
        moved
    }

    /// Whether a launch or a role still names a session whose work went on.
    pub(crate) fn names_the_past(
        &self,
        launches: &[LaunchRecord],
        file: &volee_proto::roles::RolesFile,
    ) -> bool {
        !self.is_empty()
            && (launches
                .iter()
                .any(|record| self.launch(&mut record.clone()))
                || file.roles.iter().any(|record| {
                    self.left(&record.session_id) || self.role(&mut record.role.clone())
                }))
    }

    /// Puts the sessions that have the work in a snapshot made before they were
    /// listed. One that shows both already is right as it is.
    pub(crate) fn on(&self, snapshot: &mut Snapshot) {
        if self.is_empty() {
            return;
        }
        for i in 0..snapshot.agents.len() {
            let end = self.end(&snapshot.agents[i].session_id).to_owned();
            if !snapshot.agents.iter().any(|a| a.session_id == end) {
                snapshot.agents[i].session_id = end;
            }
        }
        for agent in &mut snapshot.agents {
            self.lead_some(&mut agent.parent);
            if let Some(Ended::ByAnAgent { session, .. }) = &mut agent.ended {
                self.lead(session);
            }
        }
    }
}

/// An agent that goes on in another session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Moved {
    pub(crate) from: String,
    pub(crate) into: String,
}

/// Gives to `into` everything volee keeps for the agent of `from`: its role and
/// its mission, its launch, its colours, those under it, the reports, the
/// notices and the messages that wait. `from` is never started again. `dir` is
/// the state directory.
///
/// The step is written first: whatever is cut after it is taken up by
/// [`carry`]. Said twice, it does nothing more. `None` when `into` had the work
/// already, or when that of `from` went on elsewhere: it is not its to give.
///
/// The caller knows that both are the same agent. It calls nothing here for a
/// guess: in doubt, the reports wait where they are.
///
/// With [`Via::Settings`] volee started `into` itself, for the agent of `from`
/// whatever its session is by now: the one that has the work gives it, to the
/// one `into` went on in. `into` is `from` when the change is undone, and it has
/// the work again. `None` then says that the work is there already.
pub(crate) fn go_on(
    store: &Store,
    dir: &Path,
    from: &str,
    into: &str,
    via: Via,
    at: i64,
) -> Result<Option<Moved>, String> {
    let ways = Ways::read(store);
    let (from, into) = match via {
        Via::Settings if from == into => (ways.end(from), into),
        Via::Settings => (ways.end(from), ways.end(into)),
        _ => (from, into),
    };
    if from == into || ways.left(from) {
        return Ok(None);
    }
    let failed = |error: volee_store::StoreError| error.to_string();
    let before = role_of(store, dir, from).0;
    store.go_on(from, into, via.word(), at).map_err(failed)?;
    carry(store, dir)?;
    if let Some(before) = before {
        complete(dir, into, &before)?;
    }
    let (role, name) = role_of(store, dir, into);
    if let Some(role) = role.filter(|role| *role != Role::Alone) {
        // The conversation that was told is gone.
        if via == Via::Clear {
            let names = Names::read(store).unwrap_or_default();
            let called = |mission: &str| names.now(mission);
            let launches = crate::launches::open(store).unwrap_or_default();
            let program = crate::reports::program();
            let doing = crate::missions::in_progress(&launches, into, &program, called);
            let text = crate::notices::cleared(&as_called(&role, called), doing.as_deref());
            remind(dir, into, name.as_deref(), text, at);
        }
        let message = format!(
            "{}: it is still {}, and its reports and messages follow it",
            via.said(),
            role.words()
        );
        let written = store.journal_add(&NewJournalEntry {
            at,
            repo: "",
            branch: name.as_deref().unwrap_or(into),
            tip: "",
            kind: "role",
            ok: true,
            automatic: true,
            message: &message,
        });
        if let Err(error) = written {
            tracing::warn!(%error, "cannot write in the Journal that an agent goes on");
        }
    }
    tracing::info!(
        from,
        into,
        via = via.word(),
        "an agent goes on in another session"
    );
    Ok(Some(Moved {
        from: from.to_owned(),
        into: into.to_owned(),
    }))
}

/// A link the person gave to `into` itself says less than what volee knew of the
/// agent: its goal and its lead stay, unless the link names others.
fn complete(dir: &Path, into: &str, was: &Role) -> Result<(), String> {
    let Role::Coordinator {
        mission: of,
        objective: goal,
        lead: above,
    } = was
    else {
        return Ok(());
    };
    let done = roles::change(&dir.join(volee_proto::roles::FILE), |file| {
        let link = file.roles.iter_mut().find(|link| link.session_id == into);
        let Some(Role::Coordinator {
            mission,
            objective,
            lead,
        }) = link.map(|link| &mut link.role)
        else {
            return false;
        };
        let lacks = objective.is_none() && goal.is_some() || lead.is_none() && above.is_some();
        if mission != of || !lacks {
            return false;
        }
        *objective = objective.take().or_else(|| goal.clone());
        *lead = lead.take().or_else(|| above.clone());
        true
    });
    done.map(|_| ())
        .map_err(|error| format!("cannot complete the role of an agent: {error}"))
}

/// Gives to the session that has the work what was stored for the one before it
/// after the step: a message written while an interface still showed the earlier
/// session. Nothing names the past then, so [`carry`] is not called, and the
/// message would be given up for a session nobody sees any more. Looked at each
/// time the agents are: a few statements that find nothing, most often.
pub(crate) fn carry_late(store: &Store) -> Result<bool, String> {
    if Ways::read(store).is_empty() {
        return Ok(false);
    }
    store.carry_on().map_err(|error| error.to_string())
}

/// Gives to the sessions that have the work what is still written for those
/// before them. Whether something moved.
pub(crate) fn carry(store: &Store, dir: &Path) -> Result<bool, String> {
    let ways = Ways::read(store);
    if ways.is_empty() {
        return Ok(false);
    }
    let failed = |error: volee_store::StoreError| error.to_string();
    let mut moved = store.carry_on().map_err(failed)?;
    moved |= crate::launches::change_all(store, |record| ways.launch(record)).map_err(failed)?;
    moved |= crate::waits::Kept::carry(store, &ways).map_err(failed)?;
    moved |= crate::missions::pending::Kept::carry(store, &ways).map_err(failed)?;
    // One that fails does not keep the others from moving.
    let files = [
        roles::change(&dir.join(volee_proto::roles::FILE), |file| {
            carry_roles(file, &ways)
        }),
        crate::notices::carry(&dir.join(crate::notices::FILE), &ways),
        crate::reports::carry(&dir.join(crate::reports::FILE), &ways),
        crate::asides::carry(&dir.join(crate::asides::FILE), &ways),
        crate::tune::carry(&dir.join(crate::tune::FILE), &ways),
    ];
    for done in files {
        moved |= done.map_err(|error| format!("cannot move what waits for an agent: {error}"))?;
    }
    Ok(moved)
}

/// The roles, each on the session that has the work. One given to that session
/// itself stays.
fn carry_roles(file: &mut volee_proto::roles::RolesFile, ways: &Ways) -> bool {
    let mut moved = false;
    for record in &mut file.roles {
        moved |= ways.role(&mut record.role);
    }
    let own: Vec<String> = file
        .roles
        .iter()
        .filter(|record| !ways.left(&record.session_id))
        .map(|record| record.session_id.clone())
        .collect();
    let gone: Vec<_> = file
        .roles
        .extract_if(.., |record| ways.left(&record.session_id))
        .collect();
    moved |= !gone.is_empty();
    // The last one said wins, as when the person says it.
    for mut record in gone {
        ways.lead(&mut record.session_id);
        if !own.contains(&record.session_id) {
            file.set(record);
        }
    }
    moved
}

/// What `session` is, as the person linked it or as volee launched it, and its
/// name.
fn role_of(store: &Store, dir: &Path, session: &str) -> (Option<Role>, Option<String>) {
    let file = roles::read(&dir.join(volee_proto::roles::FILE));
    let linked = file.roles.into_iter().find(|r| r.session_id == session);
    let launches = crate::launches::open(store).unwrap_or_default();
    let launch = launches
        .into_iter()
        .rev()
        .find(|record| record.session_id.as_deref() == Some(session));
    let name = launch.as_ref().map(|record| record.name.clone());
    if let Some(linked) = linked {
        return (Some(linked.role), linked.name.or(name));
    }
    let role = launch.and_then(|record| match record.kind {
        Place::Lead => Some(Role::Lead),
        Place::Mission => Some(Role::Coordinator {
            mission: record.mission?,
            objective: record.objective,
            lead: record.parent,
        }),
        Place::Worker => Some(Role::Worker {
            mission: record.mission,
            lead: None,
        }),
        Place::Own => None,
    });
    (role, name)
}

/// Says to a cleared conversation what it still is, with its next hook: its
/// `SessionStart`, most often.
fn remind(dir: &Path, session: &str, name: Option<&str>, text: String, at: i64) {
    let notice = crate::notices::Notice {
        session_id: session.to_owned(),
        name: name.map(str::to_owned),
        text,
        created_at: at,
        state: NoticeState::Waiting,
        hook: None,
    };
    if let Err(error) = crate::notices::put(&dir.join(crate::notices::FILE), notice) {
        tracing::warn!(%error, "cannot tell a cleared conversation what it is");
    }
}
