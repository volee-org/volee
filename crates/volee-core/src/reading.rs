//! The order a change is read in (ADR 0086, point 2): tests, then interfaces
//! and data, then code, documentation and configuration; lock files and
//! generated files last, folded. A file is put in its group by fixed tables
//! of names, which the person can change, and each rule says its reason.
//!
//! The order rests on names: a file in the wrong group is moved by a table,
//! never by a model.
//!
//! # The patterns
//!
//! A pattern is read without regard to case:
//!
//! - `tests/`: a folder of that name anywhere in the path;
//! - `*.lock`, `test_*`: the name of the file, where `*` is anything;
//! - `docs/**`, `src/*.sql`: the whole path, where `*` stops at a `/` and
//!   `**` does not.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::change::{Counts, FileChange, Group, GroupCount};

/// What `.gitattributes` says of a file, for the attributes a forge folds a
/// generated file by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Marked {
    /// It says nothing.
    #[default]
    Unspecified,
    /// It says the file is generated, by the named attribute.
    Generated(&'static str),
    /// It says the file is not generated, whatever its name looks like.
    NotGenerated,
}

/// The attributes that mark a generated file, as GitHub and GitLab read them.
pub const GENERATED_ATTRIBUTES: [&str; 2] = ["linguist-generated", "gitlab-generated"];

/// The tables of names. [`Tables::default`] is what volee ships; every list
/// can be replaced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tables {
    /// Lock files.
    pub lock: Vec<String>,
    /// Generated files, when `.gitattributes` says nothing.
    pub generated: Vec<String>,
    /// Tests.
    pub tests: Vec<String>,
    /// Interfaces and data.
    pub interfaces: Vec<String>,
    /// Documentation.
    pub docs: Vec<String>,
    /// Configuration.
    pub configuration: Vec<String>,
}

fn list(patterns: &[&str]) -> Vec<String> {
    patterns.iter().map(|&pattern| pattern.to_owned()).collect()
}

/// Lock files, by name.
const LOCK: &[&str] = &[
    "*.lock",
    "Cargo.lock",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "bun.lockb",
    "pnpm-lock.yaml",
    "go.sum",
    "go.work.sum",
    "packages.lock.json",
    "gradle.lockfile",
    "Package.resolved",
];

/// Generated files, when `.gitattributes` says nothing.
const GENERATED: &[&str] = &[
    "dist/",
    "build/",
    "generated/",
    "node_modules/",
    "target/",
    "__generated__/",
    "*.min.*",
    "*.map",
    "*.pb.go",
    "*_pb2.py",
    "*_pb2_grpc.py",
    "*.generated.*",
    "*.g.dart",
];

/// Tests.
const TESTS: &[&str] = &[
    "test/",
    "tests/",
    "__tests__/",
    "spec/",
    "specs/",
    "e2e/",
    "journeys/",
    "testdata/",
    "fixtures/",
    "snapshots/",
    "*.test.*",
    "*.spec.*",
    "*_test.*",
    "*_spec.*",
    "test_*",
    "*.snap",
    "conftest.py",
];

/// Interfaces and data: schemas, migrations, API descriptions.
const INTERFACES: &[&str] = &[
    "migrations/",
    "migration/",
    "schema/",
    "schemas/",
    "proto/",
    "protos/",
    "openapi/",
    "*.proto",
    "*.graphql",
    "*.gql",
    "*.sql",
    "*.prisma",
    "*.avsc",
    "*.thrift",
    "*.xsd",
    "*.wsdl",
    "*.d.ts",
    "*.schema.json",
    "openapi.*",
    "swagger.*",
    "schema.*",
];

/// What is written for people.
const DOCS: &[&str] = &[
    "docs/",
    "doc/",
    "*.md",
    "*.mdx",
    "*.txt",
    "*.rst",
    "*.adoc",
    "license*",
    "notice*",
    "changelog*",
];

