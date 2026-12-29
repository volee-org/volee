//! What volee does by itself on finished work, one repository beside the other: where git
//! does not answer, only the work of that repository waits.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use tokio::task::{Id, JoinSet};
use volee_proto::methods::AgentCard;

/// The repositories something is being done in.
#[derive(Debug, Default)]
pub(crate) struct ByRepo {
    tasks: JoinSet<()>,
    busy: HashMap<Id, PathBuf>,
    /// Those whose agents changed meanwhile.
    skipped: HashSet<PathBuf>,
}

impl ByRepo {
    /// Does `work` on the cards of each repository. Where it is still at it, not twice:
    /// [`Self::over`] says when to look again, and in which `only` one. Asking for all of
    /// them then would mark as changed each one that is still at it, which names the first
    /// one again when it is over: two repositories would be looked at in turn for ever.
    pub(crate) fn each(
        &mut self,
        cards: Vec<AgentCard>,
        only: Option<&Path>,
        work: impl Fn(&[AgentCard]) + Clone + Send + 'static,
    ) {
        let mut repos: HashMap<PathBuf, Vec<AgentCard>> = HashMap::new();
        for card in cards {
            let root = card.repo.as_ref().map(|repo| repo.root.clone());
            let root = root.unwrap_or_else(|| card.cwd.clone());
            repos.entry(root).or_default().push(card);
        }
        for (root, cards) in repos {
            if only.is_some_and(|only| only != root) {
                continue;
            }
            if self.busy.values().any(|busy| *busy == root) {
                self.skipped.insert(root);
                continue;
            }
            let work = work.clone();
            let task = self.tasks.spawn_blocking(move || work(&cards));
            self.busy.insert(task.id(), root);
        }
    }

    /// Waits until it is over in a repository whose agents changed meanwhile, and names
    /// it: the only one to look at again.
    pub(crate) async fn over(&mut self) -> PathBuf {
        loop {
            let id = match self.tasks.join_next_with_id().await {
                Some(Ok((id, ()))) => id,
                Some(Err(error)) => {
                    tracing::error!(%error, "what volee does by itself broke");
                    error.id()
                }
                None => std::future::pending().await,
            };
            if let Some(root) = self.busy.remove(&id)
                && self.skipped.remove(&root)
            {
                return root;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    fn card(repo: &str) -> AgentCard {
        AgentCard {
            handle: None,
            session_id: repo.to_owned(),
            name: None,
            background: false,
            alive: true,
            pid: None,
            cwd: format!("/nowhere/{repo}").into(),
            started_at: None,
            state: volee_core::state::AgentState::Idle,
            waiting_for: None,
            interrupted: None,
            repo: None,
            git: None,
            git_error: None,
            git_silence: None,
            hooks: volee_proto::methods::HookFacts::default(),
            waits_for_person: None,
            asks_above: None,
            finished_work: true,
        }
    }

    #[tokio::test]
    async fn one_that_takes_long_holds_back_no_other_and_is_looked_at_again() {
        let mut by_repo = ByRepo::default();
        let (done, seen) = mpsc::channel();
        let (go, held) = mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let work = move |cards: &[AgentCard]| {
            let repo = cards[0].session_id.clone();
            if repo == "silent" {
                held.lock().unwrap().recv().unwrap();
            }
            done.send(repo).unwrap();
        };
        let next = || seen.recv_timeout(Duration::from_secs(10)).unwrap();
        by_repo.each(vec![card("silent"), card("shop")], None, work.clone());
        assert_eq!(next(), "shop");
        let soon = tokio::time::timeout(Duration::from_millis(200), by_repo.over()).await;
        assert!(soon.is_err(), "nothing changed in the shop");
        by_repo.each(vec![card("silent"), card("shop")], None, work);
        assert_eq!(next(), "shop");
        go.send(()).unwrap();
        assert_eq!(next(), "silent");
        let over = tokio::time::timeout(Duration::from_secs(10), by_repo.over()).await;
        let silent = PathBuf::from("/nowhere/silent");
        assert_eq!(
            over.ok(),
            Some(silent),
            "the silent one was asked for twice"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn one_that_changed_meanwhile_is_looked_at_once_more_and_the_other_one_is_not() {
        let mut by_repo = ByRepo::default();
        let looks = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&looks);
        let work = move |_: &[AgentCard]| {
            counted.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(30));
        };
        let both = || vec![card("site"), card("shop")];
        by_repo.each(vec![card("site")], None, work.clone());
        // The shop is finished while the site is half way: each one is over while the
        // other one is at it.
        std::thread::sleep(Duration::from_millis(15));
        by_repo.each(both(), None, work.clone());
        // As what volee does by itself goes: again where it is over, and only there.
        let a_second = tokio::time::sleep(Duration::from_secs(1));
        tokio::pin!(a_second);
        loop {
            tokio::select! {
                root = by_repo.over() => by_repo.each(both(), Some(&root), work.clone()),
                () = &mut a_second => break,
            }
        }
        assert_eq!(
            looks.load(Ordering::SeqCst),
            3,
            "each once, the site once more"
        );
    }
}
