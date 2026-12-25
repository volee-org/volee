//! The files of a project, found as a program would: whatever the case, and
//! through the folders that are links.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use crate::names::fold;

/// A project where links make more names than this is not read.
const MOST: usize = 500_000;

/// What a script may leave out of the name of a file.
const ENDS: [&str; 14] = [
    "",
    ".js",
    ".cjs",
    ".mjs",
    ".ts",
    ".mts",
    ".cts",
    ".tsx",
    ".jsx",
    ".py",
    ".sh",
    "/index.js",
    "/index.ts",
    "/index.mjs",
];

/// The real names, under their folded ones.
#[derive(Debug, Default)]
pub(crate) struct Files(BTreeMap<String, Vec<String>>);

impl Files {
    /// The files `names` of `dir`, and what its links to folders of its own give
    /// other names. With them, the links to a folder outside: where they go.
    pub(crate) fn of(
        dir: &Path,
        names: &BTreeSet<String>,
    ) -> io::Result<(Self, Vec<(String, String)>)> {
        let mut all = Self::default();
        let mut outside = Vec::new();
        for name in names {
            all.put(name.clone());
        }
        let root = dir.canonicalize()?;
        let mut links: Vec<(String, String)> = Vec::new();
        for name in names {
            let path = dir.join(name);
            let link = path.symlink_metadata();
            if !link.is_ok_and(|meta| meta.is_symlink()) || path.is_file() {
                continue;
            }
            let inside = path.canonicalize().ok();
            let inside = inside.as_deref().and_then(|to| to.strip_prefix(&root).ok());
            if let Some(to) = inside.and_then(Path::to_str) {
                links.push((name.clone(), fold(to)));
            } else {
                let to = path.read_link()?;
                outside.push((name.clone(), to.to_string_lossy().into_owned()));
            }
        }
        // A link may be under another: twice is enough for those that are not made
        // to go round.
        for _ in 0..2 {
            for (link, to) in &links {
                let start = if to.is_empty() {
                    String::new()
                } else {
                    format!("{to}/")
                };
                let own = format!("{}/", fold(link));
                let under: Vec<String> = all
                    .starting(&start)
                    .filter(|(folded, _)| !folded.starts_with(&own))
                    .filter_map(|(folded, real)| {
                        // As long as its folded name, but for a few letters.
                        let rest = real.get(start.len()..).unwrap_or(&folded[start.len()..]);
                        (!rest.is_empty()).then(|| format!("{link}/{rest}"))
                    })
                    .collect();
                for name in under {
                    all.put(name);
                }
                if all.0.len() > MOST {
                    return Err(io::Error::other(format!(
                        "{link} is a link that gives the files of the project too many names"
                    )));
                }
            }
        }
        Ok((all, outside))
    }

    fn put(&mut self, name: String) {
        let names = self.0.entry(fold(&name)).or_default();
        if !names.contains(&name) {
            names.push(name);
        }
    }

    /// Each file: its folded name, and the one to open.
    pub(crate) fn all(&self) -> impl Iterator<Item = (&String, &String)> {
        self.0
            .iter()
            .flat_map(|(folded, names)| names.iter().map(move |name| (folded, name)))
    }

    fn starting(&self, start: &str) -> impl Iterator<Item = (&String, &String)> {
        self.0
            .range(start.to_owned()..)
            .take_while({
                let start = start.to_owned();
                move |(folded, _)| folded.starts_with(&start)
            })
            .flat_map(|(folded, names)| names.iter().map(move |name| (folded, name)))
    }

    /// The files `word` names from the folder `base`.
    pub(crate) fn named(&self, base: &str, word: &str) -> Vec<&String> {
        let Some(path) = inside(base, word) else {
            return Vec::new();
        };
        let path = fold(&path);
        ENDS.iter()
            .filter_map(|end| self.0.get(&format!("{path}{end}")))
            .flatten()
            .collect()
    }