/// Configuration.
const CONFIGURATION: &[&str] = &[
    ".*",
    ".github/",
    ".gitlab/",
    ".circleci/",
    ".claude/",
    ".vscode/",
    "*.toml",
    "*.yaml",
    "*.yml",
    "*.json",
    "*.jsonc",
    "*.ini",
    "*.cfg",
    "*.conf",
    "*.env",
    "*.lua",
    "*.nix",
    "justfile",
    "makefile",
    "dockerfile",
    "dockerfile.*",
    "*.dockerfile",
];

impl Default for Tables {
    fn default() -> Self {
        Self {
            lock: list(LOCK),
            generated: list(GENERATED),
            tests: list(TESTS),
            interfaces: list(INTERFACES),
            docs: list(DOCS),
            configuration: list(CONFIGURATION),
        }
    }
}

/// Whether `text` matches `pattern`, where `*` is any run of characters.
/// With `stops`, a single `*` does not cross a `/` and `**` does.
fn wild(pattern: &[u8], text: &[u8], stops: bool) -> bool {
    let Some((&first, rest)) = pattern.split_first() else {
        return text.is_empty();
    };
    if first != b'*' {
        return text
            .split_first()
            .is_some_and(|(&c, more)| c == first && wild(rest, more, stops));
    }
    let (rest, crosses) = match rest.split_first() {
        Some((b'*', after)) if stops => {
            // `**/` also matches nothing at all.
            let after = after.strip_prefix(b"/").unwrap_or(after);
            (after, true)
        }
        _ => (rest, !stops),
    };
    (0..=text.len())
        .take_while(|&at| at == 0 || crosses || text[at - 1] != b'/')
        .any(|at| wild(rest, &text[at..], stops))
}

/// Whether the lowercase `path` matches `pattern`.
fn matches(pattern: &str, path: &str) -> bool {
    let pattern = pattern.to_ascii_lowercase();
    if let Some(folder) = pattern.strip_suffix('/') {
        let inside = path.rsplit_once('/').map_or("", |(folders, _)| folders);
        return if folder.contains('/') {
            inside == folder || inside.starts_with(&format!("{folder}/"))
        } else {
            inside.split('/').any(|part| part == folder)
        };
    }
    if pattern.contains('/') {
        return wild(pattern.as_bytes(), path.as_bytes(), true);
    }
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    wild(pattern.as_bytes(), name.as_bytes(), false)
}

/// The words that say why a pattern put a file in its group.
fn reason(pattern: &str) -> String {
    match pattern.strip_suffix('/') {
        Some(folder) => format!("in a folder named {folder}"),
        None => format!("named {pattern}"),
    }
}

impl Tables {
    /// The first pattern of `patterns` that `path` matches.
    fn first<'a>(patterns: &'a [String], path: &str) -> Option<&'a str> {
        patterns
            .iter()
            .map(String::as_str)
            .find(|pattern| matches(pattern, path))
    }

    /// The group `path` is read in, and why when a rule put it there.
    ///
    /// What `.gitattributes` says wins over every name. Then a lock file, a
    /// generated name, a test, an interface, documentation, configuration;
    /// what is left is code.
    #[must_use]
    pub fn group_of(&self, path: &str, marked: Marked) -> (Group, Option<String>) {
        let path = path.to_ascii_lowercase();
        if let Marked::Generated(attribute) = marked {
            let why = format!("{attribute} in .gitattributes");
            return (Group::Generated, Some(why));
        }
        let tables: [(Group, &[String]); 6] = [
            (Group::Lock, &self.lock),
            (Group::Generated, &self.generated),
            (Group::Tests, &self.tests),
            (Group::Interfaces, &self.interfaces),
            (Group::Docs, &self.docs),
            (Group::Configuration, &self.configuration),
        ];
        for (group, patterns) in tables {
            if group == Group::Generated && marked == Marked::NotGenerated {
                continue;
            }
            // A file of configuration under `src/` is part of the code.
            if group == Group::Configuration && matches("src/", &path) {
                continue;
            }
            if let Some(pattern) = Self::first(patterns, &path) {
                let why = match group {
                    Group::Lock => "lock file".to_owned(),
                    _ => reason(pattern),
                };
                return (group, Some(why));
            }
        }
        (Group::Code, None)
    }
}

