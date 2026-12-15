//! Whether volee's hooks can reach a session: what its project's settings
//! files say, set against the port the daemon listens on. Read only, and
//! only the port of volee's own hook entries leaves this module: the files
//! hold a token.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

const LOOPBACK: &str = "http://127.0.0.1:";

/// What a session that waits, and from which the daemon has seen no hook,
/// should be told, when the settings of its project explain it.
pub(crate) fn lead(directories: &[&Path], daemon_port: Option<u16>, project: &Path) -> String {
    let ports = ports_in(directories);
    let doctor = format!("volee doctor --project {}", project.display());
    match (daemon_port, ports.iter().next()) {
        (Some(daemon), Some(other)) if !ports.contains(&daemon) => format!(
            "Its hooks do not reach volee: they post to port {other}, the daemon listens on {daemon}. Run {doctor}, then restart the session."
        ),
        (_, None) => {
            format!("No volee hooks in this project's settings. Run {doctor}, then restart the session.")
        }
        _ => "volee has received no hook from it: Claude Code reads hooks when a session starts, restart the session.".to_owned(),
    }
}

/// The ports volee's hook entries post to, in the settings files of these
/// directories.
fn ports_in(directories: &[&Path]) -> BTreeSet<u16> {
    let mut ports = BTreeSet::new();
    for directory in directories {
        for file in [".claude/settings.local.json", ".claude/settings.json"] {
            let Ok(text) = std::fs::read_to_string(directory.join(file)) else {
                continue;
            };
            if let Ok(value) = serde_json::from_str::<Value>(&text) {
                collect(&value, &mut ports);
            }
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

    #[test]
    fn a_file_with_another_port_names_both_and_the_command() {
        let dir = project(Some(HOOKS));
        let said = lead(&[dir.path()], Some(52200), dir.path());
        assert!(said.contains("52116") && said.contains("52200"), "{said}");
        assert!(said.contains("volee doctor --project"), "{said}");
        assert!(!said.contains("secret-token"), "{said}");
    }

    #[test]
    fn no_hooks_file_says_they_are_not_installed() {
        let dir = project(None);
        let said = lead(&[dir.path()], Some(52200), dir.path());
        assert!(said.contains("No volee hooks"), "{said}");
    }

    #[test]
    fn the_right_port_without_any_hook_says_to_restart_the_session() {
        let dir = project(Some(HOOKS));
        let said = lead(&[dir.path()], Some(52116), dir.path());
        assert!(said.contains("restart the session"), "{said}");
        assert!(!said.contains("doctor"), "{said}");
    }
}
