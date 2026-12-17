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
    /// The person linked it themselves: never proposed to undo, never
    /// overwritten.
    Linked,
}

/// One session and the role proposed for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleLine {
    /// The session's name.
    pub session: String,
    /// The session's identifier, when it is known: what ties the line to ONE
    /// session. Names are not unique.
    #[serde(default)]
    pub id: Option<String>,
    /// The line is a doubt, not a proposal: it starts unticked.
    #[serde(default)]
    pub unsure: bool,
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

fn records_of<'a>(registry: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    registry
        .get(key)
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|map| map.values())
}

/// The roles the person linked, read from volee's own `roles.json` (written
/// by the daemon only; read only here): one line per session of `sessions`
/// whose last record has the source `linked`.
#[must_use]
pub fn linked_by_the_person(state_dir: &Path, sessions: &[Listed<'_>]) -> Vec<RoleLine> {
    let Ok(raw) = std::fs::read_to_string(state_dir.join("roles.json")) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for record in json
        .get("roles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if text(record, "source") != Some("linked") {
            continue;
        }
        let Some((id, name)) =
            text(record, "session_id").and_then(|id| sessions.iter().find(|s| s.0 == id))
        else {
            continue;
        };
        let kind = record.get("role");
        let (role, under) = match kind.and_then(|r| text(r, "kind")) {
            Some("lead") => (Role::Lead, None),
            Some("coordinator") => (Role::Coordinator, kind.and_then(|r| text(r, "mission"))),
            Some("worker") => (
                Role::Worker,
                kind.and_then(|r| text(r, "mission").or_else(|| text(r, "lead"))),
            ),
            _ => (Role::Alone, None),
        };
        lines.push(RoleLine {
            session: name.map_or_else(|| (*id).to_owned(), str::to_owned),
            id: Some((*id).to_owned()),
            unsure: false,
            harness: "claude".to_owned(),
            role,
            under: under.map(str::to_owned),
            source: Source::Linked,
            note: "linked by you: kept as it is".to_owned(),
        });
    }
    lines
}

/// A session the machine lists: its identifier and its name.
pub type Listed<'a> = (&'a str, Option<&'a str>);

/// One record of the registry: its role, session id, name and mission.
type Record<'a> = (Role, Option<&'a str>, Option<&'a str>, Option<&'a str>);

