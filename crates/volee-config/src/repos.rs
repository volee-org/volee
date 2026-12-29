//! The repositories volee knows: those of `config.lua`, which the person
//! writes, and those of `repos.json` beside it, a list volee owns for what is
//! added later (`volee repos add`). `config.lua` wins on the same name or the
//! same path, and volee never rewrites it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{ConfigError, expand, is_valid_name};

/// The name of volee's own repository list, beside `config.lua`.
pub const REPOS_FILE: &str = "repos.json";

#[derive(Debug, Default, Deserialize, Serialize)]
struct File {
    #[serde(default)]
    repos: BTreeMap<String, Entry>,
    /// The check command the person declared for a repository, by its name:
    /// one of this list or of `config.lua` (ADR 0079, 5.4).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    checks: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Entry {
    path: PathBuf,
}

/// What `repos.json` holds.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Added {
    /// The repositories by name, their paths with `~` expanded.
    pub repos: BTreeMap<String, PathBuf>,
    /// Entries that were left out, and why.
    pub skipped: Vec<String>,
    /// The check command declared for a repository, by its name.
    pub checks: BTreeMap<String, String>,
}

/// The list that goes with the configuration file at `config_file`.
pub fn repos_file(config_file: &Path) -> PathBuf {
    config_file.with_file_name(REPOS_FILE)
}

/// Reads the list at `file`; a missing one is empty.
pub fn read_added(file: &Path, home: &Path) -> Result<Added, ConfigError> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Added::default()),
        Err(source) => {
            return Err(ConfigError::Read {
                path: file.to_owned(),
                source,
            });
        }
    };
    let list: File = serde_json::from_str(&text).map_err(|error| ConfigError::Parse {
        path: file.to_owned(),
        message: error.to_string(),
    })?;
    let mut added = Added {
        checks: list.checks,
        ..Added::default()
    };
    added.checks.retain(|_, check| is_check(check));
    for (name, entry) in list.repos {
        let path = expand(&entry.path, home);
        if !is_valid_name(&name) {
            added.skipped.push(format!(
                "{}: \"{name}\" is not a repository name (letters, digits, `-`, `_` and `.`)",
                file.display()
            ));
        } else if !path.is_absolute() {
            added.skipped.push(format!(
                "{}: the path of {name} must be absolute or start with `~`",
                file.display()
            ));
        } else {
            added.repos.insert(name, path);
        }
    }
    Ok(added)
}

/// Writes the list, whole, beside its final place and renamed over it: a
/// crash never leaves half a file.
pub fn write_added(file: &Path, repos: &BTreeMap<String, PathBuf>) -> Result<(), ConfigError> {
    let error = |source| ConfigError::Write {
        path: file.to_owned(),
        source,
    };
    // The checks are not this caller's: they stay as the file has them.
    let checks = fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<File>(&text).ok())
        .map(|list| list.checks)
        .unwrap_or_default();
    let list = File {
        repos: repos
            .iter()
            .map(|(name, path)| (name.clone(), Entry { path: path.clone() }))
            .collect(),
        checks,
    };
    write_list(file, &list)
}

/// Whether `check` can be a check command: one line that says something.
pub fn is_check(check: &str) -> bool {
    !check.trim().is_empty() && !check.contains(['\n', '\r'])
}

/// Declares `check` as the check command of the repository `name`, or with
/// `None` takes the declaration back. The rest of the list stays as it is.
pub fn write_check(file: &Path, name: &str, check: Option<&str>) -> Result<(), ConfigError> {
    let mut list = match fs::read_to_string(file) {
        Ok(text) => serde_json::from_str::<File>(&text).map_err(|error| ConfigError::Parse {
            path: file.to_owned(),
            message: error.to_string(),
        })?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => File::default(),
        Err(source) => {
            return Err(ConfigError::Read {
                path: file.to_owned(),
                source,
            });
        }
    };
    match check {
        Some(check) => list.checks.insert(name.to_owned(), check.trim().to_owned()),
        None => list.checks.remove(name),
    };
    write_list(file, &list)
}

