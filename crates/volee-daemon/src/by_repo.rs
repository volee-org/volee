//! What volee does by itself on finished work, one repository beside the other: where git
//! does not answer, only the work of that repository waits.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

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
    /// [`Self::over`] says when to look again.
    pub(crate) fn each(
        &mut self,
        cards: Vec<AgentCard>,
        work: impl Fn(&[AgentCard]) + Clone + Send + 'static,
    ) {
        let mut repos: HashMap<PathBuf, Vec<AgentCard>> = HashMap::new();
        for card in cards {
            let root = card.repo.as_ref().map(|repo| repo.root.clone());
            let root = root.unwrap_or_else(|| card.cwd.clone());
            repos.entry(root).or_default().push(card);
        }
        for (root, cards) in repos {
            if self.busy.values().any(|busy| *busy == root) {
                self.skipped.insert(root);
                continue;
            }
            let work = work.clone();
            let task = self.tasks.spawn_blocking(move || work(&cards));
            self.busy.insert(task.id(), root);
        }
    }

    /// Waits until it is over in a repository whose agents changed meanwhile.
    pub(crate) async fn over(&mut self) {
        loop {
            let id = match self.tasks.join_next_with_id().await {
                Some(Ok((id, ()))) => id,
                Some(Err(error)) => {
                    tracing::error!(%error, "what volee does by itself broke");
                    error.id()
                }
                None => std::future::pending().await,
            };
            let root = self.busy.remove(&id);
            if root.is_some_and(|root| self.skipped.remove(&root)) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
        by_repo.each(vec![card("silent"), card("shop")], work.clone());
        assert_eq!(next(), "shop");
        let soon = tokio::time::timeout(Duration::from_millis(200), by_repo.over()).await;
        assert!(soon.is_err(), "nothing changed in the shop");
        by_repo.each(vec![card("silent"), card("shop")], work);
        assert_eq!(next(), "shop");
        go.send(()).unwrap();
        assert_eq!(next(), "silent");
        let over = tokio::time::timeout(Duration::from_secs(10), by_repo.over()).await;
        assert!(over.is_ok(), "the silent one was asked for twice");
    }
}