/// The roles `registry` states for `sessions`. A session is recognised by its
/// identifier (`claude_session`, `coordinator_session`); its name is only a
/// fallback, and only when exactly one session and exactly one record of the
/// registry carry it. A closed mission links nobody. Read only.
#[must_use]
pub fn from_registry(registry: &Path, sessions: &[Listed<'_>]) -> Vec<RoleLine> {
    let Ok(raw) = std::fs::read_to_string(registry) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let open = |mission: &Value| text(mission, "status").is_none_or(|status| status == "open");
    // Every record that can name a session: (kind, session, name, mission).
    let mut records: Vec<Record<'_>> = Vec::new();
    for lead in records_of(&json, "leads") {
        records.push((
            Role::Lead,
            text(lead, "claude_session"),
            claude_name(lead),
            None,
        ));
    }
    for mission in records_of(&json, "missions").filter(|m| open(m)) {
        records.push((
            Role::Coordinator,
            text(mission, "coordinator_session"),
            text(mission, "coordinator_name"),
            text(mission, "name"),
        ));
    }
    for worker in records_of(&json, "workers") {
        records.push((
            Role::Worker,
            text(worker, "claude_session"),
            claude_name(worker),
            text(worker, "mission"),
        ));
    }
    let mut lines = Vec::new();
    for (id, name) in sessions {
        let by_id = records.iter().find(|r| r.1 == Some(*id));
        let found = by_id.or_else(|| {
            // The name only counts when it is unique on both sides, and the
            // record has no identifier of its own that says otherwise.
            let name = (*name)?;
            let sessions_named = sessions.iter().filter(|s| s.1 == Some(name)).count();
            let mut named = records
                .iter()
                .filter(|r| r.2 == Some(name) && r.1.is_none_or(str::is_empty));
            let one = named.next()?;
            (sessions_named == 1 && named.next().is_none()).then_some(one)
        });
        let Some((role, _, _, mission)) = found else {
            continue;
        };
        lines.push(RoleLine {
            session: name.map_or_else(|| (*id).to_owned(), str::to_owned),
            id: Some((*id).to_owned()),
            unsure: false,
            harness: "claude".to_owned(),
            role: *role,
            under: mission.map(str::to_owned),
            source: Source::Registry,
            note: match role {
                Role::Lead => "rex-cockpit lead",
                Role::Coordinator => "rex-cockpit coordinator",
                _ => "rex-cockpit worker",
            }
            .to_owned(),
        });
    }
    lines
}

fn claude_name(record: &Value) -> Option<&str> {
    text(record, "claude_name").or_else(|| text(record, "name"))
}

/// The one session `word` designates, when it does: an identifier or the
/// start of one (at least 8 characters), else a name that only one session
/// carries.
#[must_use]
pub fn resolve<'a>(word: &str, sessions: &[Listed<'a>]) -> Option<Listed<'a>> {
    if let Some(found) = sessions.iter().find(|s| s.0 == word) {
        return Some(*found);
    }
    if word.len() >= 8 {
        let mut starts = sessions.iter().filter(|s| s.0.starts_with(word));
        if let (Some(one), None) = (starts.next(), starts.next()) {
            return Some(*one);
        }
    }
    let mut named = sessions.iter().filter(|s| s.1 == Some(word));
    match (named.next(), named.next()) {
        (Some(one), None) => Some(*one),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry(dir: &Path) -> PathBuf {
        let file = dir.join("agents.json");
        std::fs::write(
            &file,
            r#"{
              "leads": {"b1": {"claude_name": "chief", "claude_session": "id-chief"}},
              "missions": {
                "m": {"name": "shop", "coordinator_name": "coord-shop",
                      "coordinator_session": "id-coord", "status": "open"},
                "old": {"name": "old", "coordinator_name": "coord-old",
                        "coordinator_session": "id-old", "status": "done"}
              },
              "workers": {"b2": {"claude_name": "shop-api", "claude_session": "id-api",
                                 "mission": "shop"},
                          "b3": {"claude_name": "loose"}}
            }"#,
        )
        .unwrap();
        file
    }

    fn got(lines: &[RoleLine]) -> Vec<(&str, Role, Option<&str>)> {
        lines
            .iter()
            .map(|l| (l.id.as_deref().unwrap(), l.role, l.under.as_deref()))
            .collect()
    }

    #[test]
    fn the_registry_is_matched_by_the_identifier_of_the_session() {
        let dir = tempfile::tempdir().unwrap();
        // Two sessions are called `shop-api`: only the one whose identifier
        // the registry holds is the worker, whatever its name.
        let sessions: Vec<Listed> = vec![
            ("id-chief", Some("chief")),
            ("id-coord", Some("coord-shop")),
            ("id-api", Some("shop-api")),
            ("id-other", Some("shop-api")),
            ("id-old", Some("coord-old")),
            ("id-none", None),
        ];
        let lines = from_registry(&registry(dir.path()), &sessions);
        assert_eq!(
            got(&lines),
            vec![
                ("id-chief", Role::Lead, None),
                ("id-coord", Role::Coordinator, Some("shop")),
                ("id-api", Role::Worker, Some("shop")),
            ]
        );
        assert!(lines.iter().all(|l| l.source == Source::Registry));
    }

    #[test]
    fn a_name_is_only_a_fallback_and_only_when_unique_on_both_sides() {
        let dir = tempfile::tempdir().unwrap();
        let file = registry(dir.path());
        // `loose` has no identifier in the registry and one session carries
        // the name: it is recognised.
        let one: Vec<Listed> = vec![("id-1", Some("loose"))];
        assert_eq!(
            got(&from_registry(&file, &one)),
            vec![("id-1", Role::Worker, None)]
        );
        // Two sessions are named `loose`: nothing is linked.
        let two: Vec<Listed> = vec![("id-1", Some("loose")), ("id-2", Some("loose"))];
        assert_eq!(from_registry(&file, &two).len(), 0);
        // A record with an identifier is never matched by its name: a session
        // named `chief` with another id is not the lead.
        let other: Vec<Listed> = vec![("id-9", Some("chief"))];
        assert_eq!(from_registry(&file, &other).len(), 0);
    }

    #[test]
    fn a_missing_or_broken_registry_gives_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let sessions: Vec<Listed> = vec![("a", Some("a"))];
        assert_eq!(
            from_registry(&dir.path().join("none.json"), &sessions).len(),
            0
        );
        let bad = dir.path().join("bad.json");
        std::fs::write(&bad, "not json").unwrap();
        assert_eq!(from_registry(&bad, &sessions).len(), 0);
    }

    #[test]
    fn a_word_designates_one_session_or_none() {
        let sessions: Vec<Listed> = vec![
            ("aaaaaaaa-1", Some("x")),
            ("aaaaaaaa-2", Some("x")),
            ("bbbbbbbb-1", Some("solo")),
        ];
        assert_eq!(
            resolve("bbbbbbbb-1", &sessions).map(|s| s.0),
            Some("bbbbbbbb-1")
        );
        assert_eq!(
            resolve("bbbbbbbb", &sessions).map(|s| s.0),
            Some("bbbbbbbb-1")
        );
        assert_eq!(resolve("solo", &sessions).map(|s| s.0), Some("bbbbbbbb-1"));
        assert_eq!(
            resolve("x", &sessions),
            None,
            "a shared name designates nobody"
        );
        assert_eq!(resolve("aaaaaaaa", &sessions), None, "a shared start too");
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
