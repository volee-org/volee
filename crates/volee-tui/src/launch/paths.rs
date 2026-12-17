//! A path typed by the person: `~`, completion, and what each suggestion is.

use std::fs;
use std::path::{Path, PathBuf};

/// How many suggestions are offered.
const SHOWN: usize = 5;

/// One directory that completes what was typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Suggestion {
    /// The text the field would hold, ending with `/`.
    pub(crate) text: String,
    /// Whether it is a git repository.
    pub(crate) repository: bool,
}

/// `text` as a path, its leading `~` replaced by `home`.
pub(crate) fn expand(text: &str, home: &Path) -> PathBuf {
    match Path::new(text).strip_prefix("~") {
        Ok(rest) if rest.as_os_str().is_empty() => home.to_owned(),
        Ok(rest) => home.join(rest),
        Err(_) => PathBuf::from(text),
    }
}

/// The directories that complete `text`, which must start with `/` or `~`.
/// Hidden ones only once a dot is typed.
pub(crate) fn suggest(text: &str, home: &Path) -> Vec<Suggestion> {
    if !text.starts_with(['/', '~']) {
        return Vec::new();
    }
    let Some(slash) = text.rfind('/') else {
        // `~` alone: the home itself.
        return Vec::new();
    };
    let (parent, start) = text.split_at(slash + 1);
    let mut names: Vec<(String, bool)> = fs::read_dir(expand(parent, home))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let shown =
                name.starts_with(start) && (start.starts_with('.') || !name.starts_with('.'));
            shown.then(|| (name, entry.path().join(".git").exists()))
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .take(SHOWN)
        .map(|(name, repository)| Suggestion {
            text: format!("{parent}{name}/"),
            repository,
        })
        .collect()
}

/// What `tab` writes: the only suggestion, else what they share when that is
/// longer than what was typed, else the one the arrows are on. `None` when
/// there is nothing left to complete.
pub(crate) fn complete(
    text: &str,
    suggestions: &[Suggestion],
    at: usize,
    home: &Path,
) -> Option<String> {
    // A repository typed to its end, with or without its last `/`, is what
    // was looked for: `tab` goes on,
    // the arrows still pick a folder inside it.
    if at == 0 && expand(text, home).join(".git").exists() {
        return None;
    }
    let chosen = suggestions.get(at).or_else(|| suggestions.first())?;
    if suggestions.len() == 1 || at > 0 {
        return (chosen.text != text).then(|| chosen.text.clone());
    }
    let first = &suggestions[0].text;
    let common = suggestions.iter().fold(first.len(), |length, other| {
        first
            .char_indices()
            .zip(other.text.chars())
            .take_while(|((_, a), b)| a == b)
            .map(|((index, a), _)| index + a.len_utf8())
            .last()
            .unwrap_or(0)
            .min(length)
    });
    if common > text.len() {
        return Some(first[..common].to_owned());
    }
    (chosen.text != text).then(|| chosen.text.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for folder in [
            "code/blog/.git",
            "code/blueprints",
            "code/api/.git",
            "code/.hidden",
        ] {
            fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        fs::write(dir.path().join("code/blob"), "a file").unwrap();
        dir
    }

    fn texts(suggestions: &[Suggestion]) -> Vec<(&str, bool)> {
        suggestions
            .iter()
            .map(|s| (s.text.as_str(), s.repository))
            .collect()
    }

    #[test]
    fn directories_that_complete_are_offered_with_what_they_are() {
        let home = home();
        let found = suggest("~/code/bl", home.path());
        assert_eq!(
            texts(&found),
            [("~/code/blog/", true), ("~/code/blueprints/", false)]
        );
        assert_eq!(suggest("~/code/", home.path()).len(), 3, "no hidden one");
        assert_eq!(suggest("~/code/.h", home.path()).len(), 1);
        assert!(
            suggest("code/bl", home.path()).is_empty(),
            "not a whole path"
        );
        assert_eq!(suggest("~/nowhere/x", home.path()).len(), 0);
    }

    #[test]
    fn tab_completes_the_common_part_then_the_chosen_one() {
        let home = home();
        let complete_of =
            |text: &str, at| complete(text, &suggest(text, home.path()), at, home.path());
        assert_eq!(complete_of("~/co", 0).as_deref(), Some("~/code/"));
        assert_eq!(complete_of("~/code/b", 0).as_deref(), Some("~/code/bl"));
        assert_eq!(complete_of("~/code/bl", 0).as_deref(), Some("~/code/blog/"));
        assert_eq!(
            complete_of("~/code/bl", 1).as_deref(),
            Some("~/code/blueprints/")
        );
        assert_eq!(complete_of("~/code/blog/", 0), None);
        // A whole repository path needs no `/` to be complete.
        assert_eq!(complete_of("~/code/blog", 0), None);
        assert_eq!(complete_of("~/code/zz", 0), None);
        // Inside a repository `tab` goes on; the arrows still pick a folder.
        fs::create_dir_all(home.path().join("code/blog/src")).unwrap();
        fs::create_dir_all(home.path().join("code/blog/web")).unwrap();
        assert_eq!(complete_of("~/code/blog/", 0), None);
        assert_eq!(
            complete_of("~/code/blog/", 1).as_deref(),
            Some("~/code/blog/web/")
        );
    }

    #[test]
    fn a_tilde_is_the_home() {
        assert_eq!(expand("~", Path::new("/h")), Path::new("/h"));
        assert_eq!(expand("~/a", Path::new("/h")), Path::new("/h/a"));
        assert_eq!(expand("/a", Path::new("/h")), Path::new("/a"));
    }
}

#[cfg(test)]
mod symlink_tests {
    use super::*;

    #[test]
    fn a_link_to_a_directory_is_offered_and_descended_into() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("elsewhere/alpha");
        fs::create_dir_all(real.join(".git")).unwrap();
        fs::create_dir_all(real.join("sub")).unwrap();
        fs::create_dir_all(dir.path().join("projects")).unwrap();
        std::os::unix::fs::symlink(&real, dir.path().join("projects/alpha")).unwrap();
        let found = suggest("~/projects/al", dir.path());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].text, "~/projects/alpha/");
        assert!(found[0].repository);
        let inside = suggest("~/projects/alpha/s", dir.path());
        assert_eq!(inside[0].text, "~/projects/alpha/sub/");
        assert_eq!(complete("~/projects/alpha/", &[], 0, dir.path()), None);
    }
}
