//! The newest listing, and what is known of the agents from it while git is still
//! read. A listing takes a tenth of a second, git takes seconds over many
//! agents: a state that changed does not wait for a number. What acts on a number
//! asks which agents git was not read for since they moved.

use std::collections::{HashMap, HashSet};

use volee_core::state::AgentState;

use super::repos::Long;
use super::{
    AgentCard, Arc, Digest, HookFacts, ListedSession, Listing, Memory, Now, Published, Sources,
    Timestamp, busy, cards, sort, waiting_for,
};

/// The last listing that was read, and what moved since each reading of git.
#[derive(Clone, Debug, Default)]
pub(super) struct Newest {
    /// How many listings were read. Each whole reading says which one it is of.
    pub(super) count: u64,
    /// The last one that differed from the one before it.
    pub(super) changed: u64,
    /// The last one each session of the listing differed in.
    pub(super) moved: HashMap<String, u64>,
    /// When it was asked for. `None`: nothing was listed yet.
    pub(super) asked_at: Option<Timestamp>,
    pub(super) listing: Option<Arc<Listing>>,
    /// Why the last try failed; what was listed before it stays.
    pub(super) error: Option<String>,
    /// The last listing that was complete: whoever it left out is over.
    complete: u64,
    /// The sessions it had, or a later listing.
    seen: HashSet<String>,
    /// The repositories git was silent about at the last listing.
    silent: Vec<std::path::PathBuf>,
}

impl Newest {
    /// Notes where git is silent. Says whether that is new.
    pub(super) fn hears(&mut self, silent: Vec<Long>) -> bool {
        let silent: Vec<_> = silent.into_iter().map(|long| long.root).collect();
        let new = self.silent != silent;
        self.silent = silent;
        new
    }

    /// Takes a listing in. Says whether a person would see a difference.
    pub(super) fn take(&mut self, listing: Listing, asked_at: Timestamp) -> bool {
        self.count += 1;
        let before: HashMap<&str, &ListedSession> = self
            .listing
            .as_deref()
            .map(|listing| by_id(&listing.sessions))
            .unwrap_or_default();
        let mut moved = HashMap::with_capacity(listing.sessions.len());
        let mut differs = self.listing.is_none() || before.len() != listing.sessions.len();
        for session in &listing.sessions {
            let id = session.key.id.as_str();
            let same = before.get(id).is_some_and(|before| *before == session);
            differs |= !same;
            let at = match self.moved.get(id) {
                Some(at) if same => *at,
                _ => self.count,
            };
            moved.insert(id.to_owned(), at);
        }
        if listing.complete {
            self.complete = self.count;
            self.seen.clear();
        }
        self.seen.extend(moved.keys().cloned());
        self.moved = moved;
        self.listing = Some(Arc::new(listing));
        self.asked_at = Some(asked_at);
        if differs {
            self.changed = self.count;
        }
        self.error.take().is_some() || differs
    }

    /// Notes that a try failed. Says whether that is new.
    pub(super) fn fail(&mut self, why: &str) -> bool {
        let new = self.error.as_deref() != Some(why);
        self.error = Some(why.to_owned());
        new
    }

    /// Whether something was listed that a reading of the listing `count` does
    /// not know.
    pub(super) fn is_ahead_of(&self, count: u64) -> bool {
        self.changed > count
    }

    /// Whether a complete listing after the listing `count` left the session out, and
    /// none has had it since: one that is not complete takes nothing of that back.
    fn left_out(&self, session: &str, count: u64) -> bool {
        self.is_ahead_of(count) && self.complete > count && !self.seen.contains(session)
    }

    /// Whether the session moved since the listing `count`: it changed, or it
    /// came, and maybe went back to what it was then.
    fn moved_since(&self, session: &str, count: u64) -> bool {
        self.moved.get(session).is_some_and(|at| *at > count)
    }
}

fn by_id(sessions: &[ListedSession]) -> HashMap<&str, &ListedSession> {
    sessions
        .iter()
        .map(|session| (session.key.id.as_str(), session))
        .collect()
}

