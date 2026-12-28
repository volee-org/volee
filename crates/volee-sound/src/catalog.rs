//! The sounds the system has, found by name.

use std::path::{Path, PathBuf};

use crate::settings::Kind;

/// The sound a kind plays when nothing names one: a system sound that exists
/// on the platform.
pub fn default_name(kind: Kind) -> &'static str {
    if cfg!(target_os = "macos") {
        match kind {
            Kind::Question => "Glass",
            Kind::Permission => "Ping",
            Kind::Opinion => "Purr",
            Kind::Finished => "Hero",
        }
    } else {
        match kind {
            Kind::Question => "message",
            Kind::Permission => "dialog-warning",
            Kind::Opinion => "dialog-information",
            Kind::Finished => "complete",
        }
    }
}

/// The folders that hold sounds, with the extensions that count.
fn folders(home: &Path) -> Vec<(PathBuf, &'static [&'static str])> {
    const MAC: &[&str] = &["aiff", "aif", "wav", "mp3", "m4a"];
    const FREEDESKTOP: &[&str] = &["oga", "ogg", "wav"];
    vec![
        (home.join("Library/Sounds"), MAC),
        (PathBuf::from("/Library/Sounds"), MAC),
        (PathBuf::from("/System/Library/Sounds"), MAC),
        (home.join(".local/share/sounds"), FREEDESKTOP),
        (
            PathBuf::from("/usr/share/sounds/freedesktop/stereo"),
            FREEDESKTOP,
        ),
        (PathBuf::from("/usr/share/sounds"), FREEDESKTOP),
    ]
}

/// A path: it has a slash, or starts with `~`.
fn is_path(name: &str) -> bool {
    name.contains('/') || name.starts_with('~')
}

/// The file of a sound: `name` as a path (`~` is the home), or a system
/// sound's name. `None` when no such file exists.
pub fn resolve_file(name: &str, home: &Path) -> Option<PathBuf> {
    if is_path(name) {
        let path = match name.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(name),
        };
        return path.is_file().then_some(path);
    }
    for (folder, extensions) in folders(home) {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let known = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e.to_ascii_lowercase().as_str()));
            let same = path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case(name));
            if known && same && path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

/// The names of the system sounds, sorted, without doubles.
pub fn available(home: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for (folder, extensions) in folders(home) {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let known = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e.to_ascii_lowercase().as_str()));
            if let (true, Some(stem)) = (known, path.file_stem().and_then(|s| s.to_str())) {
                names.push(stem.to_owned());
            }
        }
    }
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_a_file_that_exists() {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("ding.wav");
        std::fs::write(&file, b"x").expect("written");
        assert_eq!(
            resolve_file(file.to_str().expect("utf8"), dir.path()),
            Some(file)
        );
        assert_eq!(resolve_file("/nowhere/ding.wav", dir.path()), None);
    }

    #[test]
    fn a_tilde_is_the_home() {
        let home = tempfile::tempdir().expect("a directory");
        std::fs::write(home.path().join("ding.wav"), b"x").expect("written");
        assert_eq!(
            resolve_file("~/ding.wav", home.path()),
            Some(home.path().join("ding.wav"))
        );
    }

    #[test]
    fn a_name_is_found_in_the_sounds_of_the_home() {
        let home = tempfile::tempdir().expect("a directory");
        let folder = home.path().join("Library/Sounds");
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("Ding.aiff"), b"x").expect("written");
        std::fs::write(folder.join("notes.txt"), b"x").expect("written");
        assert_eq!(
            resolve_file("ding", home.path()),
            Some(folder.join("Ding.aiff"))
        );
        assert!(available(home.path()).contains(&"Ding".to_owned()));
        assert!(!available(home.path()).contains(&"notes".to_owned()));
        assert_eq!(resolve_file("no-such-sound-anywhere", home.path()), None);
    }
}
