//! The external agent registry: a JSON file another tool writes, that links
//! the leads and missions it launched. It is read only, and only when
//! `VOLEE_AGENT_REGISTRY` names it. What volee launched itself is linked from
//! its own records, which are applied afterwards.
//!
//! # Format
//!
//! ```json
//! {
//!   "leads": {
//!     "<pane>": { "claude_session": "<session id>" }
//!   },
//!   "missions": {
//!     "<key>": {
//!       "name": "checkout",
//!       "objective": "Sell things",
//!       "status": "open",
//!       "coordinator_session": "<session id>",
//!       "coordinator_block": "<pane>",
//!       "lead_block": "<pane>"
//!     }
//!   },
//!   "workers": {
//!     "<pane>": {
//!       "claude_session": "<session id>",
//!       "mission": "checkout",
//!       "lead_block": "<pane>"
//!     }
//!   }
//! }
//! ```
//!
//! - `<pane>` is the id of the Rex pane the session runs in (its `REX_BLOCK`).
//!   A lead or a worker is recognised by `claude_session`, else by that pane;
//!   a coordinator by `coordinator_session`, else by `coordinator_block`. The
//!   pane is only known for a session volee's hooks reported.
//! - A mission is open when `status` is absent or `"open"`. Any other value
//!   closes it, and it then links nobody.
//! - A coordinator reports to the lead of its `lead_block`. A worker names its
//!   mission by `name` and reports to that mission's coordinator, else to the
//!   lead of its own `lead_block`.
//! - Every section and field is optional, strings only. What is missing, of
//!   another type or unknown is ignored; a file that is not JSON links nobody.

use serde_json::{Map, Value};
use volee_proto::ui::{Place, UiAgent};

struct Record<'a> {
    pane: &'a str,
    fields: &'a Map<String, Value>,
}

fn text<'a>(record: &Record<'a>, key: &str) -> Option<&'a str> {
    record.fields.get(key).and_then(Value::as_str)
}

fn records<'a>(registry: &'a Value, key: &str) -> Vec<Record<'a>> {
    registry
        .get(key)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(pane, value)| {
            Some(Record {
                pane,
                fields: value.as_object()?,
            })
        })
        .collect()
}

/// Sets the place, the parent, the mission and its objective of each agent
/// the registry knows. An agent is recognised by its session id, else by the
/// Rex pane its session named (`block`).
pub(super) fn link(
    registry: &Value,
    agents: &mut [UiAgent],
    block: &dyn Fn(&str) -> Option<String>,
) {
    let leads = records(registry, "leads");
    let workers = records(registry, "workers");
    // A closed mission links nobody: its sessions are on their own.
    let missions: Vec<Record> = records(registry, "missions")
        .into_iter()
        .filter(|mission| matches!(text(mission, "status"), None | Some("open")))
        .collect();
    let blocks: Vec<(String, String)> = agents
        .iter()
        .filter_map(|agent| Some((agent.session_id.clone(), block(&agent.session_id)?)))
        .collect();
    let listed: Vec<String> = agents.iter().map(|a| a.session_id.clone()).collect();
    // The listed session of a record: by its session field, else by pane.
    let session_of = |session: Option<&str>, pane: Option<&str>| -> Option<String> {
        if let Some(session) = session.filter(|s| listed.iter().any(|l| l == s)) {
            return Some(session.to_owned());
        }
        let pane = pane?;
        blocks
            .iter()
            .find(|(_, block)| block == pane)
            .map(|(session, _)| session.clone())
    };
    let lead_at = |pane: Option<&str>| -> Option<String> {
        let pane = pane?;
        let lead = leads.iter().find(|lead| lead.pane == pane)?;
        session_of(text(lead, "claude_session"), Some(lead.pane))
    };
    let coordinator = |mission: &Record| {
        session_of(
            text(mission, "coordinator_session"),
            text(mission, "coordinator_block"),
        )
    };
    for agent in agents {
        let id = Some(agent.session_id.clone());
        if leads
            .iter()
            .any(|lead| session_of(text(lead, "claude_session"), Some(lead.pane)) == id)
        {
            agent.place = Place::Lead;
        } else if let Some(mission) = missions.iter().find(|m| coordinator(m) == id) {
            agent.place = Place::Mission;
            agent.mission = text(mission, "name").map(str::to_owned);
            agent.objective = text(mission, "objective").map(str::to_owned);
            agent.parent = lead_at(text(mission, "lead_block"));
        } else if let Some(worker) = workers
            .iter()
            .find(|w| session_of(text(w, "claude_session"), Some(w.pane)) == id)
        {
            agent.place = Place::Worker;
            agent.mission = text(worker, "mission").map(str::to_owned);
            let mission = agent
                .mission
                .as_deref()
                .and_then(|name| missions.iter().find(|m| text(m, "name") == Some(name)));
            agent.parent = mission
                .and_then(coordinator)
                .or_else(|| lead_at(text(worker, "lead_block")));
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn agents(ids: &[&str]) -> Vec<UiAgent> {
        ids.iter()
            .map(|id| UiAgent {
                session_id: (*id).to_owned(),
                ..UiAgent::default()
            })
            .collect()
    }

    fn registry() -> Value {
        json!({
            "leads": {"block:L": {"claude_session": "lead"}},
            "missions": {
                "checkout": {"name": "checkout", "coordinator_session": null,
                             "coordinator_block": "block:M", "lead_block": "block:L",
                             "objective": "Sell things"},
                "old": {"name": "old", "coordinator_session": "gone", "status": "done"}
            },
            "workers": {
                "block:W": {"claude_session": "worker", "mission": "checkout"},
                "block:X": {"claude_session": "solo", "lead_block": "block:L"},
                "block:Y": {"claude_session": "stale", "mission": "old"}
            }
        })
    }

    #[test]
    fn lead_mission_and_workers_are_linked_and_the_rest_is_on_its_own() {
        let mut list = agents(&["lead", "coord", "worker", "solo", "stale", "other"]);
        link(&registry(), &mut list, &|session| {
            (session == "coord").then(|| "block:M".to_owned())
        });
        let got: Vec<_> = list
            .iter()
            .map(|a| (a.session_id.as_str(), a.place, a.parent.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("lead", Place::Lead, None),
                ("coord", Place::Mission, Some("lead")),
                ("worker", Place::Worker, Some("coord")),
                ("solo", Place::Worker, Some("lead")),
                ("stale", Place::Worker, None),
                ("other", Place::Own, None),
            ]
        );
        assert_eq!(list[1].objective.as_deref(), Some("Sell things"));
    }

    #[test]
    fn the_smallest_registry_needs_session_ids_only_and_ignores_the_rest() {
        let registry = json!({
            "version": 7,
            "leads": {"p1": {"claude_session": "lead", "color": "red"}},
            "missions": {"m": {"name": "m", "coordinator_session": "coord", "lead_block": "p1"}},
            "workers": {"p2": {"claude_session": "worker", "mission": "m"}}
        });
        let mut list = agents(&["lead", "coord", "worker"]);
        link(&registry, &mut list, &|_| None);
        assert_eq!(list[0].place, Place::Lead);
        assert_eq!(list[1].parent.as_deref(), Some("lead"));
        assert_eq!(list[2].parent.as_deref(), Some("coord"));
        assert_eq!(list[2].mission.as_deref(), Some("m"));
    }

    #[test]
    fn a_registry_of_another_shape_links_nobody() {
        let mut list = agents(&["a"]);
        link(&json!({"leads": 3, "workers": ["x"]}), &mut list, &|_| None);
        assert_eq!(list[0].place, Place::Own);
    }
}