/// The last reading, with the states of the newest listing on it.
///
/// - An agent that did not move is as it was read.
/// - One that moved has its new state and keeps its numbers. Its work is not
///   finished: only git says that.
/// - One that came has a card without numbers.
/// - One that ended is over at once, whatever an older reading still says, and keeps
///   its numbers: what became of its work is not known yet. Work that was there to be
///   read still is when it did nothing since. A listing that is not
///   complete does not prove an end by leaving a session out, nor does any for a
///   session whose question is still open ([`crate::waits::unlisted`]).
/// - A session is over beside another one of its own program: the one it went on in
///   after `/clear`.
pub(super) fn now(last: &Published, newest: &Newest, without_git: &Sources) -> Now {
    let mut view = last.view.clone();
    view.error = newest.error.clone().or_else(|| last.broken.clone());
    let mut now = Now {
        living: HashSet::new(),
        unread: HashSet::new(),
        rested: HashSet::new(),
        whole: last.whole,
        reading: last.since,
        view,
    };
    let agents = &mut now.view.agents;
    now.unread.clone_from(&last.behind);
    now.rested.clone_from(&last.still);
    if !last.whole {
        now.unread = agents.iter().map(|card| card.session_id.clone()).collect();
    }
    let Some(listing) = newest.listing.as_deref() else {
        return now;
    };
    now.view.updated_at = newest.asked_at;
    let living: Vec<_> = listing.sessions.iter().filter(|one| one.alive).collect();
    now.living = living.iter().map(|one| one.key.id.clone()).collect();
    let mut came = Vec::new();
    for &session in &living {
        let id = &session.key.id;
        if !newest.moved_since(id, last.count) {
            continue;
        }
        match agents.iter_mut().find(|card| card.session_id == *id) {
            Some(card) => put(session, card, without_git),
            None if last.unseen.iter().any(|card| card.session_id == *id) => continue,
            None => came.push(session.clone()),
        }
        now.rested.remove(id);
        now.unread.insert(id.clone());
    }
    let listed = by_id(&listing.sessions);
    // It ended, and that is all it did.
    let rested = |card: &AgentCard| {
        let digest = without_git.digest(&card.session_id);
        let same = |digest: &Digest| digest.facts().activity == card.hooks.activity;
        last.whole && !busy(&card.state) && digest.as_deref().is_some_and(same)
    };
    let asks = |id: &str| {
        let digest = without_git.digest(id);
        digest.is_some_and(|digest| {
            digest.left.is_none() && digest.asked.as_ref().is_some_and(|asked| !asked.cut)
        })
    };
    for card in agents.iter_mut().filter(|card| card.alive) {
        let id = &card.session_id;
        if now.living.contains(id) {
            continue;
        }
        let was_read = now.unread.insert(id.clone()) || now.rested.contains(id);
        let went_on = card.pid.is_some() && living.iter().any(|one| one.pid == card.pid);
        let state = match listed.get(id.as_str()) {
            Some(session) => session.state.clone(),
            None if went_on || newest.left_out(id, last.count) && !asks(id) => AgentState::Stopped,
            None => continue,
        };
        let finished = card.finished_work;
        let rested = was_read && !went_on && rested(card);
        end(card, state);
        if rested {
            now.rested.insert(card.session_id.clone());
            card.finished_work = finished;
        } else {
            now.rested.remove(&card.session_id);
        }
    }
    // One that came and ended before git was read for it.
    for session in listing.sessions.iter().filter(|one| !one.alive) {
        let id = &session.key.id;
        let mut known = agents.iter().chain(&last.unseen);
        if newest.moved_since(id, last.count) && !known.any(|card| card.session_id == *id) {
            came.push(session.clone());
            now.unread.insert(id.clone());
        }
    }
    if !came.is_empty() {
        let came = Listing {
            sessions: came,
            ..listing.clone()
        };
        let mut new = cards(&came, without_git, &mut Memory::default());
        new.retain(|card| !without_git.ignored.covers(&card.cwd));
        agents.extend(new);
    }
    sort(agents);
    now
}

/// Says on its card that a session is over. Nothing else: Claude Code lists an ended
/// one where it was launched, and its work is where it was read.
fn end(card: &mut AgentCard, state: AgentState) {
    card.alive = false;
    card.pid = None;
    card.waiting_for = waiting_for(&state);
    card.state = state;
    card.finished_work = false;
}

