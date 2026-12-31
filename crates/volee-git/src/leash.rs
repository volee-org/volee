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
    /// The leash this one is under: what ends that one ends this one too.
    above: Option<Arc<Self>>,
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

    /// A leash of its own for one piece of the work `above` holds: [`Self::cut`] ends that
    /// piece alone, and what ends `above` ends it too, and waits for it.
    #[must_use]
    pub fn under(above: &Arc<Self>) -> Arc<Self> {
        Arc::new(Self {
            above: Some(Arc::clone(above)),
            ..Self::default()
        })
    }

    /// Ends the commands that run on this leash, and refuses those to come, without
    /// waiting for them. Only for what reads.
    pub fn cut(&self) {
        let _running = self.running();
        self.over.store(true, Ordering::SeqCst);
    }

    /// Whether it was ended: itself, or the one it is under.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst) || self.above.as_ref().is_some_and(|above| above.is_over())
    }

    /// What this thread is held by, for the thread it starts.
    #[must_use]
    pub fn held() -> Option<Arc<Self>> {
        HELD.with_borrow(Clone::clone)
    }

    /// A command starts, and runs until this is dropped. `None` once it is over.
    pub(crate) fn enter(&self) -> Option<Running<'_>> {
        // The one above first: what pulls it waits for this command too.
        let above = match &self.above {
            Some(above) => Some(above.enter()?),
            None => None,
        };
        let mut running = self.running();
        if self.over.load(Ordering::SeqCst) {
            return None;
        }
        *running += 1;
        Some(Running(self, above.map(Box::new)))
    }

    fn running(&self) -> MutexGuard<'_, usize> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A command on a leash.
pub(crate) struct Running<'a>(&'a Leash, Option<Box<Running<'a>>>);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self.0.running() -= 1;
        self.0.ended.notify_all();
        // Then the one above, which waits for this one.
        self.1.take();
    }
}

/// Gives the thread back what held it before, even when the work breaks.
struct Back(Option<Arc<Leash>>);

impl Drop for Back {
    fn drop(&mut self) {
        HELD.set(self.0.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leash_under_another_is_cut_alone_and_ends_with_it() {
        let all = Arc::new(Leash::default());
        let (one, other) = (Leash::under(&all), Leash::under(&all));
        let running = other.enter();
        assert!(running.is_some());
        one.cut();
        assert!(one.is_over() && one.enter().is_none());
        assert!(!other.is_over() && !all.is_over());
        // What pulls the one above waits for what runs under it.
        std::thread::scope(|scope| {
            let pulled = scope.spawn(|| all.pull());
            while !other.is_over() {
                std::thread::yield_now();
            }
            drop(running);
            assert!(pulled.join().unwrap(), "nothing runs any more");
        });
        assert!(other.enter().is_none());
    }
}
