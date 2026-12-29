//! `worktrees.set_aside`: the person puts away work nothing proves (ADR 0058).
//! Its worktree goes, its branch always stays, and the Journal says how to
//! take it up again. Never forced. A lead does it when the person asks it to
//! (ADR 0036), for what is under it or under nobody.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use volee_git::Git;
use volee_proto::act::{Aside, SetAside, TidyWorktree, WorktreeRow};
use volee_proto::records::CloseMissionParams;
use volee_proto::ui::{TakenOver, UiAgent};
use volee_proto::work::Step;
use volee_store::NewJournalEntry;

use crate::acts;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

fn no(why: impl std::fmt::Display) -> Aside {
    Aside {
        message: format!("Kept: {why}"),
        ..Aside::default()
    }
}

const SETS_ASIDE: &str = "sets work aside, and a lead only what is under it or under nobody";

/// The agents that worked in this worktree, and who launched one that is no
/// longer listed. One whose place is only guessed counts too: here it can only
/// keep the work.
async fn workers_of(
    shared: &Arc<Shared>,
    agents: &[UiAgent],
    repo: &Path,
    path: &Path,
) -> Result<Vec<(String, Option<String>)>, DaemonError> {
    let there = |agent: &&UiAgent| {
        acts::inside_dir(agent.folder(), path) || acts::inside_dir(&agent.cwd, path)
    };
    let mut workers: Vec<_> = agents
        .iter()
        .filter(there)
        .map(|agent| (agent.session_id.clone(), None))
        .collect();
    let facts = acts::facts(shared).await?;
    if let Some(made) = acts::made_for(&facts, repo, path) {
        workers.push((made.session.clone(), made.asked_by.clone()));
    }
    Ok(workers)
}