/// Puts what the listing says of a living session on the card git was read for.
fn put(session: &ListedSession, card: &mut AgentCard, sources: &Sources) {
    card.name.clone_from(&session.name);
    card.background = session.background;
    card.handle.clone_from(&session.handle);
    card.alive = session.alive;
    card.pid = session.pid;
    card.started_at = session.started_at;
    card.state = session.state.clone();
    card.waiting_for = waiting_for(&session.state);
    card.hooks = sources
        .digest(&session.key.id)
        .map_or_else(HookFacts::default, |digest| digest.facts());
    card.finished_work = false;
    // The numbers are those of a folder.
    if card.cwd != session.cwd {
        card.cwd.clone_from(&session.cwd);
        card.repo = None;
        card.git = None;
        card.git_error = None;
        card.git_silence = None;
    }
}

#[cfg(test)]
mod tests {
    use volee_core::finished::Activity;
    use volee_core::harness::{HarnessKind, SessionKey};
    use volee_proto::methods::{GitFacts, RepoFacts};

    use super::super::tests::no_sources;
    use super::super::{AgentsView, Stand, since};
    use super::*;

    fn card(id: &str) -> AgentCard {
        let mut whole = whole(&[session(id, AgentState::Idle)]);
        AgentCard {
            name: Some(id.to_owned()),
            ..whole.view.agents.remove(0)
        }
    }

    fn session(id: &str, state: AgentState) -> ListedSession {
        ListedSession {
            alive: true,
            ..ListedSession::new(SessionKey::claude(id), "/nowhere/at/all", state)
        }
    }

    fn listing(sessions: &[ListedSession]) -> Listing {
        Listing {
            harness: HarnessKind::ClaudeCode,
            sessions: sessions.to_vec(),
            complete: true,
        }
    }

    fn take(newest: &mut Newest, sessions: &[ListedSession]) -> bool {
        let at = i64::try_from(newest.count).unwrap() + 1;
        newest.take(listing(sessions), Timestamp::from_millis(at))
    }

    fn ahead_by_three() -> GitFacts {
        GitFacts {
            ahead: 3,
            unique: 3,
            behind: 0,
            dirty: false,
            merged: false,
            merged_commit: None,
            merged_into: None,
            diff: volee_core::delivery::DiffStat::default(),
            push: volee_core::delivery::PushState::NoRemote,
            merge_source: None,
            merge_unknown: None,
            pull_request: None,
            taken_by: None,
            lines_landed: None,
        }
    }

    /// What git said of the sessions of the first listing: work to read when they
    /// rest.
    fn whole(sessions: &[ListedSession]) -> Published {
        let mut agents = cards(
            &listing(sessions),
            &no_sources(None),
            &mut Memory::default(),
        );
        for card in &mut agents {
            card.repo = Some(RepoFacts {
                name: "shop".to_owned(),
                root: "/nowhere".into(),
                worktree: None,
                branch: Some("cart".to_owned()),
                base: None,
                base_source: None,
            });
            card.git = Some(ahead_by_three());
            card.finished_work = card.state == AgentState::Idle;
        }
        Published {
            view: AgentsView {
                agents,
                ..AgentsView::default()
            },
            whole: true,
            count: 1,
            since: 1,
            unseen: Vec::new(),
            behind: HashSet::new(),
            still: HashSet::new(),
            broken: None,
        }
    }

    fn on_screen(last: &Published, newest: &Newest) -> Now {
        now(last, newest, &no_sources(None))
    }

