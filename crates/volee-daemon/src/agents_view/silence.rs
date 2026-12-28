//! What stays of an agent while git does not say what its work is: the last numbers,
//! with since when. They are there to be seen; no act rests on them (ADR 0075).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use volee_core::finished::Activity;
use volee_proto::reread::GitSilence;

use super::{AgentCard, Bases, GitFacts, Now, RepoFacts, Timestamp, busy, git_root};

/// A question git has not answered for this long is said, before git is given up on.
pub(super) const SAID_AFTER: Duration = Duration::from_secs(5);

/// The question that is asked now.
#[derive(Clone, Debug)]
pub(super) struct Asked {
    /// The top of the worktree it is about.
    pub(super) folder: PathBuf,
    /// The forge is asked, not git.
    pub(super) forge: bool,
    at: Timestamp,
    from: Instant,
}

impl Asked {
    pub(super) fn new(folder: &Path, forge: bool) -> Self {
        Self {
            folder: folder.to_owned(),
            forge,
            at: super::now(),
            from: Instant::now(),
        }
    }

    /// Whether git has been silent for long enough to say so.
    pub(super) fn is_long(&self) -> bool {
        !self.forge && self.from.elapsed() >= SAID_AFTER
    }

    /// What is said once git gave nothing, or takes long.
    pub(super) fn silence(&self, fails: bool) -> GitSilence {
        let root = volee_git::main_checkout(&self.folder);
        let root = root.as_deref().unwrap_or(&self.folder);
        let name = root.file_name().unwrap_or(root.as_os_str());
        GitSilence {
            repo: name.to_string_lossy().into_owned(),
            since: self.at.as_millis(),
            fails,
            known: false,
        }
    }
}

/// Why git gave nothing for a folder.
#[derive(Clone, Debug)]
pub(super) struct Failure {
    pub(super) why: String,
    pub(super) silence: GitSilence,
}

/// What a session had done: the same later, it did nothing since.
type Did = Vec<(String, Option<Activity>)>;

/// The last answer of git for a card.
#[derive(Clone, Debug)]
struct Kept {
    repo: Option<RepoFacts>,
    git: Option<GitFacts>,
    finished: bool,
    did: Option<Did>,
}

/// The last answers of git, and since when it gives none.
#[derive(Debug, Default)]
pub(super) struct Last {
    /// By session and folder: an agent that is elsewhere now keeps nothing.
    own: HashMap<(String, PathBuf), Kept>,
    /// The same for the work of a mission, shown on its coordinator.
    missions: HashMap<(String, PathBuf), Kept>,
    /// By the top of a worktree.
    since: HashMap<PathBuf, i64>,
}

/// Whose work a card says.
#[derive(Clone, Copy, Debug)]
pub(super) enum Work<'a> {
    Own,
    /// That of a mission, with what those who did it had done; `None` while one of
    /// them is at work.
    Mission(Option<&'a Did>),
}

impl Last {
    /// Notes whether git answered for the worktree `top`. A silence that lasts has one
    /// start.
    pub(super) fn note(&mut self, top: &Path, failed: Option<&mut GitSilence>) {
        match failed {
            Some(silence) => {
                let first = self.since.entry(top.to_owned());
                silence.since = *first.or_insert(silence.since);
            }
            None => {
                self.since.remove(top);
            }
        }
    }

    fn of(&mut self, work: Work<'_>) -> &mut HashMap<(String, PathBuf), Kept> {
        match work {
            Work::Own => &mut self.own,
            Work::Mission(_) => &mut self.missions,
        }
    }

    /// Keeps what git just said of `folder`, which is on `card`.
    pub(super) fn keep(&mut self, card: &AgentCard, folder: &Path, work: Work<'_>) {
        let kept = Kept {
            repo: card.repo.clone(),
            git: card.git.clone(),
            finished: card.finished_work,
            did: did(card, work),
        };
        let key = (card.session_id.clone(), folder.to_owned());
        self.of(work).insert(key, kept);
    }

    /// Puts on `card` what git last said of `folder`, now that it says nothing, unless
    /// it has numbers read now: then git is silent about one of its workers. The work is
    /// still there to be read when it was, and nobody did anything since.
    pub(super) fn put(
        &mut self,
        card: &mut AgentCard,
        folder: &Path,
        failure: Failure,
        work: Work<'_>,
    ) {
        let key = (card.session_id.clone(), folder.to_owned());
        let now = did(card, work);
        let kept = self.of(work).get(&key);
        let mut silence = failure.silence;
        if card.repo.is_none() {
            card.repo = kept.and_then(|kept| kept.repo.clone());
            card.git = kept.and_then(|kept| kept.git.clone());
        }
        silence.known = card.git.is_some();
        card.finished_work = !busy(&card.state)
            && now.is_some()
            && kept.is_some_and(|kept| kept.finished && kept.did == now);
        card.git_error = Some(failure.why);
        card.git_silence = Some(silence);
    }

    /// Forgets the sessions that have no card any more, and the folders that are gone.
    pub(super) fn forget(&mut self, cards: &[AgentCard]) {
        let there = |(session, _): &(String, PathBuf)| {
            let mut cards = cards.iter();
            cards.any(|card| card.session_id == *session)
        };
        self.own.retain(|key, _| there(key));
        self.missions.retain(|key, _| there(key));
        self.since.retain(|folder, _| folder.is_dir());
    }
}

fn did(card: &AgentCard, work: Work<'_>) -> Option<Did> {
    let mut all = vec![(card.session_id.clone(), Some(card.hooks.activity))];
    if let Work::Mission(crew) = work {
        all.extend(crew?.iter().cloned());
    }
    Some(all)
}

