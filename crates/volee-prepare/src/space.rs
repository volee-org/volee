//! What is free on a disk, and what folders weigh.

use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// A disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space {
    /// Which one: the number the system gives it.
    pub disk: u64,
    /// What a person may still write on it, in bytes.
    pub free: u64,
}

/// The disk `path` is on; `None` when the system does not say.
#[must_use]
pub fn space(path: &Path) -> Option<Space> {
    let disk = fs::metadata(path).ok()?.dev();
    let said = rustix::fs::statvfs(path).ok()?;
    Some(Space {
        disk,
        free: said.f_bavail.checked_mul(said.f_frsize)?,
    })
}

/// What a folder weighs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weight {
    /// The blocks its files take, clones counted whole: removing it gives back
    /// this at most.
    pub bytes: u64,
    /// The count stopped at a limit: there is more.
    pub capped: bool,
}

/// After this many files, the reader lets the others work.
const BREATH: u64 = 2_000;

/// Weighs `folder` without the folders of `but` and without following a link,
/// until `until` or `files` files.
#[must_use]
pub fn weigh(folder: &Path, but: &[PathBuf], files: u64, until: Instant) -> Weight {
    let mut weight = Weight::default();
    let mut seen = 0_u64;
    let mut stack = vec![folder.to_owned()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > files || Instant::now() >= until {
                weight.capped = true;
                return weight;
            }
            if seen.is_multiple_of(BREATH) {
                thread::sleep(Duration::from_millis(2));
            }
            // Of the entry itself: a link weighs what the link weighs.
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                let path = entry.path();
                if !but.contains(&path) {
                    stack.push(path);
                }
            } else {
                weight.bytes += meta.blocks() * 512;
            }
        }
    }
    weight
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(20)
    }

    #[test]
    fn a_folder_weighs_its_files_and_not_what_its_links_point_at() {
        let dir = tempfile::tempdir().unwrap();
        let (inside, outside) = (dir.path().join("in"), dir.path().join("out"));
        fs::create_dir_all(inside.join("deep")).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(inside.join("deep/a"), vec![1_u8; 100_000]).unwrap();
        fs::write(outside.join("b"), vec![1_u8; 1_000_000]).unwrap();
        std::os::unix::fs::symlink(&outside, inside.join("link")).unwrap();
        let weight = weigh(&inside, &[], 100, soon());
        assert!((100_000..500_000).contains(&weight.bytes), "{weight:?}");
        assert!(!weight.capped);
        let but = [inside.join("deep")];
        assert!(weigh(&inside, &but, 100, soon()).bytes < 100_000);
        assert!(weigh(&inside, &[], 1, soon()).capped);
        assert!(weigh(&inside, &[], 100, Instant::now()).capped);
    }

    #[test]
    fn a_disk_says_what_is_free() {
        let dir = tempfile::tempdir().unwrap();
        assert!(space(dir.path()).unwrap().free > 0);
        assert_eq!(space(&dir.path().join("gone")), None);
    }
}
