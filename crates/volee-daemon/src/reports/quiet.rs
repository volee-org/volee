//! Wakes for nothing, and grouped reports: the practice `quiet_reports`
//! (ADR 0079, 5.3). A fixed rule, no model: the kind of a report says whether it
//! asks its parent anything, and the cache of the parent says what a wake costs.
//!
//! - A report that needs the parent wakes it as before.
//! - One that asks nothing never wakes a parent whose cache is cold, or unknown
//!   under a heavy conversation: it rides on the parent's next turn.
//! - To a parent whose cache is warm, those that ask nothing wait
//!   [`GROUP_WINDOW_MS`] and go together, and leave at the latest while the
//!   cache still lives ([`hold_ms`]).
//!
//! Everything here is pure: the facts come from the snapshot, and the file of
//! the reports keeps what waits, so a held report survives the daemon.

use std::collections::HashMap;

use volee_proto::report::{Held, HeldWhy};
use volee_proto::ui::Snapshot;
use volee_proto::weight::CacheState;

/// `report_group_window`: how long reports that ask nothing wait for the ones
/// that follow them, when the cache of their parent is warm.
pub(crate) const GROUP_WINDOW_MS: i64 = 5 * 60_000;
/// Above this size, a parent whose cache cannot be read is spared like a cold
/// one (`wake_worth`: the first request of a cold wake is the dear one).
pub(crate) const HEAVY_TOKENS: u64 = 120_000;
/// The least a held report leaves before the cache of its parent ends.
const MARGIN_MS: i64 = 60_000;

/// What the person chose for this practice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Reports leave as they did before the practice.
    #[default]
    Off,
    /// volee does nothing by itself, and says what it would have held.
    Propose,
    /// volee holds and groups.
    Do,
}

/// What a wake of one parent would cost, as far as volee read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Weighs {
    /// Its cache now.
    pub(crate) cache: CacheState,
    /// How long that cache lives after an answer, in milliseconds.
    pub(crate) lifetime_ms: Option<i64>,
    /// When it last answered.
    pub(crate) answered_at: Option<i64>,
    /// The size of its conversation.
    pub(crate) tokens: Option<u64>,
}

/// The practice, for one round.
#[derive(Clone, Debug, Default)]
pub(crate) struct Quiet {
    /// For a parent that [`Self::modes`] does not name.
    pub(crate) mode: Mode,
    /// By session of a parent: the setting is set for all, for a project or
    /// for a mission, and the narrowest wins.
    pub(crate) modes: HashMap<String, Mode>,
    /// By session of a parent. One that is absent is not known.
    pub(crate) parents: HashMap<String, Weighs>,
}

impl Quiet {
    /// What the snapshot says of every agent, at `now`.
    pub(crate) fn of(mode: Mode, snapshot: &Snapshot, now: i64) -> Self {
        let parents = snapshot
            .agents
            .iter()
            .map(|agent| {
                let cache = agent.cache.unwrap_or_default();
                let weighs = Weighs {
                    cache: cache.at(now),
                    lifetime_ms: cache.lifetime_secs.map(|secs| i64::from(secs) * 1_000),
                    answered_at: cache.last_answer_at,
                    tokens: agent.context_tokens,
                };
                (agent.session_id.clone(), weighs)
            })
            .collect();
        Self {
            mode,
            modes: HashMap::new(),
            parents,
        }
    }

    /// What the person chose where `parent` works.
    pub(crate) fn mode_for(&self, parent: &str) -> Mode {
        self.modes.get(parent).copied().unwrap_or(self.mode)
    }

    /// What is known of `parent`.
    pub(crate) fn weighs(&self, parent: &str) -> Weighs {
        self.parents.get(parent).copied().unwrap_or_default()
    }
}

/// `report_hold_max`: how long a parent may have rested when a held report
/// leaves at the latest. Fifty-five minutes of a cache that lives one hour,
/// four of one that lives five: the lifetime is read, never assumed.
pub(crate) const fn hold_ms(lifetime_ms: i64) -> i64 {
    let margin = if lifetime_ms / 12 > MARGIN_MS {
        lifetime_ms / 12
    } else {
        MARGIN_MS
    };
    if lifetime_ms > margin {
        lifetime_ms - margin
    } else {
        0
    }
}

impl Weighs {
    /// Whether a wake writes the whole conversation again, as far as volee
    /// knows: a cold cache, or one it cannot read under a heavy conversation.
    pub(crate) fn dear(&self) -> Option<HeldWhy> {
        match self.cache {
            CacheState::Cold => Some(HeldWhy::Cold),
            CacheState::Unknown if self.tokens.is_some_and(|t| t >= HEAVY_TOKENS) => {
                Some(HeldWhy::Unknown)
            }
            CacheState::Warm | CacheState::Unknown => None,
        }
    }

    /// The latest a report held for a warm parent leaves.
    fn leaves_by(&self) -> Option<i64> {
        Some(self.answered_at? + hold_ms(self.lifetime_ms?))
    }

    /// The window of a group: never longer than what the cache allows.
    fn window(&self) -> i64 {
        self.lifetime_ms
            .map_or(GROUP_WINDOW_MS, |life| GROUP_WINDOW_MS.min(hold_ms(life)))
    }
}