/// What the workers on the branch of `tree`, and whoever else is in their folders, had
/// done. `None` while one of them is at work.
pub(super) fn crew(
    cards: &[AgentCard],
    bases: &Bases,
    tree: &volee_proto::records::MissionTree,
) -> Option<Did> {
    let mut found = Did::new();
    for (record, seat) in bases.on(tree) {
        let mut listed = false;
        for card in cards {
            let its = super::is_of(card, record, seat);
            if !its && !crate::acts::inside_dir(&card.cwd, &seat.folder) {
                continue;
            }
            if busy(&card.state) {
                return None;
            }
            listed |= its;
            found.push((card.session_id.clone(), Some(card.hooks.activity)));
        }
        // It is starting, or it is no more.
        if !listed {
            found.push((record.id.clone(), None));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.dedup();
    Some(found)
}

/// Says on the agents of its repository that git has been silent for a while, though
/// it is not given up on yet: that takes longer than a person waits.
pub(super) fn mark(now: &mut Now, asked: &Asked) {
    if !asked.is_long() {
        return;
    }
    let silence = asked.silence(false);
    let root = volee_git::main_checkout(&asked.folder);
    for card in &mut now.view.agents {
        let its = match &card.repo {
            Some(repo) => Some(&repo.root) == root.as_ref(),
            None => git_root(&card.cwd).as_ref() == Some(&asked.folder),
        };
        // One that is silent already says since when.
        if its && card.git_silence.is_none() {
            card.git_silence = Some(GitSilence {
                known: card.git.is_some(),
                ..silence.clone()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use volee_core::state::AgentState;

    use super::*;

    fn card(id: &str, state: AgentState, stopped_at: i64) -> AgentCard {
        let sources = super::super::tests::no_sources(None);
        let session = volee_core::reconcile::ListedSession {
            alive: true,
            ..volee_core::reconcile::ListedSession::new(
                volee_core::harness::SessionKey::claude(id),
                "/nowhere/shop",
                state,
            )
        };
        let mut card = super::super::card(&session, &sources, &mut super::super::Memory::default());
        card.hooks.activity.last_stop_at = Some(stopped_at);
        card
    }

    fn read(mut card: AgentCard) -> AgentCard {
        card.git = Some(super::super::tests::ahead_by(3));
        card.repo = Some(RepoFacts {
            name: "shop".to_owned(),
            root: "/nowhere/shop".into(),
            worktree: None,
            branch: Some("cart".to_owned()),
            base: Some("main".to_owned()),
            base_source: None,
        });
        card.finished_work = true;
        card
    }

    fn failure(since: i64) -> Failure {
        Failure {
            why: "git did not finish".to_owned(),
            silence: GitSilence {
                repo: "shop".to_owned(),
                since,
                ..GitSilence::default()
            },
        }
    }

    #[test]
    fn the_last_numbers_stay_and_the_work_is_to_read_until_somebody_does_more() {
        let folder = Path::new("/nowhere/shop");
        let mut last = Last::default();
        last.keep(&read(card("a", AgentState::Idle, 5)), folder, Work::Own);
        let mut silent = |state: AgentState, stopped_at: i64, folder: &Path| {
            let mut card = card("a", state, stopped_at);
            last.put(&mut card, folder, failure(7), Work::Own);
            card
        };

        let same = silent(AgentState::Idle, 5, folder);
        assert_eq!(same.git.as_ref().map(|git| git.ahead), Some(3));
        assert!(same.finished_work && same.git_error.is_some());
        let silence = same.git_silence.unwrap();
        assert_eq!((silence.since, silence.known), (7, true));

        let more = silent(AgentState::Idle, 6, folder);
        assert!(more.git.is_some() && !more.finished_work, "it did more");
        assert!(!silent(AgentState::Working, 5, folder).finished_work);
        let elsewhere = silent(AgentState::Idle, 5, Path::new("/nowhere/docs"));
        assert!(elsewhere.git.is_none() && !elsewhere.finished_work);
        assert!(!elsewhere.git_silence.unwrap().known);
    }

    #[test]
    fn the_work_of_a_mission_stays_to_read_while_none_of_its_workers_does_more() {
        let folder = Path::new("/nowhere/mission");
        let did = |at: i64| {
            let done = Activity {
                last_activity_at: None,
                last_stop_at: Some(at),
            };
            vec![("w".to_owned(), Some(done))]
        };
        let mut last = Last::default();
        let lead = || card("lead", AgentState::Idle, 5);
        last.keep(&read(lead()), folder, Work::Mission(Some(&did(3))));
        let mut finished = |crew: Option<&Did>| {
            let mut card = lead();
            last.put(&mut card, folder, failure(7), Work::Mission(crew));
            card.finished_work
        };
        assert!(finished(Some(&did(3))));
        assert!(!finished(Some(&did(4))), "a worker did more");
        assert!(!finished(Some(&Vec::new())), "a worker is no more there");
        assert!(!finished(None), "a worker is at work");
    }

    #[test]
    fn a_silence_that_lasts_starts_once_and_one_answer_ends_it() {
        let top = Path::new("/nowhere/shop");
        let mut last = Last::default();
        let mut since = |at: i64| {
            let mut silence = failure(at).silence;
            last.note(top, Some(&mut silence));
            silence.since
        };
        assert_eq!((since(7), since(9)), (7, 7));
        last.note(top, None);
        let mut silence = failure(11).silence;
        last.note(top, Some(&mut silence));
        assert_eq!(silence.since, 11);
    }
}
