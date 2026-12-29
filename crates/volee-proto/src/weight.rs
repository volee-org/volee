//! What a conversation weighs, as facts (ADR 0079, 5.1, 5.8 and 5.9): the window
//! its size is a share of, the state of its prompt cache, what a resume said of
//! it, the compactions, and a stop by the quota.
//!
//! Every one is a number or a state the agent program gave. None is a guess: what
//! cannot be read is absent, or says `unknown`.

use serde::{Deserialize, Serialize};

/// Which window a share of the context is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowKind {
    /// The auto-compact window: Claude Code compacts the conversation near it.
    #[default]
    AutoCompact,
    /// The whole context window of the model: auto-compaction is off.
    Whole,
}

/// Where the window was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowSource {
    /// A settings file in force says it.
    #[default]
    Settings,
    /// No settings file says one: the window Claude Code's page gives for a
    /// model with this context window.
    Default,
    /// The hook input alone: the context window of the model.
    Hook,
}

/// The window the size of a conversation is a share of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextWindow {
    /// Its size, in tokens.
    pub tokens: u64,
    pub kind: WindowKind,
    pub source: WindowSource,
}

impl ContextWindow {
    /// The share `tokens` are of it, 0 to 100.
    #[must_use]
    pub fn share(&self, tokens: u64) -> Option<u8> {
        let window = self.tokens;
        (window > 0)
            .then(|| u8::try_from(((tokens * 100 + window / 2) / window).min(100)).unwrap_or(100))
    }

    /// `400k, the auto-compact window (Claude Code's default)`.
    #[must_use]
    pub fn words(&self) -> String {
        let kind = match self.kind {
            WindowKind::AutoCompact => "the auto-compact window",
            WindowKind::Whole => "the whole window, auto-compact is off",
        };
        let source = match self.source {
            WindowSource::Settings => "from your settings",
            WindowSource::Default => "Claude Code's default",
            WindowSource::Hook => "stated by Claude Code",
        };
        format!("{}, {kind} ({source})", tokens(self.tokens))
    }
}

/// A count of tokens in a few characters: `950`, `152k`, `1M`, `1.2M`.
#[must_use]
pub fn tokens(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_499 => format!("{}k", (count + 500) / 1_000),
        _ => {
            let tenths = (count + 50_000) / 100_000;
            if tenths.is_multiple_of(10) {
                format!("{}M", tenths / 10)
            } else {
                format!("{}.{}M", tenths / 10, tenths % 10)
            }
        }
    }
}

/// Whether the next request of a conversation reads its cache or writes it again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CacheState {
    /// Its last answer is younger than the lifetime of its cache.
    Warm,
    /// It is older: the whole conversation is written again.
    Cold,
    /// The lifetime, or the time of the last answer, could not be read.
    #[default]
    Unknown,
}

impl CacheState {
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::Cold => "cold",
            Self::Unknown => "unknown",
        }
    }
}

/// Where the state of a cache was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CacheSource {
    /// The kind of the last cache write of its transcript (one hour or five
    /// minutes) and the time of its last answer.
    Writes,
    /// What Claude Code said when the session was resumed
    /// (`prompt_cache_likely_expired`), while it has not answered since.
    Resume,
}

/// The prompt cache of a conversation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cache {
    /// Its state when the daemon looked. [`Cache::at`] says it for a later moment.
    pub state: CacheState,
    /// How long it lives after an answer, in seconds, when that was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime_secs: Option<u32>,
    /// Where the state comes from. `None` when it is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CacheSource>,
    /// When the last answer was, in milliseconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_answer_at: Option<i64>,
    /// When it turns cold, when it is warm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cold_at: Option<i64>,
}

impl Cache {
    /// A cache nothing could be read of.
    #[must_use]
    pub fn unknown(last_answer_at: Option<i64>) -> Self {
        Self {
            last_answer_at,
            ..Self::default()
        }
    }

