//! The person says that a launch which waits has the subject of an open mission (ADR
//! 0093, section 5): it joins that one.

use volee_proto::above::Door;
use volee_proto::paths::command_name;
use volee_proto::subject::Waiting;
use volee_proto::work::{Asker, Origin, one_line};

use super::name_of;
use crate::delegation::Caller;
use crate::missions::above::{Settled, Work, settles};
use crate::missions::acts::{self, Did, Here};
use crate::missions::{add, closed_list, next};

/// Puts what waits in the mission `into`, as the action whoever launched it asked
/// for and the person started.
pub(crate) fn joins(here: &Here<'_>, waiting: &Waiting, into: &str) -> Result<Did, String> {
    let one = waiting.beside.iter().find(|one| one.name == into);
    let one = one.ok_or_else(|| {
        let names: Vec<&str> = waiting.beside.iter().map(|one| one.name.as_str()).collect();
        format!("it may join {}, and not {into}", names.join(", "))
    })?;
    let mission = here.launches.iter().find(|l| l.id == one.launch);
    let mission = mission.ok_or_else(|| format!("the mission {into} is closed"))?;
    crate::missions::not_closing(here.store, name_of(mission))?;
    if let Some(why) = closed_list(mission) {
        return Err(why.to_owned());
    }
    let (record, more) = (&waiting.record, &waiting.more);
    let task = record.task.as_deref().unwrap_or_default();
    // Its agent named them, whoever joins it: one question after the other.
    let caller = (waiting.by.session.clone()).map_or(Caller::Person, Caller::Agent);
    let as_asked = Here {
        caller: &caller,
        by: waiting.by.clone(),
        row: Some(waiting),
        ..*here
    };
    let named = (more.model.clone(), more.effort.clone());
    let work = Work::of(mission, task, named, Door::Join(into.to_owned()));
    let (named, line) = match settles(&as_asked, work)? {
        Settled::Goes(named, line) => (named, line),
        Settled::Waits(mut did) => {
            did.answer.message = format!(
                "it joins {into}. One more thing to choose: `{} mission choose {}` shows it with \
                 the answers",
                command_name(),
                waiting.id
            );
            return Ok(*did);
        }
    };
    let mut id = 0;
    let after = acts::rewritten(here, mission, |change| {
        id = add(change, task, Origin::Asked, waiting.by.clone(), here.now);
        acts::name(change, id, named);
        acts::keyed(change, id, &record.id);
        acts::marked(change, id, true);
        if let Some(action) = change.actions.iter_mut().find(|a| a.id == id) {
            action.started_by = Some(Asker::person());
            action.chosen_at = Some(here.now);
        }
        next::name_one(here.snapshot, change, id, here.launches, false);
    })?;
    let mut did = acts::said(here, &after, id, false, "started");
    let goal = one_line(task);
    did.noted = Some(format!(
        "{}: joined {into} as action {id}, as the person said. {goal}. {}",
        name_of(mission),
        crate::missions::split::out_of(into, id)
    ));
    Ok(did.with(line))
}