fn write_list(file: &Path, list: &File) -> Result<(), ConfigError> {
    let error = |source| ConfigError::Write {
        path: file.to_owned(),
        source,
    };
    let mut text = serde_json::to_string_pretty(list).map_err(|why| error(why.into()))?;
    text.push('\n');
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(error)?;
    }
    let temporary = file.with_extension("json.volee-tmp");
    fs::write(&temporary, text).map_err(error)?;
    fs::rename(&temporary, file).map_err(error)
}

/// The name of a repository after its directory, made of the characters a
/// name may have, with `-2`, `-3`... when `taken` says it is used.
pub fn repo_name(path: &Path, taken: impl Fn(&str) -> bool) -> String {
    let directory = path.file_name().unwrap_or_default().to_string_lossy();
    let cleaned: String = directory
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let base = if cleaned.chars().any(|c| c.is_ascii_alphanumeric()) {
        cleaned
    } else {
        "repo".to_owned()
    };
    let mut name = base.clone();
    let mut number = 1;
    while taken(&name) {
        number += 1;
        name = format!("{base}-{number}");
    }
    name
}

/// `path` with the home directory written `~`, as a person would.
pub fn with_tilde(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if !home.as_os_str().is_empty() && !rest.as_os_str().is_empty() => {
            format!("~/{}", rest.display())
        }
        _ => path.display().to_string(),
    }
}

/// The `config.lua` volee writes when there is none: the repositories, and
/// the review switched off when the person did not say yes to it. `base` is
/// never written: it would override how the base of a branch is found (ADR
/// 0046). `command` is how the person calls this program.
pub fn starting_config(
    repos: &[(String, PathBuf)],
    home: &Path,
    auto_review: bool,
    command: &str,
) -> String {
    let mut text = format!(
        "-- volee configuration (Lua). volee wrote this file once and never rewrites it:\n\
         -- it is yours to edit. Every setting is optional.\n\
         -- Docs: https://volee-org.github.io/volee/guide/configuration.html\n\
         -- `{command} repos add <path>` lists more repositories, in {REPOS_FILE} beside it.\n\
         \n\
         return {{\n"
    );
    if !repos.is_empty() {
        text.push_str("  repos = {\n");
        for (name, path) in repos {
            // Writing to a `String` cannot fail.
            let _ = writeln!(
                text,
                "    [{}] = {{ path = {} }},",
                lua_string(name),
                lua_string(&with_tilde(path, home))
            );
        }
        text.push_str("  },\n");
    }
    if !auto_review {
        text.push_str(
            "  -- No AI review on its own (it uses your quota): ask for one on a finished work.\n  \
             review = { auto = false },\n",
        );
    }
    text.push_str("}\n");
    text
}

