//! What an agent launched and did, in words, the same on every screen (ADR 0071, point
//! 14). A command as it was typed may hold a secret: it is whole only where the person
//! judges it, in a request for permission.

use ratatui::style::Color;
use volee_proto::ui::{Drone, DroneEnd, DroneSource, How, UiAgent};

use crate::app::App;
use crate::draw::age;
use crate::theme;

/// `text` on one line, when it says something.
fn said(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The name a person understands. A daemon older than 0.31.0 gives none: what the
/// agent asked, or its command, is all there is then.
pub(crate) fn name(drone: &Drone) -> String {
    let given = drone.name.as_deref().and_then(said);
    given
        .or_else(|| drone.task.as_deref().and_then(said))
        .or_else(|| said(&drone.kind))
        .unwrap_or_else(|| {
            let what = match drone.source {
                DroneSource::Subagent => "a subagent",
                DroneSource::Command => "a command",
                DroneSource::Monitor => "a monitor",
                DroneSource::Program => "a program",
            };
            what.to_owned()
        })
}

/// How it ended, once it has. An older daemon says that it is done also when nobody
/// knows: it is never said to have gone well then.
pub(crate) fn how(drone: &Drone) -> Option<How> {
    drone.ended_at?;
    Some(drone.how.unwrap_or(match drone.end {
        DroneEnd::Failed => How::Failed,
        DroneEnd::Done => How::Unknown,
    }))
}

pub(crate) fn failed(drone: &Drone) -> bool {
    how(drone) == Some(How::Failed)
}

/// `failed`, and the exit code when something said it.
fn failure(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("failed, exit {code}"),
        None => "failed".to_owned(),
    }
}

/// How it ended, in words and in its color: `None` while it runs.
pub(crate) fn end(drone: &Drone) -> Option<(String, Color)> {
    how(drone).map(|how| match how {
        How::Done => ("done".to_owned(), theme::GREEN.into()),
        How::Failed => (failure(drone.code), theme::RED.into()),
        How::Stopped => ("stopped".to_owned(), theme::DIM.into()),
        How::Unknown => ("ended".to_owned(), theme::DIM.into()),
    })
}

/// How it stands on one short line, and its color: `● 3 min`, `✓ 3 min`, `ended 3 min`.
pub(crate) fn state(app: &App, drone: &Drone) -> (String, Color) {
    let Some((ended, hue)) = drone
        .ended_at
        .zip(end(drone))
        .map(|(at, (_, hue))| (at, hue))
    else {
        let age = age(app.now - drone.started_at);
        return (format!("{} {age}", app.spinner("●")), theme::BLUE.into());
    };
    let sign = match how(drone) {
        Some(How::Done) => "✓",
        Some(How::Failed) => "✗",
        Some(How::Stopped) => "stopped",
        _ => "ended",
    };
    (format!("{sign} {}", age(app.now - ended)), hue)
}

/// What the agent does now, in clear.
pub(crate) fn now(agent: &UiAgent) -> Option<String> {
    let doing = agent.doing.as_deref().and_then(said);
    let told = agent.doing_for.as_deref().and_then(said);
    told.or_else(|| {
        let last = agent.did.last().filter(|_| doing.is_some());
        last.and_then(|did| said(&did.what))
    })
    .or(doing)
}

/// The last thing it did, for one that says nothing else.
pub(crate) fn last(agent: &UiAgent) -> Option<String> {
    let did = agent.did.last()?;
    let what = format!("Last did: {}", said(&did.what)?);
    Some(if did.failed {
        format!("{what} ({})", failure(did.code))
    } else {
        what
    })
}

/// Its last calls that are over, the newest first: what each was, how it failed if it
/// did, and when.
pub(crate) fn calls(agent: &UiAgent) -> Vec<(String, Option<String>, i64)> {
    // The one it is at is said elsewhere.
    let over = agent.did.len() - usize::from(agent.doing.is_some() && !agent.did.is_empty());
    let calls = agent.did[..over].iter().rev();
    calls
        .filter_map(|did| {
            let failed = did.failed.then(|| failure(did.code));
            Some((said(&did.what)?, failed, did.at))
        })
        .collect()
}

/// Whether `words`, what an agent does, are those of something it launched and that is
/// shown beside them: `runs cargo test` over `cargo test`.
pub(crate) fn repeats(words: &str, drone: &Drone) -> bool {
    drone.ended_at.is_none() && words.trim_end_matches('.').ends_with(&name(drone))
}

#[cfg(test)]
mod tests;
