//! The window the size of a conversation is a share of, and the state of its
//! prompt cache (ADR 0079, 5.1 and 5.8). Rules on facts that were read: what is
//! not known gives no share and an `unknown` cache, never a guess.
//!
//! The window is trusted in this order. What Claude Code states in a hook input
//! (`context_window.context_window_size`, the context window of the model) comes
//! first: without it nothing is said. Then a settings file in force, for the
//! auto-compact window, or for auto-compaction turned off. Then the window
//! Claude Code's page gives when no setting names one, for a model of one
//! million tokens only (<https://code.claude.com/docs/en/model-config>).
//!
//! The settings files are the person's. They are only read, for the few keys
//! named here; nothing else of them is kept, shown or logged, and a file that
//! cannot be read or understood says nothing.

use std::path::Path;

use serde_json::Value;
use volee_proto::weight::{Cache, CacheSource, CacheState, ContextWindow, Resumed};
use volee_proto::weight::{WindowKind, WindowSource};

use crate::transcript::Meta;

/// The auto-compact window of `auto`, the default, on a model whose context
/// window is [`LONG`]: "On `auto` at 400K, compaction runs at about 367K tokens".
const AUTO_AT_LONG: u64 = 400_000;
/// The context window that default is given for.
const LONG: u64 = 1_000_000;
/// The least auto-compact window Claude Code takes.
const LEAST: u64 = 100_000;

/// What the settings in force say of the auto-compact window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Said {
    /// Nothing: Claude Code uses its default.
    #[default]
    Nothing,
    /// This many tokens.
    Window(u64),
    /// The whole context window of the model.
    Whole,
    /// Auto-compaction is off.
    Off,
    /// Something volee does not understand: no window is known.
    Unclear,
}

/// The project settings of these directories, the nearest first, then the
/// account's: the first that names a key wins, as in Claude Code. Managed
/// settings and the environment of the session's shell are not read.
pub(crate) fn settings(directories: &[&Path], account: Option<&Path>, model: Option<&str>) -> Said {
    let mut files = Vec::new();
    for directory in directories {
        for file in [".claude/settings.local.json", ".claude/settings.json"] {
            files.push(directory.join(file));
        }
    }
    files.extend(account.map(Path::to_path_buf));
    let read = |file: &std::path::PathBuf| {
        let text = std::fs::read_to_string(file).ok()?;
        serde_json::from_str::<Value>(&text).ok()
    };
    let files: Vec<Value> = files.iter().filter_map(read).collect();
    said(&files, model)
}

/// The same, of settings already read, the strongest first.
fn said(files: &[Value], model: Option<&str>) -> Said {
    let first = |pick: &dyn Fn(&Value) -> Option<&Value>| files.iter().find_map(pick);
    let env = |name: &'static str| first(&|file| file.get("env")?.get(name));
    let on = |value: &Value| match value {
        Value::Bool(on) => *on,
        Value::String(text) => !matches!(text.trim(), "" | "0" | "false" | "no" | "off"),
        Value::Number(number) => number.as_u64() != Some(0),
        _ => false,
    };
    let off = env("DISABLE_AUTO_COMPACT").is_some_and(on)
        || env("DISABLE_COMPACT").is_some_and(on)
        || first(&|file| file.get("autoCompactEnabled")) == Some(&Value::Bool(false));
    if off {
        return Said::Off;
    }
    // The variable wins over a window saved for the model, which wins over the
    // setting for every model.
    let of_model = first(&|file| {
        let saved = file.get("modelSettings")?;
        let name = model?;
        let bare = name.strip_suffix("[1m]").unwrap_or(name);
        let entry = saved.get(name).or_else(|| saved.get(bare))?;
        entry.get("autoCompactWindow")
    });
    let named = env("CLAUDE_CODE_AUTO_COMPACT_WINDOW")
        .or(of_model)
        .or_else(|| first(&|file| file.get("autoCompactWindow")));
    match named.map(tokens) {
        // `auto`, or no window named: the default.
        Some(Some(0)) | None => {}
        Some(Some(window)) => return Said::Window(window),
        Some(None) => return Said::Unclear,
    }
    // Without a window, this variable makes the default the whole window.
    if env("CLAUDE_AUTOCOMPACT_PCT_OVERRIDE").is_some() {
        return Said::Whole;
    }
    Said::Nothing
}

