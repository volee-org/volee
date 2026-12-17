//! The repositories worth listing: those already listed, the main checkout of
//! each open session and of the directory volee was started in, those that
//! hold the mark of an AI (`CLAUDE.md`, `.codex/`, ...) found by a bounded
//! search, and the places the history of an AI names (ADR 0023). The home
//! directory is never proposed.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use volee_config::{Config, repo_name};
use volee_git::{Git, GitCli};

use crate::hooks::{self, SettingsFile};
use crate::{Input, Listed, Session, ais};

/// The file volee's own hooks used to be written in, per repository: read to
/// tell whether a session is followed.
const HOOKS_FILE: &str = ".claude/settings.local.json";

/// One repository.
#[derive(Clone, Debug, Serialize)]
pub struct Repository {
    /// Its listed name, else the one it would be listed under.
    pub name: String,
    /// Its main checkout.
    pub path: PathBuf,
    /// Whether the directory is there.
    pub exists: bool,
    /// `config.lua` or `repos.json` when it is listed.
    pub listed_in: Option<&'static str>,
    /// Why it was found.
    pub seen: Vec<String>,
    /// How many open sessions run in it or in one of its worktrees.
    pub sessions: usize,
    /// Whether volee was started in it (or in one of its worktrees).
    pub started_here: bool,
    /// The AIs that left a mark in it or whose history names it.
    pub ais: Vec<&'static str>,
    /// The marks of AIs in it, as named on disk (`CLAUDE.md`, `.codex`...).
    pub marks: Vec<&'static str>,
}

