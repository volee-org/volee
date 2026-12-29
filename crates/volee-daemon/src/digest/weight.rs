//! What the hooks of a session say of the weight of its conversation (ADR 0079,
//! 5.1, 5.7, 5.8 and 5.9): the context window of its model, what a resume cost,
//! its compactions, the instruction files it loaded, what stays scheduled when a
//! turn ends, and a stop by the quota.
//!
//! Numbers, states and the names of files: never a word of the conversation, nor
//! the content of an instruction file.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_proto::weight::{Compacted, QuotaState, QuotaWait, Resumed};

/// More instruction files than this are not noted.
const FILES: usize = 64;
/// Two marks of a compaction nearer than this are the same one: Claude Code says
/// it with `PostCompact` and with a `SessionStart` whose source is `compact`.
const SAME_COMPACTION_MS: i64 = 60_000;

/// An instruction file a session loaded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Loaded {
    /// `User`, `Project`, `Local` or `Managed`.
    pub(crate) kind: Option<String>,
    /// Why, such as `session_start` or `nested_traversal`.
    pub(crate) reason: Option<String>,
    /// How many times.
    pub(crate) times: u32,
}

/// The compactions of a conversation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Compactions {
    pub(crate) times: u32,
    pub(crate) last_at: Option<i64>,
    /// Whether Claude Code decided the last one by itself.
    pub(crate) auto: Option<bool>,
    /// What the newest `PreCompact` said, until its compaction is counted.
    pending: Option<bool>,
    /// The newest mark that counted: when, and whether it was a `PostCompact`.
    mark: Option<(i64, bool)>,
}

impl Compactions {
    fn mark(&mut self, post: bool, at: i64, auto: Option<bool>) {
        let same = self
            .mark
            .is_some_and(|(was, by)| by != post && (at - was).abs() < SAME_COMPACTION_MS);
        if same {
            self.mark = None;
            self.auto = auto.or(self.auto);
            return;
        }
        self.times = self.times.saturating_add(1);
        self.last_at = Some(at);
        self.auto = auto.or(self.pending.take());
        self.mark = Some((at, post));
    }

    pub(crate) fn said(&self) -> Option<Compacted> {
        Some(Compacted {
            times: self.times,
            last_at: self.last_at?,
            auto: self.auto,
        })
    }
}

/// The weight of a session, as its hooks say it. Stored with the summary: a
/// field is only added, with a default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Weight {
    /// `context_window.context_window_size` of its newest hook that says it: the
    /// context window of its model, in tokens.
    pub(crate) window: Option<u64>,
    /// What its last resume said, until it starts anew.
    pub(crate) resumed: Option<Resumed>,
    pub(crate) compactions: Compactions,
    /// The instruction files it loaded, by path.
    pub(crate) instructions: BTreeMap<String, Loaded>,
    /// How many scheduled prompts its last turn left (`session_crons`). `None`
    /// when its `Stop` does not say.
    pub(crate) crons: Option<usize>,
    /// A usage limit stopped its turn, and nothing happened since.
    pub(crate) quota: Option<QuotaWait>,
}

fn word(payload: &Value, key: &str) -> Option<String> {
    let text = payload.get(key)?.as_str()?.trim();
    (!text.is_empty() && text.len() <= 64).then(|| text.to_owned())
}

/// A price in dollars as millionths of a dollar.
fn micros(dollars: f64) -> Option<u64> {
    let micros = (dollars * 1_000_000.0).round();
    // A price is not negative, and one above this is not a price.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (micros.is_finite() && (0.0..1e15).contains(&micros)).then_some(micros as u64)
}

impl Weight {
    /// Takes an event of the session itself, not of a subagent.
    pub(crate) fn take(&mut self, event: &str, payload: &Value, at: i64) {
        let size = payload.pointer("/context_window/context_window_size");
        if let Some(size) = size.and_then(Value::as_u64).filter(|size| *size > 0) {
            self.window = Some(size);
        }
        let trigger = || word(payload, "trigger").map(|trigger| trigger == "auto");
        match event {
            "SessionStart" => self.start(payload, at),
            "PreCompact" => self.compactions.pending = trigger(),
            "PostCompact" => self.compactions.mark(true, at, trigger()),
            "InstructionsLoaded" => self.loaded(payload),
            "Stop" => {
                let crons = payload.get("session_crons").and_then(Value::as_array);
                self.crons = crons.map(Vec::len);
            }
            _ => {}
        }
        self.note_quota(event, payload, at);
    }

