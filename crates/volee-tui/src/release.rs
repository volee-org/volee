//! Releasing a worker of a mission (ADR 0050): it is done, so its session ends
//! and its own worktree goes, by the rule of closing a mission (ADR 0028).
//!
//! The daemon says whether the worker may be released. This does the rest, as
//! for a close: everything is looked at first, and nothing is ended when the
//! worktree would have to stay.

use std::path::Path;
use std::time::Duration;

use volee_mux::process;
use volee_proto::blocking;
use volee_proto::methods::Empty;
use volee_proto::records::LaunchRecord;
use volee_proto::trees::{Looking, MissionRelease, Release, ReleaseParams, ReleaseStep};
use volee_proto::ui::{UiAgent, UiSubscribe};

use crate::close::{self, Plan, Reach, Stop, Tidy};
use crate::end::Target;

/// How long the daemon has to answer.
const ANSWER: Duration = Duration::from_secs(60);

/// Tells the daemon which agent this interface shows, or that it shows none.
pub(crate) fn look(socket: &Path, session: Option<String>) {
    let params = Looking {
        pid: std::process::id(),
        session_id: session,
    };
    if let Err(error) = blocking::call::<volee_proto::trees::LiveLooking>(socket, params, ANSWER) {
        tracing::debug!(%error, "the daemon was not told what is shown");
    }
}

/// Who asks for a release, and to only look.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    /// The session of the agent that asks.
    pub by: Option<String>,
    /// Nothing is ended: say what would be.
    pub dry_run: bool,
    /// Who went on with its work: its worktree and its branch stay.
    pub taken_by: Option<String>,
}

/// What a release does, found before anything is touched.
struct Found {
    record: LaunchRecord,
    plan: Plan,
}

fn step(
    reach: &Reach,
    session: &str,
    step: ReleaseStep,
    asked: &Asked,
) -> Result<LaunchRecord, String> {
    let params = ReleaseParams {
        session_id: session.to_owned(),
        step,
        taken_by: asked.taken_by.clone(),
        by: asked.by.clone(),
    };
    let Release {
        ok,
        message,
        record,
    } = blocking::call::<MissionRelease>(&reach.socket, params, ANSWER)
        .map_err(|error| error.to_string())?;
    record.filter(|_| ok).ok_or(message)
}

/// The commands that show a session of the background with `claude attach`:
/// somebody looks at it.
/// `short` is what Claude Code calls it there.
fn attached(short: &str, machine: close::programs::ReadMachine) -> Result<bool, String> {
    let pids: Vec<u32> = machine()?.iter().map(|program| program.pid).collect();
    Ok(
        process::details(&pids, volee_proto::records::LAUNCH_VARIABLE)
            .values()
            .any(|details| shows(&details.command, short)),
    )
}

/// Whether `command` is `claude attach <short>`.
fn shows(command: &str, short: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    words
        .windows(2)
        .any(|two| two[0] == "attach" && !short.is_empty() && two[1].starts_with(short))
}

/// Looks at everything, and refuses when something would have to stay.
fn find(session: &str, asked: &Asked, reach: &Reach) -> Result<Found, String> {
    let record = step(reach, session, ReleaseStep::Check, asked)?;
    let session = record.session_id.as_deref().unwrap_or(session);
    let nothing =
        |why: String| format!("{} is not released, nothing was ended: {why}", record.name);
    let snapshot = blocking::call::<UiSubscribe>(&reach.socket, Empty {}, ANSWER)
        .map_err(|error| nothing(error.to_string()))?;
    let agent = snapshot.agents.iter().find(|a| a.session_id == session);
    let stop = match agent.filter(|agent| agent.alive) {
        Some(agent) => {
            let stop = target(agent, &record, reach).map_err(nothing)?;
            // Its own word for it: a `/clear` there changes only the session.
            if let Some(Target::Background { id, .. }) = stop.as_ref().map(|stop| &stop.target)
                && attached(id, reach.machine).map_err(nothing)?
            {
                return Err(nothing(
                    "somebody looks at it with `claude attach`".to_owned(),
                ));
            }
            stop
        }
        None => None,
    };
    let folder = record
        .seat
        .as_ref()
        .filter(|seat| seat.own && seat.folder.is_dir())
        // Only the person removes work that is not proven.
        .filter(|_| asked.taken_by.is_none())
        .map(|seat| seat.folder.clone());
    let tidy = match &folder {
        Some(folder) => Some(
            close::one_worktree(folder, &record.name, reach)
                .map_err(|why| nothing(format!("its worktree would have to stay: {why}")))?,
        ),
        None => None,
    };
    let plan = close::plan_of_one(
        record.mission.clone().unwrap_or_default(),
        stop,
        tidy,
        agent,
        &record,
        reach,
    )
    .map_err(nothing)?;
    Ok(Found { record, plan })
}

/// How its session is ended; `None` when it ended meanwhile.
fn target(agent: &UiAgent, record: &LaunchRecord, reach: &Reach) -> Result<Option<Stop>, String> {
    match close::find_one(agent, reach) {
        Ok(target) => Ok(Some(Stop {
            name: record.name.clone(),
            session: agent.session_id.clone(),
            cwd: agent.cwd.clone(),
            target,
        })),
        Err(why) if why.starts_with(close::ENDED) => Ok(None),
        Err(why) => Err(why),
    }
}

