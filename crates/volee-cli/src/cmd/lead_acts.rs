//! `volee merge` and `volee tidy`: what `space g m` then `y`, and `c` then `y`
//! in Worktrees, do in the interface, from a shell (ADR 0036). The daemon
//! judges, by the same rule. Typed by an agent, it counts only when that
//! agent is a lead, for what is under it, and nothing a person would have to
//! agree to passes.

use std::path::Path;

use anyhow::{Result, bail};
use volee_proto::act::{
    AgentRef, ListWorktrees, Merge, MergeParams, TidyWorktree, WorkGet, WorktreeRow, WorktreesList,
    WorktreesTidy,
};
use volee_proto::methods::Empty;
use volee_proto::trees::{DeliverParams, MissionDeliver};
use volee_proto::ui::{UiAgent, UiSubscribe};
use volee_tui::close::programs;

use crate::connect::connect_or_start;
use crate::text::printable;

/// The session this command is typed in, when an agent types it.
fn by() -> Option<String> {
    std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty())
}

pub(crate) async fn merge(agent: String, dry_run: bool) -> Result<()> {
    let client = connect_or_start().await?;
    let snapshot = client.call::<UiSubscribe>(Empty {}).await?;
    let session_id = session(&snapshot.agents, &agent)?;
    // The tip it reads now is the one it merges: a commit made meanwhile is
    // not.
    let work = client
        .call::<WorkGet>(AgentRef {
            session_id: session_id.clone(),
        })
        .await?;
    let Some(tip) = work.tip else {
        bail!("{} has no finished commit to merge", printable(&agent));
    };
    let done = client
        .call::<Merge>(MergeParams {
            session_id,
            tip,
            base: work.base,
            by: by(),
            dry_run,
        })
        .await?;
    said(done.ok, &done.message)
}

pub(crate) async fn tidy(worktree: String, dry_run: bool) -> Result<()> {
    let client = connect_or_start().await?;
    let list = client
        .call::<WorktreesList>(ListWorktrees::default())
        .await?;
    let row = named(&list.rows, &worktree)?;
    // The daemon judges the rest, and looks at programs too: this one may be
    // older than this command.
    if row.kept_because.is_none() {
        let path = row.path.clone();
        let why = tokio::task::spawn_blocking(move || {
            programs::why_occupied(&path, programs::read_machine)
        })
        .await?;
        if let Some(why) = why {
            bail!("Kept: {}", printable(&why));
        }
    }
    let done = client
        .call::<WorktreesTidy>(TidyWorktree {
            repo: row.repo.clone(),
            path: row.path.clone(),
            by: by(),
            dry_run,
            ..TidyWorktree::default()
        })
        .await?;
    said(done.ok, &done.message)
}

/// `volee deliver`, typed by a worker of a mission (ADR 0050).
pub(crate) async fn deliver() -> Result<()> {
    let client = connect_or_start().await?;
    let done = client
        .call::<MissionDeliver>(DeliverParams { by: by() })
        .await?;
    said(done.ok, &done.message)
}

pub(crate) async fn release(worker: String, dry_run: bool, taken_by: Option<String>) -> Result<()> {
    let client = connect_or_start().await?;
    let snapshot = client.call::<UiSubscribe>(Empty {}).await?;
    // One that ended a while ago is in no list: the daemon knows its launch.
    let session = if called(&snapshot.agents, &worker).is_empty() {
        worker
    } else {
        session(&snapshot.agents, &worker)?
    };
    let reach = super::launch::reach(&crate::connect::paths()?);
    let asked = volee_tui::release::Asked {
        by: by(),
        dry_run,
        taken_by,
    };
    let lines =
        tokio::task::spawn_blocking(move || volee_tui::release::release(&session, &asked, &reach))
            .await?
            .map_err(|why| anyhow::anyhow!("{}", printable(&why)))?;
    println!("{}", printable(&lines.join("\n")));
    Ok(())
}

fn said(ok: bool, message: &str) -> Result<()> {
    if !ok {
        bail!("{}", printable(message));
    }
    println!("{}", printable(message));
    Ok(())
}

/// The agent of that name or session id, else the only one whose id starts so.
fn session(agents: &[UiAgent], who: &str) -> Result<String> {
    match called(agents, who).as_slice() {
        [one] => Ok(one.session_id.clone()),
        [] => bail!("no listed agent is named or numbered {}", printable(who)),
        many => bail!(
            "{} agents are called {}: give the start of a session id",
            many.len(),
            printable(who)
        ),
    }
}

fn called<'a>(agents: &'a [UiAgent], who: &str) -> Vec<&'a UiAgent> {
    let mut found: Vec<&UiAgent> = agents
        .iter()
        .filter(|a| a.session_id == who || a.name.as_deref() == Some(who))
        .collect();
    if found.is_empty() && !who.is_empty() {
        found = agents
            .iter()
            .filter(|a| a.session_id.starts_with(who))
            .collect();
    }
    found
}

/// The worktree at that path, else the only one whose folder or branch has
/// that name.
fn named<'a>(rows: &'a [WorktreeRow], which: &str) -> Result<&'a WorktreeRow> {
    let given = Path::new(which);
    let full = given.canonicalize().ok();
    let at = |row: &&WorktreeRow| row.path == given || full.as_ref() == Some(&row.path);
    if let Some(row) = rows.iter().find(at) {
        return Ok(row);
    }
    let called: Vec<&WorktreeRow> = rows
        .iter()
        .filter(|row| {
            !row.main
                && (row.path.file_name().is_some_and(|name| name == which)
                    || row.branch.as_deref() == Some(which))
        })
        .collect();
    match called.as_slice() {
        [one] => Ok(one),
        [] => bail!(
            "volee knows no worktree {}: give its path, its folder or its branch",
            printable(which)
        ),
        many => bail!(
            "{} worktrees are called {}: give the path",
            many.len(),
            printable(which)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &str, branch: &str, main: bool) -> WorktreeRow {
        WorktreeRow {
            path: path.into(),
            branch: Some(branch.to_owned()),
            main,
            ..WorktreeRow::default()
        }
    }

    #[test]
    fn a_worktree_is_told_by_its_path_its_folder_or_its_branch_and_never_guessed() {
        let rows = [
            row("/code/api", "main", true),
            row("/code/api/.claude/worktrees/cart", "worktree-cart", false),
            row("/code/web/.claude/worktrees/cart", "worktree-cart", false),
            row("/code/web/.claude/worktrees/login", "feat/login", false),
        ];
        let path = |which: &str| named(&rows, which).map(|r| r.path.clone());
        assert_eq!(path("login").unwrap(), rows[3].path);
        assert_eq!(path("feat/login").unwrap(), rows[3].path);
        assert_eq!(
            path("/code/web/.claude/worktrees/cart").unwrap(),
            rows[2].path
        );
        assert!(
            path("cart")
                .unwrap_err()
                .to_string()
                .contains("2 worktrees")
        );
        assert!(path("api").is_err(), "a main checkout has no name here");
        assert!(path("nope").is_err());
    }

    #[test]
    fn an_agent_is_told_by_its_name_or_the_start_of_its_id() {
        let agent = |id: &str, name: &str| UiAgent {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            ..UiAgent::default()
        };
        let agents = [agent("11aa", "api"), agent("11bb", "web")];
        assert_eq!(session(&agents, "api").unwrap(), "11aa");
        assert_eq!(session(&agents, "11b").unwrap(), "11bb");
        assert!(session(&agents, "11").is_err());
        assert!(session(&agents, "").is_err());
    }
}