    fn start(&mut self, payload: &Value, at: i64) {
        match payload.get("source").and_then(Value::as_str) {
            Some("compact") => self.compactions.mark(false, at, None),
            Some("resume" | "fork") => {
                let number = |key: &str| payload.get(key).and_then(Value::as_u64);
                let price = payload.get("estimated_cache_write_usd");
                let resumed = Resumed {
                    at,
                    context_tokens: number("context_tokens"),
                    cache_likely_expired: payload
                        .get("prompt_cache_likely_expired")
                        .and_then(Value::as_bool),
                    cache_write_microusd: price.and_then(Value::as_f64).and_then(micros),
                    rested_secs: number("seconds_since_last_response"),
                };
                // An older Claude Code, or a conversation with no answer, says none.
                let said = resumed
                    != Resumed {
                        at,
                        ..Resumed::default()
                    };
                self.resumed = said.then_some(resumed);
            }
            // A new conversation, or a wiped one: what the last resume said is over.
            _ => {
                self.resumed = None;
                self.compactions = Compactions::default();
            }
        }
    }

    fn loaded(&mut self, payload: &Value) {
        let Some(path) = payload.get("file_path").and_then(Value::as_str) else {
            return;
        };
        if !self.instructions.contains_key(path) && self.instructions.len() >= FILES {
            return;
        }
        let file = self.instructions.entry(path.to_owned()).or_default();
        file.kind = word(payload, "memory_type");
        file.reason = word(payload, "load_reason");
        file.times = file.times.saturating_add(1);
    }

