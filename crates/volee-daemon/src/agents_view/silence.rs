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
