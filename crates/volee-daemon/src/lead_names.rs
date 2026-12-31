//! The names the person gives the leads (ADR 0087). A lead is told apart by its
//! session, and its launch, its role, its missions, its messages and its links have
//! the name it was launched with: none of them moves. What it is called since is a
//! list the daemon keeps, and this module says what it means now.
//!
//! A name is given to the session the lead had at that moment. When the lead goes
//! on in another session (ADR 0063), the names are those of the session that has
//! its work: nothing is rewritten for it.

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, UiAgent};
use volee_proto::work::{Answer, LeadRenameParams, RenameParams};
use volee_store::{NewJournalEntry, Store};

use crate::delegation::person_only;
use crate::error::DaemonError;
use crate::follow::Ways;
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;

/// Where the list is, in what the daemon keeps of its own.
const KEY: &str = "lead-names";

/// One lead was given a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Given {
    /// The session it had then.
    session: String,
    /// What it is called from then on.
    shown: String,
    /// When.
    at: i64,
}

/// Every name that was given, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Names {
    given: Vec<Given>,
}

impl Names {
    /// What `store` holds. The names it cannot read are an error: nothing is
    /// written over them.
    pub(crate) fn read(store: &Store) -> Result<Self, String> {
        let given = match store.kept(KEY).map_err(|error| error.to_string())? {
            Some(text) => serde_json::from_str(&text)
                .map_err(|error| format!("the names of the leads cannot be read: {error}"))?,
            None => Vec::new(),
        };
        Ok(Self { given })
    }

    /// Whether nobody was ever renamed: most never rename one.
    pub(crate) fn is_empty(&self) -> bool {
        self.given.is_empty()
    }

    /// The names given to the agent that has `session` now, the oldest first.
    fn of<'a>(&'a self, ways: &Ways, session: &str) -> Vec<&'a str> {
        let its = |given: &&Given| ways.end(&given.session) == session;
        let its = self.given.iter().filter(its);
        its.map(|given| given.shown.as_str()).collect()
    }

    /// Says on each agent what the person called it since. The session an agent
    /// left keeps the name it was launched with alone.
    pub(crate) fn mark(&self, ways: &Ways, agents: &mut [UiAgent]) {
        for agent in agents {
            let of = self.of(ways, &agent.session_id);
            let launched = agent.name.as_deref();
            let now = of.last().copied().filter(|now| Some(*now) != launched);
            let mut before: Vec<String> = Vec::new();
            for name in &of {
                let said = Some(*name) == now || Some(*name) == launched;
                if !said && !before.iter().any(|b| b == name) {
                    before.push((*name).to_owned());
                }
            }
            agent.shown = now.map(str::to_owned);
            agent.before = before;
        }
    }

    /// Adds a line to the list.
    pub(crate) fn give(store: &Store, session: &str, shown: &str, at: i64) -> Result<(), String> {
        let mut names = Self::read(store)?;
        names.given.push(Given {
            session: session.to_owned(),
            shown: shown.to_owned(),
            at,
        });
        let text = serde_json::to_string(&names.given).map_err(|error| error.to_string())?;
        store.keep(KEY, &text).map_err(|error| error.to_string())
    }
}

/// Whether the lead `it` may be called `wanted`. `agents` are all the listed ones,
/// with their names as they are now, and `launches` the open ones: a session that
/// is not listed yet has its name too.
fn may_be_called(
    agents: &[UiAgent],
    launches: &[LaunchRecord],
    it: &UiAgent,
    wanted: &str,
) -> Result<(), String> {
    volee_proto::work::check_name(wanted)?;
    if it.called() == Some(wanted) {
        return Err(format!("this lead is called {wanted} already"));
    }
    // The sessions it had before are listed with its name, and are itself.
    let itself = |a: &UiAgent| {
        a.session_id == it.session_id || it.earlier.iter().any(|e| e.session == a.session_id)
    };
    let has = |a: &&UiAgent| a.is_called(wanted) || a.session_name.as_deref() == Some(wanted);
    if let Some(other) = agents.iter().filter(|a| !itself(a)).find(has) {
        let which = if other.place == Place::Lead {
            "a lead"
        } else {
            "an agent"
        };
        let now = other.called() == Some(wanted) || other.session_name.as_deref() == Some(wanted);
        let had = if now { "is called" } else { "was called" };
        return Err(format!(
            "{which} {had} {wanted} already: choose another name"
        ));
    }
    let its_own = |launch: &&LaunchRecord| {
        Some(&launch.id) == it.launch.as_ref()
            || launch.session_id.as_ref().is_some_and(|session| {
                *session == it.session_id || it.earlier.iter().any(|e| e.session == *session)
            })
    };
    let mut others = launches.iter().filter(|launch| !its_own(launch));
    if others.any(|launch| launch.name == wanted) {
        return Err(format!(
            "an agent is called {wanted} already: choose another name"
        ));
    }
    Ok(())
}

