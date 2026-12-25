//! `worktrees.set_aside`: the person puts away work nothing proves (ADR 0058).
//! Its worktree goes, its branch always stays, and the Journal says how to
//! take it up again. Never forced, never for an agent.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use volee_git::Git;
use volee_proto::act::{Aside, SetAside, TidyWorktree, WorktreeRow};
use volee_proto::ui::{Snapshot, TakenOver, UiAgent};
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

/// Without a tip, says what would be set aside; with the one that was read,
/// does it, judged again from git right before.
pub(crate) async fn set_aside(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SetAside,
) -> Result<Aside, DaemonError> {
    let (caller, snapshot) = acts::caller_of(shared, peer, params.by.clone()).await;
    if let Err(why) = crate::delegation::may_set_aside(&caller) {
        return Ok(Aside {
            message: why,
            ..Aside::default()
        });
    }
    let git = crate::support::git(shared)?;
    let path = params.path.clone();
    let found = blocking(move || worktree_of(git.as_ref(), &path)).await?;
    let Some((repo, path)) = found else {
        return Ok(no("this folder is in no worktree any more"));
    };
    let taken_over = match who_took_it(shared, &snapshot, &path, params.taken_by.as_deref()).await?
    {
        Ok(known) => known,
        Err(why) => return Ok(no(why)),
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
        return Ok(no("volee does not list this worktree"));
    };
    let git = crate::support::git(shared)?;
    let actions = acts::actions(shared)?;
    let programs = shared.programs;
    let removed = row.path.clone();
    let done = blocking(move || {
        let (branch, tip) = match judge(git.as_ref(), &row, programs) {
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
        if let Err(error) = git.remove_worktree(&row.repo, &row.path) {
            return no(error);
        }
        aside.ok = true;
        let taken = aside.taken_over.as_ref();
        let taken = taken.map_or_else(String::new, |taken| format!(", {}", taken.words()));
        aside.message = format!(
            "Set aside the work of {branch}{taken}: the worktree {} is removed, the branch stays at \
             {tip}. To take it up again: {}",
            row.path.display(),
            aside.back
        );
        actions.note(&NewJournalEntry {
            at: acts::now_ms(),
            repo: &row.repo.to_string_lossy(),
            branch: &branch,
            tip: &tip,
            kind: "aside",
            ok: true,
            automatic: false,
            message: &aside.message,
        });
        aside
    })
    .await?;
    if done.ok && !done.message.is_empty() {
        shared.worktrees.forget(&removed);
        if let Some(ui) = shared.ui.get() {
            ui.look_again();
        }
    }
    Ok(done)
}

/// Who went on with the work of `path`: as `said`, and it is then noted, even
/// when the worktree has to stay; else as it is known already. The inner error
/// says why a name is not one.
async fn who_took_it(
    shared: &Arc<Shared>,
    snapshot: &Snapshot,
    path: &Path,
    said: Option<&str>,
) -> Result<Result<Option<TakenOver>, String>, DaemonError> {
    let by = match taker(said) {
        Ok(by) => by,
        Err(why) => return Ok(Err(why)),
    };
    let whose: Vec<&UiAgent> = snapshot
        .agents
        .iter()
        .filter(|agent| acts::inside_dir(agent.folder(), path))
        .collect();
    let Some(by) = by else {
        let known = whose.iter().find_map(|agent| agent.taken_over.clone());
        return Ok(Ok(known));
    };
    let store = crate::ui::launch_store(shared)?;
    let launches: Vec<String> = whose.iter().filter_map(|a| a.launch.clone()).collect();
    let name = by.clone();
    let write = move || {
        launches.iter().try_for_each(|id| {
            let noted = store.rewrite(id, |record| record.taken_by = Some(name.clone()));
            noted.map(drop)
        })
    };
    blocking(write).await?.map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    Ok(Ok(Some(TakenOver { by, noted: true })))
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
    programs: volee_mux::programs::ReadMachine,
) -> Result<(String, String), String> {
    if let Some(mission) = &row.mission {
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
