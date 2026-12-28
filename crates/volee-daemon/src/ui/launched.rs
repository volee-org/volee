//! What an agent launched, once its hooks, the sessions it had before and the process
//! table are put together: what is sent, and what is only counted.

use std::sync::Arc;

use volee_proto::ui::{Drone, DroneSource, ENDED, How, UiAgent};

use crate::digest::Digest;

/// What `drones` are once their agent is gone: it took them with it, and nothing says
/// how they ended.
pub(super) fn cut(drones: &mut [Drone]) {
    for drone in drones {
        if drone.ended_at.is_none() {
            (drone.ended_at, drone.how) = (Some(drone.started_at), Some(How::Unknown));
        }
        drone.stays = false;
    }
}

/// Gives each agent what the sessions it had before still run (ADR 0063): commands and
/// monitors outlive a `/clear` and the left arrow while the program they were started
/// in runs. Only a notification to the session it has now ends one: that its turns do
/// not list it proves nothing, it did not start it. What had ended does not follow.
pub(super) fn follow(agents: &mut [UiAgent], digest: &dyn Fn(&str) -> Arc<Digest>) {
    for agent in agents.iter_mut().filter(|agent| agent.alive) {
        let running = agent.earlier.iter().filter(|one| one.pid.is_some());
        let mut left: Vec<Drone> = running
            .flat_map(|one| digest(&one.session).drones())
            .filter(|drone| drone.ended_at.is_none() && drone.source != DroneSource::Subagent)
            .collect();
        if left.is_empty() {
            continue;
        }
        let now = digest(&agent.session_id);
        for mut drone in left.drain(..) {
            if agent.drones.iter().any(|known| known.id == drone.id) {
                continue;
            }
            now.settle(&mut drone);
            agent.drones.push(drone);
        }
        agent.drones.sort_by_key(|drone| drone.started_at);
    }
}

/// Keeps of what each agent launched what runs, the failures it has not gone on from
/// and the newest that ended. The others are counted: an agent that works for days
/// would send hundreds of them at each change.
pub(super) fn bound(agents: &mut [UiAgent]) {
    for agent in agents {
        let mut ends: Vec<i64> = agent.drones.iter().filter_map(only_ended).collect();
        if ends.len() <= ENDED {
            continue;
        }
        ends.sort_unstable_by(|a, b| b.cmp(a));
        let oldest = ends[ENDED - 1];
        // Several can have ended at that moment.
        let mut room = ENDED - ends.iter().filter(|end| **end > oldest).count();
        let before = agent.drones.len();
        agent.drones.retain(|drone| match only_ended(drone) {
            Some(end) if end == oldest && room > 0 => {
                room -= 1;
                true
            }
            Some(end) => end > oldest,
            None => true,
        });
        let left_out = before - agent.drones.len();
        agent.more_ended = u32::try_from(left_out).unwrap_or(u32::MAX);
    }
}

/// When `drone` ended, unless it stays among what runs.
fn only_ended(drone: &Drone) -> Option<i64> {
    drone.ended_at.filter(|_| !drone.stays)
}

#[cfg(test)]
mod tests;
