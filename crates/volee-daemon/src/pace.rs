//! How long the daemon lets a stop settle, and how often it looks again.

use std::time::Duration;

use crate::reports::{GROUP_MS, SETTLE_MS};

/// How often the reports are looked at when nothing changes: a stop settles, a
/// minute passes.
const REPORTS_EVERY: Duration = Duration::from_secs(10);
/// How often the missions are looked at when nothing changes: a turn settles with
/// time.
const MISSIONS_EVERY: Duration = Duration::from_secs(5);

/// The delays of the reports and of the missions that are passed in. The default is
/// what the daemon runs with, and the only one outside tests: a test gives shorter
/// ones, in the same order (a stop settles, then its report waits for the next ones,
/// then a round sees it), so that it waits for less.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// How long after its stop a turn may still be followed by a subagent or a task
    /// (`reports::SETTLE_MS`).
    pub settle: Duration,
    /// How long a new report waits before a wake, for the ones that follow it
    /// (`reports::GROUP_MS`).
    pub group: Duration,
    /// How long after an end that nobody asked for a session is not started again:
    /// less than a report takes to leave.
    pub cut: Duration,
    /// The wait before each resume of a stopped session.
    pub resume: Duration,
    /// How often the reports are looked at when nothing changes.
    pub reports: Duration,
    /// How often the missions are looked at when nothing changes.
    pub missions: Duration,
    /// How often what git says of the missions is read.
    pub facts: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            settle: Duration::from_millis(SETTLE_MS.unsigned_abs()),
            group: Duration::from_millis(GROUP_MS.unsigned_abs()),
            cut: Duration::from_millis(crate::actions::CUT_MS.unsigned_abs()),
            resume: crate::actions::fix::RESUME_AFTER,
            reports: REPORTS_EVERY,
            missions: MISSIONS_EVERY,
            facts: crate::missions::FACTS_EVERY,
        }
    }
}

impl Pace {
    /// [`Self::settle`], as the reports count time.
    pub(crate) fn settle_ms(&self) -> i64 {
        i64::try_from(self.settle.as_millis()).unwrap_or(i64::MAX)
    }

    /// [`Self::group`], as the reports count time.
    pub(crate) fn group_ms(&self) -> i64 {
        i64::try_from(self.group.as_millis()).unwrap_or(i64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_daemon_runs_with_the_delays_it_always_had() {
        let pace = Pace::default();
        assert_eq!((pace.settle_ms(), pace.group_ms()), (6_000, 5_000));
        assert_eq!((pace.settle_ms(), pace.group_ms()), (SETTLE_MS, GROUP_MS));
        assert_eq!(
            (pace.cut, pace.resume),
            (Duration::from_secs(5), Duration::from_secs(5))
        );
        assert_eq!(pace.reports, Duration::from_secs(10));
        assert_eq!(pace.missions, Duration::from_secs(5));
        assert_eq!(pace.facts, Duration::from_secs(10));
    }
}
