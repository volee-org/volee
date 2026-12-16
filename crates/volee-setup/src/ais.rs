//! The coding AIs of the machine, found without favouring one (ADR 0023).
//!
//! Three things are read, all read only and all bounded: the program of each
//! AI on the `PATH`, the marks each one leaves in git repositories
//! (`.claude/`, `CLAUDE.md`, `.codex/`, `GEMINI.md`, ...) and the history of
//! the AI, as the names of the places it worked in. Only Claude Code has a
//! history reader: the others have the same shape and no implementation yet.
//!
//! The search for marks never scans the disk: it starts at the home
//! directory, goes at most [`DEPTH`] folders down, stops at a repository,
//! skips hidden folders and the ones that only hold what is built or
//! installed, and gives up after [`ENTRIES`] folders read.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use volee_mux::Vars;

/// How many folders below the home directory the search goes.
const DEPTH: usize = 4;
/// How many folders it reads before it stops and says so.
const ENTRIES: usize = 30_000;
/// Folders that hold what is built, installed or the system's, never work.
const SKIPPED: &[&str] = &[
    "node_modules",
    "Library",
    "target",
    "vendor",
    "venv",
    "dist",
    "build",
    "Applications",
    "Movies",
    "Music",
    "Pictures",
    "Public",
    "Downloads",
];

/// One AI volee knows by name.
struct Known {
    /// Its stable name.
    id: &'static str,
    /// As people write it.
    name: &'static str,
    /// The programs that start it.
    programs: &'static [&'static str],
    /// What it leaves in a repository.
    marks: &'static [&'static str],
}

/// The AIs, Claude Code first. The only one volee works with today is the
/// first (see [`Ai::usable`]); the others are named, not used.
const KNOWN: &[Known] = &[
    Known {
        id: "claude",
        name: "Claude Code",
        programs: &["claude"],
        marks: &[".claude", "CLAUDE.md"],
    },
    Known {
        id: "codex",
        name: "Codex",
        programs: &["codex"],
        marks: &[".codex"],
    },
    Known {
        id: "gemini",
        name: "Gemini CLI",
        programs: &["gemini"],
        marks: &[".gemini", "GEMINI.md"],
    },
    Known {
        id: "cursor",
        name: "Cursor",
        programs: &["cursor-agent"],
        marks: &[".cursor", ".cursorrules"],
    },
    Known {
        id: "opencode",
        name: "OpenCode",
        programs: &["opencode"],
        marks: &[".opencode", "opencode.json"],
    },
    Known {
        id: "aider",
        name: "Aider",
        programs: &["aider"],
        marks: &[".aider.conf.yml", ".aiderignore"],
    },
];

/// Marks that belong to no AI in particular: several read the same file.
const SHARED_MARKS: &[&str] = &["AGENTS.md"];

/// One AI.
#[derive(Clone, Debug, Serialize)]
pub struct Ai {
    /// Its stable name: `claude`, `codex`, ...
    pub id: &'static str,
    /// As people write it.
    pub name: &'static str,
    /// Whether one of its programs is on the `PATH`.
    pub installed: bool,
    /// Repositories that hold one of its marks.
    pub projects: usize,
    /// Places its history says it worked in (those still there).
    pub history: usize,
    /// Whether volee can work with it: Claude Code, in a version it knows.
    pub usable: bool,
    /// Why it cannot be used, when it cannot.
    pub why_not: Option<String>,
}

/// What the search found in one repository.
#[derive(Clone, Debug, Default)]
pub(crate) struct Marked {
    /// The ids of the AIs that left a mark, then those of shared marks.
    pub(crate) ais: Vec<&'static str>,
    /// The marks themselves, as named on disk.
    pub(crate) files: Vec<&'static str>,
}

/// The marks of the AIs in the repository at `path`.
pub(crate) fn marks_of(path: &Path) -> Marked {
    let mut marked = Marked::default();
    for known in KNOWN {
        for mark in known.marks {
            if path.join(mark).exists() {
                if !marked.ais.contains(&known.id) {
                    marked.ais.push(known.id);
                }
                marked.files.push(mark);
            }
        }
    }
    for mark in SHARED_MARKS {
        if path.join(mark).exists() {
            marked.files.push(mark);
        }
    }
    marked
}

/// The result of the search for marks.
#[derive(Debug, Default)]
pub(crate) struct Scan {
    /// Main checkouts that hold at least one mark, sorted.
    pub(crate) repositories: Vec<PathBuf>,
    /// Whether the search stopped before it had read everything.
    pub(crate) cut: bool,
}

