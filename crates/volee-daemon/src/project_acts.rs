//! The socket's methods on ignored projects.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use volee_proto::act::Acted;

use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

fn acted(ok: bool, message: impl Into<String>) -> Acted {
    Acted {
        ok,
        message: message.into(),
    }
}

/// `projects.list`: the ignored projects, then the ones with sessions.
pub(crate) async fn projects(
    shared: &Arc<Shared>,
) -> Result<volee_proto::act::ProjectList, DaemonError> {
    use volee_proto::act::{ProjectList, ProjectRow};
    let agents = agents_of(shared)?;
    let mut rows: Vec<ProjectRow> = agents
        .ignored()
        .list()
        .into_iter()
        .map(|entry| ProjectRow {
            name: name_of(&entry.path),
            path: entry.path,
            ignored: true,
            reason: entry.reason,
            sessions: 0,
        })
        .collect();
    let view = agents.latest().await;
    let mut seen: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for card in &view.agents {
        let root = card.repo.as_ref().map_or_else(
            || crate::ignored::project_of(&card.cwd),
            |repo| repo.root.clone(),
        );
        *seen.entry(root).or_default() += 1;
    }
    rows.extend(seen.into_iter().map(|(path, sessions)| ProjectRow {
        name: name_of(&path),
        path,
        ignored: false,
        reason: None,
        sessions,
    }));
    Ok(ProjectList { projects: rows })
}

fn agents_of(shared: &Arc<Shared>) -> Result<&Arc<crate::agents_view::Agents>, DaemonError> {
    shared
        .agents
        .as_ref()
        .ok_or_else(|| DaemonError::Unavailable("the agents view is not running".to_owned()))
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// What an ignored project does is hidden from the person: they say so.
async fn person_only(shared: &Arc<Shared>, peer: Option<u32>) -> Result<(), String> {
    let caller = crate::acts::caller_of(shared, peer, None).await.0;
    crate::delegation::person_only(&caller, "says which projects volee ignores")
}

/// `projects.ignore`.
pub(crate) async fn ignore_project(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: volee_proto::act::IgnoreProject,
) -> Result<Acted, DaemonError> {
    if let Err(why) = person_only(shared, peer).await {
        return Ok(acted(false, why));
    }
    let agents = agents_of(shared)?;
    let reason = params.reason;
    let ignored = Arc::clone(agents.ignored());
    let path = params.path;
    let done = blocking(move || ignored.ignore(&path, reason)).await?;
    match done {
        Ok(project) => {
            agents.nudge();
            Ok(acted(
                true,
                format!(
                    "{} is ignored: its sessions are hidden and their events dropped.",
                    project.display()
                ),
            ))
        }
        Err(why) => Ok(acted(false, why)),
    }
}

/// `projects.restore`.
pub(crate) async fn restore_project(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: &volee_proto::act::ProjectRef,
) -> Result<Acted, DaemonError> {
    if let Err(why) = person_only(shared, peer).await {
        return Ok(acted(false, why));
    }
    let agents = agents_of(shared)?;
    match agents.ignored().restore(&params.path) {
        Ok(true) => {
            agents.nudge();
            Ok(acted(true, format!("{} is back.", params.path.display())))
        }
        Ok(false) => Ok(acted(false, "this project was not ignored")),
        Err(why) => Ok(acted(false, why)),
    }
}
