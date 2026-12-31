//! The parts a change touches (ADR 0086, point 9), read from git: what the
//! manifests of the repository declare at the two commits of the change.
//!
//! A part is a package: a `Cargo.toml` with a `[package]`, or a
//! `package.json` with a name. Each commit is read in two commands: the list
//! of its files with their sizes, then the content of its manifests, one
//! after the other. The worktree is never read.

use std::path::Path;

use volee_core::change::FileChange;
use volee_core::parts::{self, Declared, PartKind, Parts};

use crate::GitCli;
use crate::error::GitError;

/// How many manifests are read at one commit; a repository with more says so.
const MANIFESTS: usize = 600;

/// How large a manifest may be to be read.
const MANIFEST_BYTES: usize = 512 * 1024;

/// How many manifests one `git show` prints.
const AT_ONCE: usize = 100;

/// Folders whose manifests are not parts of the repository.
const NOT_PARTS: [&str; 4] = ["node_modules", "vendor", "target", "third_party"];

impl GitCli {
    /// What the change from `from` to `to` does to the parts of the
    /// repository; `files` are the files of that change.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn change_parts(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
        files: &[FileChange],
    ) -> Result<Parts, GitError> {
        let mut notes = Vec::new();
        let before = self.declared(dir, from, &mut notes)?;
        let after = self.declared(dir, to, &mut notes)?;
        notes.sort();
        notes.dedup();
        Ok(Parts {
            from: from.to_owned(),
            to: to.to_owned(),
            notes,
            ..parts::touched(&before, &after, files)
        })
    }

    /// What the manifests of the repository declare at `commit`.
    fn declared(
        &self,
        dir: &Path,
        commit: &str,
        notes: &mut Vec<String>,
    ) -> Result<Vec<Declared>, GitError> {
        let listed = self
            .git(dir)
            .args(["ls-tree", "-r", "-l", "-z", "--end-of-options", commit])
            .stdout()?;
        let mut manifests = manifests(&listed);
        if manifests.len() > MANIFESTS {
            notes.push(format!(
                "this repository has more than {MANIFESTS} manifests: only the first are read"
            ));
            manifests.truncate(MANIFESTS);
        }
        let mut declared = Vec::new();
        for some in manifests.chunks(AT_ONCE) {
            // The contents come one after the other: the sizes cut them.
            let shown = self
                .git(dir)
                .args(["show", "--no-textconv", "--end-of-options"])
                .args(some.iter().map(|(path, _)| format!("{commit}:{path}")))
                .stdout()?;
            let mut at = 0;
            for (path, size) in some {
                let Some(content) = shown.get(at..at + size) else {
                    notes.push("volee could not read every manifest".to_owned());
                    break;
                };
                at += size;
                match read(path, &String::from_utf8_lossy(content)) {
                    Ok(Some(part)) => declared.push(part),
                    Ok(None) => {}
                    Err(()) => notes.push(format!("volee could not read {path}")),
                }
            }
        }
        Ok(declared)
    }
}

/// The manifests in the output of `git ls-tree -r -l -z`, with their sizes.
fn manifests(listed: &[u8]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for entry in listed.split(|byte| *byte == 0) {
        // `<mode> blob <object> <size>\t<path>`.
        let Some(tab) = entry.iter().position(|byte| *byte == b'\t') else {
            continue;
        };
        let (head, path) = (&entry[..tab], String::from_utf8_lossy(&entry[tab + 1..]));
        let name = path.rsplit('/').next().unwrap_or(&path);
        if !matches!(name, "Cargo.toml" | "package.json")
            || path.split('/').any(|folder| NOT_PARTS.contains(&folder))
        {
            continue;
        }
        let head = String::from_utf8_lossy(head);
        let mut fields = head.split_ascii_whitespace();
        let (Some(_), Some("blob"), Some(_), Some(size)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        match size.parse::<usize>() {
            Ok(size) if size <= MANIFEST_BYTES => found.push((path.into_owned(), size)),
            _ => {}
        }
    }
    found
}

/// What the manifest at `path` declares: `None` when it declares no package
/// (the root of a workspace), an error when it cannot be read.
fn read(path: &str, content: &str) -> Result<Option<Declared>, ()> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let declared = if name == "Cargo.toml" {
        cargo(content)?
    } else {
        npm(content)?
    };
    Ok(declared.map(|(name, kind, needs)| Declared {
        name,
        path: folder.to_owned(),
        kind,
        needs,
    }))
}

