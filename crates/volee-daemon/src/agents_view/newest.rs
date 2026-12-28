//! The newest listing, and what an interface shows from it while git is still
//! read. A listing takes a tenth of a second, git takes seconds over many
//! agents: a state that changed does not wait for a number. Nothing that acts
//! takes its facts from here, only from a whole reading.

use std::collections::HashMap;

use super::{
    AgentCard, AgentsView, Arc, HookFacts, ListedSession, Listing, Memory, Sources, Timestamp,
    cards, sort, waiting_for,
};

/// The last listing that was read, and what moved since each reading of git.
#[derive(Clone, Debug, Default)]
pub(super) struct Newest {
    /// How many listings were read. Each whole reading says which one it is of.
    pub(super) count: u64,
    /// The last one that differed from the one before it.
    pub(super) changed: u64,
    /// The last one each session of the listing differed in.
    moved: HashMap<String, u64>,
    /// When it was asked for. `None`: nothing was listed yet.
    pub(super) asked_at: Option<Timestamp>,
    pub(super) listing: Option<Arc<Listing>>,
    /// Why the last try failed; what was listed before it stays.
    pub(super) error: Option<String>,
}

impl Newest {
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

/// The last whole reading `view`, of the listing `count`, with the states of the
/// newest listing on it.
///
/// - An agent that did not move is as it was read.
/// - One that moved has its new state and keeps its numbers. Its work is not
///   finished: only git says that.
/// - One that came has a card without numbers.
/// - One that ended stays as it was: what became of its work is not known yet. But
///   not beside another session of its own program, the one it went on in after
///   `/clear`: it is over.
pub(super) fn shown(
    view: &AgentsView,
    count: u64,
    newest: &Newest,
    unseen: &[String],
    without_git: &Sources,
) -> AgentsView {
    let mut view = view.clone();
    view.error.clone_from(&newest.error);
    let Some(listing) = newest.listing.as_deref() else {
        return view;
    };
    view.updated_at = newest.asked_at;
    let mut came = Vec::new();
    for session in listing.sessions.iter().filter(|session| session.alive) {
        let id = &session.key.id;
        if !newest.moved_since(id, count) {
            continue;
        }
        match view.agents.iter_mut().find(|card| card.session_id == *id) {
            Some(card) => put(session, card, without_git),
            None if unseen.contains(id) => {}
            None => came.push(session.clone()),
        }
    }
    let living: Vec<_> = listing.sessions.iter().filter(|one| one.alive).collect();
    for card in view.agents.iter_mut().filter(|card| card.pid.is_some()) {
        let here = living.iter().any(|one| one.key.id == card.session_id);
        if !here && living.iter().any(|one| one.pid == card.pid) {
            card.alive = false;
        }
    }
    if !came.is_empty() {
        let came = Listing {
            sessions: came,
            ..listing.clone()
        };
        let mut new = cards(&came, without_git, &mut Memory::default());
        new.retain(|card| !without_git.ignored.covers(&card.cwd));
        view.agents.extend(new);
    }
    sort(&mut view.agents);
    view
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
    }
}

#[cfg(test)]
mod tests {
    use volee_core::harness::{HarnessKind, SessionKey};
    use volee_core::state::AgentState;
    use volee_proto::methods::{GitFacts, RepoFacts};

    use super::super::tests::no_sources;
    use super::*;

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

    /// What git said of the sessions of a listing: work to read when they rest.
    fn whole(sessions: &[ListedSession]) -> AgentsView {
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
        AgentsView {
            agents,
            ..AgentsView::default()
        }
    }

    fn on_screen(view: &AgentsView, count: u64, newest: &Newest) -> AgentsView {
        shown(view, count, newest, &[], &no_sources(None))
    }

    fn one<'a>(view: &'a AgentsView, id: &str) -> &'a AgentCard {
        let mut agents = view.agents.iter();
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
        let view = on_screen(&read, 1, &newest);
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
        let late = whole(&rests);
        assert_eq!(
            one(&on_screen(&late, 1, &newest), "a").state,
            AgentState::Working
        );
        // It changed twice, and is back where that reading saw it: what it did
        // meanwhile was not read.
        take(&mut newest, &rests);
        let view = on_screen(&late, 1, &newest);
        assert_eq!(one(&view, "a").state, AgentState::Idle);
        assert!(!one(&view, "a").finished_work);
        // Read since.
        assert!(!newest.is_ahead_of(3));
        assert!(one(&on_screen(&late, 3, &newest), "a").finished_work);
    }

    #[test]
    fn one_that_came_has_no_number_and_one_that_ended_stays_as_it_was() {
        let mut newest = Newest::default();
        let before = [
            session("a", AgentState::Idle),
            session("gone", AgentState::Idle),
            session("over", AgentState::Idle),
        ];
        take(&mut newest, &before);
        let read = whole(&before);
        let mut over = session("over", AgentState::Stopped);
        over.alive = false;
        let after = [
            session("a", AgentState::Idle),
            over,
            session("new", AgentState::Working),
            session("hidden", AgentState::Working),
        ];
        assert!(take(&mut newest, &after));
        let hidden = ["hidden".to_owned()];
        let view = shown(&read, 1, &newest, &hidden, &no_sources(None));
        assert!(view.agents.iter().all(|card| card.session_id != "hidden"));
        let new = one(&view, "new");
        assert!(new.git.is_none() && new.repo.is_none() && !new.finished_work);
        for id in ["a", "gone", "over"] {
            assert_eq!(one(&view, id), one(&read, id));
        }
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
        take(&mut newest, &[of("b", 10)]);
        let view = on_screen(&read, 1, &newest);
        assert!(!one(&view, "a").alive);
        assert!(one(&view, "b").alive);
        assert_eq!(one(&view, "quit"), one(&read, "quit"));
    }

    #[test]
    fn a_listing_that_fails_takes_nothing_away_and_is_said_once() {
        let mut newest = Newest::default();
        let sessions = [session("a", AgentState::Idle)];
        take(&mut newest, &sessions);
        let read = whole(&sessions);
        assert!(newest.fail("no answer"));
        assert!(!newest.fail("no answer"));
        let view = on_screen(&read, 1, &newest);
        assert_eq!(view.error.as_deref(), Some("no answer"));
        assert_eq!(view.agents, read.agents);
        // It works again, and that is news though nobody moved.
        assert!(take(&mut newest, &sessions));
        assert!(!newest.is_ahead_of(1));
        assert!(!take(&mut newest, &sessions), "nothing to show again");
    }
}
