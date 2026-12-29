//! The parts a change touches (ADR 0084, point 9): the packages a repository
//! declares in its manifests, how much of the change is in each, the links
//! they declare between them, and the links this change adds or removes.
//!
//! These are facts read from git and from the manifests: no model, no cost,
//! exact. This module holds the data and what is worked out from it without
//! reading anything; a drawing is made elsewhere.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::change::FileChange;

/// What declares a part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PartKind {
    /// A package of Cargo: a `Cargo.toml` with a `[package]`.
    #[default]
    Cargo,
    /// A package of npm, pnpm, yarn or bun: a `package.json` with a name.
    Npm,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

/// What a manifest declares, at one commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declared {
    /// The name of the package.
    pub name: String,
    /// The folder of the manifest, without a trailing slash; empty at the
    /// root.
    pub path: String,
    /// What declares it.
    pub kind: PartKind,
    /// The names it depends on, whatever they are: only those that are
    /// parts of the same repository make a link.
    pub needs: Vec<String>,
}

/// One part of the repository, with what the change does in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// Its name, as its manifest says it.
    pub name: String,
    /// Its folder, without a trailing slash; empty at the root.
    pub path: String,
    /// What declares it.
    #[serde(default)]
    pub kind: PartKind,
    /// Files of the change in it.
    #[serde(default)]
    pub files: u32,
    /// Lines added in it.
    #[serde(default)]
    pub added: u32,
    /// Lines removed in it.
    #[serde(default)]
    pub removed: u32,
    /// The change creates it: it was not declared before.
    #[serde(default)]
    pub new: bool,
    /// The change removes it: it is not declared any more.
    #[serde(default)]
    pub gone: bool,
}

/// What a change does to a link.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkChange {
    /// It was declared before and still is.
    #[default]
    Kept,
    /// This change adds it.
    Added,
    /// This change removes it.
    Removed,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

/// One part needs another: its manifest says so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// The part that needs the other.
    pub from: String,
    /// The part it needs.
    pub to: String,
    /// What the change does to it.
    #[serde(default)]
    pub change: LinkChange,
}

/// The parts a change touches and the links between them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parts {
    /// The commit the change starts from.
    pub from: String,
    /// The commit it ends at.
    pub to: String,
    /// The parts the change touches, the largest change first, then those
    /// it only links to.
    pub parts: Vec<Part>,
    /// The links between those parts: every one this change adds or
    /// removes, and those that were there between two parts it touches.
    #[serde(default)]
    pub links: Vec<Link>,
    /// How many parts the repository declares at the end of the change.
    #[serde(default)]
    pub declared: u32,
    /// How many of them the change touches.
    #[serde(default)]
    pub touched: u32,
    /// Files of the change that are in no part.
    #[serde(default)]
    pub outside: u32,
    /// What a reader should know: manifests volee could not read, more
    /// manifests than it reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

impl Parts {
    /// Whether a drawing says more than one line would: several parts are
    /// touched, or a link changes.
    #[must_use]
    pub fn worth_drawing(&self) -> bool {
        self.touched > 1
            || self
                .links
                .iter()
                .any(|link| link.change != LinkChange::Kept)
    }
}

/// The links `declared` holds between its own parts, as pairs of names.
fn links_of(declared: &[Declared]) -> BTreeSet<(String, String)> {
    let names: BTreeSet<&str> = declared.iter().map(|part| part.name.as_str()).collect();
    let mut links = BTreeSet::new();
    for part in declared {
        for need in &part.needs {
            if need != &part.name && names.contains(need.as_str()) {
                links.insert((part.name.clone(), need.clone()));
            }
        }
    }
    links
}

/// The part of `declared` a path is in: the one with the longest folder that
/// holds it.
fn part_of<'a>(declared: &'a [Declared], path: &str) -> Option<&'a Declared> {
    declared
        .iter()
        .filter(|part| {
            part.path.is_empty()
                || path
                    .strip_prefix(part.path.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        })
        .max_by_key(|part| part.path.len())
}

