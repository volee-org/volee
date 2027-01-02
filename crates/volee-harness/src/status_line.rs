//! The status line of the agents volee starts (ADR 0094, point 6). Claude Code gives its
//! command the share of the subscription that is used. `--settings` takes the place of
//! the person's own line: volee's command runs theirs, and where it is not sure which one
//! that is, volee puts none.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// The setting of Claude Code.
const KEY: &str = "statusLine";

/// A share of the subscription: what was used of a window, and when it starts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// In percent, rounded down: 79.9 is not 80 yet.
    pub used: u8,
    /// In milliseconds since the Unix epoch.
    pub resets_at: i64,
}

/// What one run of a status line says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shares {
    /// The window of five hours.
    pub five_hour: Option<Window>,
    /// The window of seven days.
    pub seven_day: Option<Window>,
    /// The same number when the line runs again with no new answer, as it does when
    /// somebody attaches: what it says then is as old as the answer.
    pub mark: Option<u64>,
}

impl Shares {
    /// What the input of a status line says; `None` when it names no window, as before
    /// the first answer or without a subscription.
    #[must_use]
    pub fn of(input: &[u8]) -> Option<Self> {
        let input: Value = serde_json::from_slice(input).ok()?;
        let window = |name: &str| {
            let window = input.get("rate_limits")?.get(name)?;
            let used = window.get("used_percentage")?.as_f64()?;
            let resets_at = window.get("resets_at")?.as_f64()?;
            let sure = (0.0..=1000.0).contains(&used) && (1.0..1e11).contains(&resets_at);
            // Both are in bounds: neither cast loses more than the fraction.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            sure.then(|| Window {
                used: used.min(100.0) as u8,
                resets_at: resets_at as i64 * 1000,
            })
        };
        let shares = Self {
            five_hour: window("five_hour"),
            seven_day: window("seven_day"),
            mark: mark(&input),
        };
        (shares.five_hour.is_some() || shares.seven_day.is_some()).then_some(shares)
    }
}

/// A digest of the session and of the time its model worked: nobody reads either in it.
fn mark(input: &Value) -> Option<u64> {
    let session = input.get("session_id")?.as_str()?;
    let worked = input.get("cost")?.get("total_api_duration_ms")?;
    Some(digest(format!("{session} {worked}").as_bytes()))
}

/// The same number for the same bytes, in every process and every version (FNV-1a).
#[must_use]
pub fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Which account of Claude Code an environment is of: a digest of the folder of its
/// configuration, never its path. `None` when nobody knows.
pub fn account(variable: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<u64> {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    let folder = set("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(set("HOME")?).join(".claude")))?;
    let folder = folder.canonicalize().unwrap_or(folder);
    Some(digest(folder.as_os_str().as_encoded_bytes()))
}

/// Why volee puts no status line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoLine {
    /// A settings file is there, and could not be read.
    #[error("a settings file of Claude Code cannot be read")]
    Unread,
    /// The project names one.
    #[error("the project has a status line of its own")]
    OfTheProject,
    /// It is not a command.
    #[error("the status line of the account is not a command")]
    NotACommand,
}

/// The status line an agent started in `cwd` would have: the one of the settings
/// `account`, or `None` when nobody set any. Reads only. An error when volee is not sure.
pub fn theirs(account: &Path, cwd: &Path, home: &Path) -> Result<Option<Value>, NoLine> {
    let own = line(account)?;
    for folder in projects(cwd, home) {
        for name in ["settings.local.json", "settings.json"] {
            let file = folder.join(".claude").join(name);
            if file != account && line(&file)?.is_some_and(|line| Some(&line) != own.as_ref()) {
                return Err(NoLine::OfTheProject);
            }
        }
    }
    if own.as_ref().is_some_and(|line| command(line).is_none()) {
        return Err(NoLine::NotACommand);
    }
    Ok(own)
}

/// The command of a status line.
#[must_use]
pub fn command(line: &Value) -> Option<&str> {
    let is_command = line.get("type").and_then(Value::as_str) == Some("command");
    line.get("command")?.as_str().filter(|_| is_command)
}

/// `line` with `command` for its command, and the rest of it as it was.
#[must_use]
pub fn with_command(line: Option<Value>, command: &str) -> Value {
    let mut line = line.unwrap_or_else(|| json!({ "type": "command" }));
    line["command"] = command.into();
    line
}

fn line(file: &Path) -> Result<Option<Value>, NoLine> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None);
        }
        Err(_) => return Err(NoLine::Unread),
    };
    if text.trim().is_empty() {
        return Ok(None);
    }
    let settings: Value = serde_json::from_str(&text).map_err(|_| NoLine::Unread)?;
    Ok(settings.get(KEY).filter(|line| !line.is_null()).cloned())
}