/// What the rule says of the reports that wait for one parent at rest, none of
/// which needs it. `oldest` is when the oldest of them was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Nothing holds them: they leave as before the practice.
    Go,
    /// They wait.
    Hold(Held),
}

/// The rule. `needed` says that one of the reports needs the parent, or that
/// the person asked to send them now.
pub(crate) fn judge(weighs: &Weighs, needed: bool, oldest: i64, now: i64) -> Verdict {
    if needed {
        return Verdict::Go;
    }
    if let Some(why) = weighs.dear() {
        return Verdict::Hold(Held { until: None, why });
    }
    if weighs.cache != CacheState::Warm {
        // Nothing read, and nothing heavy: no fact, no hold.
        return Verdict::Go;
    }
    let grouped = oldest + weighs.window();
    let until = weighs.leaves_by().map_or(grouped, |by| by.min(grouped));
    if now >= until {
        Verdict::Go
    } else {
        Verdict::Hold(Held {
            until: Some(until),
            why: HeldWhy::Grouped,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;
    const HOUR: i64 = 60 * MIN;

    fn warm(answered: i64, lifetime_ms: i64) -> Weighs {
        Weighs {
            cache: CacheState::Warm,
            lifetime_ms: Some(lifetime_ms),
            answered_at: Some(answered),
            tokens: Some(300_000),
        }
    }

    #[test]
    fn the_hold_is_55_minutes_of_an_hour_and_4_of_five() {
        assert_eq!(hold_ms(HOUR), 55 * MIN);
        assert_eq!(hold_ms(5 * MIN), 4 * MIN);
        assert_eq!(hold_ms(30_000), 0);
    }

    #[test]
    fn a_report_that_needs_the_parent_is_never_held() {
        let cold = Weighs {
            cache: CacheState::Cold,
            ..Weighs::default()
        };
        assert_eq!(judge(&cold, true, 0, 1), Verdict::Go);
        assert_eq!(judge(&warm(0, HOUR), true, 0, 1), Verdict::Go);
    }

    #[test]
    fn one_that_asks_nothing_never_wakes_a_cold_parent() {
        let cold = Weighs {
            cache: CacheState::Cold,
            tokens: Some(10_000),
            ..Weighs::default()
        };
        let held = Held {
            until: None,
            why: HeldWhy::Cold,
        };
        assert_eq!(judge(&cold, false, 0, 1), Verdict::Hold(held));
        // A day later too: the price no longer grows with the wait.
        assert_eq!(judge(&cold, false, 0, 24 * HOUR), Verdict::Hold(held));
    }

    #[test]
    fn an_unknown_cache_holds_only_under_a_heavy_conversation() {
        let unknown = |tokens| Weighs {
            tokens,
            ..Weighs::default()
        };
        let held = Verdict::Hold(Held {
            until: None,
            why: HeldWhy::Unknown,
        });
        assert_eq!(judge(&unknown(Some(HEAVY_TOKENS)), false, 0, 1), held);
        assert_eq!(
            judge(&unknown(Some(HEAVY_TOKENS - 1)), false, 0, 1),
            Verdict::Go
        );
        // No size read: no fact, no hold.
        assert_eq!(judge(&unknown(None), false, 0, 1), Verdict::Go);
    }

    #[test]
    fn to_a_warm_parent_they_wait_the_window_and_go() {
        let parent = warm(0, HOUR);
        let made = 10 * MIN;
        let held = Verdict::Hold(Held {
            until: Some(15 * MIN),
            why: HeldWhy::Grouped,
        });
        assert_eq!(judge(&parent, false, made, made + 1), held);
        assert_eq!(judge(&parent, false, made, 15 * MIN - 1), held);
        assert_eq!(judge(&parent, false, made, 15 * MIN), Verdict::Go);
    }

    #[test]
    fn a_held_report_leaves_before_the_cache_ends() {
        let parent = warm(0, HOUR);
        // Made after 53 minutes of rest: the window would end at 58.
        let made = 53 * MIN;
        let held = Verdict::Hold(Held {
            until: Some(55 * MIN),
            why: HeldWhy::Grouped,
        });
        assert_eq!(judge(&parent, false, made, made + 1), held);
        assert_eq!(judge(&parent, false, made, 55 * MIN), Verdict::Go);
        // Made past the 55 minutes, while it is still warm: at once.
        assert_eq!(judge(&parent, false, 57 * MIN, 57 * MIN + 1), Verdict::Go);
    }

    #[test]
    fn where_the_cache_lives_five_minutes_the_window_shrinks_under_it() {
        let parent = warm(0, 5 * MIN);
        let made = MIN;
        // Four minutes of rest at the latest, not five minutes of window.
        let held = Verdict::Hold(Held {
            until: Some(4 * MIN),
            why: HeldWhy::Grouped,
        });
        assert_eq!(judge(&parent, false, made, made + 1), held);
        assert_eq!(judge(&parent, false, made, 4 * MIN), Verdict::Go);
        // A fresh answer: the window is four minutes too.
        let fresh = warm(10 * MIN, 5 * MIN);
        let held = Verdict::Hold(Held {
            until: Some(14 * MIN),
            why: HeldWhy::Grouped,
        });
        assert_eq!(judge(&fresh, false, 10 * MIN, 10 * MIN + 1), held);
    }
}
