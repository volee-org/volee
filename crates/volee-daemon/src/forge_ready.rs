//! Whether the forge client can be used: it may reach the network, so it is
//! asked on a thread of its own, and the reading of the agents waits for its
//! first answer only a moment. A yes holds. After a no (a daemon that started
//! before the network, a person not signed in yet) it is asked again.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use volee_git::Forge;

/// How long a no holds.
const ASK_AGAIN: Duration = Duration::from_secs(60);

/// How long a reading of the agents waits for the first answer.
pub(crate) const READING_WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
struct State {
    yes: bool,
    /// When it last answered.
    answered: Option<Instant>,
    /// When it was last asked, while it has not answered.
    asking: Option<Instant>,
}

/// See the module.
#[derive(Debug, Default)]
pub(crate) struct ForgeReady {
    state: Mutex<State>,
    answer: Condvar,
}

impl ForgeReady {
    /// Whether `forge` can be used, as far as is known. Before its first
    /// answer, waits for it until `wait` after it was asked: many callers wait
    /// no longer than one.
    pub(crate) fn ready(self: &Arc<Self>, forge: &Arc<dyn Forge>, wait: Duration) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.yes {
            return true;
        }
        if state.asking.is_none() && state.answered.is_none_or(|at| at.elapsed() >= ASK_AGAIN) {
            state.asking = Some(Instant::now());
            let (this, forge) = (Arc::clone(self), Arc::clone(forge));
            let asked = std::thread::Builder::new()
                .name("forge-status".to_owned())
                .spawn(move || this.answered(forge.status().available));
            if let Err(error) = asked {
                tracing::warn!(%error, "cannot ask whether the forge client works");
                state.asking = None;
                state.answered = Some(Instant::now());
            }
        }
        if let (None, Some(asked)) = (state.answered, state.asking) {
            let left = wait.saturating_sub(asked.elapsed());
            let waited = self
                .answer
                .wait_timeout_while(state, left, |state| state.answered.is_none());
            state = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        state.yes
    }

    fn answered(&self, yes: bool) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        *state = State {
            yes,
            answered: Some(Instant::now()),
            asking: None,
        };
        self.answer.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use volee_core::delivery::PullRequest;
    use volee_git::{BranchHead, ForgeStatus, GitError, MergeMethod, MergedPullRequest};

    use super::*;

    /// A client that answers after `slow`, and counts.
    #[derive(Default)]
    struct Client {
        signed_in: AtomicBool,
        asked: AtomicUsize,
        slow: Duration,
    }

    impl Forge for Client {
        fn status(&self) -> ForgeStatus {
            self.asked.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.slow);
            ForgeStatus {
                program: "fake-gh".into(),
                available: self.signed_in.load(Ordering::SeqCst),
                version: None,
                detail: None,
            }
        }
        fn pull_request(
            &self,
            _: &Path,
            _: &BranchHead<'_>,
        ) -> Result<Option<PullRequest>, GitError> {
            unreachable!("not asked")
        }
        fn merged(&self, _: &Path) -> Result<Vec<MergedPullRequest>, GitError> {
            unreachable!("not asked")
        }
        fn merge(
            &self,
            _: &Path,
            _: &PullRequest,
            _: Option<MergeMethod>,
        ) -> Result<MergeMethod, GitError> {
            unreachable!("not asked")
        }
    }

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn a_no_is_asked_again_later_and_a_yes_never() {
        let client = Arc::new(Client::default());
        let forge: Arc<dyn Forge> = Arc::clone(&client) as _;
        let ready = Arc::new(ForgeReady::default());
        assert!(!ready.ready(&forge, LONG));
        client.signed_in.store(true, Ordering::SeqCst);
        // Not at each reading.
        assert!(!ready.ready(&forge, LONG));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(client.asked.load(Ordering::SeqCst), 1);
        ready.state.lock().unwrap().answered = Instant::now().checked_sub(ASK_AGAIN);
        // Asked beside this reading, known to a later one.
        for _ in 0..400 {
            if ready.ready(&forge, LONG) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(ready.ready(&forge, LONG));
        client.signed_in.store(false, Ordering::SeqCst);
        ready.state.lock().unwrap().answered = Instant::now().checked_sub(ASK_AGAIN);
        assert!(ready.ready(&forge, LONG));
        assert_eq!(client.asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_slow_answer_is_waited_for_a_moment_once_for_all() {
        let client = Arc::new(Client {
            signed_in: AtomicBool::new(true),
            slow: Duration::from_secs(3),
            ..Client::default()
        });
        let forge: Arc<dyn Forge> = Arc::clone(&client) as _;
        let ready = Arc::new(ForgeReady::default());
        let started = Instant::now();
        for _ in 0..20 {
            assert!(!ready.ready(&forge, Duration::from_millis(200)));
        }
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(ready.ready(&forge, LONG));
        assert_eq!(client.asked.load(Ordering::SeqCst), 1);
    }
}