/// Reading order: by group, then by path as a tree lists it (a folder with
/// everything under it, names in order).
#[must_use]
pub fn order(a: &FileChange, b: &FileChange) -> Ordering {
    a.group
        .cmp(&b.group)
        .then_with(|| a.path.split('/').cmp(b.path.split('/')))
}

/// Sorts `files` for reading, and counts them: each group that holds
/// something, then the whole change.
#[must_use]
pub fn arrange(mut files: Vec<FileChange>) -> (Vec<FileChange>, Vec<GroupCount>, Counts) {
    files.sort_by(order);
    let mut groups: Vec<GroupCount> = Vec::new();
    let mut counts = Counts::default();
    for file in &files {
        if groups.last().is_none_or(|last| last.group != file.group) {
            groups.push(GroupCount {
                group: file.group,
                folded: file.group.folded(),
                ..GroupCount::default()
            });
        }
        let (added, removed) = (file.added.unwrap_or(0), file.removed.unwrap_or(0));
        if let Some(group) = groups.last_mut() {
            group.files += 1;
            group.added = group.added.saturating_add(added);
            group.removed = group.removed.saturating_add(removed);
        }
        counts.files += 1;
        counts.added = counts.added.saturating_add(added);
        counts.removed = counts.removed.saturating_add(removed);
        counts.binary += u32::from(file.binary);
        counts.edited += u32::from(file.edited);
        if file.group.folded() {
            counts.folded += 1;
        } else {
            counts.read += u32::from(file.read);
        }
    }
    (files, groups, counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(path: &str) -> Group {
        Tables::default().group_of(path, Marked::Unspecified).0
    }

    fn why(path: &str) -> Option<String> {
        Tables::default().group_of(path, Marked::Unspecified).1
    }

    #[test]
    fn every_group_is_found_by_its_names() {
        assert_eq!(group("src/main.rs"), Group::Code);
        assert_eq!(group("ui/src/App.svelte"), Group::Code);
        assert_eq!(group("ui/tests/ui.test.ts"), Group::Tests);
        assert_eq!(group("crates/x/src/a_test.rs"), Group::Tests);
        assert_eq!(group("pkg/test_api.py"), Group::Tests);
        assert_eq!(
            group("crates/tui/src/snapshots/a.snap"),
            Group::Tests,
            "a snapshot is a test, not something generated"
        );
        assert_eq!(group("db/migrations/0003_users.sql"), Group::Interfaces);
        assert_eq!(group("api/openapi.yaml"), Group::Interfaces);
        assert_eq!(group("proto/agent.proto"), Group::Interfaces);
        assert_eq!(group("web/types/api.d.ts"), Group::Interfaces);
        assert_eq!(group("README.md"), Group::Docs);
        assert_eq!(group("docs/src/adr/0001.md"), Group::Docs);
        assert_eq!(group("LICENSE"), Group::Docs);
        assert_eq!(group("Cargo.toml"), Group::Configuration);
        assert_eq!(group(".github/workflows/ci.yml"), Group::Configuration);
        assert_eq!(group(".gitignore"), Group::Configuration);
        assert_eq!(group("Dockerfile"), Group::Configuration);
        assert_eq!(group("ui/package-lock.json"), Group::Lock);
        assert_eq!(group("Cargo.lock"), Group::Lock);
        assert_eq!(group("ui/dist/app.js"), Group::Generated);
        assert_eq!(group("static/app.min.js"), Group::Generated);
    }

    #[test]
    fn configuration_under_src_is_code() {
        assert_eq!(group("src/locales/en.json"), Group::Code);
        assert_eq!(group("crates/a/src/defaults.toml"), Group::Code);
        assert_eq!(group("crates/a/Cargo.toml"), Group::Configuration);
    }

    #[test]
    fn each_rule_says_its_reason() {
        assert_eq!(why("Cargo.lock").as_deref(), Some("lock file"));
        assert_eq!(
            why("a/tests/b.rs").as_deref(),
            Some("in a folder named tests")
        );
        assert_eq!(why("a/b.min.js").as_deref(), Some("named *.min.*"));
        assert_eq!(why("src/lib.rs"), None);
    }

    #[test]
    fn gitattributes_win_over_names() {
        let tables = Tables::default();
        assert_eq!(
            tables.group_of("src/schema.rs", Marked::Generated("linguist-generated")),
            (
                Group::Generated,
                Some("linguist-generated in .gitattributes".to_owned())
            )
        );
        assert_eq!(
            tables.group_of("build/tool.rs", Marked::NotGenerated).0,
            Group::Code,
            "a folder named build that the person says is written by hand"
        );
        assert_eq!(
            tables.group_of("Cargo.lock", Marked::NotGenerated).0,
            Group::Lock
        );
    }

    #[test]
    fn the_person_can_change_a_table() {
        let tables: Tables =
            serde_json::from_str(r#"{"interfaces":["crates/*-proto/**","api/"]}"#).unwrap();
        let of = |path: &str| tables.group_of(path, Marked::Unspecified).0;
        assert_eq!(of("crates/volee-proto/src/work.rs"), Group::Interfaces);
        assert_eq!(of("crates/volee-daemon/src/work.rs"), Group::Code);
        assert_eq!(of("services/api/users.go"), Group::Interfaces);
        assert_eq!(of("a.sql"), Group::Code, "the list was replaced");
        assert_eq!(of("tests/a.rs"), Group::Tests, "the others are kept");
    }

    #[test]
    fn patterns_read_names_folders_and_paths() {
        assert!(matches("*.lock", "a/b/yarn.lock"));
        assert!(!matches("*.lock", "a/b.lock/c"));
        assert!(matches("tests/", "a/tests/b/c.rs"));
        assert!(
            !matches("tests/", "a/tests"),
            "a file named like the folder"
        );
        assert!(!matches("tests/", "a/mytests/c.rs"));
        assert!(matches("docs/src/", "docs/src/a/b.md"));
        assert!(!matches("docs/src/", "x/docs/src/a.md"));
        assert!(matches("src/*.sql", "src/a.sql"));
        assert!(!matches("src/*.sql", "src/a/b.sql"));
        assert!(matches("src/**/*.sql", "src/a/b/c.sql"));
        assert!(matches("src/**/*.sql", "src/c.sql"));
        assert!(matches("docs/**", "docs/a/b"));
        assert!(matches("LICENSE*", "license-mit"));
        assert!(matches(".*", "a/.env"));
        assert!(!matches(".*", "a/b"));
    }

    #[test]
    fn files_are_arranged_and_counted_for_reading() {
        let file = |path: &str, added: u32, binary: bool| {
            let (group, reason) = Tables::default().group_of(path, Marked::Unspecified);
            FileChange {
                path: path.to_owned(),
                added: (!binary).then_some(added),
                removed: (!binary).then_some(1),
                binary,
                group,
                reason,
                ..FileChange::default()
            }
        };
        let mut read = file("src/a/mod.rs", 2, false);
        read.read = true;
        let (files, groups, counts) = arrange(vec![
            file("Cargo.lock", 300, false),
            file("src/b.rs", 5, false),
            read,
            file("src/a.rs", 1, false),
            file("logo.png", 0, true),
            file("tests/api.rs", 10, false),
            file("Cargo.toml", 1, false),
        ]);
        let order: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            order,
            [
                "tests/api.rs",
                "logo.png",
                "src/a/mod.rs",
                "src/a.rs",
                "src/b.rs",
                "Cargo.toml",
                "Cargo.lock"
            ]
        );
        let seen: Vec<(Group, u32, u32, bool)> = groups
            .iter()
            .map(|g| (g.group, g.files, g.added, g.folded))
            .collect();
        assert_eq!(
            seen,
            [
                (Group::Tests, 1, 10, false),
                (Group::Code, 4, 8, false),
                (Group::Configuration, 1, 1, false),
                (Group::Lock, 1, 300, true),
            ]
        );
        assert_eq!(
            counts,
            Counts {
                files: 7,
                added: 319,
                removed: 6,
                binary: 1,
                folded: 1,
                read: 1,
                edited: 0,
            }
        );
    }
}
