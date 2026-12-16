//! Whether volee's hooks can reach a session: what its project's settings
//! files say, set against the port the daemon listens on. Read only, and
//! only the port of volee's own hook entries leaves this module: the files
//! hold a token.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

const LOOPBACK: &str = "http://127.0.0.1:";

/// What a session that waits, and from which the daemon has seen no hook,
/// should be told, when the settings of its project and the account's explain
/// it. `account` is the account's settings file.
pub(crate) fn lead(
    directories: &[&Path],
    daemon_port: Option<u16>,
    account: Option<&Path>,
) -> String {
    let setup = "volee agents setup";
    let files = settings_files(directories, account);
    // A command hook names no port: it finds the daemon of its home itself.
    if files.iter().any(|text| has_command_hook(text)) {
        return "volee has received no hook from it yet: it joins at its next turn (Claude Code reads its settings again as it goes).".to_owned();
    }
    let ports = ports_in(&files);
    match (daemon_port, ports.iter().next()) {
        (Some(daemon), Some(other)) if !ports.contains(&daemon) => format!(
            "Its hooks do not reach volee: they post to port {other}, the daemon listens on {daemon}. Run {setup}: it joins at its next turn."
        ),
        (_, None) => {
            format!("No volee hooks in its settings. Run {setup}: it joins at its next turn.")
        }
        _ => "volee has received no hook from it yet: it joins at its next turn.".to_owned(),
    }
}

/// Claude Code's account settings file: in `CLAUDE_CONFIG_DIR` when it moves
/// its directory, else under the home.
pub(crate) fn account_settings() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".claude")))?;
    Some(dir.join("settings.json"))
}

/// The text of the settings files of these directories, and the account's.
fn settings_files(directories: &[&Path], account: Option<&Path>) -> Vec<String> {
    let mut texts = Vec::new();
    for directory in directories {
        for file in [".claude/settings.local.json", ".claude/settings.json"] {
            texts.extend(std::fs::read_to_string(directory.join(file)).ok());
        }
    }
    texts.extend(account.and_then(|file| std::fs::read_to_string(file).ok()));
    texts
}

/// What a volee command hook starts with (`volee-setup` writes it).
const MARKER: &str = "VOLEE_HOOK=1 ";

fn has_command_hook(text: &str) -> bool {
    fn any(value: &Value) -> bool {
        match value {
            Value::String(text) => text.starts_with(MARKER),
            Value::Array(items) => items.iter().any(any),
            Value::Object(map) => map.values().any(any),
            _ => false,
        }
    }
    serde_json::from_str::<Value>(text).is_ok_and(|value| any(&value))
}

/// The ports volee's earlier `http` hook entries post to.
fn ports_in(files: &[String]) -> BTreeSet<u16> {
    let mut ports = BTreeSet::new();
    for text in files {
        if let Ok(value) = serde_json::from_str::<Value>(text) {
            collect(&value, &mut ports);
        }
    }
    ports
}

fn collect(value: &Value, ports: &mut BTreeSet<u16>) {
    match value {
        Value::String(text) => {
            if (text.contains("/hooks/") || text.contains("/decide/"))
                && let Some((_, after)) = text.split_once(LOOPBACK)
                && let Some(port) = after.split('/').next().and_then(|p| p.parse().ok())
            {
                ports.insert(port);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect(item, ports)),
        Value::Object(map) => map.values().for_each(|item| collect(item, ports)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(settings: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        if let Some(text) = settings {
            std::fs::create_dir_all(dir.path().join(".claude")).unwrap();
            std::fs::write(dir.path().join(".claude/settings.local.json"), text).unwrap();
        }
        dir
    }

    const HOOKS: &str = r#"{"hooks":{"PermissionRequest":[{"hooks":[{"type":"http","url":"http://127.0.0.1:52116/hooks/PermissionRequest","headers":{"x":"secret-token"}}]}]}}"#;
    const COMMANDS: &str = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"VOLEE_HOOK=1 /opt/volee hook Stop"}]}]}}"#;

    #[test]
    fn a_file_with_another_port_names_both_and_the_command() {
        let dir = project(Some(HOOKS));
        let said = lead(&[dir.path()], Some(52200), None);
        assert!(said.contains("52116") && said.contains("52200"), "{said}");
        assert!(said.contains("volee agents setup"), "{said}");
        assert!(!said.contains("secret-token"), "{said}");
    }

    #[test]
    fn no_hooks_file_says_they_are_not_installed() {
        let dir = project(None);
        let said = lead(&[dir.path()], Some(52200), None);
        assert!(said.contains("No volee hooks"), "{said}");
    }

    #[test]
    fn a_session_is_never_told_to_restart_since_claude_code_reads_settings_as_it_goes() {
        for settings in [HOOKS, COMMANDS] {
            let dir = project(Some(settings));
            let said = lead(&[dir.path()], Some(52116), None);
            assert!(said.contains("at its next turn"), "{said}");
            assert!(!said.contains("restart"), "{said}");
        }
        let said = lead(&[], Some(1), None);
        assert!(!said.contains("restart"), "{said}");
    }

    #[test]
    fn command_hooks_in_the_account_file_count() {
        let account = project(Some(COMMANDS));
        let file = account.path().join(".claude/settings.local.json");
        let nothing = project(None);
        let said = lead(&[nothing.path()], Some(52200), Some(&file));
        assert!(said.contains("no hook from it yet"), "{said}");
        assert!(!said.contains("No volee hooks"), "{said}");
    }
}