/// Without a tip, says what would be set aside; with the one that was read,
/// does it, judged again from git right before.
#[allow(clippy::too_many_lines)] // One story, told in order.
pub(crate) async fn set_aside(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SetAside,
) -> Result<Aside, DaemonError> {
    let about = crate::agents_view::About::Folder(params.path.clone());
    let (caller, snapshot) = match acts::caller_now(shared, peer, params.by.clone(), &about).await {
        Ok(now) => now,
        // Its worktree goes: never on what git said before.
        Err(why) => return Ok(no(why)),
    };
    let refused = |message: String| Aside {
        message,
        ..Aside::default()
    };
    let lead = match crate::delegation::acting_lead(&snapshot, &caller, SETS_ASIDE) {
        Ok(lead) => lead,
        Err(why) => return Ok(refused(why)),
    };
    let params_by = params.by.clone();
    if lead.is_some() && params.taken_by.is_some() {
        return Ok(refused(
            "refused: who went on with a work is said by the person, or by the coordinator of its \
             mission"
                .to_owned(),
        ));
    }
    let git = crate::support::git(shared)?;
    let path = params.path.clone();
    let found = blocking(move || worktree_of(git.as_ref(), &path)).await?;
    let Some((repo, path)) = found else {
        return Ok(no("this folder is in no worktree any more"));
    };
    if let Some(lead) = lead {
        let workers = workers_of(shared, &snapshot.agents, &repo, &path).await?;
        if let Err(why) = crate::delegation::may_set_aside(&snapshot, lead, &workers) {
            return Ok(refused(why));
        }
    }
    let by = lead.map(volee_proto::mission::display_name);
    let said = match taker(params.taken_by.as_deref()) {
        Ok(said) => said,
        Err(why) => return Ok(no(why)),
    };
    let whose: Vec<&UiAgent> = snapshot
        .agents
        .iter()
        .filter(|agent| !agent.place_guessed && acts::inside_dir(agent.folder(), &path))
        .collect();
    let taken_over = match said.clone() {
        Some(by) => Some(TakenOver { by, noted: true }),
        None => whose.iter().find_map(|agent| agent.taken_over.clone()),
    };
    let only = TidyWorktree {
        repo: repo.clone(),
        path: path.clone(),
        ..TidyWorktree::default()
    };
    let list = crate::worktrees::read(shared, Some(only)).await?;
    let row = list
        .rows
        .into_iter()
        .find(|row| acts::same(&row.path, &path) && acts::same(&row.repo, &repo));
    let Some(row) = row else {
        if !list.silent.is_empty() {
            let repo = repo.display();
            return Ok(no(format!("{repo} does not answer (git), try again")));
        }
        return Ok(no("volee does not list this worktree"));
    };
    let entire = match row.mission.clone() {
        Some(name) => whole_mission(shared, name, &row.path).await?,
        None => None,
    };
    let closes = entire.clone();
    let git = crate::support::git(shared)?;
    let actions = acts::actions(shared)?;
    let store = crate::ui::launch_store(shared)?;
    let shown = snapshot.clone();
    let programs = shared.programs;
    let removed = row.path.clone();
    let mut done = blocking(move || {
        // One stopped for a moment comes back there, and none starts there from here to
        // the end.
        let all = crate::missions::Launches {
            store: &store,
            snapshot: &shown,
            preparations: &[],
        };
        let agents = crate::missions::agents_of(&all, &row.path);
        let _going = match actions.go_with_their_folder(&agents) {
            Ok(going) => going,
            Err(why) => return no(why),
        };
        let (branch, tip) = match judge(git.as_ref(), &row, closes.as_deref(), programs) {
            Ok(found) => found,
            Err(why) => return no(why),
        };
        let mut aside = Aside {
            repo: row.repo.clone(),
            path: row.path.clone(),
            branch: branch.clone(),
            tip: tip.clone(),
            base: row.base.clone(),
            ahead: row.ahead,
            taken_over: taken_over.or_else(|| {
                let by = row.taken_by.clone()?;
                Some(TakenOver { by, noted: false })
            }),
            back: format!(
                "git worktree add {} {}",
                quoted(&row.path.to_string_lossy()),
                quoted(&branch)
            ),
            closes,
            ..Aside::default()
        };
        let Some(read) = params.tip else {
            aside.ok = true;
            return aside;
        };
        if read != tip {
            return no(format!("{branch} moved since you read it: look again"));
        }
        acts::unlock(&row, programs);
        let taken = aside.taken_over.as_ref();
        let taken = taken.map_or_else(String::new, |taken| format!(", {}", taken.words()));
        let who = by
            .as_ref()
            .map_or_else(String::new, |name| format!("set aside by agent {name}: "));
        aside.message = format!(
            "{who}Set aside the work of {branch}{taken}: the worktree {} is removed, the branch stays at \
             {tip}. To take it up again: {}",
            row.path.display(),
            aside.back
        );
        let note = |ok: bool, message: &str| {
            actions.note(&NewJournalEntry {
                at: acts::now_ms(),
                repo: &row.repo.to_string_lossy(),
                branch: &branch,
                tip: &tip,
                kind: "aside",
                ok,
                automatic: by.is_some(),
                message,
            });
        };
        // Said first: a daemon that stops in between leaves the way back.
        note(true, &aside.message);
        if let Err(error) = git.remove_worktree(&row.repo, &row.path) {
            let why = format!("{who}Not set aside after all, the worktree stays: {error}");
            note(false, &why);
            return no(error);
        }
        aside.ok = true;
        aside
    })
    .await?;
    if done.ok && !done.message.is_empty() {
        shared.worktrees.forget(&removed);
        if let Some(by) = said {
            note_taker(shared, &whose, by).await?;
        }
        if let Some(name) = entire {
            let said = close(shared, peer, params_by.as_ref(), &name, &done.branch).await;
            done.message.push_str(&said);
        }
        if let Some(ui) = shared.ui.get() {
            ui.look_again();
        }
    }
    Ok(done)
}

/// The mission `name`, when the work in `folder` is all of it.
async fn whole_mission(
    shared: &Arc<Shared>,
    name: String,
    folder: &Path,
) -> Result<Option<String>, DaemonError> {
    let store = crate::ui::launch_store(shared)?;
    let launches = blocking(move || store.open()).await?;
    let launches = launches.map_err(DaemonError::Unavailable)?;
    let snapshot = shared.ui.get().and_then(|ui| ui.with_roles());
    // Somebody may coordinate it since it was opened.
    let launches = match &snapshot {
        Some(snapshot) => crate::trees::with_links(launches, snapshot),
        None => launches,
    };
    let record = crate::missions::record_of(&launches, &name);
    let whole = record.is_some_and(|r| crate::missions::is_all_of(r, &launches, folder));
    Ok(whole.then_some(name))
}

