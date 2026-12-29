//! Commands that whoever asked for them can end all at once. One that hangs in a group of
//! its own would outlive the program that started it, with nobody left to stop it.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long [`Leash::pull`] waits: longer than a command is given to clean up.
const ENDS_WITHIN: Duration = Duration::from_secs(3);

thread_local! {
    static HELD: RefCell<Option<Arc<Leash>>> = const { RefCell::new(None) };
}

/// See the module.
#[derive(Debug, Default)]
pub struct Leash {
    over: AtomicBool,
    /// How many commands run on it.
    running: Mutex<usize>,
    ended: Condvar,
}

impl Leash {
    /// Does `work`: the commands of this crate it runs, on this thread, end with the leash.
    /// Only for what reads: a write is never cut in its middle.
    pub fn hold<T>(self: &Arc<Self>, work: impl FnOnce() -> T) -> T {
        let _back = Back(HELD.replace(Some(Arc::clone(self))));
        work()
    }

    /// Ends the commands that run, and refuses those to come. Blocks until none runs, for a
    /// few seconds at most, and says whether none does.
    pub fn pull(&self) -> bool {
        let running = self.running();
        self.over.store(true, Ordering::SeqCst);
        let waited = self
            .ended
            .wait_timeout_while(running, ENDS_WITHIN, |running| *running > 0);
        *waited.unwrap_or_else(PoisonError::into_inner).0 == 0
    }

    /// What this thread is held by, for the thread it starts.
    #[must_use]
    pub fn held() -> Option<Arc<Self>> {
        HELD.with_borrow(Clone::clone)
    }

    pub(crate) fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }

    /// A command starts, and runs until this is dropped. `None` once it is over.
    pub(crate) fn enter(&self) -> Option<Running<'_>> {
        let mut running = self.running();
        if self.is_over() {
            return None;
        }
        *running += 1;
        Some(Running(self))
    }

    fn running(&self) -> MutexGuard<'_, usize> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A command on a leash.
pub(crate) struct Running<'a>(&'a Leash);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self.0.running() -= 1;
        self.0.ended.notify_all();
    }
}

/// Gives the thread back what held it before, even when the work breaks.
struct Back(Option<Arc<Leash>>);

impl Drop for Back {
    fn drop(&mut self) {
        HELD.set(self.0.take());
    }
}