/// A window as Claude Code takes it: a count of tokens, `200k`, `1M`, or a bare
/// number from 100 to 1000 for thousands. `auto` is 0: the default. `None`: not
/// one of these.
fn tokens(value: &Value) -> Option<u64> {
    let text = match value {
        Value::Number(number) => number.as_u64()?.to_string(),
        Value::String(text) => text.trim().to_ascii_lowercase(),
        _ => return None,
    };
    if text == "auto" {
        return Some(0);
    }
    let (digits, unit) = match text.as_bytes().last()? {
        b'k' => (&text[..text.len() - 1], 1_000),
        b'm' => (&text[..text.len() - 1], 1_000_000),
        _ => (text.as_str(), 1),
    };
    let count: u64 = digits.parse().ok()?;
    let count = match (count, unit) {
        (100..=1_000, 1) => count * 1_000,
        _ => count.checked_mul(unit)?,
    };
    (count >= LEAST).then_some(count)
}

/// The window a share is of. `stated` is the context window of the model, as a
/// hook of the session stated it: without it nothing is known.
pub(crate) fn window(stated: Option<u64>, said: Said) -> Option<ContextWindow> {
    let whole = stated?;
    let auto = |tokens: u64, source| ContextWindow {
        // Claude Code caps it at the context window of the model.
        tokens: tokens.min(whole),
        kind: WindowKind::AutoCompact,
        source,
    };
    match said {
        Said::Off => Some(ContextWindow {
            tokens: whole,
            kind: WindowKind::Whole,
            source: WindowSource::Hook,
        }),
        Said::Window(tokens) => Some(auto(tokens, WindowSource::Settings)),
        Said::Whole => Some(auto(whole, WindowSource::Settings)),
        Said::Nothing if whole == LONG => Some(auto(AUTO_AT_LONG, WindowSource::Default)),
        // The page gives no default for another size.
        Said::Nothing | Said::Unclear => None,
    }
}

