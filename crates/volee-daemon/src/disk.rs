//! What is free, what the worktrees weigh, and removing the builds of those no
//! agent is in (ADR 0053).
//!
//! Weighing reads every file, so it never holds back the list of the
//! worktrees: it waits for it, takes one worktree at a time and stops at a
//! limit. Removing trusts nothing of what was shown: who asks, the agents, the
//! programs, git and what others use are read again right before.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use volee_git::GitCli;
use volee_git::builds::{holds_repository, linked_folders, used_from_elsewhere};
use volee_git::sensitive::human;
use volee_mux::programs::ReadMachine;
use volee_proto::act::{Acted, WorktreeRow};
use volee_proto::disk::{Build, CleanParams, DiskView, TreeWeight};
use volee_store::NewJournalEntry;

use crate::acts::{self, Facts};
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

/// How long a weight is shown before the worktree is weighed again.
const SERVES: Duration = Duration::from_secs(10 * 60);

/// How long one worktree is weighed at most, and how many files.
const AT_MOST: Duration = Duration::from_secs(20);
const FILES: u64 = 1_500_000;

/// How often the weighing looks whether the list is read.
const WAIT: Duration = Duration::from_millis(200);

/// A GB, as disks are sold and as macOS counts.
const GB: u64 = 1_000_000_000;

/// The weights that are known.
#[derive(Debug, Default)]
pub(crate) struct Weights {
    known: Mutex<HashMap<PathBuf, (Instant, TreeWeight)>>,
    running: AtomicBool,
}

impl Weights {
    fn known(&self) -> MutexGuard<'_, HashMap<PathBuf, (Instant, TreeWeight)>> {
        // Values that are never left half-written.
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The worktrees of `rows` that were not weighed, or long ago.
    fn missing(&self, rows: &[WorktreeRow]) -> Vec<WorktreeRow> {
        let known = self.known();
        let fresh = |row: &&WorktreeRow| {
            let at = known.get(&row.path).map(|(at, _)| at.elapsed());
            at.is_none_or(|old| old >= SERVES)
        };
        rows.iter().filter(fresh).cloned().collect()
    }
}

/// `disk.read`: what is known now. What is missing is weighed meanwhile.
pub(crate) async fn read(shared: &Arc<Shared>) -> Result<DiskView, DaemonError> {
    let weights = Arc::clone(&shared.weights);
    let list = shared.worktrees.known();
    let missing = list.reading || !weights.missing(&list.rows).is_empty();
    if missing && !weights.running.swap(true, Ordering::AcqRel) {
        let shared = Arc::clone(shared);
        tokio::task::spawn_blocking(move || {
            // Freed whatever happens: a weighing that failed starts again.
            let _free = Free(Arc::clone(&shared.weights));
            weigh_all(&shared);
        });
    }
    let warn_below = shared.settings.disk.warn_below;
    blocking(move || {
        let free = fullest(list.rows.iter().map(|row| row.path.clone()));
        let known = weights.known();
        DiskView {
            free,
            low: free.is_some_and(|free| free < warn_below.saturating_mul(GB)),
            trees: list
                .rows
                .iter()
                .filter_map(|row| known.get(&row.path).map(|(_, weight)| weight.clone()))
                .collect(),
            weighing: missing,
        }
    })
    .await
}

struct Free(Arc<Weights>);

impl Drop for Free {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::Release);
    }
}

fn weigh_all(shared: &Shared) {
    let mut list = shared.worktrees.known();
    while list.reading {
        std::thread::sleep(WAIT);
        list = shared.worktrees.known();
    }
    {
        let mut known = shared.weights.known();
        known.retain(|path, _| list.rows.iter().any(|row| row.path == *path));
    }
    let places: Vec<PathBuf> = list.rows.iter().map(|row| row.path.clone()).collect();
    let git = GitCli::new();
    let used = used(&places);
    for row in shared.weights.missing(&list.rows) {
        let weight = weigh_one(&git, &row, &places, used.as_deref().ok());
        shared
            .weights
            .known()
            .insert(row.path.clone(), (Instant::now(), weight));
    }
}