/// Looks for repositories with a mark of an AI below `home`.
pub(crate) fn scan(home: &Path) -> Scan {
    let mut scan = Scan::default();
    let mut read = 0;
    let mut pending = vec![(home.to_owned(), 0_usize)];
    while let Some((folder, depth)) = pending.pop() {
        read += 1;
        if read > ENTRIES {
            scan.cut = true;
            break;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            // `file_type` does not follow a link: a link is never entered.
            if name.starts_with('.')
                || SKIPPED.contains(&name.as_str())
                || !entry.file_type().is_ok_and(|kind| kind.is_dir())
            {
                continue;
            }
            let path = entry.path();
            if path.join(".git").is_dir() {
                if !marks_of(&path).files.is_empty() {
                    scan.repositories.push(path);
                }
            } else if depth + 1 < DEPTH {
                pending.push((path, depth + 1));
            }
        }
    }
    scan.repositories.sort();
    scan
}

/// What the AIs did on this machine, as the places they worked in.
pub(crate) fn history(id: &str, home: &Path) -> Vec<PathBuf> {
    match id {
        "claude" => claude_history(home),
        // The others keep a history too; reading it is not done yet.
        _ => Vec::new(),
    }
}

/// The places Claude Code worked in, from the names of the folders of
/// `~/.claude/projects` and never their content (ADR 0023). A name is the path
/// with every character that is not a letter or a digit written `-`, so the
/// path is found again by looking at what exists.
fn claude_history(home: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(home.join(".claude/projects")) else {
        return Vec::new();
    };
    let mut places: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            decode(&name)
        })
        .collect();
    places.sort();
    places.dedup();
    places
}

fn encode(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// The folder an encoded name stands for, when there is one.
pub(crate) fn decode(name: &str) -> Option<PathBuf> {
    resolve(Path::new("/"), name.strip_prefix('-')?)
}

/// `rest` (the encoded path below `folder`) as an existing path.
fn resolve(folder: &Path, rest: &str) -> Option<PathBuf> {
    if rest.is_empty() {
        return Some(folder.to_owned());
    }
    let mut names: Vec<(String, PathBuf)> = fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| (encode(&entry.file_name().to_string_lossy()), entry.path()))
        .filter(|(encoded, _)| {
            rest == encoded
                || rest
                    .strip_prefix(encoded.as_str())
                    .is_some_and(|after| after.starts_with('-'))
        })
        .collect();
    // The longest name first: `my-app` before `my`.
    names.sort_by_key(|(encoded, _)| std::cmp::Reverse(encoded.len()));
    names.into_iter().find_map(|(encoded, path)| {
        // One `-` stands for the `/` between two names.
        let after = rest[encoded.len()..].strip_prefix('-').unwrap_or("");
        resolve(&path, after)
    })
}

/// The main checkout a place of history belongs to, found without running
/// anything: the work trees volee's agents use live in `.claude/worktrees` of
/// their repository, and a folder inside a repository belongs to it. `None`
/// when it is no repository or is the home directory.
pub(crate) fn repository_of(place: &Path, home: &Path) -> Option<PathBuf> {
    let text = place.to_string_lossy();
    let main = match text.find("/.claude/worktrees/") {
        Some(at) => PathBuf::from(&text[..at]),
        None => place.to_owned(),
    };
    main.ancestors()
        .take_while(|folder| *folder != home && folder.parent().is_some())
        .find(|folder| folder.join(".git").is_dir())
        .map(Path::to_owned)
}

