//! The named values of a fresh lead (ADR 0080, and `heavy_session` of ADR 0079),
//! read from this one place. None was checked by doing the thing: each is a
//! default, and a trial may lower it by changing a line here.

use volee_proto::weight::CacheState;

/// The one line a quality trial changes, and its sentence for the settings
/// window: they live where an interface reads them too.
pub(crate) use volee_proto::fresh::ONLY_ON_A_YES;

/// What writing a token to the cache costs against reading it, for the model of
/// a session (ADR 0079, named values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ratio {
    /// The small models.
    Twenty,
    /// The middle and large ones, and any model volee does not know.
    Forty,
    /// The largest.
    Eighty,
}

impl Ratio {
    /// By the name of the model, as Claude Code says it or as it was asked.
    pub(crate) fn of(model: Option<&str>) -> Self {
        let name = model.unwrap_or_default().to_ascii_lowercase();
        if name.contains("haiku") {
            Self::Twenty
        } else if name.contains("fable") || name.contains("mythos") {
            Self::Eighty
        } else {
            Self::Forty
        }
    }
}

/// The sizes and the delays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Values {
    /// `heavy_session`, for a lead whose next action is of the same work, by ratio.
    pub(crate) heavy_at_20: u64,
    pub(crate) heavy_at_40: u64,
    pub(crate) heavy_at_80: u64,
    /// The size from which a session whose cache is cold is heavy.
    pub(crate) heavy_cold: u64,
    /// The auto-compact window the sizes above were measured with.
    pub(crate) measured_window: u64,
    /// The share of another window that is heavy, and the one at ratio 80.
    pub(crate) share: (u64, u64),
    pub(crate) share_at_80: (u64, u64),
    /// `quiet_before_replace` on a yes to the advice: how long since the person
    /// last wrote to the lead. Not from the figures: a trial.
    pub(crate) quiet_on_a_yes_ms: i64,
    /// `note_late_in_rest`: the share of the lifetime of its cache a lead must
    /// have rested before volee asks for its notes by itself. From there it is
    /// likely to go cold, and turns that follow each other are never reached.
    pub(crate) note_late: (i64, i64),
    /// How long before the cache turns cold a note is no longer asked: the
    /// turn must begin while it is warm.
    pub(crate) note_before_cold_ms: i64,
}

impl Default for Values {
    fn default() -> Self {
        Self {
            heavy_at_20: 200_000,
            heavy_at_40: 250_000,
            heavy_at_80: 300_000,
            heavy_cold: 120_000,
            measured_window: 400_000,
            share: (2, 3),
            share_at_80: (4, 5),
            quiet_on_a_yes_ms: 2 * 60_000,
            note_late: (2, 3),
            note_before_cold_ms: 60_000,
        }
    }
}

impl Values {
    /// The defaults, but for what a trial lowers through the environment of the
    /// daemon: `VOLEE_FRESH_HEAVY_TOKENS` for every size, and
    /// `VOLEE_FRESH_QUIET_SECS`. Read once, when the daemon starts.
    pub(crate) fn read(variable: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name: &str| variable(name)?.trim().parse::<u64>().ok();
        let mut values = Self::default();
        if let Some(tokens) = number("VOLEE_FRESH_HEAVY_TOKENS") {
            values.heavy_at_20 = tokens;
            values.heavy_at_40 = tokens;
            values.heavy_at_80 = tokens;
            values.heavy_cold = tokens.min(values.heavy_cold);
            // The share of a window would be another size: only this one counts.
            values.measured_window = 0;
        }
        if let Some(seconds) = number("VOLEE_FRESH_QUIET_SECS") {
            values.quiet_on_a_yes_ms =
                i64::try_from(seconds.saturating_mul(1_000)).unwrap_or(i64::MAX);
        }
        values
    }

    /// The size from which a lead is heavy. `window` is its auto-compact window,
    /// when it was read.
    pub(crate) fn heavy_from(&self, ratio: Ratio, window: Option<u64>, cache: CacheState) -> u64 {
        let table = match ratio {
            Ratio::Twenty => self.heavy_at_20,
            Ratio::Forty => self.heavy_at_40,
            Ratio::Eighty => self.heavy_at_80,
        };
        let warm = match window {
            // Another window than the one measured: the same, as a share.
            Some(window) if self.measured_window != 0 && window != self.measured_window => {
                let (part, of) = match ratio {
                    Ratio::Eighty => self.share_at_80,
                    Ratio::Twenty | Ratio::Forty => self.share,
                };
                window / of.max(1) * part
            }
            _ => table,
        };
        match cache {
            CacheState::Cold => warm.min(self.heavy_cold),
            CacheState::Warm | CacheState::Unknown => warm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lead_is_heavy_by_its_model_its_window_and_its_cache() {
        let values = Values::default();
        let measured = Some(400_000);
        let warm = CacheState::Warm;
        assert_eq!(values.heavy_from(Ratio::Forty, measured, warm), 250_000);
        assert_eq!(values.heavy_from(Ratio::Eighty, measured, warm), 300_000);
        assert_eq!(values.heavy_from(Ratio::Twenty, None, warm), 200_000);
        // Two thirds of another window, four fifths at ratio 80.
        assert_eq!(
            values.heavy_from(Ratio::Forty, Some(300_000), warm),
            200_000
        );
        assert_eq!(
            values.heavy_from(Ratio::Eighty, Some(200_000), warm),
            160_000
        );
        // Cold, any size above 120k; a cache nobody read is not called cold.
        assert_eq!(
            values.heavy_from(Ratio::Forty, measured, CacheState::Cold),
            120_000
        );
        assert_eq!(
            values.heavy_from(Ratio::Forty, measured, CacheState::Unknown),
            250_000
        );
        // A small window is heavy before the cold size.
        assert_eq!(
            values.heavy_from(Ratio::Forty, Some(150_000), CacheState::Cold),
            100_000
        );
    }

    #[test]
    fn the_ratio_is_read_from_the_name_of_the_model() {
        assert_eq!(Ratio::of(Some("claude-haiku-5-5")), Ratio::Twenty);
        assert_eq!(Ratio::of(Some("Opus 5.6")), Ratio::Forty);
        assert_eq!(Ratio::of(Some("fable[1m]")), Ratio::Eighty);
        assert_eq!(Ratio::of(None), Ratio::Forty);
    }

    #[test]
    fn a_trial_lowers_the_sizes_from_one_place() {
        let values = Values::read(|name| match name {
            "VOLEE_FRESH_HEAVY_TOKENS" => Some("20000".to_owned()),
            "VOLEE_FRESH_QUIET_SECS" => Some("5".to_owned()),
            _ => None,
        });
        for cache in [CacheState::Warm, CacheState::Cold] {
            assert_eq!(
                values.heavy_from(Ratio::Forty, Some(400_000), cache),
                20_000
            );
            assert_eq!(
                values.heavy_from(Ratio::Eighty, Some(200_000), cache),
                20_000
            );
        }
        assert_eq!(values.quiet_on_a_yes_ms, 5_000);
        assert_eq!(Values::read(|_| None), Values::default());
    }
}