fn weigh_one(
    git: &GitCli,
    row: &WorktreeRow,
    places: &[PathBuf],
    used: Option<&[PathBuf]>,
) -> TreeWeight {
    let until = Instant::now() + AT_MOST;
    // Nothing is offered that holds a repository, nor while it is not known who uses what.
    let folders = used
        .filter(|_| !row.main)
        .and_then(|used| offered(git, &row.path, places, used).ok())
        .unwrap_or_default();
    let folders: Vec<String> = folders
        .into_iter()
        .filter(|folder| matches!(holds_repository(&row.path.join(folder)), Ok(false)))
        .collect();
    // The worktrees kept inside a main checkout are weighed on their own.
    let mut but: Vec<PathBuf> = places.iter().filter(|p| **p != row.path).cloned().collect();
    but.extend(folders.iter().map(|folder| row.path.join(folder)));
    let own = volee_prepare::weigh(&row.path, &but, FILES, until);
    let mut whole = TreeWeight {
        path: row.path.clone(),
        bytes: own.bytes,
        capped: own.capped,
        builds: Vec::new(),
    };
    for folder in folders {
        let weight = volee_prepare::weigh(&row.path.join(&folder), &[], FILES, until);
        whole.bytes += weight.bytes;
        whole.capped |= weight.capped;
        whole.builds.push(Build {
            folder,
            bytes: weight.bytes,
            capped: weight.capped,
        });
    }
    whole
}

/// What is free on the fullest disk these folders are on.
fn fullest(paths: impl Iterator<Item = PathBuf>) -> Option<u64> {
    let paths: BTreeSet<PathBuf> = paths.collect();
    let spaces = paths.iter().filter_map(|path| volee_prepare::space(path));
    spaces.map(|space| space.free).min()
}

/// How many GB are free, when it is fewer than the person wants.
pub(crate) fn low(shared: &Shared, roots: impl Iterator<Item = PathBuf>) -> Option<u64> {
    let warn_below = shared.settings.disk.warn_below;
    if warn_below == 0 {
        return None;
    }
    let listed = shared.settings.current_repos().into_values();
    let free = fullest(roots.chain(listed.map(|repo| repo.path)))? / GB;
    (free < warn_below).then_some(free)
}

/// The build folders someone uses from another place: read in every worktree
/// and in the folders cargo looks for its configuration in.
fn used(places: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut read: BTreeSet<PathBuf> = places
        .iter()
        .flat_map(|place| place.ancestors().map(Path::to_owned))
        .collect();
    read.extend(std::env::home_dir());
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut programs: BTreeSet<PathBuf> = std::env::split_paths(&path).collect();
    if let Some(home) = std::env::home_dir() {
        programs.extend([".local/bin", ".cargo/bin", ".bun/bin", "bin"].map(|dir| home.join(dir)));
    }
    programs.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    let named = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    let read: Vec<PathBuf> = read.into_iter().collect();
    let mut used = used_from_elsewhere(&read, &named.into_iter().collect::<Vec<_>>());
    used.extend(linked_files(&programs));
    for place in places.iter().filter(|place| place.is_dir()) {
        used.extend(
            linked_folders(place).map_err(|error| {
                format!("the links of {} are not read: {error}", place.display())
            })?,
        );
    }
    Ok(used)
}

/// What the links of these folders point at: a program the person installed by a
/// link to its build. Real paths.
fn linked_files(folders: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
    folders
        .iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flat_map(Iterator::flatten)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_symlink()))
        .filter_map(|entry| entry.path().canonicalize().ok())
        .collect()
}

/// The builds of the worktree `path` that removing gives room for: nobody uses
/// them from elsewhere, no other worktree is in them, and they do not share
/// their files with a store of the machine.
fn offered(
    git: &GitCli,
    path: &Path,
    places: &[PathBuf],
    used: &[PathBuf],
) -> Result<Vec<String>, String> {
    let inside = places
        .iter()
        .filter(|place| *place != path && place.starts_with(path));
    let used: Vec<PathBuf> = used.iter().chain(inside).cloned().collect();
    let builds = git.builds(path, &used).map_err(|error| error.to_string())?;
    Ok(builds
        .into_iter()
        .filter(|folder| {
            let place = path.join(folder);
            let name = place.file_name().unwrap_or_default().to_string_lossy();
            !volee_prepare::shares_its_files(place.parent().unwrap_or(path), &name)
        })
        .collect())
}