type Package = (String, PartKind, Vec<String>);

/// The package of a `Cargo.toml` and the names it depends on, in every
/// table of dependencies. A dependency renamed with `package` counts under
/// the name of its package.
fn cargo(content: &str) -> Result<Option<Package>, ()> {
    let manifest = content.parse::<toml::Table>().map_err(|_| ())?;
    let Some(name) = manifest
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
    else {
        return Ok(None);
    };
    let mut needs = Vec::new();
    let mut tables: Vec<&toml::Table> = vec![&manifest];
    // `[target.'cfg(unix)'.dependencies]`.
    if let Some(toml::Value::Table(targets)) = manifest.get("target") {
        tables.extend(targets.values().filter_map(toml::Value::as_table));
    }
    for table in tables {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let Some(toml::Value::Table(dependencies)) = table.get(kind) else {
                continue;
            };
            for (key, value) in dependencies {
                let package = value.get("package").and_then(toml::Value::as_str);
                needs.push(package.unwrap_or(key).to_owned());
            }
        }
    }
    needs.sort();
    needs.dedup();
    Ok(Some((name.to_owned(), PartKind::Cargo, needs)))
}

/// The package of a `package.json` and the names it depends on.
fn npm(content: &str) -> Result<Option<Package>, ()> {
    let manifest: serde_json::Value = serde_json::from_str(content).map_err(|_| ())?;
    let Some(name) = manifest.get("name").and_then(serde_json::Value::as_str) else {
        return Ok(None);
    };
    let mut needs = Vec::new();
    for kind in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        if let Some(dependencies) = manifest.get(kind).and_then(serde_json::Value::as_object) {
            needs.extend(dependencies.keys().cloned());
        }
    }
    needs.sort();
    needs.dedup();
    Ok(Some((name.to_owned(), PartKind::Npm, needs)))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use volee_core::change::Limits;
    use volee_core::parts::LinkChange;
    use volee_core::reading::Tables;

    use super::*;
    use crate::change::TreeQuery;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    fn write(dir: &Path, file: &str, content: &str) {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn commit(dir: &Path, subject: &str) {
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", subject]);
    }

    #[test]
    fn the_parts_of_a_workspace_and_the_link_a_change_adds() {
        let bench = tempfile::tempdir().unwrap();
        let dir = bench.path();
        git(dir, &["init", "-q", "-b", "main"]);
        write(dir, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
        write(
            dir,
            "crates/core/Cargo.toml",
            "[package]\nname = \"app-core\"\n[dependencies]\nserde = \"1\"\n",
        );
        write(
            dir,
            "crates/git/Cargo.toml",
            "[package]\nname = \"app-git\"\n[dependencies]\napp-core.workspace = true\n",
        );
        write(
            dir,
            "crates/cli/Cargo.toml",
            "[package]\nname = \"app-cli\"\n\
             [target.'cfg(unix)'.dependencies]\ncore = { package = \"app-core\", path = \"../core\" }\n",
        );
        write(
            dir,
            "ui/package.json",
            r#"{"name":"@app/ui","dependencies":{"react":"19"}}"#,
        );
        write(
            dir,
            "ui/node_modules/react/package.json",
            r#"{"name":"react"}"#,
        );
        write(dir, "crates/core/src/lib.rs", "pub fn a() {}\n");
        write(dir, "crates/git/src/lib.rs", "pub fn b() {}\n");
        commit(dir, "start");
        git(dir, &["checkout", "-q", "-b", "work"]);
        write(
            dir,
            "crates/core/src/lib.rs",
            "pub fn a() {}\npub fn more() {}\n",
        );
        write(
            dir,
            "crates/git/src/lib.rs",
            "pub fn b() {}\n// one\n// two\n",
        );
        write(
            dir,
            "crates/cli/Cargo.toml",
            "[package]\nname = \"app-cli\"\n[dependencies]\napp-git = { path = \"../git\" }\n\
             [target.'cfg(unix)'.dependencies]\ncore = { package = \"app-core\", path = \"../core\" }\n",
        );
        write(dir, "README.md", "# App\n");
        commit(dir, "the work");

        let cli = GitCli::new()
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
        let query = TreeQuery {
            base: "main",
            to: "work",
            since: None,
            worktree: false,
            counts: true,
        };
        let tree = cli
            .change_tree(dir, &query, &Tables::default(), Limits::default())
            .unwrap();
        let parts = cli
            .change_parts(dir, &tree.from, &tree.to, &tree.files)
            .unwrap();
        let seen: Vec<(&str, &str, u32, u32)> = parts
            .parts
            .iter()
            .map(|part| {
                (
                    part.name.as_str(),
                    part.path.as_str(),
                    part.files,
                    part.added,
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("app-cli", "crates/cli", 1, 2),
                ("app-git", "crates/git", 1, 2),
                ("app-core", "crates/core", 1, 1)
            ]
        );
        // Four packages: what is under node_modules is not one of them.
        assert_eq!((parts.declared, parts.touched, parts.outside), (4, 3, 1));
        let links: Vec<(&str, &str, LinkChange)> = parts
            .links
            .iter()
            .map(|link| (link.from.as_str(), link.to.as_str(), link.change))
            .collect();
        assert_eq!(
            links,
            [
                ("app-cli", "app-core", LinkChange::Kept),
                ("app-cli", "app-git", LinkChange::Added),
                ("app-git", "app-core", LinkChange::Kept),
            ]
        );
        assert!(parts.notes.is_empty() && parts.worth_drawing());
        assert_eq!((parts.from, parts.to), (tree.from, tree.to));
    }

    #[test]
    fn a_manifest_that_cannot_be_read_is_said_and_the_others_are_read() {
        assert_eq!(read("a/Cargo.toml", "[package\nname ="), Err(()));
        assert_eq!(read("Cargo.toml", "[workspace]\nmembers = []\n"), Ok(None));
        assert_eq!(read("ui/package.json", "{}"), Ok(None));
        let package = read(
            "web/package.json",
            r#"{"name":"web","devDependencies":{"@app/ui":"workspace:*"},"dependencies":{"a":"1"}}"#,
        )
        .unwrap()
        .unwrap();
        assert_eq!(package.path, "web");
        assert_eq!(package.kind, PartKind::Npm);
        assert_eq!(package.needs, ["@app/ui", "a"]);
    }

    #[test]
    fn only_manifests_of_the_repository_are_listed() {
        let listed = b"100644 blob aaaa      12\tCargo.toml\0\
100644 blob bbbb     120\tcrates/a/Cargo.toml\0\
100644 blob cccc      40\tcrates/a/src/Cargo.toml.rs\0\
100644 blob dddd      40\tweb/node_modules/x/package.json\0\
160000 commit eeee       -\tsub\0\
100644 blob ffff 9999999\tbig/package.json\0\
100644 blob 1111      33\twith space/package.json\0";
        assert_eq!(
            manifests(listed),
            [
                ("Cargo.toml".to_owned(), 12),
                ("crates/a/Cargo.toml".to_owned(), 120),
                ("with space/package.json".to_owned(), 33)
            ]
        );
    }
}