    fn one<'a>(now: &'a Now, id: &str) -> &'a AgentCard {
        let mut agents = now.view.agents.iter();
        agents.find(|card| card.session_id == id).expect("a card")
    }

    #[test]
    fn a_state_that_changed_shows_with_the_last_numbers_and_no_finished_work() {
        let mut newest = Newest::default();
        let before = [
            session("a", AgentState::Working),
            session("b", AgentState::Idle),
        ];
        assert!(take(&mut newest, &before));
        let read = whole(&before);
        assert!(!newest.is_ahead_of(1));

        let after = [
            session("a", AgentState::Idle),
            session("b", AgentState::Working),
        ];
        assert!(take(&mut newest, &after));
        assert!(newest.is_ahead_of(1));
        let view = on_screen(&read, &newest);
        assert!(view.unread.contains("a") && view.unread.contains("b"));
        assert_eq!(one(&view, "a").state, AgentState::Idle);
        assert_eq!(one(&view, "a").git.as_ref().unwrap().ahead, 3);
        assert!(!one(&view, "a").finished_work, "git has not said so");
        assert_eq!(one(&view, "b").state, AgentState::Working);
        assert!(!one(&view, "b").finished_work, "it works again");
    }

    /// A reading that lasts is of an old listing: it says what git knew then, and
    /// takes no state back.
    #[test]
    fn a_slow_reading_never_takes_a_newer_state_back() {
        let mut newest = Newest::default();
        let rests = [session("a", AgentState::Idle)];
        let works = [session("a", AgentState::Working)];
        take(&mut newest, &rests);
        take(&mut newest, &works);
        let mut late = whole(&rests);
        assert_eq!(
            one(&on_screen(&late, &newest), "a").state,
            AgentState::Working
        );
        // It changed twice, and is back where that reading saw it: what it did
        // meanwhile was not read.
        take(&mut newest, &rests);
        let view = on_screen(&late, &newest);
        assert_eq!(one(&view, "a").state, AgentState::Idle);
        assert!(!one(&view, "a").finished_work);
        assert!(view.unread.contains("a"));
        // Read since.
        assert!(!newest.is_ahead_of(3));
        late.count = 3;
        let view = on_screen(&late, &newest);
        assert!(one(&view, "a").finished_work && view.unread.is_empty());
    }

    #[test]
    fn one_that_came_has_no_number_and_one_that_ended_keeps_its_own() {
        let mut newest = Newest::default();
        let before = [
            session("a", AgentState::Idle),
            session("gone", AgentState::Idle),
            session("over", AgentState::Idle),
        ];
        take(&mut newest, &before);
        let mut read = whole(&before);
        read.unseen = whole(&[session("hidden", AgentState::Working)]).view.agents;
        let before = read.clone();
        let mut over = session("over", AgentState::Stopped);
        over.alive = false;
        let after = [
            session("a", AgentState::Idle),
            over,
            session("new", AgentState::Working),
            session("hidden", AgentState::Working),
        ];
        assert!(take(&mut newest, &after));
        let view = on_screen(&read, &newest);
        assert!(
            view.view
                .agents
                .iter()
                .all(|card| card.session_id != "hidden")
        );
        let new = one(&view, "new");
        assert!(new.git.is_none() && new.repo.is_none() && !new.finished_work);
        let was = |id: &str| {
            let mut agents = before.view.agents.iter();
            agents.find(|card| card.session_id == id).unwrap()
        };
        assert_eq!(one(&view, "a"), was("a"));
        for id in ["gone", "over"] {
            let card = one(&view, id);
            assert!(!card.alive && !card.finished_work, "{id}");
            assert_eq!(card.state, AgentState::Stopped);
            assert_eq!((&card.git, &card.repo), (&was(id).git, &was(id).repo));
            assert_eq!(card.cwd, was(id).cwd);
        }
        let mut unread: Vec<_> = view.unread.iter().map(String::as_str).collect();
        unread.sort_unstable();
        assert_eq!(
            unread,
            ["gone", "new", "over"],
            "git was not read for those"
        );
        assert!(view.living.contains("new") && !view.living.contains("gone"));
    }

    /// `/clear`: the same program, in another session.
    #[test]
    fn a_session_whose_program_went_on_in_another_one_is_over() {
        let mut newest = Newest::default();
        let of = |id: &str, pid: u32| ListedSession {
            pid: Some(pid),
            ..session(id, AgentState::Idle)
        };
        let before = [of("a", 10), of("quit", 11)];
        take(&mut newest, &before);
        let read = whole(&before);
        // That one proves its end whatever else the listing leaves out.
        let part = Listing {
            complete: false,
            ..listing(&[of("b", 10)])
        };
        newest.take(part, Timestamp::from_millis(9));
        let view = on_screen(&read, &newest);
        assert!(!one(&view, "a").alive);
        assert!(one(&view, "b").alive);
        assert!(one(&view, "quit").alive, "only left out");
        take(&mut newest, &[of("b", 10)]);
        let view = on_screen(&read, &newest);
        assert!(!one(&view, "a").alive);
        assert!(!one(&view, "quit").alive, "left out of all there is");
    }

    /// A slow git: its reading of an older listing comes after the agent ended.
    #[test]
    fn one_that_ended_never_comes_back_with_an_older_reading() {
        for listed_ended in [false, true] {
            let mut newest = Newest::default();
            let lead = session("lead", AgentState::Idle);
            let runs = ListedSession {
                pid: Some(10),
                ..session("a", AgentState::Idle)
            };
            take(&mut newest, std::slice::from_ref(&lead));
            let first = whole(std::slice::from_ref(&lead));
            take(&mut newest, &[lead.clone(), runs.clone()]);
            let late = Published {
                count: 2,
                since: 2,
                ..whole(&[lead.clone(), runs.clone()])
            };
            let mut after = vec![lead];
            if listed_ended {
                after.push(ListedSession {
                    alive: false,
                    ..session("a", AgentState::Stopped)
                });
            }
            take(&mut newest, &after);
            // Git was not read since it came: only a listing can say that it ended.
            let view = on_screen(&first, &newest);
            let card = view.view.agents.iter().find(|card| card.session_id == "a");
            assert_eq!(card.is_some(), listed_ended);
            assert!(card.is_none_or(|card| !card.alive && card.git.is_none()));
            assert_eq!(view.unread.contains("a"), listed_ended);
            // The older reading ends, and has it alive.
            let view = on_screen(&late, &newest);
            let card = one(&view, "a");
            assert!(!card.alive && card.pid.is_none() && !card.finished_work);
            assert!(card.git.is_some() && view.unread.contains("a"));
            // The same agent again, in another program.
            let again = ListedSession {
                pid: Some(11),
                ..session("a", AgentState::Idle)
            };
            take(&mut newest, &[again]);
            let view = on_screen(&late, &newest);
            assert_eq!(
                (one(&view, "a").alive, one(&view, "a").pid),
                (true, Some(11))
            );
        }
    }

    /// Claude Code lists an ended session of the background where it was launched.
    #[test]
    fn one_that_ended_keeps_the_folder_it_worked_in() {
        let mut newest = Newest::default();
        let before = [session("a", AgentState::Working)];
        take(&mut newest, &before);
        let read = whole(&before);
        let ended = ListedSession {
            alive: false,
            ..ListedSession::new(SessionKey::claude("a"), "/launched", AgentState::Done)
        };
        take(&mut newest, &[ended]);
        let view = on_screen(&read, &newest);
        let card = one(&view, "a");
        assert!(!card.alive);
        assert_eq!(card.state, AgentState::Done);
        assert_eq!(card.cwd, read.view.agents[0].cwd);
        assert!(card.git.is_some() && card.repo.is_some());
    }

    /// What it asked is still for the person to answer ([`crate::waits::unlisted`]).
    #[test]
    fn a_session_that_asks_is_not_over_because_a_listing_leaves_it_out() {
        let store = volee_store::Store::open_in_memory().unwrap();
        let payload =
            r#"{"tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Which?"}]}}"#;
        let says = |id: &str, name: &str, payload: &str| {
            let event = volee_store::NewHookEvent {
                received_at: 1,
                event: name.to_owned(),
                session_id: Some(id.to_owned()),
                cwd: None,
                payload: payload.to_owned(),
            };
            store.append_hook_event(&event).unwrap();
        };
        let ids = ["asks", "left", "quit"];
        for id in ids {
            says(id, "UserPromptSubmit", "{}");
        }
        says("asks", "PermissionRequest", payload);
        says("left", "PermissionRequest", payload);
        says("left", "SessionEnd", r#"{"reason":"other"}"#);
        let sources = Sources {
            store: Some(Arc::new(std::sync::Mutex::new(store))),
            ..no_sources(None)
        };
        let mut newest = Newest::default();
        let before = ids.map(|id| session(id, AgentState::Idle));
        take(&mut newest, &before);
        let read = whole(&before);
        take(&mut newest, &[]);
        let view = now(&read, &newest, &sources);
        let alive = ids.map(|id| one(&view, id).alive);
        assert_eq!(alive, [true, false, false], "{ids:?}");
        assert!(view.unread.contains("asks"));
    }

    /// Claude Code left it out of a complete listing, and the next one says nothing of
    /// those it lacks.
    #[test]
    fn a_listing_that_is_not_complete_brings_nobody_back() {
        let mut newest = Newest::default();
        let (lead, a) = (
            session("lead", AgentState::Idle),
            session("a", AgentState::Idle),
        );
        let part = |sessions: &[ListedSession]| Listing {
            complete: false,
            ..listing(sessions)
        };
        let at = Timestamp::from_millis(9);
        take(&mut newest, &[lead.clone(), a.clone()]);
        let read = whole(&[lead.clone(), a.clone()]);
        newest.take(part(std::slice::from_ref(&lead)), at);
        assert!(
            one(&on_screen(&read, &newest), "a").alive,
            "nothing proves it"
        );
        take(&mut newest, std::slice::from_ref(&lead));
        assert!(!one(&on_screen(&read, &newest), "a").alive);
        newest.take(part(std::slice::from_ref(&lead)), at);
        assert!(!one(&on_screen(&read, &newest), "a").alive);
        // It is there again, then left out by a listing that proves nothing.
        newest.take(part(&[lead.clone(), a]), at);
        assert!(one(&on_screen(&read, &newest), "a").alive);
        newest.take(part(&[lead]), at);
        assert!(one(&on_screen(&read, &newest), "a").alive);
    }

    /// Its work is there to be read as before: only its session is over.
    #[test]
    fn finished_work_stays_to_read_when_its_agent_only_ends() {
        let store = volee_store::Store::open_in_memory().unwrap();
        let says = |id: &str, name: &str, at: i64| {
            let event = volee_store::NewHookEvent {
                received_at: at,
                event: name.to_owned(),
                session_id: Some(id.to_owned()),
                cwd: None,
                payload: "{}".to_owned(),
            };
            store.append_hook_event(&event).unwrap();
        };
        for id in ["rests", "worked"] {
            says(id, "UserPromptSubmit", 1);
            says(id, "Stop", 2);
        }
        let before = ["rests", "worked"].map(|id| session(id, AgentState::Idle));
        let mut read = whole(&before);
        let done = Activity {
            last_activity_at: Some(1),
            last_stop_at: Some(2),
        };
        for card in &mut read.view.agents {
            card.hooks.activity = done;
        }
        // Git was not read for that turn.
        says("worked", "UserPromptSubmit", 3);
        says("worked", "Stop", 4);
        for id in ["rests", "worked"] {
            says(id, "SessionEnd", 5);
        }
        let sources = Sources {
            store: Some(Arc::new(std::sync::Mutex::new(store))),
            ..no_sources(None)
        };
        let mut newest = Newest::default();
        take(&mut newest, &before);
        take(&mut newest, &[]);
        let view = now(&read, &newest, &sources);
        let said = |id: &str| (one(&view, id).alive, one(&view, id).finished_work);
        assert_eq!(said("rests"), (false, true));
        assert_eq!(said("worked"), (false, false));
        assert!(view.unread.contains("rests"), "no act rests on its numbers");
        assert!(view.rested.contains("rests") && !view.rested.contains("worked"));

        // The next reading, while git is still at it: the same, and once more.
        let mut late = read.clone();
        late.behind = HashSet::from(["rests", "worked"].map(str::to_owned));
        late.still = HashSet::from(["rests".to_owned()]);
        for card in &mut late.view.agents {
            card.finished_work = card.session_id == "rests";
        }
        for last in [
            Published {
                count: 2,
                ..late.clone()
            },
            late,
        ] {
            let view = now(&last, &newest, &sources);
            assert!(one(&view, "rests").finished_work && !one(&view, "worked").finished_work);
            assert!(view.unread.contains("rests") && view.rested.contains("rests"));
            assert!(!view.rested.contains("worked"));
        }
    }

    #[test]
    fn a_listing_that_fails_takes_nothing_away_and_is_said_once() {
        let mut newest = Newest::default();
        let sessions = [session("a", AgentState::Idle)];
        take(&mut newest, &sessions);
        let read = whole(&sessions);
        assert!(newest.fail("no answer"));
        assert!(!newest.fail("no answer"));
        let now = on_screen(&read, &newest);
        assert_eq!(now.view.error.as_deref(), Some("no answer"));
        assert_eq!(now.view.agents, read.view.agents);
        // Nor does a reading that broke, which is said too.
        let broken = Published {
            broken: Some("it broke".to_owned()),
            ..read.clone()
        };
        let quiet = Newest {
            error: None,
            ..newest.clone()
        };
        let now = on_screen(&broken, &quiet);
        assert_eq!(now.view.error.as_deref(), Some("it broke"));
        // It works again, and that is news though nobody moved.
        assert!(take(&mut newest, &sessions));
        assert!(!newest.is_ahead_of(1));
        assert!(!take(&mut newest, &sessions), "nothing to show again");
    }

    /// Work is merged by itself only when nobody who did it may be at it again.
    #[test]
    fn who_works_is_asked_of_the_whole_crew_and_of_whoever_is_in_its_folders() {
        let dir = tempfile::tempdir().unwrap();
        let (hers, other) = (dir.path().join("hers"), dir.path().join("other"));
        for tree in [&hers, &other] {
            std::fs::create_dir_all(tree.join(".git")).unwrap();
        }
        let agents = super::super::Agents::none();
        let lead = session("lead", AgentState::Idle);
        take(&mut agents.newest(), std::slice::from_ref(&lead));
        *agents.published.lock().unwrap() = Some(whole(std::slice::from_ref(&lead)));
        let may = |works: &str, cwd: &std::path::Path| {
            let at_work = ListedSession {
                cwd: cwd.to_owned(),
                ..session(works, AgentState::Working)
            };
            take(
                &mut agents.newest(),
                &[session("lead", AgentState::Idle), at_work],
            );
            let its = ["lead".to_owned(), "worker".to_owned()];
            match agents.stand(&its, std::slice::from_ref(&hers)) {
                Stand::Works(name) => name == super::super::called(&card(works)),
                other => {
                    assert_eq!(other, Stand::Rests);
                    false
                }
            }
        };
        assert!(may("worker", &other), "one of the crew");
        assert!(may("cleared", &hers), "another life of one");
        assert!(!may("stranger", &other));
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&hers, &link).unwrap();
        assert!(may("linked", &link), "the same folder");
        // It worked and rests again, all since git was read.
        take(
            &mut agents.newest(),
            &[
                session("lead", AgentState::Idle),
                session("worker", AgentState::Idle),
            ],
        );
        let mut read = whole(&[
            session("lead", AgentState::Idle),
            session("worker", AgentState::Idle),
        ]);
        let its = ["lead".to_owned(), "worker".to_owned()];
        *agents.published.lock().unwrap() = Some(read.clone());
        assert_eq!(agents.stand(&its, &[]), Stand::Moved, "moved since");
        read.count = agents.newest().count;
        *agents.published.lock().unwrap() = Some(read);
        assert_eq!(agents.stand(&its, &[]), Stand::Rests, "read since");
        agents.newest().fail("no answer");
        let nobody_knows = Stand::Unlisted("no answer".to_owned());
        assert_eq!(agents.stand(&[], &[]), nobody_knows);
    }

    /// A prompt is known by its hook before Claude Code lists the agent as working.
    #[test]
    fn what_an_agent_does_since_git_was_read_is_in_its_state_and_its_hooks() {
        let did = |activity, stop| Activity {
            last_activity_at: activity,
            last_stop_at: stop,
        };
        let is = |state: AgentState, moved, did| {
            let card = AgentCard { state, ..card("a") };
            since(&card, moved, did)
        };
        let works = || Stand::Works("a".to_owned());
        let rested = did(Some(1), Some(2));
        assert_eq!(is(AgentState::Idle, false, rested), Stand::Rests);
        assert_eq!(is(AgentState::Working, false, rested), works());
        assert_eq!(is(AgentState::Idle, true, did(Some(3), Some(2))), works());
        assert_eq!(
            is(AgentState::Idle, true, did(Some(3), Some(4))),
            Stand::Moved
        );
        // No hook ever came of it: nothing says that it works.
        assert_eq!(is(AgentState::Idle, true, did(None, None)), Stand::Moved);
        // Whoever waits for the person is named, or nothing would say why nothing goes.
        let waits = || AgentState::NeedsInput {
            request: volee_core::state::InputRequest::Permission { tool: None },
        };
        for moved in [false, true] {
            assert_eq!(is(waits(), moved, rested), Stand::Asks("a".to_owned()));
        }
    }
}
