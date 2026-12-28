//! The projects volee ignores: their sessions and the events of those are not
//! shown, stored or answered. The list is kept in volee's state directory.
//! A project is told by its main checkout, which covers its worktrees.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use volee_proto::act::IgnoredProject;

/// The ignored projects, and the file that keeps them.
#[derive(Debug)]
pub(crate) struct Ignored {
    file: PathBuf,
    entries: Mutex<Vec<IgnoredProject>>,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    ignored: Vec<IgnoredProject>,
}

impl Ignored {
    /// The list kept in `file`; empty when there is none or it cannot be read.
    pub(crate) fn load(file: PathBuf) -> Self {
        let entries = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Saved>(&text).ok())
            .map(|saved| saved.ignored)
            .unwrap_or_default();
        Self {
            file,
            entries: Mutex::new(entries),
        }
    }

    /// A list that is never saved (tests, and a daemon without state).
    #[cfg(test)]
    pub(crate) fn in_memory() -> Self {
        Self {
            file: PathBuf::new(),
            entries: Mutex::new(Vec::new()),
        }
    }

    /// The ignored projects.
    pub(crate) fn list(&self) -> Vec<IgnoredProject> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The ignored projects as they are now, for one reading: take another one
    /// for the next, since a link or a folder may have moved by then.
    pub(crate) fn view(&self) -> View {
        self.seen_with::<fn(&Path) -> PathBuf>(canonical)
    }

    /// The lock is let go before anything is resolved: every hook takes it, and
    /// a disk may be slow.
    fn seen_with<R: Fn(&Path) -> PathBuf>(&self, resolve: R) -> View<R> {
        View::new(&self.list(), resolve)
    }

    /// Whether the directory is in an ignored project.
    pub(crate) fn covers(&self, directory: &Path) -> bool {
        self.view().covers(directory)
    }

    /// Ignores the project of `directory`; the project's path is returned.
    pub(crate) fn ignore(
        &self,
        directory: &Path,
        reason: Option<String>,
    ) -> Result<PathBuf, String> {
        let project = project_of(directory);
        {
            let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
            entries.retain(|entry| canonical(&entry.path) != project);
            entries.push(IgnoredProject {
                path: project.clone(),
                reason: reason.filter(|text| !text.trim().is_empty()),
            });
        }
        self.save()?;
        Ok(project)
    }

    /// Takes a project back; whether it was ignored.
    pub(crate) fn restore(&self, path: &Path) -> Result<bool, String> {
        let wanted = canonical(path);
        let found = {
            let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
            let before = entries.len();
            entries.retain(|entry| canonical(&entry.path) != wanted);
            entries.len() != before
        };
        if found {
            self.save()?;
        }
        Ok(found)
    }

    fn save(&self) -> Result<(), String> {
        if self.file.as_os_str().is_empty() {
            return Ok(());
        }
        let saved = Saved {
            ignored: self.list(),
        };
        let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        let temporary = self.file.with_extension("json.tmp");
        std::fs::write(&temporary, text)
            .and_then(|()| std::fs::rename(&temporary, &self.file))
            .map_err(|e| format!("cannot write {}: {e}", self.file.display()))
    }
}

/// The ignored projects, resolved once: what asks for many directories in one
/// reading asks it, not the list.
#[derive(Clone)]
pub(crate) struct View<R = fn(&Path) -> PathBuf> {
    projects: Vec<PathBuf>,
    resolve: R,
}