/// The prompt cache of a conversation at `now`: from the time of its last answer
/// and the lifetime of its newest cache write, both read in its transcript. A
/// resume that found it expired, with no answer since, says cold.
pub(crate) fn cache(meta: &Meta, resumed: Option<&Resumed>, now: i64) -> Cache {
    let answered = meta.answered_at;
    let expired = resumed.is_some_and(|resumed| {
        resumed.cache_likely_expired == Some(true) && answered.is_none_or(|at| at < resumed.at)
    });
    if expired {
        return Cache {
            state: CacheState::Cold,
            lifetime_secs: meta.cache_lifetime,
            source: Some(CacheSource::Resume),
            last_answer_at: answered,
            cold_at: None,
        };
    }
    match (answered, meta.cache_lifetime) {
        (Some(at), Some(lifetime)) => Cache::of(at, lifetime, now),
        _ => Cache::unknown(answered),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn nothing_is_said_of_a_window_claude_code_did_not_state() {
        for said in [Said::Nothing, Said::Window(200_000), Said::Off, Said::Whole] {
            assert_eq!(window(None, said), None);
        }
    }

    #[test]
    fn the_default_is_the_one_of_the_page_and_only_for_its_model() {
        let default = window(Some(1_000_000), Said::Nothing).unwrap();
        assert_eq!(
            (default.tokens, default.kind, default.source),
            (400_000, WindowKind::AutoCompact, WindowSource::Default)
        );
        assert_eq!(default.share(152_000), Some(38));
        // No default is written for another size: tokens, and no share.
        assert_eq!(window(Some(200_000), Said::Nothing), None);
        assert_eq!(window(Some(1_000_000), Said::Unclear), None);
    }

    #[test]
    fn a_setting_wins_and_is_capped_at_the_model() {
        let set = window(Some(1_000_000), Said::Window(600_000)).unwrap();
        assert_eq!((set.tokens, set.source), (600_000, WindowSource::Settings));
        let capped = window(Some(200_000), Said::Window(600_000)).unwrap();
        assert_eq!(capped.tokens, 200_000);
        let off = window(Some(1_000_000), Said::Off).unwrap();
        assert_eq!(
            (off.tokens, off.kind, off.source),
            (1_000_000, WindowKind::Whole, WindowSource::Hook)
        );
        let whole = window(Some(1_000_000), Said::Whole).unwrap();
        assert_eq!(
            (whole.tokens, whole.kind),
            (1_000_000, WindowKind::AutoCompact)
        );
    }

    #[test]
    fn the_settings_are_read_for_their_window_only() {
        let model = Some("claude-opus-5-5[1m]");
        assert_eq!(said(&[], model), Said::Nothing);
        assert_eq!(said(&[json!({"model": "opus"})], model), Said::Nothing);
        let account = json!({"autoCompactWindow": 200_000});
        assert_eq!(
            said(std::slice::from_ref(&account), model),
            Said::Window(200_000)
        );
        // The nearest file wins, and the variable over the setting.
        let project = json!({"autoCompactWindow": "500k"});
        assert_eq!(
            said(&[project, account.clone()], model),
            Said::Window(500_000)
        );
        let variable = json!({"env": {"CLAUDE_CODE_AUTO_COMPACT_WINDOW": "1M"},
            "autoCompactWindow": 300});
        assert_eq!(said(&[variable], model), Said::Window(1_000_000));
        // A window saved for this model wins over the one for all.
        let saved = json!({"autoCompactWindow": 200,
            "modelSettings": {"claude-opus-5-5": {"autoCompactWindow": 700_000}}});
        assert_eq!(
            said(std::slice::from_ref(&saved), model),
            Said::Window(700_000)
        );
        assert_eq!(
            said(&[saved], Some("claude-haiku-5-5")),
            Said::Window(200_000)
        );
        assert_eq!(
            said(&[json!({"autoCompactWindow": "auto"})], model),
            Said::Nothing
        );
        for odd in [
            json!("a lot"),
            json!(12),
            json!(-4),
            json!([1]),
            json!("50k"),
        ] {
            let file = json!({"autoCompactWindow": odd});
            assert_eq!(said(&[file], model), Said::Unclear);
        }
    }

    #[test]
    fn auto_compaction_turned_off_is_read() {
        for file in [
            json!({"env": {"DISABLE_AUTO_COMPACT": "1"}, "autoCompactWindow": 200_000}),
            json!({"env": {"DISABLE_COMPACT": "true"}}),
            json!({"autoCompactEnabled": false}),
        ] {
            assert_eq!(said(&[file], None), Said::Off);
        }
        let kept = json!({"env": {"DISABLE_AUTO_COMPACT": "0"}, "autoCompactEnabled": true});
        assert_eq!(said(&[kept], None), Said::Nothing);
        let share = json!({"env": {"CLAUDE_AUTOCOMPACT_PCT_OVERRIDE": "80"}});
        assert_eq!(said(&[share], None), Said::Whole);
    }

    #[test]
    fn a_file_that_cannot_be_read_says_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".claude")).unwrap();
        let local = dir.path().join(".claude/settings.local.json");
        std::fs::write(&local, "{ not json").unwrap();
        let account = dir.path().join("settings.json");
        std::fs::write(&account, r#"{"autoCompactWindow": 250000}"#).unwrap();
        let places = [dir.path()];
        assert_eq!(
            settings(&places, Some(&account), None),
            Said::Window(250_000)
        );
        assert_eq!(settings(&places, None, None), Said::Nothing);
        std::fs::write(&local, r#"{"autoCompactWindow": "300k"}"#).unwrap();
        assert_eq!(
            settings(&places, Some(&account), None),
            Said::Window(300_000)
        );
    }

    fn meta(answered_at: Option<i64>, cache_lifetime: Option<u32>) -> Meta {
        Meta {
            model: "Opus 5.5".to_owned(),
            context_tokens: 1,
            answered_at,
            cache_lifetime,
        }
    }

    #[test]
    fn a_cache_is_warm_for_the_lifetime_that_was_read() {
        let minute = 60_000;
        let hour = meta(Some(0), Some(3_600));
        assert_eq!(cache(&hour, None, 59 * minute).state, CacheState::Warm);
        assert_eq!(cache(&hour, None, 60 * minute).state, CacheState::Cold);
        let five = meta(Some(0), Some(300));
        assert_eq!(cache(&five, None, 4 * minute).state, CacheState::Warm);
        assert_eq!(cache(&five, None, 6 * minute).state, CacheState::Cold);
        // No lifetime read, or no time: unknown, whatever the rest was.
        assert_eq!(
            cache(&meta(Some(0), None), None, minute).state,
            CacheState::Unknown
        );
        assert_eq!(
            cache(&meta(None, Some(300)), None, minute).state,
            CacheState::Unknown
        );
    }

    #[test]
    fn a_resume_that_found_it_expired_says_cold_until_an_answer() {
        let resumed = Resumed {
            at: 10_000,
            cache_likely_expired: Some(true),
            ..Resumed::default()
        };
        let before = cache(&meta(Some(5_000), None), Some(&resumed), 11_000);
        assert_eq!(
            (before.state, before.source),
            (CacheState::Cold, Some(CacheSource::Resume))
        );
        // It answered since: its transcript says it again.
        let after = cache(&meta(Some(20_000), Some(3_600)), Some(&resumed), 21_000);
        assert_eq!(
            (after.state, after.source),
            (CacheState::Warm, Some(CacheSource::Writes))
        );
        let kept = Resumed {
            cache_likely_expired: Some(false),
            ..resumed
        };
        let unknown = cache(&meta(Some(5_000), None), Some(&kept), 11_000);
        assert_eq!(unknown.state, CacheState::Unknown);
    }
}
