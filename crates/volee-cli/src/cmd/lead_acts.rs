//! `volee merge`, `volee tidy` and `volee set-aside`: what `space g m` then `y`,
//! and `c` or `s` then `y` in Worktrees, do in the interface, from a shell (ADRs
//! 0036 and 0058). The daemon
//! judges, by the same rule. Typed by an agent, it counts only when that
//! agent is a lead, for what is under it, and nothing a person would have to
//! agree to passes.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use volee_proto::act::{
    AgentRef, Aside, ListWorktrees, Merge, MergeParams, SetAside, TidyWorktree, WorkGet,
    WorktreeRow, WorktreesList, WorktreesSetAside, WorktreesTidy,
};
use volee_proto::methods::Empty;
use volee_proto::mission::{agents_named, each_named};
use volee_proto::trees::{DeliverParams, MissionDeliver};
use volee_proto::ui::{UiAgent, UiSubscribe};
use volee_proto::waits::{BringWaitBack, DeclareWait, WaitsBringBack, WaitsDeclare};
use volee_tui::close::programs;

use crate::connect::connect_or_start;
use crate::text::printable;

/// The session this command is typed in, when an agent types it.
pub(super) fn by() -> Option<String> {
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
    // Only to find it: the daemon reads that one again, whole, and judges.
    let list = client
        .call::<WorktreesList>(ListWorktrees {
            names: true,
            ..ListWorktrees::default()
        })
        .await?;
    let row = named(&list.rows, &worktree)?;
    // The daemon judges who asks, then the programs. Only one older than this
    // command, which read every row, may not look at programs.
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

/// `volee waits`: an agent says that only the person's word unblocks it, or
/// with no `why` that this is over.
pub(crate) async fn waits(why: Option<String>, back: Option<String>) -> Result<()> {
    if let Some(agent) = back {
        return wait_back(agent).await;
    }
    let client = connect_or_start().await?;
    let done = client
        .call::<WaitsDeclare>(DeclareWait {
            over: why.is_none(),
            why: why.unwrap_or_default(),
            by: by(),
        })
        .await?;
    said(done.ok, &done.message)
}

/// `volee waits --back`: what an agent seemed to wait for is shown again.
async fn wait_back(agent: String) -> Result<()> {
    let client = connect_or_start().await?;
    let snapshot = client.call::<UiSubscribe>(Empty {}).await?;
    let session_id = session(&snapshot.agents, &agent)?;
    let done = client
        .call::<WaitsBringBack>(BringWaitBack {
            session_id,
            by: by(),
        })
        .await?;
    said(done.ok, &done.message)
}

/// `volee set-aside`: each work on its own, in the order given.
pub(crate) async fn set_aside(names: Vec<String>, dry_run: bool) -> Result<()> {
    let client = connect_or_start().await?;
    let snapshot = client.call::<UiSubscribe>(Empty {}).await?;
    let mut rows = None;
    // Each one found before any is removed: the last may be the first again.
    let mut works: Vec<(String, Result<PathBuf>)> = Vec::new();
    for name in names {
        let found = folder(&client, &snapshot.agents, &mut rows, &name).await;
        works.push((name, found));
    }
    let works = once(works);
    let all = works.len();
    let mut kept = Vec::new();
    for (name, found) in works {
        let done = match found {
            Ok(path) => one_aside(&client, path, dry_run).await,
            Err(error) => Err(error),
        };
        match done {
            Ok(said) => println!("{}: {}", printable(&name), printable(&said)),
            Err(why) => {
                let why = format!("{why:#}");
                println!("{}: NOT set aside. {}", printable(&name), printable(&why));
                kept.push((name, why));
            }
        }
    }
    if !kept.is_empty() {
        bail!("{}", printable(&not_aside(&kept, all, dry_run)));
    }
    Ok(())
}

/// Each work once, by the first name given for it.
fn once(works: Vec<(String, Result<PathBuf>)>) -> Vec<(String, Result<PathBuf>)> {
    let mut one: Vec<(String, Result<PathBuf>)> = Vec::new();
    for (name, found) in works {
        let same = |(known, at): &(String, Result<PathBuf>)| match (at, &found) {
            (Ok(at), Ok(found)) => at == found,
            _ => *known == name,
        };
        if !one.iter().any(same) {
            one.push((name, found));
        }
    }
    one
}

/// The last line, when some of `all` works were not set aside. Why is said for
/// each above. Here too when it is who asks, which has a command to type.
fn not_aside(kept: &[(String, String)], all: usize, dry_run: bool) -> String {
    let would = if dry_run { "would not be" } else { "were not" };
    let names: Vec<&str> = kept.iter().map(|(name, _)| name.as_str()).collect();
    let mut line = format!(
        "{} of {all} {would} set aside: {}",
        kept.len(),
        names.join(", ")
    );
    let mut said: Vec<&str> = Vec::new();
    for (_, why) in kept {
        if why.starts_with("refused:") && !said.contains(&why.as_str()) {
            line = format!("{line}. {why}");
            said.push(why);
        }
    }
    line
}

/// The folder where the agent `name` works, else the worktree of that name.
async fn folder(
    client: &volee_proto::client::Client,
    agents: &[UiAgent],
    rows: &mut Option<Vec<WorktreeRow>>,
    name: &str,
) -> Result<PathBuf> {
    match agents_named(agents, name).as_slice() {
        [one] if one.place_guessed => {
            bail!("volee is not sure which worktree is its own: give the path of the worktree")
        }
        [one] => return Ok(one.folder().to_owned()),
        [] => {}
        many => bail!(
            "{} agents are called so, {}: give the path",
            many.len(),
            printable(&each_named(many))
        ),
    }
    if rows.is_none() {
        // Only to find it: the daemon reads that one again, whole, and judges.
        let list = client.call::<WorktreesList>(ListWorktrees {
            names: true,
            ..ListWorktrees::default()
        });
        *rows = Some(list.await?.rows);
    }
    Ok(named(rows.as_deref().unwrap_or_default(), name)?
        .path
        .clone())
}

/// Reads what it would do, then does it on the commit it read.
async fn one_aside(
    client: &volee_proto::client::Client,
    path: PathBuf,
    dry_run: bool,
) -> Result<String> {
    let asked = |tip| SetAside {
        path: path.clone(),
        tip,
        taken_by: None,
        by: by(),
    };
    let look = client.call::<WorktreesSetAside>(asked(None)).await?;
    if !look.ok {
        bail!("{}", look.message);
    }
    if dry_run {
        return Ok(would(&look));
    }
    let tip = look.tip.clone();
    let done = client.call::<WorktreesSetAside>(asked(Some(tip))).await?;
    if !done.ok {
        bail!("{}", done.message);
    }
    Ok(done.message)
}

fn would(look: &Aside) -> String {
    let commits = match look.ahead {
        1 => "1 commit".to_owned(),
        many => format!("{many} commits"),
    };
    let ahead = look.base.as_ref().map_or_else(String::new, |base| {
        format!(", with {commits} {base} does not have")
    });
    let taken = look.taken_over.as_ref();
    let taken = taken.map_or_else(String::new, |taken| {
        format!(" The work was {}.", taken.words())
    });
    let closes = look.closes.as_ref();
    let closes = closes.map_or_else(String::new, |name| {
        format!(" The mission {name}, which was only that, is closed with it.")
    });
    format!(
        "would remove the worktree {}. The branch {} stays at {}{ahead}.{taken}{closes} To take it up \
         again: {}",
        look.path.display(),
        look.branch,
        look.tip,
        look.back
    )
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
    // One that ended a while ago is in no list, and its name may be the one of the
    // session of another: the daemon knows the launches.
    let mut found = agents_named(&snapshot.agents, &worker).into_iter();
    let session = if found.all(|a| a.session_name.as_ref() == Some(&worker)) {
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

pub(super) fn said(ok: bool, message: &str) -> Result<()> {
    if !ok {
        bail!("{}", printable(message));
    }
    println!("{}", printable(message));
    Ok(())
}

/// The agent of that name or session id, else the only one whose id starts so.
pub(super) fn session(agents: &[UiAgent], who: &str) -> Result<String> {
    match agents_named(agents, who).as_slice() {
        [one] => Ok(one.session_id.clone()),
        [] => bail!("no listed agent is named or numbered {}", printable(who)),
        many => bail!(
            "{} agents are called {}, {}: give the name of one, or the start of its session id",
            many.len(),
            printable(who),
            printable(&each_named(many))
        ),
    }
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
    fn a_dry_run_says_what_goes_what_stays_and_the_way_back() {
        let look = Aside {
            path: "/code/api/.claude/worktrees/cart".into(),
            branch: "worktree-cart".to_owned(),
            tip: "abc123".to_owned(),
            base: Some("main".to_owned()),
            ahead: 2,
            back: "git worktree add /code/api/.claude/worktrees/cart worktree-cart".to_owned(),
            ..Aside::default()
        };
        assert_eq!(
            would(&look),
            "would remove the worktree /code/api/.claude/worktrees/cart. The branch worktree-cart \
             stays at abc123, with 2 commits main does not have. To take it up again: git worktree \
             add /code/api/.claude/worktrees/cart worktree-cart"
        );
    }

    #[test]
    fn a_work_named_twice_is_one() {
        let at = |name: &str, path: &str| (name.to_owned(), Ok(PathBuf::from(path)));
        let gone = |name: &str| (name.to_owned(), Err(anyhow::anyhow!("not found")));
        let works = once(vec![
            at("cart", "/w/cart"),
            gone("x"),
            at("11aa", "/w/cart"),
            at("api", "/w/api"),
            gone("x"),
        ]);
        let names: Vec<&str> = works.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["cart", "x", "api"]);
    }

    #[test]
    fn the_last_line_gives_no_reason_but_the_true_one() {
        let kept = |why: &str| ("cart".to_owned(), why.to_owned());
        let line = not_aside(&[kept("Kept: it holds .env")], 2, false);
        assert_eq!(line, "1 of 2 were not set aside: cart");
        // Who asks is the reason: the command to type is then given after it.
        let who = "refused: api is a worker. Only the person, or a lead they asked, does";
        assert_eq!(
            not_aside(&[kept(who), kept("Kept: it runs"), kept(who)], 3, true),
            format!("3 of 3 would not be set aside: cart, cart, cart. {who}")
        );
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