/// The folders whose project settings may reach an agent in `cwd`: it and those above,
/// up to the checkout they are of, and the main checkout of a worktree.
fn projects(cwd: &Path, home: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for folder in cwd.ancestors() {
        // The home is no project, unless the agent works there.
        if folder == home && folder != cwd {
            break;
        }
        all.push(folder.to_path_buf());
        let git = folder.join(".git");
        if git.is_dir() {
            break;
        }
        // `gitdir: <main>/.git/worktrees/<name>`
        let main = std::fs::read_to_string(git).ok().and_then(|text| {
            let path = Path::new(text.strip_prefix("gitdir:")?.trim());
            path.ancestors().nth(3).map(Path::to_path_buf)
        });
        if let Some(main) = main {
            all.push(main);
            break;
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn both_windows_are_read_rounded_down_and_nothing_else() {
        let input = json!({"session_id": "s", "cost": {"total_api_duration_ms": 12},
            "rate_limits": {"five_hour": {"used_percentage": 79.9, "resets_at": 1_800_000_000},
                            "seven_day": {"used_percentage": 120, "resets_at": 1_800_000_001}}});
        let shares = Shares::of(input.to_string().as_bytes()).unwrap();
        let window = |used, resets_at| Some(Window { used, resets_at });
        assert_eq!(shares.five_hour, window(79, 1_800_000_000_000));
        assert_eq!(shares.seven_day, window(100, 1_800_000_001_000));
        // The same answer has the same mark, the next one another.
        let again = Shares::of(input.to_string().as_bytes()).unwrap();
        assert_eq!(shares.mark, again.mark);
        let mut next = input;
        next["cost"]["total_api_duration_ms"] = 13.into();
        let next = Shares::of(next.to_string().as_bytes()).unwrap();
        assert_ne!(shares.mark, next.mark);
    }

    #[test]
    fn an_input_that_names_no_window_says_nothing() {
        for input in [
            "",
            "{",
            "{}",
            r#"{"rate_limits": null}"#,
            r#"{"rate_limits": {"five_hour": {"used_percentage": "a lot", "resets_at": 1}}}"#,
            r#"{"rate_limits": {"five_hour": {"used_percentage": -1, "resets_at": 1}}}"#,
            r#"{"rate_limits": {"five_hour": {"used_percentage": 3}}}"#,
        ] {
            assert_eq!(Shares::of(input.as_bytes()), None, "{input}");
        }
    }

    #[test]
    fn two_folders_of_configuration_are_two_accounts() {
        let of = |config: &str| {
            account(|name| match name {
                "HOME" => Some("/h".into()),
                _ => Some(config.into()),
            })
        };
        assert_eq!(of(""), of("/h/.claude"));
        assert_ne!(of(""), of("/h/.other"));
        assert_eq!(account(|_| None), None);
    }

    #[test]
    fn the_line_of_the_account_is_known_only_when_no_project_names_another() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let account = home.join(".claude/settings.json");
        let (repo, tree) = (home.join("repo"), home.join("trees/one"));
        let put = |file: &Path, text: &str| {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        fs::create_dir_all(repo.join(".git/worktrees/one")).unwrap();
        let git = format!("gitdir: {}\n", repo.join(".git/worktrees/one").display());
        put(&tree.join(".git"), &git);
        let of = |cwd: &Path| theirs(&account, cwd, home);
        assert_eq!(of(&repo), Ok(None));
        let mine = json!({"type": "command", "command": "mine", "padding": 2});
        put(&account, &json!({"statusLine": mine}).to_string());
        assert_eq!(of(&repo), Ok(Some(mine.clone())));
        assert_eq!(of(home), Ok(Some(mine.clone())));
        let wrapped = with_command(Some(mine), "volee");
        assert_eq!(
            wrapped,
            json!({"type": "command", "command": "volee", "padding": 2})
        );
        // The main checkout counts for its worktrees, wherever they are.
        let local = repo.join(".claude/settings.local.json");
        put(
            &local,
            r#"{"statusLine": {"type": "command", "command": "its"}}"#,
        );
        for cwd in [&repo.join(".claude/worktrees/a"), &repo, &tree] {
            assert_eq!(of(cwd), Err(NoLine::OfTheProject), "{}", cwd.display());
        }
        put(&local, "{");
        assert_eq!(of(&repo), Err(NoLine::Unread));
        put(&local, r#"{"model": "opus"}"#);
        assert!(of(&repo).is_ok());
        put(&account, r#"{"statusLine": {"type": "other"}}"#);
        assert_eq!(of(&repo), Err(NoLine::NotACommand));
    }
}
