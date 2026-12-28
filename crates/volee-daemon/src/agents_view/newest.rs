//! The newest listing, and what is known of the agents from it while git is still
//! read. A listing takes a tenth of a second, git takes seconds over many
//! agents: a state that changed does not wait for a number. What acts on a number
//! asks which agents git was not read for since they moved.

use std::collections::{HashMap, HashSet};

use super::{
    AgentCard, Arc, HookFacts, ListedSession, Listing, Memory, Now, Published, Sources, Timestamp,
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
    /// The folder git was silent about at the last listing.
    silent: Option<std::path::PathBuf>,
}

impl Newest {
    /// Notes the folder git is silent about. Says whether that is new.
    pub(super) fn hears(&mut self, silent: Option<std::path::PathBuf>) -> bool {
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

/// The last reading, with the states of the newest listing on it.
///
/// - An agent that did not move is as it was read.
/// - One that moved has its new state and keeps its numbers. Its work is not
///   finished: only git says that.
/// - One that came has a card without numbers.
/// - One that ended stays as it was: what became of its work is not known yet. But
///   not beside another session of its own program, the one it went on in after
///   `/clear`: it is over.
pub(super) fn now(last: &Published, newest: &Newest, without_git: &Sources) -> Now {
    let mut view = last.view.clone();
    view.error = newest.error.clone().or_else(|| last.broken.clone());
    let mut now = Now {
        living: HashSet::new(),
        unread: HashSet::new(),
        whole: last.whole,
        reading: last.since,
        view,
    };
    let agents = &mut now.view.agents;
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
        now.unread.insert(id.clone());
    }
    for card in agents.iter_mut().filter(|card| card.alive) {
        if now.living.contains(&card.session_id) {
            continue;
        }
        now.unread.insert(card.session_id.clone());
        if card.pid.is_some() && living.iter().any(|one| one.pid == card.pid) {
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
        agents.extend(new);
    }
    sort(agents);
    now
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
    use volee_core::harness::{HarnessKind, SessionKey};
    use volee_core::state::AgentState;
    use volee_proto::methods::{GitFacts, RepoFacts};

    use super::super::AgentsView;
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
    fn one_that_came_has_no_number_and_one_that_ended_stays_as_it_was() {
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
        for id in ["a", "gone", "over"] {
            let was = before.view.agents.iter().find(|card| card.session_id == id);
            assert_eq!(Some(one(&view, id)), was);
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
        take(&mut newest, &[of("b", 10)]);
        let view = on_screen(&read, &newest);
        assert!(!one(&view, "a").alive);
        assert!(one(&view, "b").alive);
        assert!(one(&view, "quit").alive);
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
    fn who_may_work_is_asked_of_the_whole_crew_and_of_whoever_is_in_its_folders() {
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
            agents.may_work(
                &["lead".to_owned(), "worker".to_owned()],
                std::slice::from_ref(&hers),
            )
        };
        assert!(may("worker", &other), "one of the crew");
        assert!(may("came-by-clear", &hers), "another life of one");
        assert!(!may("stranger", &other));
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&hers, &link).unwrap();
        assert!(may("came-by-a-link", &link), "the same folder");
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
        assert!(agents.may_work(&its, &[]), "moved since");
        read.count = agents.newest().count;
        *agents.published.lock().unwrap() = Some(read);
        assert!(!agents.may_work(&its, &[]), "read since");
        agents.newest().fail("no answer");
        assert!(agents.may_work(&[], &[]), "nobody knows");
    }
}
