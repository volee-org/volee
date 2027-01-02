//! A worker whose conversation grows heavy during an action (ADR 0094, point 3). volee
//! writes nothing to it: the agent above it is told, once per action, with what nobody
//! committed and what it can advise. Under a person with no lead, it is an advice.
//!
//! [`found`] is pure; [`work_of`] reads git, only for what was not said yet.

use std::path::Path;
use std::time::Duration;

use volee_core::practice::{HEAVY_SESSION, Part, Subject};
use volee_git::GitCli;
use volee_proto::mission::called;
use volee_proto::ui::{MissionCard, Place, Snapshot, UiAgent};
use volee_proto::work::Action;

use super::{Event, What, closed, in_hand, mission_of, name_of, role_of};
use crate::missions::cited;
use crate::practice::Offer;
use crate::practice::stands::Stands;

/// How the key of such a report starts.
pub(super) const KEY: &str = "heavy:";

/// A worker that is heavy, in the middle of an action.
pub(super) struct Heavy<'a> {
    /// The same for the whole action, whoever does it and however heavy it gets.
    pub(super) key: String,
    pub(super) child: &'a UiAgent,
    /// The agent above it; `None`: the person leads it themself.
    parent: Option<&'a UiAgent>,
    mission: &'a MissionCard,
    action: &'a Action,
    /// Its size, in words.
    weighs: String,
    tokens: u64,
}

fn key(mission: &MissionCard, action: &Action) -> String {
    format!("{KEY}{}/{}:{}", mission.name, action.id, action.at)
}

/// The workers that are heavy during an action. `weighs` says how heavy one is, in
/// words, and nothing when it is light or when the setting says never.
pub(super) fn found(
    snapshot: &Snapshot,
    weighs: impl Fn(&UiAgent) -> Option<(u64, String)>,
) -> Vec<Heavy<'_>> {
    let worker = |child: &&UiAgent| child.place == Place::Worker && child.alive;
    let mut found = Vec::new();
    for child in snapshot.agents.iter().filter(worker) {
        let Some(mission) = mission_of(snapshot, child) else {
            continue;
        };
        let Some(action) = in_hand(mission, child) else {
            continue;
        };
        if closed(snapshot, child.mission.as_deref()) {
            continue;
        }
        let Some((tokens, words)) = weighs(child) else {
            continue;
        };
        let mut agents = snapshot.agents.iter();
        let parent = match child.parent.as_deref() {
            None => None,
            Some(above) => {
                let above =
                    agents.find(|a| a.session_id == above && a.session_id != child.session_id);
                // It has one, which volee does not see now: nobody else is told for it.
                let Some(above) = above.filter(|a| matches!(a.place, Place::Lead | Place::Mission))
                else {
                    continue;
                };
                if closed(snapshot, above.mission.as_deref()) {
                    continue;
                }
                Some(above)
            }
        };
        found.push(Heavy {
            key: key(mission, action),
            child,
            parent,
            mission,
            action,
            weighs: words,
            tokens,
        });
    }
    found
}

/// Whether the action of a report `about` is over for `child`, or no longer its own:
/// what it says holds no more.
pub(super) fn is_over(snapshot: &Snapshot, child: &UiAgent, about: &str) -> bool {
    let mission = mission_of(snapshot, child);
    let now = mission.and_then(|mission| Some(key(mission, in_hand(mission, child)?)));
    now.as_deref() != Some(about)
}

/// What nobody committed in `folder`, and since when. What git does not say is said
/// not to be known.
pub(super) fn work_of(git: &GitCli, folder: &Path, now: i64) -> String {
    let files = match git.uncommitted(folder).map(|files| files.len()) {
        Ok(0) => "everything in its worktree is committed".to_owned(),
        Ok(1) => "1 file is not committed in its worktree".to_owned(),
        Ok(many) => format!("{many} files are not committed in its worktree"),
        Err(_) => "volee cannot read what is not committed in its worktree".to_owned(),
    };
    match git.last_commit_at(folder) {
        Ok(at) => {
            let ago = Duration::from_millis(u64::try_from(now - at).unwrap_or_default());
            format!("{files}, and the last commit there is {} old", age(ago))
        }
        Err(_) => files,
    }
}

fn age(ago: Duration) -> String {
    let minutes = ago.as_secs() / 60;
    match minutes {
        0 => "less than a minute".to_owned(),
        1..=119 => format!("{minutes} min"),
        _ => format!("{} h", minutes / 60),
    }
}

impl Heavy<'_> {
    /// The report for the agent above, or `None` when the person leads the worker.
    pub(super) fn event(
        &self,
        snapshot: &Snapshot,
        work: &str,
        program: &str,
        now: i64,
    ) -> Option<Event> {
        let parent = self.parent?;
        let name = name_of(self.child);
        let quoted = volee_mux::shell::quote(&name);
        let text = format!(
            "The {} is heavy in the middle of an action: {}. It is on {}; {work}. volee writes \
             nothing to it. The advice: that it commits, says the state of its work as its \
             result (what is done, what is left) and rests, then that a fresh agent takes the \
             rest ({program} tell {quoted} \"...\", then {program} mission ask {} \"...\").",
            role_of(snapshot, self.child),
            self.weighs,
            cited(self.action),
            called(&snapshot.missions, &self.mission.name),
        );
        Some(Event {
            key: self.key.clone(),
            parent: parent.session_id.clone(),
            parent_name: parent.name.clone(),
            child: self.child.session_id.clone(),
            child_name: self.child.name.clone(),
            what: What::Heavy,
            summary: format!("{name} is heavy in the middle of an action"),
            text,
            at: now,
            rested: None,
            held_until: None,
            turned: None,
            asks: What::Heavy.asks(),
            while_on: None,
        })
    }

    /// The advice for the person, when nobody is above the worker.
    pub(super) fn offer(&self, work: &str) -> Option<Offer> {
        if self.parent.is_some() {
            return None;
        }
        let name = name_of(self.child);
        let stands = Stands::of(self.child.repo.as_deref(), self.child.mission.as_deref());
        Some(Offer {
            practice: HEAVY_SESSION,
            part: Part::Advice,
            subject: Subject::Agent(self.child.session_id.clone()),
            about: name.clone(),
            event: self.key.clone(),
            // It is at work, and the advice is for now: it does not wait for its rest.
            agent: None,
            always: stands.always(),
            project: stands.project.clone(),
            mission: self.child.mission.clone(),
            projects: stands.unsure(),
            seen: format!("{name} is heavy in the middle of action {}", self.action.id),
            why: format!(
                "{}; {work}. Ask it to commit, to say the state of its work as its result and to \
                 rest: a fresh agent takes the rest",
                self.weighs
            ),
            cost: self.tokens,
            yes: None,
        })
    }
}
