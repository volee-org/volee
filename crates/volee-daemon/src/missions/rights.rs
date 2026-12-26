//! Who changes what a mission has to do (ADR 0061). In doubt, it is not the
//! person (ADR 0059).

use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::Asker;

use crate::delegation::{self, Caller};

/// Who asks, as an action keeps it. One volee cannot tell is never the person.
pub(crate) fn asker(snapshot: &Snapshot, caller: &Caller) -> Asker {
    match caller {
        Caller::Person => Asker::person(),
        Caller::Agent(id) => {
            let known = snapshot.agents.iter().find(|a| a.session_id == *id);
            Asker {
                session: Some(id.clone()),
                name: known.map(display_name),
            }
        }
        Caller::Unknown(_) => Asker::agent("", "an agent volee does not know"),
    }
}

/// Whether `caller` leads `mission`: the person, a lead above it, or its
/// coordinator, who does not `release`. `what` is the act, for the refusal.
pub(crate) fn may_lead(
    snapshot: &Snapshot,
    caller: &Caller,
    mission: &LaunchRecord,
    release: bool,
    what: &str,
) -> Result<(), String> {
    let who = if release {
        "the person or the lead above the mission"
    } else {
        "the person, the lead above the mission or its coordinator"
    };
    let id = match caller {
        Caller::Person => return Ok(()),
        Caller::Agent(id) => id,
        Caller::Unknown(doubt) => {
            return Err(format!(
                "refused: only {who} {what}, and volee cannot tell who asks: {doubt}"
            ));
        }
    };
    let coordinator = mission
        .session_id
        .as_deref()
        .filter(|_| !mission.no_session);
    let find = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    let leads = |a: &UiAgent| a.session_id == *id && a.place == Place::Lead;
    let is_coordinator =
        coordinator == Some(id) && find(id).is_some_and(|a| a.place == Place::Mission);
    // Above its coordinator as it is linked now, else above who asked for it.
    let above = [coordinator, mission.parent.as_deref()]
        .into_iter()
        .flatten()
        .any(|from| {
            find(from).is_some_and(leads)
                || delegation::above(snapshot, from).into_iter().any(leads)
        });
    if above || is_coordinator && !release {
        Ok(())
    } else {
        Err(format!("refused: only {who} {what}"))
    }
}