impl<R: Fn(&Path) -> PathBuf> View<R> {
    pub(crate) fn new(ignored: &[IgnoredProject], resolve: R) -> Self {
        Self {
            projects: ignored.iter().map(|entry| resolve(&entry.path)).collect(),
            resolve,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.projects.is_empty()
    }

    /// Whether the directory is in an ignored project.
    pub(crate) fn covers(&self, directory: &Path) -> bool {
        if self.is_empty() {
            return false;
        }
        let directory = (self.resolve)(directory);
        let project = project_at(&directory, &self.resolve);
        self.projects
            .iter()
            .any(|ignored| *ignored == project || directory.starts_with(ignored))
    }
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The main checkout of the project `directory` is in: read from the `.git`
/// entries, with no process. A directory outside any repository is its own
/// project.
pub(crate) fn project_of(directory: &Path) -> PathBuf {
    project_at(&canonical(directory), canonical)
}

/// The same, of a directory already resolved.
fn project_at(directory: &Path, resolve: impl Fn(&Path) -> PathBuf) -> PathBuf {
    let Some(top) = crate::agents_view::git_root(directory) else {
        return directory.to_path_buf();
    };
    match crate::agents_view::git_dirs(&top).map(|(_, common)| resolve(&common)) {
        Some(common) if common.file_name().is_some_and(|name| name == ".git") => {
            common.parent().map_or(top, Path::to_path_buf)
        }
        _ => top,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(path: &Path) {
        std::fs::create_dir_all(path.join(".git")).unwrap();
    }

    #[test]
    fn a_project_is_ignored_with_its_subdirectories_and_worktrees() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("api");
        repository(&main);
        std::fs::create_dir_all(main.join("src")).unwrap();
        // A linked worktree: its `.git` is a file that names a git directory
        // under the main checkout's, whose `commondir` leads back.
        let git_dir = main.join(".git/worktrees/w");
        std::fs::create_dir_all(&git_dir).unwrap();
        std::fs::write(git_dir.join("commondir"), "../..\n").unwrap();
        let linked = dir.path().join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        std::fs::write(
            linked.join(".git"),
            format!("gitdir: {}\n", git_dir.display()),
        )
        .unwrap();
        let other = dir.path().join("web");
        repository(&other);

        let ignored = Ignored::in_memory();
        assert!(!ignored.covers(&main));
        ignored
            .ignore(&main.join("src"), Some("a trial".into()))
            .unwrap();
        assert!(ignored.covers(&main));
        assert!(ignored.covers(&main.join("src")));
        assert!(ignored.covers(&linked), "a worktree is its project's");
        assert!(!ignored.covers(&other));
        assert_eq!(ignored.list().len(), 1);
        assert_eq!(ignored.list()[0].reason.as_deref(), Some("a trial"));
        ignored.ignore(&main, None).unwrap();
        assert_eq!(ignored.list().len(), 1, "one entry per project");
        assert!(ignored.restore(&main).unwrap());
        assert!(!ignored.covers(&linked));
        assert!(!ignored.restore(&main).unwrap());
    }

    #[test]
    fn a_reading_sees_what_moved_since_the_one_before() {
        let dir = tempfile::tempdir().unwrap();
        let [first, second] = ["first", "second"].map(|name| {
            let project = dir.path().join(name);
            repository(&project);
            project
        });
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&first, &link).unwrap();

        // The directory asked for goes through a link that moves.
        let ignored = Ignored::in_memory();
        ignored.ignore(&first, None).unwrap();
        assert!(ignored.view().covers(&link));
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(&second, &link).unwrap();
        assert!(!ignored.view().covers(&link));

        // The ignored project itself becomes a link to another place.
        std::fs::remove_dir_all(&first).unwrap();
        std::os::unix::fs::symlink(&second, &first).unwrap();
        assert!(ignored.view().covers(&second));

        // Taken back, then ignored again.
        assert!(ignored.restore(&first).unwrap());
        assert!(!ignored.view().covers(&second));
        ignored.ignore(&second, None).unwrap();
        assert!(ignored.view().covers(&second.join("src")));
    }

    #[test]
    fn nothing_is_resolved_while_the_list_is_held() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("api");
        repository(&project);
        let ignored = Ignored::in_memory();
        ignored.ignore(&project, None).unwrap();
        let resolved = std::cell::Cell::new(0);
        let resolve = |path: &Path| {
            assert!(ignored.entries.try_lock().is_ok(), "held for {path:?}");
            resolved.set(resolved.get() + 1);
            canonical(path)
        };
        assert!(ignored.seen_with(resolve).covers(&project));
        assert!(resolved.get() > 1);
    }

    #[test]
    fn a_view_resolves_the_projects_once_and_an_empty_one_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let count = std::cell::Cell::new(0);
        let resolve = |path: &Path| {
            count.set(count.get() + 1);
            canonical(path)
        };
        let none = View::new(&[], resolve);
        assert!(!none.covers(dir.path()));
        assert_eq!(count.get(), 0);

        let entries: Vec<_> = (0..19)
            .map(|n| IgnoredProject {
                path: dir.path().join(format!("p{n}")),
                reason: None,
            })
            .collect();
        let view = View::new(&entries, resolve);
        assert_eq!(count.get(), 19);
        for _ in 0..100 {
            assert!(!view.covers(&dir.path().join("elsewhere")));
        }
        assert_eq!(count.get(), 19 + 100, "outside a repository: itself only");
    }

    #[test]
    fn the_list_is_kept_between_two_daemons() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("api");
        repository(&project);
        let file = dir.path().join("state/ignored-projects.json");
        Ignored::load(file.clone())
            .ignore(&project, Some("trial".into()))
            .unwrap();
        let again = Ignored::load(file);
        assert!(again.covers(&project));
        assert_eq!(again.list()[0].reason.as_deref(), Some("trial"));
    }

    #[test]
    fn a_broken_file_is_an_empty_list() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ignored-projects.json");
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(Ignored::load(file).list().len(), 0);
    }
}
