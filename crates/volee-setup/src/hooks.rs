//! The hooks a Claude Code settings file already holds. Read only, and only
//! the two keys volee needs; a file that cannot be read or is not JSON is
//! said and skipped. Nothing of a hook leaves this module but its count and,
//! for volee's own, the port it posts to: the files hold tokens.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

const LOOPBACK: &str = "http://127.0.0.1:";

/// What a command hook of volee starts with: the variable it sets for itself
/// (`VOLEE_HOOK=1 <volee> hook <Event>`), which no other tool sets. It tells
/// volee's entries from any other command, and these from the earlier `http`
/// ones, which have a port and a token instead.
pub const MARKER: &str = "VOLEE_HOOK=1 ";

/// Whether a hook entry (`{"matcher": ..., "hooks": [...]}`) is volee's: an
/// `http` hook, or the `curl` command used where `http` is not accepted, that
/// posts to a `/hooks/` path on the loopback interface.
pub fn is_volee_entry(entry: &Value) -> bool {
    is_command_entry(entry) || volee_target(entry).is_some()
}

/// Whether a hook of the entry is a volee command (`volee hook <Event>`).
pub fn is_command_entry(entry: &Value) -> bool {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|hook| hook.get("command").and_then(Value::as_str))
        .any(|command| command.starts_with(MARKER))
}

/// The address a volee hook of the entry posts to.
fn volee_target(entry: &Value) -> Option<&str> {
    entry.get("hooks")?.as_array()?.iter().find_map(|hook| {
        let target = match hook.get("type").and_then(Value::as_str) {
            Some("http") => hook.get("url"),
            Some("command") => hook.get("command"),
            _ => None,
        };
        target.and_then(Value::as_str).filter(|text| {
            text.contains(LOOPBACK) && (text.contains("/hooks/") || text.contains("/decide/"))
        })
    })
}

/// The port the `http` (or `curl`) hook of the entry posts to, when it is a volee
/// hook of the earlier format: `Some` for those, which `volee agents setup`
/// replaces and `remove` takes out.
pub fn legacy_port(entry: &Value) -> Option<u16> {
    volee_target(entry).and_then(port_of)
}

fn port_of(target: &str) -> Option<u16> {
    let (_, after) = target.split_once(LOOPBACK)?;
    after.split('/').next()?.parse().ok()
}

/// What one settings file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SettingsFile {
    /// The file.
    pub file: String,
    /// Whether it is there.
    pub exists: bool,
    /// Hook entries that are volee's.
    pub volee: usize,
    /// Of those, the command hooks (`volee hook <Event>`), which name no
    /// port: the daemon is found from the home, not from the file.
    pub volee_commands: usize,
    /// The ports volee's entries post to.
    pub volee_ports: BTreeSet<u16>,
    /// Hook entries that are not volee's.
    pub others: usize,
    /// `permissions.defaultMode`, when it is set.
    pub permission_mode: Option<String>,
    /// Why the file was skipped.
    pub problem: Option<String>,
}

/// Reads one settings file.
pub fn read(file: &Path) -> SettingsFile {
    let mut found = SettingsFile {
        file: file.display().to_string(),
        ..SettingsFile::default()
    };
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return found,
        Err(error) => {
            found.exists = true;
            found.problem = Some(format!("cannot be read: {error}"));
            return found;
        }
    };
    found.exists = true;
    if text.trim().is_empty() {
        return found;
    }
    // The parser's own message is left out: it may quote the file, and the
    // file may hold a secret.
    let Ok(settings) = serde_json::from_str::<Value>(&text) else {
        found.problem = Some("is not valid JSON".to_owned());
        return found;
    };
    found.permission_mode = settings
        .pointer("/permissions/defaultMode")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let entries = settings
        .get("hooks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|hooks| hooks.values())
        .filter_map(Value::as_array)
        .flatten();
    for entry in entries {
        if is_command_entry(entry) {
            found.volee += 1;
            found.volee_commands += 1;
            continue;
        }
        match volee_target(entry) {
            Some(target) => {
                found.volee += 1;
                found.volee_ports.extend(port_of(target));
            }
            None => found.others += 1,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn volee_s_hooks_are_recognized_and_others_only_counted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(
            &file,
            r#"{ "permissions": { "defaultMode": "auto" }, "unknown": 1, "hooks": {
                "Stop": [
                  { "hooks": [{ "type": "http", "url": "http://127.0.0.1:47835/hooks/Stop",
                                "headers": { "Authorization": "Bearer secret" } }] },
                  { "hooks": [{ "type": "command", "command": "say done" }] } ],
                "SessionStart": [{ "hooks": [{ "type": "command",
                    "command": "curl http://127.0.0.1:4000/hooks/SessionStart" }] }],
                "Odd": "not a list" } }"#,
        )
        .unwrap();
        let found = read(&file);
        assert_eq!((found.volee, found.others), (2, 1));
        assert_eq!(found.volee_ports, BTreeSet::from([4000, 47835]));
        assert_eq!(found.permission_mode.as_deref(), Some("auto"));
        assert!(!serde_json::to_string(&found).unwrap().contains("secret"));
    }

    #[test]
    fn a_missing_or_broken_file_is_said_and_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        assert!(!read(&file).exists);
        fs::write(&file, r#"{ "token": "secret" "#).unwrap();
        let broken = read(&file);
        assert!(broken.exists);
        assert_eq!(broken.problem.as_deref(), Some("is not valid JSON"));
    }
}