/// Closes the mission that was only the work just set aside, and says so.
async fn close(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    by: Option<&String>,
    name: &str,
    branch: &str,
) -> String {
    // Its agent will not finish what it was doing: that is set aside too.
    let given_up = {
        let (store, name) = (crate::ui::launch_store(shared).ok(), name.to_owned());
        let doing = move || {
            let launches = store?.open().ok()?;
            let record = crate::missions::record_of(&launches, &name)?;
            let doing = record.actions.iter().filter(|a| a.state == Step::Doing);
            Some(doing.map(|a| a.id).collect::<Vec<_>>())
        };
        blocking(doing).await.ok().flatten().unwrap_or_default()
    };
    let params = CloseMissionParams {
        undone: given_up,
        // Nobody is stopped here: whoever lives in it keeps it open.
        leaves: Some(Vec::new()),
        name: name.to_owned(),
        by: by.cloned(),
        summary: String::new(),
        keep: Vec::new(),
        report: format!("its work was set aside, and the branch {branch} stays"),
        frozen: false,
    };
    match crate::ui::close_mission(shared, peer, params).await {
        Ok(_) => format!(". The mission {name} is closed with it"),
        Err(why) => format!(". The mission {name} stays open: {why}"),
    }
}

/// Notes who went on with the work of these agents, once it was set aside.
async fn note_taker(
    shared: &Arc<Shared>,
    whose: &[&UiAgent],
    by: String,
) -> Result<(), DaemonError> {
    let store = crate::ui::launch_store(shared)?;
    let launches: Vec<String> = whose.iter().filter_map(|a| a.launch.clone()).collect();
    let write = move || {
        launches.iter().try_for_each(|id| {
            let noted = store.rewrite(id, |record| record.taken_by = Some(by.clone()));
            noted.map(drop)
        })
    };
    blocking(write).await?.map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    Ok(())
}

/// The name of who went on with a work, as it was given: one short line.
pub(crate) fn taker(said: Option<&str>) -> Result<Option<String>, String> {
    let Some(name) = said.map(str::trim) else {
        return Ok(None);
    };
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err("who went on with it is a name, on one line".to_owned());
    }
    Ok(Some(name.to_owned()))
}

/// The main checkout and the worktree `dir` is in.
fn worktree_of(git: &dyn Git, dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let all = git.worktrees(dir).ok()?;
    let main = all.first()?.path.clone();
    let holds = all.iter().filter(|w| acts::inside_dir(dir, &w.path));
    // A linked worktree may live inside the main checkout.
    let deepest = holds.max_by_key(|w| w.path.components().count())?;
    Some((main, deepest.path.clone()))
}

/// The branch and the commit it is at, when nothing but the proof that its
/// work landed keeps this worktree; else why it stays.
fn judge(
    git: &dyn Git,
    row: &WorktreeRow,
    closes: Option<&str>,
    programs: volee_mux::programs::ReadMachine,
) -> Result<(String, String), String> {
    if let Some(mission) = row.mission.as_ref().filter(|_| closes.is_none()) {
        return Err(format!(
            "the mission {mission} is open: close it first, then set aside what it left"
        ));
    }
    if row.delivered.is_some() || row.if_agreed.is_some() {
        return Err("its work landed: `c` in Worktrees removes it".to_owned());
    }
    let (true, Some(branch)) = (row.unproven_only, &row.branch) else {
        let why = row.kept_because.clone();
        return Err(why.unwrap_or_else(|| "it could not be read".to_owned()));
    };
    // The rule every removal applies: files git ignores and nothing else has.
    if let Some(lost) = acts::would_lose(&row.path) {
        return Err(lost);
    }
    if let Some(why) = volee_mux::programs::why_occupied(&row.path, programs) {
        return Err(why);
    }
    let read = |found: Result<Option<String>, _>| -> Result<String, String> {
        found
            .map_err(|error: volee_git::GitError| error.to_string())?
            .ok_or_else(|| "git does not say at which commit it is".to_owned())
    };
    let tip = read(git.branch_tip(&row.repo, branch))?;
    let worktrees = git.worktrees(&row.repo).map_err(|e| e.to_string())?;
    let here = worktrees.iter().find(|w| acts::same(&w.path, &row.path));
    if here.and_then(|w| w.head.as_ref()) != Some(&tip) {
        return Err("its worktree is not at the tip of its branch".to_owned());
    }
    Ok((branch.clone(), tip))
}

/// A word of a shell command, quoted when it has to be.
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+@%:,".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn the_way_back_can_be_pasted() {
        assert_eq!(quoted("/work/a-b"), "/work/a-b");
        assert_eq!(quoted("/my work/it's"), r"'/my work/it'\''s'");
        assert_eq!(quoted("feat/$(x)"), "'feat/$(x)'");
    }
}