pub(crate) struct Found {
    pub(crate) sessions: Vec<Session>,
    pub(crate) repositories: Vec<Repository>,
    /// How many places each AI's history names that still exist.
    pub(crate) history: Vec<(&'static str, usize)>,
}

/// The work tree a directory is in: its own root, and the main checkout.
struct Tree {
    root: PathBuf,
    main: PathBuf,
}

fn tree_of(git: &GitCli, directory: &Path, problems: &mut Vec<String>) -> Option<Tree> {
    if !directory.is_dir() {
        return None;
    }
    match git.repo_info(directory) {
        Ok(Some(info)) => {
            // A bare repository has no checkout to write anything in.
            info.main_checkout.join(".git").exists().then(|| Tree {
                main: canonical(&info.main_checkout),
                root: info.top_level,
            })
        }
        Ok(None) => None,
        Err(error) => {
            problems.push(format!("{}: {error}", directory.display()));
            None
        }
    }
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// The candidates, in the order they were first seen.
#[derive(Default)]
struct Candidates(Vec<Candidate>);

struct Candidate {
    path: PathBuf,
    listed: Option<(String, &'static str)>,
    seen: Vec<String>,
    sessions: usize,
    started_here: bool,
    history: Vec<&'static str>,
}

impl Candidates {
    fn at(&mut self, path: &Path) -> &mut Candidate {
        let index = self
            .0
            .iter()
            .position(|c| c.path == path)
            .unwrap_or_else(|| {
                self.0.push(Candidate {
                    path: path.to_owned(),
                    listed: None,
                    seen: Vec::new(),
                    sessions: 0,
                    started_here: false,
                    history: Vec::new(),
                });
                self.0.len() - 1
            });
        &mut self.0[index]
    }

    fn see(&mut self, path: &Path, why: String) {
        let seen = &mut self.at(path).seen;
        if !seen.contains(&why) {
            seen.push(why);
        }
    }
}

// One source of candidates after another, then what each one is.
#[allow(clippy::too_many_lines)]
pub(crate) fn find(
    input: &Input,
    home: &Path,
    config: &Config,
    listed: &[Listed],
    user: &SettingsFile,
    problems: &mut Vec<String>,
) -> Found {
    let git = git(input, home);
    let port = config.hooks.port;
    let home = canonical(home);
    let mut candidates = Candidates::default();

    for (name, repo) in &config.repos {
        let from = if config.added.contains(name) {
            volee_config::REPOS_FILE
        } else {
            volee_config::CONFIG_FILE
        };
        let path = canonical(&repo.path);
        candidates.at(&path).listed = Some((name.clone(), from));
        candidates.see(&path, format!("listed in {from}"));
    }

    let mut sessions = Vec::new();
    for session in listed {
        let tree = tree_of(&git, &session.directory, problems);
        let reached = reached(user, tree.as_ref(), port);
        sessions.push(Session {
            id: session.id.clone(),
            name: session.name.clone(),
            directory: session.directory.display().to_string(),
            status: session.status,
            hooks: reached,
        });
        if let Some(tree) = tree
            && tree.main != home
        {
            candidates.see(&tree.main, "a session runs there".to_owned());
            candidates.at(&tree.main).sessions += 1;
        }
    }
    if let Some(tree) = tree_of(&git, &input.cwd, problems)
        && tree.main != home
    {
        candidates.see(&tree.main, format!("{} was started in it", input.command));
        candidates.at(&tree.main).started_here = true;
    }

    // The marks of AIs in the repositories below the home directory.
    let scan = ais::scan(&home);
    if scan.cut {
        problems.push(
            "the search for projects stopped early (too many folders): some may be missing"
                .to_owned(),
        );
    }
    for path in scan.repositories {
        let path = canonical(&path);
        if path != home {
            candidates.at(&path);
        }
    }

    // What each AI's history says it worked in.
    let mut history = Vec::new();
    for id in ais::ids() {
        let mut places = 0;
        for place in ais::history(id, &home) {
            places += 1;
            let Some(main) = ais::repository_of(&place, &home) else {
                continue;
            };
            let main = canonical(&main);
            if main != home {
                let candidate = candidates.at(&main);
                if !candidate.history.contains(&id) {
                    candidate.history.push(id);
                }
            }
        }
        history.push((id, places));
    }

    let mut taken: BTreeSet<String> = config.repos.keys().cloned().collect();
    let repositories = candidates
        .0
        .into_iter()
        .map(|candidate| {
            let (name, listed_in) = if let Some((name, from)) = candidate.listed {
                (name, Some(from))
            } else {
                let name = repo_name(&candidate.path, |name| taken.contains(name));
                taken.insert(name.clone());
                (name, None)
            };
            let path = candidate.path;
            let exists = path.is_dir();
            let marked = if exists {
                ais::marks_of(&path)
            } else {
                ais::Marked::default()
            };
            let mut seen = candidate.seen;
            if !marked.files.is_empty() {
                seen.push(format!("holds {}", marked.files.join(", ")));
            }
            let mut ais = marked.ais;
            for id in &candidate.history {
                seen.push(format!("{} worked there", ai_name(id)));
                if !ais.contains(id) {
                    ais.push(id);
                }
            }
            Repository {
                name,
                path,
                exists,
                listed_in,
                seen,
                sessions: candidate.sessions,
                started_here: candidate.started_here,
                ais,
                marks: marked.files,
            }
        })
        .collect();

    Found {
        sessions,
        repositories,
        history,
    }
}

fn ai_name(id: &str) -> &'static str {
    match id {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "gemini" => "Gemini CLI",
        "cursor" => "Cursor",
        "opencode" => "OpenCode",
        "aider" => "Aider",
        _ => "an AI",
    }
}

/// git with the person's home, so that their own ignore rules apply.
fn git(input: &Input, home: &Path) -> GitCli {
    let program = volee_mux::find_program("git", &input.env);
    let git = program.map_or_else(GitCli::new, GitCli::with_program);
    let configuration = input
        .env
        .get("XDG_CONFIG_HOME")
        .map_or_else(|| home.join(".config"), PathBuf::from);
    git.env("HOME", home).env("XDG_CONFIG_HOME", configuration)
}

/// Whether volee's hooks reach a session: those of the person's settings, of
/// the work tree it runs in (its committed settings), or of the repository's
/// main checkout, whose local settings Claude Code reads for every work tree.
fn reached(user: &SettingsFile, tree: Option<&Tree>, port: u16) -> &'static str {
    let mut files = vec![user.clone()];
    let root = tree.map(|tree| tree.root.as_path());
    if let Some(tree) = tree {
        files.push(hooks::read(&tree.root.join(".claude/settings.json")));
        files.push(hooks::read(&tree.root.join(HOOKS_FILE)));
        if tree.main != tree.root {
            files.push(hooks::read(&tree.main.join(".claude/settings.json")));
            files.push(hooks::read(&tree.main.join(HOOKS_FILE)));
        }
    }
    // A command hook names no port: it finds the daemon of its home itself.
    if files
        .iter()
        .any(|file| file.volee_commands > 0 || file.volee_ports.contains(&port))
    {
        "yes"
    } else if files.iter().any(|file| file.volee > 0) {
        "another port"
    } else if root.is_none() {
        "not a repository"
    } else {
        "no"
    }
}