/// `disk.clean`.
pub(crate) async fn clean(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: CleanParams,
) -> Result<Acted, DaemonError> {
    let caller = acts::caller_of(shared, peer, None).await.0;
    if caller != Caller::Person {
        tracing::warn!(?caller, "not the person, as far as volee can tell");
        return Ok(Acted {
            ok: false,
            message: "refused: only the person removes builds, in volee".to_owned(),
        });
    }
    let actions = acts::actions(shared)?;
    let facts = acts::facts(shared).await?;
    let programs = shared.programs;
    let path = params.path.clone();
    let (acted, packages) = blocking(move || {
        let done = remove(&GitCli::new(), &facts, &params, programs);
        let packages = done.packages;
        if !done.removed.is_empty() {
            actions.note(&NewJournalEntry {
                at: acts::now_ms(),
                repo: &params.repo.to_string_lossy(),
                branch: "",
                tip: "",
                kind: "clean",
                ok: done.acted.ok,
                automatic: false,
                message: &done.acted.message,
            });
        }
        (done.acted, packages)
    })
    .await?;
    shared.weights.known().remove(&path);
    if packages && let Some(all) = shared.preparations.get() {
        all.forget_folder(&path);
    }
    Ok(acted)
}

struct Cleaned {
    acted: Acted,
    removed: Vec<String>,
    /// Packages went: they have to be installed again.
    packages: bool,
}

/// Removes what may go of `params`, and says what that gave back.
fn remove(git: &GitCli, facts: &Facts, params: &CleanParams, programs: ReadMachine) -> Cleaned {
    let refused = |why: String| Cleaned {
        acted: Acted {
            ok: false,
            message: format!("Kept: {why}"),
        },
        removed: Vec::new(),
        packages: false,
    };
    let (places, may_go) = match judge(git, facts, params, programs) {
        Ok(found) => found,
        Err(why) => return refused(why),
    };
    let before = volee_prepare::space(&params.path);
    let (mut removed, mut kept) = (Vec::new(), Vec::new());
    for folder in &params.folders {
        // The first ones took a while: someone may have come.
        if let Some(why) = volee_mux::programs::why_occupied(&params.path, programs) {
            kept.push(format!("{folder}: {why}"));
            continue;
        }
        if !may_go.contains(folder) {
            kept.push(format!(
                "{folder}: it is not a folder a build makes again and nobody else uses"
            ));
            continue;
        }
        let gone = used(&places).and_then(|used| {
            git.remove_build(&params.path, folder, &used)
                .map_err(|error| error.to_string())
        });
        match gone {
            Ok(()) => removed.push(folder.clone()),
            Err(why) => kept.push(format!("{folder}: {why}")),
        }
    }
    let after = volee_prepare::space(&params.path);
    let name = params
        .path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let mut message = String::new();
    if !removed.is_empty() {
        message = format!("Removed {} of {name}.", removed.join(", "));
        if let (Some(before), Some(after)) = (before, after) {
            let given = after.free.saturating_sub(before.free);
            let _ = write!(message, " The disk has {} more free.", human(given));
        }
    }
    if !kept.is_empty() {
        if !message.is_empty() {
            message.push('\n');
        }
        let _ = write!(message, "Kept {}", kept.join("\nKept "));
    }
    let of_packages =
        |folder: &String| folder.ends_with("node_modules") || Path::new(folder).ends_with(".venv");
    Cleaned {
        acted: Acted {
            ok: kept.is_empty() && !removed.is_empty(),
            message,
        },
        packages: removed.iter().any(of_packages),
        removed,
    }
}

/// Whether builds of this worktree may be removed now: every worktree there
/// is, and the folders that may go.
fn judge(
    git: &GitCli,
    facts: &Facts,
    params: &CleanParams,
    programs: ReadMachine,
) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    use volee_git::Git as _;
    let mut places = Vec::new();
    let mut known = false;
    for repo in facts.repos.keys() {
        let listed = match git.worktrees(repo) {
            Ok(listed) => listed,
            // A repository that is gone uses nothing.
            Err(_) if !repo.is_dir() => continue,
            Err(error) => return Err(format!("{} is not read: {error}", repo.display())),
        };
        // The first one is the main checkout, never touched.
        known |= acts::same(repo, &params.repo)
            && listed.iter().skip(1).any(|tree| tree.path == params.path);
        places.extend(listed.into_iter().map(|tree| tree.path));
    }
    if !known {
        return Err("it is not a worktree volee lists, or it is a main checkout".to_owned());
    }
    let inside = |dir: &Path| acts::inside_dir(dir, &params.path);
    if let Some((_, name)) = facts.live.iter().find(|(dir, _)| inside(dir)) {
        return Err(format!("{name} is in it"));
    }
    if let Some(why) = volee_mux::programs::why_occupied(&params.path, programs) {
        return Err(why);
    }
    let used = used(&places)?;
    let may_go = offered(git, &params.path, &places, &used)?;
    Ok((places, may_go))
}

#[cfg(test)]
mod tests;