/// Releases the worker of `session`: the lines that say what was done.
///
/// # Errors
///
/// Why it is not released.
pub fn release(session: &str, asked: &Asked, reach: &Reach) -> Result<Vec<String>, String> {
    let Found { record, plan } = find(session, asked, reach)?;
    let name = &record.name;
    // It may have been asked for by its name.
    let session = record.session_id.as_deref().unwrap_or(session);
    if asked.dry_run {
        let how = asked.taken_by.as_ref().map_or_else(
            || "delivered".to_owned(),
            |taker| format!("taken over by {taker}"),
        );
        let mut lines = vec![format!("{name} can be released: its work is {how}.")];
        lines.extend(plan.expected().lines().into_iter().skip(1));
        return Ok(lines);
    }
    // Judged again: finding took a moment.
    step(reach, session, ReleaseStep::Ends, asked)?;
    let mut report = plan.expected();
    report.dry_run = false;
    if let Err(why) = close::end_one(&plan, &mut report, reach) {
        let _ = step(reach, session, ReleaseStep::Kept, asked);
        return Err(format!("{name} is not released: {why}"));
    }
    step(reach, session, ReleaseStep::Done, asked)?;
    close::tidy_the_one(&plan, asked.by.as_deref(), &mut report, reach);
    let _ = step(reach, session, ReleaseStep::Tidied, asked);
    let mut lines = said(&record, session, &report);
    if let Some(taker) = &asked.taken_by {
        lines.insert(
            1,
            format!(
                "Its work is noted as taken over by {taker}. Its worktree and its branch stay: the \
                 person puts the worktree away."
            ),
        );
    }
    Ok(lines)
}

/// After the person ended the worker of `session`: when its work is delivered
/// it is done, and its worktree goes as in a release. Nothing for an agent that
/// is not such a worker.
pub(crate) fn after_the_end(session: &str, reach: &Reach) -> Option<Vec<String>> {
    let params = ReleaseParams {
        session_id: session.to_owned(),
        step: ReleaseStep::Done,
        ..ReleaseParams::default()
    };
    let told = blocking::call::<MissionRelease>(&reach.socket, params, ANSWER).ok()?;
    let record = told.record.filter(|_| told.ok)?;
    let lines = tidy_after(&record, reach);
    let _ = step(reach, session, ReleaseStep::Tidied, &Asked::default());
    lines
}

/// Removes the worktree the worker of `record` had for itself.
fn tidy_after(record: &LaunchRecord, reach: &Reach) -> Option<Vec<String>> {
    let folder = record.seat.as_ref().filter(|seat| seat.own)?.folder.clone();
    let tidy = close::one_worktree(&folder, &record.name, reach);
    let plan = tidy.and_then(|tidy| {
        let mission = record.mission.clone().unwrap_or_default();
        close::plan_of_one(mission, None, Some(tidy), None, record, reach)
    });
    let plan = match plan {
        Ok(plan) => plan,
        Err(why) => return Some(vec![format!("Its worktree stays: {why}.")]),
    };
    let mut report = plan.expected();
    report.dry_run = false;
    close::tidy_the_one(&plan, None, &mut report, reach);
    Some(report.lines().into_iter().skip(1).collect())
}

fn said(record: &LaunchRecord, session: &str, report: &close::Report) -> Vec<String> {
    let mut lines = vec![format!("Released {}.", record.name)];
    lines.extend(report.lines().into_iter().skip(1).filter(|line| {
        // It is about taking up a close.
        !line.starts_with("What stays can be taken up later")
    }));
    if !(report.kept.is_empty() && report.unknown.is_empty()) {
        lines.push(format!(
            "Once that is gone: {} release {}",
            volee_proto::command_name(),
            record.name
        ));
    }
    let Some(seat) = &record.seat else {
        return lines;
    };
    let gone = report.tidied.first().map(|t: &Tidy| {
        let branch = t.branches.iter().find(|b| b.goes && b.name == t.branch);
        match branch {
            Some(b) => format!(
                "git worktree add -b {} {} {}, then there: ",
                b.name,
                t.path.display(),
                b.tip
            ),
            None => format!(
                "git worktree add {} {}, then there: ",
                t.path.display(),
                t.branch
            ),
        }
    });
    lines.push(format!(
        "Its conversation stays. To take it up again: {}claude --resume {session}",
        gone.unwrap_or_else(|| format!("in {}, ", seat.folder.display()))
    ));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_attach_to_this_session_shows_it() {
        assert!(shows("claude attach 1a2b3c4d", "1a2b3c4d"));
        assert!(shows("/bin/claude attach 1a2b3c4d-55", "1a2b3c4d"));
        assert!(!shows("claude attach 99999999", "1a2b3c4d"));
        assert!(!shows("claude --resume 1a2b3c4d", "1a2b3c4d"));
        assert!(!shows("claude attach x", ""));
    }
}