    /// The cache of a conversation whose last answer was at `answered` and whose
    /// last cache write lives `lifetime_secs`, at `now`.
    #[must_use]
    pub fn of(answered: i64, lifetime_secs: u32, now: i64) -> Self {
        let cold_at = answered + i64::from(lifetime_secs) * 1_000;
        Self {
            state: if now < cold_at {
                CacheState::Warm
            } else {
                CacheState::Cold
            },
            lifetime_secs: Some(lifetime_secs),
            source: Some(CacheSource::Writes),
            last_answer_at: Some(answered),
            cold_at: Some(cold_at),
        }
    }

    /// Its state at `now`: a warm one turns cold without a word of the daemon.
    #[must_use]
    pub fn at(&self, now: i64) -> CacheState {
        match (self.state, self.cold_at) {
            (CacheState::Warm, Some(cold_at)) if now >= cold_at => CacheState::Cold,
            (state, _) => state,
        }
    }

    /// The lifetime in words: `1 h` or `5 min`.
    #[must_use]
    pub fn lifetime(&self) -> Option<String> {
        self.lifetime_secs.map(|secs| match secs {
            secs if secs.is_multiple_of(3_600) => format!("{} h", secs / 3_600),
            secs => format!("{} min", secs / 60),
        })
    }

    /// One line for the detail of an agent, at `now`.
    #[must_use]
    pub fn words(&self, now: i64) -> String {
        let state = self.at(now);
        let minutes = |millis: i64| (millis.max(0) / 60_000).to_string();
        match (state, self.source) {
            (CacheState::Unknown, _) | (_, None) => {
                "unknown (no cache write read in its transcript)".to_owned()
            }
            (_, Some(CacheSource::Resume)) => {
                format!("{}, said by Claude Code at the resume", state.word())
            }
            (_, Some(CacheSource::Writes)) => {
                let life = self.lifetime().unwrap_or_default();
                let when = match (state, self.cold_at) {
                    (CacheState::Warm, Some(at)) => format!(" for {} min more", minutes(at - now)),
                    (_, Some(at)) => format!(" for {} min", minutes(now - at)),
                    _ => String::new(),
                };
                format!(
                    "{}{when} (lives {life}, read in its transcript)",
                    state.word()
                )
            }
        }
    }
}

/// What Claude Code said when a session was resumed (`SessionStart`, source
/// `resume` or `fork`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resumed {
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
    /// The size of the conversation that is read again, in tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
    /// Whether its cache had likely expired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_likely_expired: Option<bool>,
    /// What writing it again costs, as Claude Code estimates it, in millionths of
    /// a dollar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_microusd: Option<u64>,
    /// How long after its last answer, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rested_secs: Option<u64>,
}

impl Resumed {
    /// One line for the detail of an agent: `182k read again, cache likely
    /// expired, about $1.14 to write it again`.
    #[must_use]
    pub fn words(&self) -> String {
        let mut parts = Vec::new();
        if let Some(count) = self.context_tokens {
            parts.push(format!("{} read again", tokens(count)));
        }
        match self.cache_likely_expired {
            Some(true) => parts.push("cache likely expired".to_owned()),
            Some(false) => parts.push("cache likely kept".to_owned()),
            None => {}
        }
        if let Some(micros) = self.cache_write_microusd {
            let cents = (micros + 5_000) / 10_000;
            parts.push(format!(
                "about ${}.{:02} to write it again",
                cents / 100,
                cents % 100
            ));
        }
        parts.join(", ")
    }
}

/// How a stop by the quota stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuotaState {
    /// The turn was stopped by a usage limit, and nothing came since.
    #[default]
    Waiting,
    /// The limit was reset while the machine slept: Claude Code waits for a key
    /// in its terminal (`quota_auto_resume_stale`).
    Back,
    /// Claude Code will not go on by itself (`quota_auto_resume_disabled`).
    GaveUp,
}

/// An agent whose turn the quota stopped (ADR 0079, 5.9): it waits, it did not fail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaWait {
    /// Since when, in milliseconds since the Unix epoch.
    pub since: i64,
    pub state: QuotaState,
}

