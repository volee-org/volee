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

    /// Whether the directory is in an ignored project.
    pub(crate) fn covers(&self, directory: &Path) -> bool {
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.is_empty() {
            return false;
        }
        let project = project_of(directory);
        let directory = canonical(directory);
        entries.iter().any(|entry| {
            let ignored = canonical(&entry.path);
            ignored == project || directory.starts_with(&ignored)
        })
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

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The main checkout of the project `directory` is in: read from the `.git`
/// entries, with no process. A directory outside any repository is its own
/// project.
pub(crate) fn project_of(directory: &Path) -> PathBuf {
    let directory = canonical(directory);
    let Some(top) = crate::agents_view::git_root(&directory) else {
        return directory;
    };
    match crate::agents_view::git_dirs(&top).map(|(_, common)| canonical(&common)) {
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
