//! The repositories worth listing: those already listed, the main checkout of
//! each open session and of the directory volee was started in, and the
//! repositories beside those, one level. The home directory is never scanned
//! and never proposed.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use volee_config::{Config, repo_name};
use volee_git::{Git, GitCli};

use crate::hooks::{self, SettingsFile};
use crate::{Input, Listed, Session};

/// The file volee's hooks are written in.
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
    /// The branch work starts from, as far as git says.
    pub default_branch: Option<String>,
    /// `origin/HEAD` or `main checkout`.
    pub default_branch_from: Option<&'static str>,
    /// The hooks of the repository's two settings files.
    pub settings: Vec<SettingsFile>,
    /// Whether git leaves the hooks file out, so that its token is not
    /// committed; absent when git does not say.
    pub hooks_file_ignored: Option<bool>,
}

pub(crate) struct Found {
    pub(crate) sessions: Vec<Session>,
    pub(crate) repositories: Vec<Repository>,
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

    // Those the neighbours are looked for around.
    let mut seeds = BTreeSet::new();
    let mut sessions = Vec::new();
    for session in listed {
        let tree = tree_of(&git, &session.directory, problems);
        let reached = reached(user, tree.as_ref(), port);
        sessions.push(Session {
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
            seeds.insert(tree.main);
        }
    }
    if let Some(tree) = tree_of(&git, &input.cwd, problems)
        && tree.main != home
    {
        candidates.see(&tree.main, format!("{} was started in it", input.command));
        candidates.at(&tree.main).started_here = true;
        seeds.insert(tree.main);
    }

    for typed in &input.typed {
        if let Some(tree) = tree_of(&git, typed, problems) {
            candidates.see(&tree.main, "you typed its path".to_owned());
        }
    }

    for seed in &seeds {
        let Some(parent) = seed.parent() else {
            continue;
        };
        // Beside a repository that sits in the home directory, or above it,
        // there is the whole home: that is a scan, and volee does not.
        if parent.parent().is_none() || home.starts_with(parent) {
            continue;
        }
        let beside = seed.file_name().unwrap_or_default().to_string_lossy();
        for path in neighbours(parent) {
            if path != *seed && path != home && !seeds.contains(&path) {
                candidates.see(&path, format!("beside {beside}"));
            }
        }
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
            let (default_branch, default_branch_from) = default_branch(&git, &path);
            let settings = if exists {
                [".claude/settings.json", HOOKS_FILE]
                    .iter()
                    .map(|file| hooks::read(&path.join(file)))
                    .collect()
            } else {
                Vec::new()
            };
            for file in &settings {
                if let Some(problem) = &file.problem {
                    problems.push(format!("{} {problem}: skipped", file.file));
                }
            }
            Repository {
                hooks_file_ignored: git.is_ignored(&path, Path::new(HOOKS_FILE)).ok(),
                name,
                path,
                exists,
                listed_in,
                seen: candidate.seen,
                sessions: candidate.sessions,
                started_here: candidate.started_here,
                default_branch,
                default_branch_from,
                settings,
            }
        })
        .collect();

    Found {
        sessions,
        repositories,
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

/// The main checkouts directly in `parent`.
fn neighbours(parent: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(parent)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .filter(|path| path.join(".git").is_dir())
        .map(|path| canonical(&path))
        .collect();
    found.sort();
    found
}

fn default_branch(git: &GitCli, repo: &Path) -> (Option<String>, Option<&'static str>) {
    if let Ok(Some(branch)) = git.remote_default(repo) {
        return (Some(branch), Some("origin/HEAD"));
    }
    match git
        .repo_info(repo)
        .map(|info| info.and_then(|info| info.branch))
    {
        Ok(Some(branch)) => (Some(branch), Some("main checkout")),
        _ => (None, None),
    }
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
