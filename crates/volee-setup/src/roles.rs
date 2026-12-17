//! The roles of the sessions already running, for the guided start: the ones
//! another tool's registry states (rex-cockpit's `agents.json`, read only),
//! and the ones the setup's AI proposes (in the proposal file). The person
//! validates both on one screen; nothing is written here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_mux::Vars;

/// What a session is in the work volee shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The session the person talks to; it starts the others.
    Lead,
    /// The session that leads one mission.
    Coordinator,
    /// One task in one repository.
    Worker,
    /// Tied to nothing: a role of its own, not a gap.
    Alone,
}

impl Role {
    /// Every role, in the order `←` and `→` go through them.
    pub const ALL: [Role; 4] = [Role::Lead, Role::Coordinator, Role::Worker, Role::Alone];

    /// The word the person reads.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Lead => "lead",
            Self::Coordinator => "coordinator",
            Self::Worker => "worker",
            Self::Alone => "on its own",
        }
    }

    /// The word typed on a command line (`--role`).
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "lead" => Some(Self::Lead),
            "coordinator" => Some(Self::Coordinator),
            "worker" => Some(Self::Worker),
            "alone" | "on-its-own" | "on its own" => Some(Self::Alone),
            _ => None,
        }
    }
}

/// Where a role comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Another tool's registry, read as it is.
    Registry,
    /// The setup's AI, with a reason.
    Ai,
}

/// One session and the role proposed for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleLine {
    /// The session's name.
    pub session: String,
    /// The AI that runs it (`claude`, `codex`, `opencode`...), when known.
    #[serde(default)]
    pub harness: String,
    /// Its role.
    pub role: Role,
    /// The mission of a worker or a coordinator, the lead of a mission.
    #[serde(default)]
    pub under: Option<String>,
    /// Where the role comes from.
    pub source: Source,
    /// Why, in a few words.
    #[serde(default)]
    pub note: String,
}

/// Where the registry of another tool is: the file `VOLEE_AGENT_REGISTRY`
/// names, else rex-cockpit's own state file when it is there.
#[must_use]
pub fn registry_path(env: &Vars, home: &Path) -> Option<PathBuf> {
    if let Some(named) = env.get("VOLEE_AGENT_REGISTRY").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(named));
    }
    let state = env
        .get("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map_or_else(|| home.join(".local/state"), PathBuf::from);
    let file = state.join("rex-cockpit/agents.json");
    file.is_file().then_some(file)
}

fn text<'a>(record: &'a Value, key: &str) -> Option<&'a str> {
    record.get(key).and_then(Value::as_str)
}

fn records<'a>(registry: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    registry
        .get(key)
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|map| map.values())
}

/// The roles `registry` states for the sessions called `names`, recognised by
/// their Claude name. A closed mission links nobody. Read only.
#[must_use]
pub fn from_registry(registry: &Path, names: &[String]) -> Vec<RoleLine> {
    let Ok(raw) = std::fs::read_to_string(registry) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let line = |name: &str, role, under: Option<&str>, note: &str| RoleLine {
        session: name.to_owned(),
        harness: "claude".to_owned(),
        role,
        under: under.map(str::to_owned),
        source: Source::Registry,
        note: note.to_owned(),
    };
    let mut lines = Vec::new();
    for name in names {
        let is = |record: &Value| {
            text(record, "claude_name") == Some(name) || text(record, "name") == Some(name)
        };
        if records(&json, "leads").any(&is) {
            lines.push(line(name, Role::Lead, None, "rex-cockpit lead"));
        } else if let Some(mission) = records(&json, "missions").find(|m| {
            text(m, "coordinator_name") == Some(name)
                && text(m, "status").is_none_or(|status| status == "open")
        }) {
            lines.push(line(
                name,
                Role::Coordinator,
                text(mission, "name"),
                "rex-cockpit coordinator",
            ));
        } else if let Some(worker) = records(&json, "workers").find(|w| is(w)) {
            lines.push(line(
                name,
                Role::Worker,
                text(worker, "mission"),
                "rex-cockpit worker",
            ));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry(dir: &Path) -> PathBuf {
        let file = dir.join("agents.json");
        std::fs::write(
            &file,
            r#"{
              "leads": {"b1": {"claude_name": "chief"}},
              "missions": {
                "m": {"name": "shop", "coordinator_name": "coord-shop", "status": "open"},
                "old": {"name": "old", "coordinator_name": "coord-old", "status": "done"}
              },
              "workers": {"b2": {"claude_name": "shop-api", "mission": "shop"},
                          "b3": {"claude_name": "loose"}}
            }"#,
        )
        .unwrap();
        file
    }

    #[test]
    fn the_registry_gives_a_role_to_the_sessions_it_knows() {
        let dir = tempfile::tempdir().unwrap();
        let names: Vec<String> = [
            "chief",
            "coord-shop",
            "shop-api",
            "coord-old",
            "loose",
            "other",
        ]
        .map(str::to_owned)
        .to_vec();
        let lines = from_registry(&registry(dir.path()), &names);
        let got: Vec<_> = lines
            .iter()
            .map(|l| (l.session.as_str(), l.role, l.under.as_deref()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("chief", Role::Lead, None),
                ("coord-shop", Role::Coordinator, Some("shop")),
                ("shop-api", Role::Worker, Some("shop")),
                ("loose", Role::Worker, None),
            ]
        );
        assert!(lines.iter().all(|l| l.source == Source::Registry));
    }

    #[test]
    fn a_missing_or_broken_registry_gives_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            from_registry(&dir.path().join("none.json"), &["a".into()]).len(),
            0
        );
        let bad = dir.path().join("bad.json");
        std::fs::write(&bad, "not json").unwrap();
        assert_eq!(from_registry(&bad, &["a".into()]).len(), 0);
    }

    #[test]
    fn the_registry_is_the_named_file_else_rex_cockpits() {
        let dir = tempfile::tempdir().unwrap();
        let mut env = Vars::new();
        assert_eq!(registry_path(&env, dir.path()), None);
        let state = dir.path().join(".local/state/rex-cockpit");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("agents.json"), "{}").unwrap();
        assert_eq!(
            registry_path(&env, dir.path()),
            Some(state.join("agents.json"))
        );
        env.insert("VOLEE_AGENT_REGISTRY".into(), "/x/r.json".into());
        assert_eq!(registry_path(&env, dir.path()), Some("/x/r.json".into()));
    }

    #[test]
    fn a_role_is_read_from_its_word() {
        assert_eq!(Role::parse("worker"), Some(Role::Worker));
        assert_eq!(Role::parse("alone"), Some(Role::Alone));
        assert_eq!(Role::parse("boss"), None);
    }
}
