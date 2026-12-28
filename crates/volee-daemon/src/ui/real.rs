//! Where the folders of the agents really are, when a link leads there.
//!
//! git names every worktree by its real path, and an agent may have been started
//! through a link: compared letter for letter, the two are never the same. The disk
//! is asked once for each folder, and never while a snapshot is made: one that is
//! slow, or gone, holds back no agent. Until it answers, the folder is shown as it
//! was given.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::watch;

/// What is known of one folder.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Known {
    /// The disk was asked, and did not answer yet.
    Asked,
    /// It is there: its real path, when that is another one.
    There(Option<PathBuf>),
    /// It was not there, then.
    Absent(Instant),
}

/// How long a folder that is not there is left alone: it may be made later, and a
/// snapshot is made many times a second.
const ABSENT: Duration = Duration::from_secs(30);

/// The folders asked about.
#[derive(Clone, Default)]
pub(super) struct Folders {
    known: Arc<Mutex<HashMap<PathBuf, Known>>>,
    /// What wakes who makes the snapshot, once a link is known.
    wake: Option<watch::Sender<u64>>,
    /// How many times the disk was asked.
    #[cfg(test)]
    asks: Arc<std::sync::atomic::AtomicUsize>,
}

impl Folders {
    pub(super) fn waking(wake: watch::Sender<u64>) -> Self {
        Self {
            wake: Some(wake),
            ..Self::default()
        }
    }

    /// The real path of each of `folders`, for those a link leads to. The others are
    /// forgotten: one that comes back is asked again.
    pub(super) fn of(&self, folders: &[PathBuf]) -> HashMap<PathBuf, PathBuf> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.retain(|folder, is| *is == Known::Asked || folders.contains(folder));
        let mut real = HashMap::new();
        for folder in folders {
            let known_of = known.get(folder);
            match known_of.filter(|is| !matches!(is, Known::Absent(at) if at.elapsed() >= ABSENT)) {
                Some(Known::There(Some(path))) => {
                    real.insert(folder.clone(), path.clone());
                }
                Some(_) => {}
                None => {
                    let (this, asked) = (self.clone(), folder.clone());
                    // Its answer waits for this lock, so it is never written over.
                    let asks = std::thread::Builder::new().spawn(move || this.ask(&asked));
                    if asks.is_ok() {
                        known.insert(folder.clone(), Known::Asked);
                    }
                }
            }
        }
        real
    }

    /// Asks the disk about `folder`.
    fn ask(&self, folder: &Path) {
        #[cfg(test)]
        self.asks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let there = folder.canonicalize();
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(real) = there else {
            known.insert(folder.to_owned(), Known::Absent(Instant::now()));
            return;
        };
        let link = (real != folder).then_some(real);
        let found = link.is_some();
        known.insert(folder.to_owned(), Known::There(link));
        drop(known);
        if let Some(wake) = self.wake.as_ref().filter(|_| found) {
            wake.send_modify(|count| *count += 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is known of `folder` once the disk answered.
    async fn asked(folders: &Folders, folder: &Path) -> Option<PathBuf> {
        let all = [folder.to_owned()];
        folders.of(&all);
        for _ in 0..500 {
            let waits = folders.known.lock().unwrap().get(folder) == Some(&Known::Asked);
            if !waits {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        folders.of(&all).remove(folder)
    }

    #[tokio::test]
    async fn only_a_folder_reached_through_a_link_has_another_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (home, link) = (root.join("home"), root.join("link"));
        std::fs::create_dir_all(home.join("shop")).unwrap();
        std::os::unix::fs::symlink(&home, &link).unwrap();
        let (wake, mut woken) = watch::channel(0);
        let folders = Folders::waking(wake);
        // The first snapshot does not wait for the disk.
        assert!(folders.of(&[link.join("shop")]).is_empty());
        let real = asked(&folders, &link.join("shop")).await;
        assert_eq!(real, Some(home.join("shop")));
        assert!(woken.has_changed().unwrap());
        woken.mark_unchanged();
        assert_eq!(asked(&folders, &home.join("shop")).await, None);
        assert!(!woken.has_changed().unwrap(), "nothing to show");
    }

    #[tokio::test]
    async fn a_folder_that_is_not_there_is_asked_again_after_a_while() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let link = root.join("link");
        let folders = Folders::default();
        let asks = || folders.asks.load(std::sync::atomic::Ordering::Relaxed);
        for _ in 0..5 {
            assert_eq!(asked(&folders, &link).await, None);
        }
        assert_eq!(asks(), 1, "one snapshot after the other asks nothing more");
        std::fs::create_dir(root.join("home")).unwrap();
        std::os::unix::fs::symlink(root.join("home"), &link).unwrap();
        let long_ago = Instant::now().checked_sub(ABSENT).unwrap();
        let absent = Known::Absent(long_ago);
        folders.known.lock().unwrap().insert(link.clone(), absent);
        let real = asked(&folders, &link).await;
        assert_eq!((real, asks()), (Some(root.join("home")), 2));
        // Nobody works there any more: it is forgotten.
        folders.of(&[]);
        assert!(folders.known.lock().unwrap().is_empty());
    }
}