/// `text` as a Lua string literal.
fn lua_string(text: &str) -> String {
    let mut literal = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                literal.push('\\');
                literal.push(c);
            }
            c if c.is_ascii_control() => {
                let _ = write!(literal, "\\{:03}", u32::from(c));
            }
            c => literal.push(c),
        }
    }
    literal.push('"');
    literal
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    const HOME: &str = "/home/ada";

    #[test]
    fn a_missing_list_is_empty_and_a_written_one_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config").join(REPOS_FILE);
        assert_eq!(
            read_added(&file, Path::new(HOME)).unwrap(),
            Added::default()
        );
        let repos = BTreeMap::from([("api".to_owned(), PathBuf::from("/srv/api"))]);
        write_added(&file, &repos).unwrap();
        assert_eq!(read_added(&file, Path::new(HOME)).unwrap().repos, repos);
    }

    #[test]
    fn unusable_entries_are_skipped_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(REPOS_FILE);
        fs::write(
            &file,
            r#"{ "repos": { "ok": { "path": "~/code/ok" }, "a b": { "path": "/x" },
                "rel": { "path": "code" } } }"#,
        )
        .unwrap();
        let added = read_added(&file, Path::new(HOME)).unwrap();
        assert_eq!(
            added.repos,
            BTreeMap::from([("ok".to_owned(), PathBuf::from("/home/ada/code/ok"))])
        );
        assert_eq!(added.skipped.len(), 2);
    }

    #[test]
    fn a_broken_list_does_not_lose_the_configuration() {
        let dir = tempfile::tempdir().unwrap();
        let config_file = dir.path().join("config.lua");
        fs::write(
            &config_file,
            "return { repos = { a = { path = '/srv/a' } } }",
        )
        .unwrap();
        fs::write(repos_file(&config_file), "{ nope").unwrap();
        let config = Config::load(&config_file, Path::new(HOME)).unwrap();
        assert!(config.repos.contains_key("a"));
        assert!(config.repos_warning.unwrap().contains("repos.json"));
    }

    #[test]
    fn config_lua_wins_on_a_name_and_on_a_path() {
        let dir = tempfile::tempdir().unwrap();
        let config_file = dir.path().join("config.lua");
        fs::write(
            &config_file,
            "return { repos = { api = { path = '/srv/api', base = 'develop' } } }",
        )
        .unwrap();
        write_added(
            &repos_file(&config_file),
            &BTreeMap::from([
                ("api".to_owned(), PathBuf::from("/srv/other")),
                ("twin".to_owned(), PathBuf::from("/srv/api")),
                ("web".to_owned(), PathBuf::from("/srv/web")),
            ]),
        )
        .unwrap();
        let config = Config::load(&config_file, Path::new(HOME)).unwrap();
        assert_eq!(config.repos.keys().collect::<Vec<_>>(), ["api", "web"]);
        assert_eq!(config.repos["api"].path, Path::new("/srv/api"));
        assert_eq!(config.added.iter().collect::<Vec<_>>(), ["web"]);
        assert_eq!(config.repos["web"].base, None);
    }

    #[test]
    fn the_list_counts_without_a_config_lua_and_is_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let config_file = dir.path().join("config.lua");
        let config = Config::load(&config_file, Path::new(HOME)).unwrap();
        assert!(config.current_repos().is_empty());
        let file = repos_file(&config_file);
        write_added(
            &file,
            &BTreeMap::from([("web".to_owned(), PathBuf::from("/srv/web"))]),
        )
        .unwrap();
        assert_eq!(config.current_repos().keys().collect::<Vec<_>>(), ["web"]);
        let loaded = Config::load(&config_file, Path::new(HOME)).unwrap();
        assert_eq!(loaded.repos.keys().collect::<Vec<_>>(), ["web"]);
        write_added(&file, &BTreeMap::new()).unwrap();
        assert!(loaded.current_repos().is_empty(), "a removal is seen too");
    }

    #[test]
    fn names_come_from_the_directory() {
        let none = |_: &str| false;
        assert_eq!(repo_name(Path::new("/code/api"), none), "api");
        assert_eq!(repo_name(Path::new("/code/My App"), none), "My-App");
        assert_eq!(repo_name(Path::new("/code/ééé"), none), "repo");
        assert_eq!(
            repo_name(Path::new("/code/api"), |name| name == "api"
                || name == "api-2"),
            "api-3"
        );
    }

    #[test]
    fn the_starting_config_runs_to_what_was_asked() {
        let repos = vec![
            ("api".to_owned(), PathBuf::from("/home/ada/code/api")),
            ("end".to_owned(), PathBuf::from("/srv/a \"b\" \\c")),
        ];
        let text = starting_config(&repos, Path::new(HOME), false, "volee-dev");
        assert!(text.contains("path = \"~/code/api\""), "{text}");
        assert!(text.contains("`volee-dev repos add <path>`"), "{text}");
        assert!(!text.contains("base"), "{text}");
        let config = Config::parse(&text, Path::new("config.lua"), Path::new(HOME)).unwrap();
        assert_eq!(config.repos["api"].path, Path::new("/home/ada/code/api"));
        assert_eq!(config.repos["end"].path, Path::new("/srv/a \"b\" \\c"));
        assert!(!config.review.auto && config.review.enabled);
        let reviewed = starting_config(&[], Path::new(HOME), true, "volee");
        let config = Config::parse(&reviewed, Path::new("config.lua"), Path::new(HOME)).unwrap();
        assert_eq!(config, Config::default());
    }
}