    fn note_quota(&mut self, event: &str, payload: &Value, at: i64) {
        let kind = payload.get("notification_type").and_then(Value::as_str);
        let since = self.quota.map_or(at, |quota| quota.since);
        match (event, kind) {
            ("StopFailure", _) => {
                let limit = payload.get("error").and_then(Value::as_str) == Some("rate_limit");
                self.quota = limit.then_some(QuotaWait {
                    since: at,
                    state: QuotaState::Waiting,
                });
            }
            ("Notification", Some("quota_auto_resume_fired")) => self.quota = None,
            ("Notification", Some("quota_auto_resume_stale")) => {
                let state = QuotaState::Back;
                self.quota = Some(QuotaWait { since, state });
            }
            ("Notification", Some("quota_auto_resume_disabled")) => {
                let state = QuotaState::GaveUp;
                self.quota = Some(QuotaWait { since, state });
            }
            ("SessionStart" | "SessionEnd" | "UserPromptSubmit" | "Stop" | "PreToolUse", _) => {
                self.quota = None;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn of(events: &[(&str, Value)]) -> Weight {
        let mut weight = Weight::default();
        for (index, (event, payload)) in events.iter().enumerate() {
            weight.take(event, payload, i64::try_from(index).unwrap() * 1_000);
        }
        weight
    }

    #[test]
    fn the_window_is_the_one_the_newest_hook_says() {
        let said = |size: u64| json!({"context_window": {"context_window_size": size}});
        let weight = of(&[
            ("PreToolUse", said(200_000)),
            ("Stop", said(1_000_000)),
            ("UserPromptSubmit", json!({})),
        ]);
        assert_eq!(weight.window, Some(1_000_000));
        assert_eq!(of(&[("Stop", json!({}))]).window, None);
    }

    #[test]
    fn a_resume_keeps_what_claude_code_said_of_it() {
        let resume = json!({"source": "resume", "seconds_since_last_response": 5400,
            "context_tokens": 182_340, "prompt_cache_likely_expired": true,
            "estimated_cache_write_usd": 1.1396});
        let weight = of(&[
            ("SessionStart", json!({"source": "startup"})),
            ("SessionStart", resume),
        ]);
        assert_eq!(
            weight.resumed,
            Some(Resumed {
                at: 1_000,
                context_tokens: Some(182_340),
                cache_likely_expired: Some(true),
                cache_write_microusd: Some(1_139_600),
                rested_secs: Some(5_400),
            })
        );
        // An older Claude Code says nothing: nothing is kept, and nothing guessed.
        let bare = of(&[("SessionStart", json!({"source": "resume"}))]);
        assert_eq!(bare.resumed, None);
        // A wiped conversation is a new one.
        let wiped = of(&[
            (
                "SessionStart",
                json!({"source": "resume", "context_tokens": 9}),
            ),
            ("SessionStart", json!({"source": "clear"})),
        ]);
        assert_eq!(wiped.resumed, None);
    }

    #[test]
    fn a_compaction_said_twice_is_counted_once() {
        let weight = of(&[
            ("PreCompact", json!({"trigger": "auto"})),
            ("PostCompact", json!({"trigger": "auto"})),
            ("SessionStart", json!({"source": "compact"})),
        ]);
        let said = weight.compactions.said().unwrap();
        assert_eq!(
            (said.times, said.last_at, said.auto),
            (1, 1_000, Some(true))
        );
        // Without the newer hook, the start alone tells it, and `PreCompact` who asked.
        let older = of(&[
            ("PreCompact", json!({"trigger": "manual"})),
            ("SessionStart", json!({"source": "compact"})),
        ]);
        let said = older.compactions.said().unwrap();
        assert_eq!((said.times, said.auto), (1, Some(false)));
        // Two compactions are two.
        let mut twice = weight;
        twice.take("PostCompact", &json!({"trigger": "manual"}), 900_000);
        twice.take("SessionStart", &json!({"source": "compact"}), 900_500);
        let said = twice.compactions.said().unwrap();
        assert_eq!((said.times, said.auto), (2, Some(false)));
        assert_eq!(Weight::default().compactions.said(), None);
    }

    #[test]
    fn instruction_files_are_counted_by_name_and_never_read() {
        let load = |path: &str, reason: &str| {
            let payload = json!({"file_path": path, "memory_type": "Project",
                "load_reason": reason});
            ("InstructionsLoaded", payload)
        };
        let weight = of(&[
            load("/work/CLAUDE.md", "session_start"),
            load("/work/docs/CLAUDE.md", "nested_traversal"),
            load("/work/CLAUDE.md", "compact"),
        ]);
        assert_eq!(weight.instructions.len(), 2);
        let main = &weight.instructions["/work/CLAUDE.md"];
        assert_eq!((main.times, main.reason.as_deref()), (2, Some("compact")));
        let mut many = Weight::default();
        for index in 0..200 {
            let (event, payload) = load(&format!("/work/{index}.md"), "include");
            many.take(event, &payload, 0);
        }
        assert_eq!(many.instructions.len(), FILES);
    }

    #[test]
    fn a_turn_says_what_stays_scheduled() {
        let stop = json!({"session_crons": [{"id": "c1", "schedule": "0 9 * * 1-5",
            "recurring": true, "prompt": "check"}]});
        assert_eq!(of(&[("Stop", stop)]).crons, Some(1));
        assert_eq!(of(&[("Stop", json!({"session_crons": []}))]).crons, Some(0));
        assert_eq!(of(&[("Stop", json!({}))]).crons, None);
    }

    #[test]
    fn a_stop_by_the_quota_is_a_wait_until_something_happens() {
        let limit = ("StopFailure", json!({"error": "rate_limit"}));
        let note = |kind: &str| ("Notification", json!({"notification_type": kind}));
        let state = |events: &[(&str, Value)]| of(events).quota.map(|quota| quota.state);
        assert_eq!(
            state(std::slice::from_ref(&limit)),
            Some(QuotaState::Waiting)
        );
        assert_eq!(
            state(&[limit.clone(), note("idle_prompt")]),
            Some(QuotaState::Waiting)
        );
        assert_eq!(
            state(&[limit.clone(), note("quota_auto_resume_stale")]),
            Some(QuotaState::Back)
        );
        let gave_up = of(&[limit.clone(), note("quota_auto_resume_disabled")]).quota;
        assert_eq!(
            gave_up,
            Some(QuotaWait {
                since: 0,
                state: QuotaState::GaveUp
            })
        );
        assert_eq!(
            state(&[limit.clone(), note("quota_auto_resume_fired")]),
            None
        );
        assert_eq!(state(&[limit, ("UserPromptSubmit", json!({}))]), None);
        // Another error is a failure, not a wait.
        let error = ("StopFailure", json!({"error": "server_error"}));
        assert_eq!(state(&[error]), None);
    }
}