/// `lead.rename`.
pub(crate) async fn rename(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LeadRenameParams,
) -> Result<Answer, DaemonError> {
    let refused = |message: String| {
        Ok(Answer {
            message,
            ..Answer::default()
        })
    };
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, params.by.clone()).await;
    let session = match crate::ui::session_named(&params.session_id, &snapshot) {
        Ok(session) => session,
        Err(why) => return refused(why),
    };
    let Some(agent) = snapshot.agents.iter().find(|a| a.session_id == session) else {
        return refused(format!("no listed session is {session}"));
    };
    // A coordinator is called as its mission is: the name of the mission moves,
    // with the rights and the words of its own rename (ADR 0068).
    if agent.place == Place::Mission
        && let Some(mission) = agent.mission.clone()
    {
        let params = RenameParams {
            mission,
            name: params.name,
            by: params.by,
        };
        return crate::missions::rename(shared, peer, params).await;
    }
    if let Err(why) = person_only(&caller, "renames a lead") {
        return refused(why);
    }
    if agent.place != Place::Lead {
        return refused(format!(
            "{} is not a lead: only a lead, or the mission of a coordinator, gets another name",
            display_name(agent)
        ));
    }
    let store = crate::ui::launch_store(shared)?;
    let wanted = params.name.trim().to_owned();
    let (asked, it) = (wanted.clone(), agent.clone());
    let mut agents = snapshot.agents.clone();
    let done = blocking(move || {
        // One at a time: of two that ask for one name at once, the second reads
        // that it is taken.
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        // The names as they are written now, and not as the snapshot saw them.
        store.mark_leads(&mut agents)?;
        let it = agents.iter().find(|a| a.session_id == it.session_id);
        let it = it.ok_or("this lead is listed no more")?;
        may_be_called(&agents, &launches, it, &asked)?;
        store.name_lead(&it.session_id, &asked)?;
        Ok::<_, String>((it.name.clone(), display_name(it)))
    })
    .await?;
    let (launched, before) = match done {
        Ok(done) => done,
        Err(why) => return refused(why),
    };
    let said = format!("renamed from {before} to {wanted}");
    if let Some(actions) = shared.services.get().and_then(|s| s.actions.clone()) {
        actions.note(&NewJournalEntry {
            at: crate::acts::now_ms(),
            repo: "",
            // The name it was launched with: what every other line about it says.
            branch: launched.as_deref().unwrap_or(&session),
            tip: "",
            kind: "rename",
            ok: true,
            automatic: false,
            message: &format!("{said}, by you"),
        });
    }
    crate::ui::launches_changed(shared);
    shown_as(shared, &session, &wanted).await;
    // Short: an interface says it on one line. Its session keeps its own name.
    let stays = match launched.filter(|launched| *launched != wanted) {
        Some(launched) => format!(": {launched} still finds it, as every name it had"),
        None => String::new(),
    };
    Ok(Answer {
        ok: true,
        message: format!("{said}{stays}"),
        ..Answer::default()
    })
}