/// What a change does to the parts of a repository: `before` and `after` are
/// what its manifests declare at the two commits, `files` the files of the
/// change. The commits and the notes are left for the caller to fill.
#[must_use]
pub fn touched(before: &[Declared], after: &[Declared], files: &[FileChange]) -> Parts {
    let mut parts: Vec<Part> = Vec::new();
    let mut outside = 0u32;
    let known = |name: &str, among: &[Declared]| among.iter().any(|part| part.name == name);
    let part_named = |parts: &mut Vec<Part>, declared: &Declared| -> usize {
        if let Some(at) = parts.iter().position(|part| part.name == declared.name) {
            return at;
        }
        parts.push(Part {
            name: declared.name.clone(),
            path: declared.path.clone(),
            kind: declared.kind,
            new: !known(&declared.name, before),
            gone: !known(&declared.name, after),
            ..Part::default()
        });
        parts.len() - 1
    };
    for file in files {
        // A file that is gone was in a part of before.
        let found = part_of(after, &file.path).or_else(|| part_of(before, &file.path));
        let Some(declared) = found else {
            outside += 1;
            continue;
        };
        let at = part_named(&mut parts, declared);
        let part = &mut parts[at];
        part.files += 1;
        part.added = part.added.saturating_add(file.added.unwrap_or(0));
        part.removed = part.removed.saturating_add(file.removed.unwrap_or(0));
    }
    let touched = u32::try_from(parts.len()).unwrap_or(u32::MAX);
    parts.sort_by(|a, b| {
        (b.added + b.removed)
            .cmp(&(a.added + a.removed))
            .then_with(|| a.name.cmp(&b.name))
    });

    let (were, are) = (links_of(before), links_of(after));
    let is_touched = |name: &str, parts: &[Part]| {
        parts
            .iter()
            .take(touched as usize)
            .any(|part| part.name == name)
    };
    let mut links = Vec::new();
    for (from, to) in were.union(&are) {
        let pair = (from.clone(), to.clone());
        let change = match (were.contains(&pair), are.contains(&pair)) {
            (true, true) => LinkChange::Kept,
            (false, _) => LinkChange::Added,
            (true, false) => LinkChange::Removed,
        };
        let between = is_touched(from, &parts) && is_touched(to, &parts);
        if change == LinkChange::Kept && !between {
            continue;
        }
        // The end of a link that changes is shown, touched or not.
        for name in [from, to] {
            let declared = after.iter().chain(before).find(|part| &part.name == name);
            if let Some(declared) = declared {
                part_named(&mut parts, declared);
            }
        }
        links.push(Link {
            from: from.clone(),
            to: to.clone(),
            change,
        });
    }
    Parts {
        parts,
        links,
        declared: u32::try_from(after.len()).unwrap_or(u32::MAX),
        touched,
        outside,
        ..Parts::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(name: &str, path: &str, needs: &[&str]) -> Declared {
        Declared {
            name: name.to_owned(),
            path: path.to_owned(),
            kind: PartKind::Cargo,
            needs: needs.iter().map(|&need| need.to_owned()).collect(),
        }
    }

    fn file(path: &str, added: u32) -> FileChange {
        FileChange {
            path: path.to_owned(),
            added: Some(added),
            removed: Some(1),
            ..FileChange::default()
        }
    }

    fn workspace() -> Vec<Declared> {
        vec![
            declared("core", "crates/core", &["serde"]),
            declared("git", "crates/git", &["core", "serde"]),
            declared("daemon", "crates/daemon", &["core", "git"]),
            declared("cli", "crates/cli", &["daemon"]),
        ]
    }

    #[test]
    fn files_are_counted_in_the_part_that_holds_them() {
        let all = workspace();
        let parts = touched(
            &all,
            &all,
            &[
                file("crates/core/src/a.rs", 10),
                file("crates/git/src/b.rs", 30),
                file("crates/git/Cargo.toml", 1),
                file("crates/gitlab/src/c.rs", 5),
                file("README.md", 2),
            ],
        );
        let seen: Vec<(&str, u32, u32, u32)> = parts
            .parts
            .iter()
            .map(|part| (part.name.as_str(), part.files, part.added, part.removed))
            .collect();
        assert_eq!(seen, [("git", 2, 31, 2), ("core", 1, 10, 1)]);
        assert_eq!((parts.declared, parts.touched, parts.outside), (4, 2, 2));
        // The link between the two parts it touches, and no other.
        assert_eq!(
            parts.links,
            [Link {
                from: "git".to_owned(),
                to: "core".to_owned(),
                change: LinkChange::Kept
            }]
        );
        assert!(parts.worth_drawing());
    }

    #[test]
    fn one_part_and_no_link_that_changes_is_not_worth_a_drawing() {
        let all = workspace();
        let parts = touched(&all, &all, &[file("crates/cli/src/main.rs", 3)]);
        assert_eq!(parts.touched, 1);
        assert!(parts.links.is_empty() && !parts.worth_drawing());
    }

    #[test]
    fn a_link_the_change_adds_or_removes_is_always_there() {
        let before = workspace();
        let mut after = workspace();
        // The command line now needs git, and the daemon no longer does.
        after[3].needs.push("git".to_owned());
        after[2].needs.retain(|need| need != "git");
        after.push(declared("mux", "crates/mux", &["core"]));
        let parts = touched(
            &before,
            &after,
            &[
                file("crates/cli/Cargo.toml", 1),
                file("crates/daemon/Cargo.toml", 0),
                file("crates/mux/src/lib.rs", 80),
            ],
        );
        let changes: Vec<(&str, &str, LinkChange)> = parts
            .links
            .iter()
            .map(|link| (link.from.as_str(), link.to.as_str(), link.change))
            .collect();
        assert_eq!(
            changes,
            [
                ("cli", "daemon", LinkChange::Kept),
                ("cli", "git", LinkChange::Added),
                ("daemon", "git", LinkChange::Removed),
                ("mux", "core", LinkChange::Added),
            ]
        );
        let names: Vec<(&str, u32, bool)> = parts
            .parts
            .iter()
            .map(|part| (part.name.as_str(), part.files, part.new))
            .collect();
        // What it touches first, then the ends of the links that change.
        assert_eq!(
            names,
            [
                ("mux", 1, true),
                ("cli", 1, false),
                ("daemon", 1, false),
                ("git", 0, false),
                ("core", 0, false)
            ]
        );
        assert_eq!(parts.touched, 3);
    }

    #[test]
    fn a_part_at_the_root_holds_what_no_other_does() {
        let all = vec![
            declared("app", "", &["ui"]),
            declared("ui", "packages/ui", &[]),
        ];
        let parts = touched(
            &all,
            &all,
            &[file("src/main.ts", 4), file("packages/ui/button.ts", 9)],
        );
        assert_eq!(parts.outside, 0);
        assert_eq!(parts.parts[0].name, "ui");
        assert_eq!(parts.parts[1].path, "");
    }

    #[test]
    fn a_part_the_change_removes_is_said_gone() {
        let before = workspace();
        let after: Vec<Declared> = before[..3].to_vec();
        let parts = touched(&before, &after, &[file("crates/cli/src/main.rs", 0)]);
        assert!(parts.parts[0].gone && parts.parts[0].name == "cli");
        assert_eq!(parts.links[0].change, LinkChange::Removed);
    }

    #[test]
    fn a_later_word_is_read() {
        let link: Link = serde_json::from_str(r#"{"from":"a","to":"b","change":"moved"}"#).unwrap();
        assert_eq!(link.change, LinkChange::Unknown);
        let parts: Parts = serde_json::from_str(r#"{"from":"1","to":"2","parts":[]}"#).unwrap();
        assert!(!parts.worth_drawing());
    }
}