    /// The same for a word of a script: also a pattern, and, with `folder`, all
    /// that is in the folder it names.
    pub(crate) fn called(&self, base: &str, word: &str, folder: bool) -> Vec<&String> {
        if let Some((before, after)) = pattern(word) {
            let Some(start) = inside_folder(base, before) else {
                return Vec::new();
            };
            let (start, after) = (fold(&start), fold(after));
            let found = self.starting(&start);
            return found
                .filter(|(folded, _)| folded.ends_with(&after))
                .map(|(_, name)| name)
                .collect();
        }
        let mut found = self.named(base, word);
        if folder && let Some(path) = inside(base, word) {
            let start = format!("{}/", fold(&path));
            found.extend(self.starting(&start).map(|(_, name)| name));
        }
        found
    }

    /// The files `word` names from any folder.
    pub(crate) fn called_anywhere(&self, word: &str) -> Vec<&String> {
        let word = fold(word.trim_start_matches(['.', '/']));
        if word.is_empty() || word.starts_with('-') {
            return Vec::new();
        }
        if let Some((before, after)) = pattern(&word) {
            let start = format!("/{before}");
            return self
                .all()
                .filter(|(folded, _)| folded.ends_with(after))
                .filter(|(folded, _)| format!("/{folded}").contains(&start))
                .map(|(_, name)| name)
                .collect();
        }
        let ends: Vec<String> = ENDS.iter().map(|end| format!("/{word}{end}")).collect();
        self.all()
            .filter(|(folded, _)| ends.iter().any(|end| folded.ends_with(end.as_str())))
            .map(|(_, name)| name)
            .collect()
    }
}

/// What is before the first joker of `word` and after its last one.
fn pattern(word: &str) -> Option<(&str, &str)> {
    let first = word.find(['*', '?'])?;
    let last = word.rfind(['*', '?'])?;
    Some((&word[..first], &word[last + 1..]))
}

/// As [`inside`], for the start of a name: `scripts/` stays a folder.
fn inside_folder(base: &str, start: &str) -> Option<String> {
    let (folder, rest) = start.rsplit_once('/').unwrap_or(("", start));
    let folder = if folder.is_empty() { "." } else { folder };
    let mut parts = parts(base, folder)?;
    parts.push(rest);
    Some(parts.join("/"))
}

/// `path` seen from the folder `base`, as a path of the project; `None` when it
/// leaves it, or is the project.
fn inside(base: &str, path: &str) -> Option<String> {
    let parts = parts(base, path)?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn parts<'a>(base: &'a str, path: &'a str) -> Option<Vec<&'a str>> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    if path.starts_with('/') && !base.is_empty() {
        return None;
    }
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Files {
        let mut all = Files::default();
        for name in names {
            all.put((*name).to_owned());
        }
        all
    }

    #[test]
    fn a_word_of_a_script_finds_files_by_name_pattern_and_folder() {
        let all = files(&["a/one.sh", "a/b/two.sh", "a/three.js", "Web/x.ts", "one.sh"]);
        for (base, word, found) in [
            ("", "a/*.sh", &["a/b/two.sh", "a/one.sh"][..]),
            ("a", "./*.js", &["a/three.js"]),
            ("a", "../on?.sh", &["one.sh"]),
            ("", "a/three", &["a/three.js"]),
            ("", "WEB/X", &["Web/x.ts"]),
            ("", "web", &["Web/x.ts"]),
            ("", "../a", &[]),
            ("", ".", &[]),
        ] {
            assert_eq!(all.called(base, word, true), found, "{base} {word}");
        }
        assert_eq!(all.called("", "web", false), [""; 0]);
        assert_eq!(all.called_anywhere("../x.ts"), ["Web/x.ts"]);
        assert_eq!(all.called_anywhere("*.js"), ["a/three.js"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_gives_its_files_another_name() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("cfg")).unwrap();
        std::fs::write(root.join("cfg/config.toml"), "x").unwrap();
        symlink("cfg", root.join(".cargo")).unwrap();
        symlink(".", root.join("round")).unwrap();
        symlink("../elsewhere", root.join("out")).unwrap();
        let names = ["cfg/config.toml", ".cargo", "round", "out"];
        let names: BTreeSet<String> = names.iter().map(|&n| n.to_owned()).collect();
        let (all, outside) = Files::of(root, &names).unwrap();
        assert_eq!(all.named("", ".cargo/config.toml").len(), 1);
        assert_eq!(all.named("", "round/.cargo/config.toml").len(), 1);
        assert_eq!(outside, [("out".to_owned(), "../elsewhere".to_owned())]);
    }
}
