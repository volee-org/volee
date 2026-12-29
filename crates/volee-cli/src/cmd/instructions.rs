//! `volee instructions`: the person's own instructions per role (ADR 0078),
//! and the whole text an agent of a role would get now. volee reads these
//! files and never writes one.

use std::path::Path;

use anyhow::{Result, bail};
use volee_proto::ui::Place;
use volee_tui::launch::{self, Kind, Request, own};

use super::launch::{running, setup};
use crate::connect::paths;

/// The role a word names.
fn kind(role: &str) -> Result<Kind> {
    Ok(match role {
        "worker" => Kind::Worker,
        "coordinator" => Kind::Mission,
        "lead" => Kind::Lead,
        other => bail!("no role {other}: lead, coordinator or worker"),
    })
}

/// How many lines the file at `path` has; `None` when there is none to read.
fn lines(path: &Path) -> Option<usize> {
    let text = std::fs::read_to_string(path).ok()?;
    (!text.trim().is_empty()).then(|| text.lines().count())
}

/// The files there are, where they are and how long, never their words.
pub(crate) fn list() -> Result<()> {
    let paths = paths()?;
    let setup = setup(&paths)?;
    let folder = &setup.instructions;
    println!(
        "Your own instructions per role, read at each launch: {}",
        folder.display()
    );
    let said = |path: &Path| match lines(path) {
        Some(1) => "1 line".to_owned(),
        Some(lines) => format!("{lines} lines"),
        None => "none".to_owned(),
    };
    for role in [Kind::Lead, Kind::Mission, Kind::Worker] {
        let path = own::file(folder, role, None);
        println!(
            "  {:<12} {:<10} {}",
            own::role(role),
            said(&path),
            path.display()
        );
    }
    for repo in &setup.repos {
        for role in [Kind::Mission, Kind::Worker] {
            let path = own::file(folder, role, Some(&repo.name));
            if lines(&path).is_some() {
                let what = format!("{} in {}", own::role(role), repo.name);
                println!("  {what:<22} {:<10} {}", said(&path), path.display());
            }
        }
    }
    // A folder that matches no project is read by nobody: a project renamed.
    if let Ok(found) = std::fs::read_dir(folder.join("projects")) {
        for entry in found.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() && !setup.repos.iter().any(|repo| repo.name == name) {
                println!("  projects/{name}: no project of that name, so nobody reads it");
            }
        }
    }
    println!(
        "The general file comes first, then the project's, before volee's own text. A change \
         reaches an agent at its next launch only: one that runs keeps what it started with. \
         `volee instructions show <role> [--repo <project>]` prints the whole text."
    );
    Ok(())
}

/// The whole text an agent of `role` would get now, in `repo` when one is said.
pub(crate) fn show(role: &str, repo: Option<&str>) -> Result<()> {
    let kind = kind(role)?;
    let paths = paths()?;
    let setup = setup(&paths)?;
    // An agent reads the text of its own role only: it holds the person's words.
    if let Some(session) = setup.env.get("CLAUDE_CODE_SESSION_ID") {
        let snapshot = running()?;
        let place = snapshot
            .agents
            .iter()
            .find(|agent| &agent.session_id == session)
            .map(|agent| agent.place);
        let own = matches!(
            (place, kind),
            (Some(Place::Worker), Kind::Worker)
                | (Some(Place::Mission), Kind::Mission)
                | (Some(Place::Lead), Kind::Lead)
        );
        if !own {
            bail!("an agent reads the instructions of its own role only");
        }
    }
    let here = std::env::current_dir().unwrap_or_default();
    let repos = match repo {
        Some(name) => vec![launch::repo_named(&setup, name, &here).map_err(anyhow::Error::msg)?],
        None => Vec::new(),
    };
    let request = Request {
        kind,
        name: "<name>".to_owned(),
        task: "<task>".to_owned(),
        repos,
        ..Request::default()
    };
    let (_, text) = launch::whole_brief(&request, &setup).map_err(anyhow::Error::msg)?;
    println!("{text}");
    Ok(())
}