/// Waits until what the interfaces and `volee ls` read says the new name, so that
/// the next command finds it. It is written all the same when they are late.
async fn shown_as(shared: &Arc<Shared>, session: &str, wanted: &str) {
    let Some(ui) = shared.ui.get() else {
        return;
    };
    let mut latest = ui.snapshots();
    let shown = latest.wait_for(|snapshot| {
        snapshot.as_ref().is_some_and(|snapshot| {
            let mut agents = snapshot.agents.iter();
            agents.any(|a| a.session_id == session && a.called() == Some(wanted))
        })
    });
    if tokio::time::timeout(Duration::from_secs(5), shown)
        .await
        .is_err()
    {
        tracing::warn!(
            session,
            wanted,
            "the view is late to show the name of a lead"
        );
    }
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::Earlier;
    use volee_store::WentOn;

    use super::*;

    fn agent(session: &str, name: &str, place: Place) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            name: Some(name.to_owned()),
            place,
            ..UiAgent::default()
        }
    }

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        (dir, store)
    }

    fn marked(store: &Store, ways: &Ways, mut agents: Vec<UiAgent>) -> Vec<UiAgent> {
        Names::read(store).unwrap().mark(ways, &mut agents);
        agents
    }

    #[test]
    fn a_lead_shows_the_last_name_it_was_given_and_keeps_the_others() {
        let (_dir, store) = store();
        let none = Ways::default();
        let listed = || {
            vec![
                agent("a1", "lead-1", Place::Lead),
                agent("b1", "lead-2", Place::Lead),
            ]
        };
        assert_eq!(
            marked(&store, &none, listed()),
            listed(),
            "nobody was renamed"
        );
        Names::give(&store, "a1", "money", 1).unwrap();
        Names::give(&store, "a1", "billing", 2).unwrap();
        let agents = marked(&store, &none, listed());
        assert_eq!(agents[0].name.as_deref(), Some("lead-1"), "its name stays");
        assert_eq!(agents[0].called(), Some("billing"));
        assert_eq!(agents[0].before, ["money"]);
        assert_eq!(agents[1], listed()[1], "the other lead is as it was");
        // Back to the name it was launched with: nothing more to show.
        Names::give(&store, "a1", "lead-1", 3).unwrap();
        let agents = marked(&store, &none, listed());
        assert_eq!(agents[0].shown, None);
        assert_eq!(agents[0].called(), Some("lead-1"));
        assert_eq!(agents[0].before, ["money", "billing"]);
    }

    #[test]
    fn the_name_follows_the_lead_into_the_session_it_goes_on_in() {
        let (_dir, store) = store();
        Names::give(&store, "a1", "billing", 1).unwrap();
        let ways = Ways::of(vec![WentOn {
            session_id: "a1".to_owned(),
            into: "a2".to_owned(),
            via: "clear".to_owned(),
            at: 2,
        }]);
        let listed = vec![
            agent("a1", "lead-1", Place::Own),
            agent("a2", "lead-1", Place::Lead),
        ];
        let agents = marked(&store, &ways, listed);
        assert_eq!(
            agents[0].shown, None,
            "the session it left has its first name alone"
        );
        assert_eq!(agents[1].called(), Some("billing"));
    }

    #[test]
    fn a_name_that_is_taken_is_refused_in_one_line() {
        let billing = UiAgent {
            shown: Some("billing".to_owned()),
            before: vec!["money".to_owned()],
            ..agent("b1", "lead-2", Place::Lead)
        };
        let it = UiAgent {
            earlier: vec![Earlier {
                session: "a0".to_owned(),
                pid: None,
            }],
            before: vec!["first".to_owned()],
            ..agent("a1", "lead-1", Place::Lead)
        };
        let agents = vec![
            it.clone(),
            agent("a0", "lead-1", Place::Own),
            billing,
            agent("w1", "cart", Place::Worker),
        ];
        let launches = vec![LaunchRecord {
            id: "l9".to_owned(),
            name: "soon".to_owned(),
            ..LaunchRecord::default()
        }];
        let asked = |wanted: &str| may_be_called(&agents, &launches, &it, wanted);
        assert_eq!(
            asked("billing").unwrap_err(),
            "a lead is called billing already: choose another name"
        );
        assert_eq!(
            asked("money").unwrap_err(),
            "a lead was called money already: choose another name"
        );
        assert_eq!(
            asked("lead-2").unwrap_err(),
            "a lead was called lead-2 already: choose another name"
        );
        assert_eq!(
            asked("cart").unwrap_err(),
            "an agent is called cart already: choose another name"
        );
        assert_eq!(
            asked("soon").unwrap_err(),
            "an agent is called soon already: choose another name",
            "a launch whose session is not listed yet has its name"
        );
        assert_eq!(
            asked("lead-1").unwrap_err(),
            "this lead is called lead-1 already"
        );
        assert!(
            asked("two words")
                .unwrap_err()
                .starts_with("a name is up to")
        );
        // A free name, and one it had itself.
        assert_eq!(asked("ledger"), Ok(()));
        assert_eq!(asked("first"), Ok(()));
    }
}
