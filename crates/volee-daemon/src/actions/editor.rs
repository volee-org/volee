//! The file a person asks their editor to open: always inside the worktree.

use std::path::{Component, Path, PathBuf};

/// The absolute path of `file` (relative to the worktree), when it stays
/// inside the worktree and exists.
pub(crate) fn inside(worktree: &Path, file: &str) -> Result<PathBuf, String> {
    let relative = Path::new(file);
    if file.is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(format!("{file:?} is not a path inside the worktree"));
    }
    let path = worktree.join(relative);
    if !path.is_file() {
        return Err(format!("{file} does not exist in the worktree"));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_inside_the_worktree_is_opened() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("here.txt"), "x").unwrap();
        assert!(inside(dir.path(), "here.txt").is_ok());
        for outside in ["", "../here.txt", "/etc/hosts", "missing.txt"] {
            assert!(inside(dir.path(), outside).is_err(), "{outside}");
        }
    }
}
