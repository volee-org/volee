//! Which repository a folder is of, read from its files: git may be silent.

use std::path::{Path, PathBuf};

/// The main checkout of the repository `folder` is in, from the `.git` above it. No
/// program runs, so it answers when git does not. `None` outside any repository.
#[must_use]
pub fn main_checkout(folder: &Path) -> Option<PathBuf> {
    let top = folder.ancestors().find(|at| at.join(".git").exists())?;
    let dot_git = top.join(".git");
    if dot_git.is_dir() {
        return Some(top.to_owned());
    }
    // A linked worktree names a folder of its own in the common one; a submodule has
    // no common one, and is a repository by itself.
    let common = || {
        let pointer = std::fs::read_to_string(&dot_git).ok()?;
        let own = top.join(pointer.trim().strip_prefix("gitdir:")?.trim());
        let common = std::fs::read_to_string(own.join("commondir")).ok()?;
        let common = own.join(common.trim()).canonicalize().ok()?;
        let is_inside = common.file_name().is_some_and(|name| name == ".git");
        if is_inside {
            common.parent().map(Path::to_path_buf)
        } else {
            Some(common)
        }
    };
    Some(common().unwrap_or_else(|| top.to_owned()))
}