/// Every AI volee knows, with what was found of it.
pub(crate) fn list(
    env: &Vars,
    claude: &crate::Claude,
    repositories: &[crate::Repository],
    history_counts: &[(&'static str, usize)],
) -> Vec<Ai> {
    KNOWN
        .iter()
        .map(|known| {
            let installed = known
                .programs
                .iter()
                .any(|program| volee_mux::find_program(program, env).is_some());
            let usable = known.id == "claude" && claude.supported;
            let why_not = if usable {
                None
            } else if known.id == "claude" {
                Some(match &claude.version {
                    None => claude.how.clone(),
                    Some(version) => format!("{version} is too old, {} is needed", claude.minimum),
                })
            } else {
                Some("not supported yet".to_owned())
            };
            Ai {
                id: known.id,
                name: known.name,
                installed,
                projects: repositories
                    .iter()
                    .filter(|repository| repository.ais.contains(&known.id))
                    .count(),
                history: history_counts
                    .iter()
                    .find(|(id, _)| *id == known.id)
                    .map_or(0, |(_, count)| *count),
                usable,
                why_not,
            }
        })
        .filter(|ai| ai.installed || ai.projects > 0 || ai.history > 0 || ai.id == "claude")
        .collect()
}

/// The ids of the AIs volee knows.
pub(crate) fn ids() -> impl Iterator<Item = &'static str> {
    KNOWN.iter().map(|known| known.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn repository(root: &Path, at: &str, marks: &[&str]) -> PathBuf {
        let path = root.join(at);
        fs::create_dir_all(path.join(".git")).unwrap();
        for mark in marks {
            if mark.ends_with('/') {
                fs::create_dir_all(path.join(mark)).unwrap();
            } else {
                fs::write(path.join(mark), "").unwrap();
            }
        }
        path
    }

    #[test]
    fn the_marks_of_each_ai_are_told_apart_and_agents_md_belongs_to_none() {
        let dir = tree();
        let both = repository(
            dir.path(),
            "both",
            &[".claude/", "CLAUDE.md", ".codex/", "AGENTS.md"],
        );
        let marked = marks_of(&both);
        assert_eq!(marked.ais, ["claude", "codex"]);
        assert_eq!(
            marked.files,
            [".claude", "CLAUDE.md", ".codex", "AGENTS.md"]
        );
        let shared = repository(dir.path(), "shared", &["AGENTS.md"]);
        let marked = marks_of(&shared);
        assert_eq!(marked.ais.len(), 0);
        assert_eq!(marked.files, ["AGENTS.md"]);
    }

    #[test]
    fn the_search_is_bounded_and_never_enters_what_it_must_not() {
        let dir = tree();
        let home = dir.path();
        let near = repository(home, "Developer/Labs/api", &["CLAUDE.md"]);
        repository(home, "Developer/Labs/plain", &[]);
        repository(home, ".hidden/secret", &["CLAUDE.md"]);
        repository(home, "Library/Caches/x", &["CLAUDE.md"]);
        repository(home, "code/node_modules/dep", &["CLAUDE.md"]);
        repository(home, "a/b/c/d/too-deep", &["CLAUDE.md"]);
        // Never entered below a repository: its worktrees are not repositories.
        repository(&near, ".claude/worktrees/x", &["CLAUDE.md"]);
        let found = scan(home);
        assert_eq!(found.repositories, [near]);
        assert!(!found.cut);
    }

    #[test]
    fn a_link_is_never_followed() {
        let dir = tree();
        let home = dir.path().join("home");
        let outside = dir.path().join("outside");
        repository(&outside, "api", &["CLAUDE.md"]);
        fs::create_dir_all(&home).unwrap();
        std::os::unix::fs::symlink(&outside, home.join("link")).unwrap();
        assert_eq!(scan(&home).repositories.len(), 0);
    }

    #[test]
    fn a_name_of_history_is_found_again_as_a_path() {
        let dir = tree();
        let root = dir.path().canonicalize().unwrap();
        // `-` stands for a slash, a dot, an underscore and a dash alike.
        let wanted = root.join("my-app/.claude/worktrees/fix_it.v2");
        fs::create_dir_all(&wanted).unwrap();
        fs::create_dir_all(root.join("my/app")).unwrap();
        let name = encode(&wanted.to_string_lossy());
        assert!(name.starts_with('-'));
        assert_eq!(decode(&name), Some(wanted.clone()));
        assert_eq!(decode(&encode("/no/such/place/at/all")), None);
        assert_eq!(decode("not-a-name"), None);
    }

    #[test]
    fn the_history_is_read_from_the_names_of_the_folders_only() {
        let dir = tree();
        let home = dir.path().canonicalize().unwrap().join("home");
        let api = repository(&home, "code/api", &[]);
        let tree = api.join(".claude/worktrees/fix");
        fs::create_dir_all(&tree).unwrap();
        let projects = home.join(".claude/projects");
        fs::create_dir_all(projects.join(encode(&api.to_string_lossy()))).unwrap();
        fs::create_dir_all(projects.join(encode(&tree.to_string_lossy()))).unwrap();
        // The folder holds a transcript; it is not read.
        fs::write(
            projects
                .join(encode(&api.to_string_lossy()))
                .join("s.jsonl"),
            "secret",
        )
        .unwrap();
        fs::create_dir_all(projects.join(encode("/gone/away"))).unwrap();
        let places = claude_history(&home);
        assert_eq!(places, [api.clone(), tree.clone()]);
        assert_eq!(repository_of(&tree, &home), Some(api.clone()));
        assert_eq!(repository_of(&api, &home), Some(api));
        assert_eq!(repository_of(&home, &home), None);
        assert_eq!(history("codex", &home).len(), 0);
    }
}