impl QuotaWait {
    /// What it waits for, in words.
    #[must_use]
    pub fn words(&self) -> &'static str {
        match self.state {
            QuotaState::Waiting => "the quota: its turn stopped at a usage limit",
            QuotaState::Back => "the quota is back: press Enter in its terminal",
            QuotaState::GaveUp => "the quota: it will not go on by itself",
        }
    }
}

/// The compactions of a conversation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compacted {
    /// How many volee heard of.
    pub times: u32,
    /// When the last one was, in milliseconds since the Unix epoch.
    pub last_at: i64,
    /// Whether Claude Code decided the last one itself. `None`: no hook said who.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<bool>,
}

impl Compacted {
    /// `2 times, the last one by Claude Code`.
    #[must_use]
    pub fn words(&self) -> String {
        let times = match self.times {
            1 => "once".to_owned(),
            n => format!("{n} times"),
        };
        let by = match (self.auto, self.times) {
            (Some(true), 1) => ", by Claude Code",
            (Some(false), 1) => ", asked for",
            (Some(true), _) => ", the last one by Claude Code",
            (Some(false), _) => ", the last one asked for",
            (None, _) => "",
        };
        format!("{times}{by}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_of_the_window_it_names() {
        let window = ContextWindow {
            tokens: 400_000,
            ..ContextWindow::default()
        };
        assert_eq!(window.share(152_000), Some(38));
        assert_eq!(window.share(900_000), Some(100));
        assert_eq!(ContextWindow::default().share(10), None);
        assert_eq!(
            window.words(),
            "400k, the auto-compact window (from your settings)"
        );
    }

    #[test]
    fn tokens_are_short() {
        for (count, said) in [
            (950, "950"),
            (152_340, "152k"),
            (999_499, "999k"),
            (999_500, "1M"),
            (1_000_000, "1M"),
            (1_240_000, "1.2M"),
        ] {
            assert_eq!(tokens(count), said);
        }
    }

    #[test]
    fn a_warm_cache_turns_cold_by_itself() {
        let cache = Cache::of(1_000_000, 3_600, 1_000_000 + 60_000);
        assert_eq!(cache.state, CacheState::Warm);
        assert_eq!(cache.at(1_000_000 + 3_599_000), CacheState::Warm);
        assert_eq!(cache.at(1_000_000 + 3_600_000), CacheState::Cold);
        assert_eq!(
            cache.words(1_000_000 + 60_000),
            "warm for 59 min more (lives 1 h, read in its transcript)"
        );
        let short = Cache::of(0, 300, 600_000);
        assert_eq!(short.state, CacheState::Cold);
        assert_eq!(
            short.words(600_000),
            "cold for 5 min (lives 5 min, read in its transcript)"
        );
    }

    #[test]
    fn a_cache_nothing_was_read_of_says_unknown() {
        let cache = Cache::unknown(Some(5));
        assert_eq!(cache.at(i64::MAX), CacheState::Unknown);
        assert!(cache.words(0).starts_with("unknown"));
    }

    #[test]
    fn a_resume_says_what_claude_code_said() {
        let resumed = Resumed {
            at: 1,
            context_tokens: Some(182_340),
            cache_likely_expired: Some(true),
            cache_write_microusd: Some(1_139_600),
            rested_secs: Some(5_400),
        };
        assert_eq!(
            resumed.words(),
            "182k read again, cache likely expired, about $1.14 to write it again"
        );
        assert_eq!(Resumed::default().words(), "");
    }

    #[test]
    fn an_older_window_reads_an_agent_without_these_facts() {
        let cache: Cache = serde_json::from_str(r#"{"state":"warm"}"#).unwrap();
        assert_eq!(cache.at(0), CacheState::Warm);
        assert_eq!(
            Compacted {
                times: 2,
                last_at: 0,
                auto: Some(true)
            }
            .words(),
            "2 times, the last one by Claude Code"
        );
    }
}
