//! The detection against a home of its own: temporary repositories, a `PATH`
//! of empty files and a runner that answers for them.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use volee_harness::{CommandRunner, Invocation, Output, RunError};
use volee_mux::Vars;

use super::*;

/// Answers `--version` and `agents --json`.
#[derive(Debug)]
struct Programs {
    claude: &'static str,
    sessions: String,
}

impl CommandRunner for Programs {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        let program = invocation
            .program
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let args = invocation.args_lossy().join(" ");
        Ok(match (program.as_ref(), args.as_str()) {
            ("claude", "--version") => Output::success(format!("{} (Claude Code)\n", self.claude)),
            ("claude", "agents --json") => Output::success(self.sessions.clone()),
            (_, "--version") => Output::success("delta 0.18.2\n"),
            _ => Output::failure(1, "unexpected"),
        })
    }
}

struct World {
    _dir: tempfile::TempDir,
    home: PathBuf,
    env: Vars,
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap().join("home");
        let bin = home.join("bin");
        fs::create_dir_all(&bin).unwrap();
        for program in ["claude", "delta", "nvim", "tmux"] {
            fs::write(bin.join(program), "").unwrap();
        }
        let env = Vars::from([
            ("HOME".to_owned(), home.display().to_string()),
            ("PATH".to_owned(), bin.display().to_string()),
            ("TMUX".to_owned(), "/tmp/tmux,1,0".to_owned()),
        ]);
        Self {
            _dir: dir,
            home,
            env,
        }
    }

    fn git(&self, dir: &Path, args: &[&str]) {
        let done = std::process::Command::new("git")
            .args(["-c", "user.name=Ada", "-c", "user.email=ada@example.org"])
            .args(args)
            .current_dir(dir)
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(done.status.success(), "git {args:?}: {done:?}");
    }

    fn repository(&self, at: &str) -> PathBuf {
        let path = self.home.join(at);
        fs::create_dir_all(&path).unwrap();
        self.git(&path, &["init", "--quiet", "--initial-branch=main"]);
        self.git(&path, &["commit", "--quiet", "--allow-empty", "-m", "one"]);
        path
    }

    fn write(file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn detect(&self, cwd: &Path, claude: &'static str, sessions: &[(&str, &Path)]) -> Detection {
        self.detect_in(cwd, claude, sessions, None)
    }

    fn detect_in(
        &self,
        cwd: &Path,
        claude: &'static str,
        sessions: &[(&str, &Path)],
        state_dir: Option<PathBuf>,
    ) -> Detection {
        let sessions: Vec<_> = sessions
            .iter()
            .enumerate()
            .map(|(n, (name, cwd))| {
                json!({ "sessionId": format!("s{n}"), "name": name, "cwd": cwd,
                        "kind": "interactive", "pid": 40 + n, "status": "busy" })
            })
            .collect();
        let input = Input {
            env: self.env.clone(),
            cwd: cwd.to_owned(),
            config_file: self.home.join(".config/volee/config.lua"),
            command: "volee-dev".to_owned(),
            state_dir,
        };
        let programs = Programs {
            claude,
            sessions: serde_json::to_string(&sessions).unwrap(),
        };
        detect(&input, &programs)
    }
}

fn hooks(port: u16) -> String {
    json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "http",
        "url": format!("http://127.0.0.1:{port}/hooks/Stop"),
        "headers": { "Authorization": "Bearer the-token" } }] }] } })
    .to_string()
}

fn repo<'a>(found: &'a Detection, name: &str) -> &'a Repository {
    found
        .repositories
        .iter()
        .find(|repo| repo.name == name)
        .unwrap_or_else(|| panic!("no {name} in {:?}", found.repositories))
}

#[test]
fn a_machine_is_described_with_how_each_fact_was_found() {
    let world = World::new();
    let api = world.repository("code/api");
    let web = world.repository("code/web");
    let docs = world.repository("code/docs");
    let blog = world.repository("elsewhere/blog");
    let notes = world.home.join("notes");
    fs::create_dir_all(api.join("src")).unwrap();
    fs::create_dir_all(&notes).unwrap();
    // A repository with no mark of an AI is not proposed, even beside others.
    world.repository("code/plain");
    World::write(&api.join("CLAUDE.md"), "");
    World::write(&web.join(".claude/settings.local.json"), &hooks(4000));
    World::write(&docs.join("AGENTS.md"), "");
    World::write(&docs.join(".codex/config.toml"), "");
    World::write(&docs.join(".claude/settings.json"), "{ nope");
    World::write(
        &world.home.join(".claude/settings.json"),
        r#"{ "permissions": { "defaultMode": "auto" } }"#,
    );
    World::write(
        &world.home.join(".config/volee/config.lua"),
        "return { repos = { journal = { path = '~/elsewhere/blog' } } }",
    );

    let found = world.detect(
        &api.join("src"),
        "2.1.347",
        &[("api-fix", &api), ("web-ui", &web), ("notes", &notes)],
    );

    assert!(found.claude.supported);
    assert_eq!(found.claude.how, "`claude --version`");
    assert_eq!(found.claude.permission_mode.as_deref(), Some("auto"));
    let tmux = &found.multiplexers[0];
    assert!(tmux.runs_in && tmux.installed);
    assert_eq!(tmux.how, "TMUX is set, on the PATH");
    assert!(found.tools.iter().any(|t| t.name == "delta" && t.found));
    assert!(found.tools.iter().any(|t| t.name == "gh" && !t.found));
    assert_eq!(found.editors.len(), 1);

    let sessions: Vec<_> = found
        .sessions
        .list
        .iter()
        .map(|s| (s.name.as_deref().unwrap(), s.status, s.hooks))
        .collect();
    assert_eq!(
        sessions,
        [
            ("api-fix", "working", "no"),
            ("web-ui", "working", "another port"),
            ("notes", "working", "not a repository"),
        ]
    );

    let names: Vec<_> = found.repositories.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["journal", "api", "web", "docs"]);
    assert_eq!(repo(&found, "journal").listed_in, Some("config.lua"));
    assert_eq!(repo(&found, "journal").path, blog);
    let api = repo(&found, "api");
    assert_eq!(api.listed_in, None);
    assert_eq!(api.sessions, 1);
    assert_eq!(
        api.seen,
        [
            "a session runs there",
            "volee-dev was started in it",
            "holds CLAUDE.md"
        ]
    );
    assert_eq!(api.ais, ["claude"]);
    assert!(api.started_here);
    assert!(!repo(&found, "web").started_here);
    let docs = repo(&found, "docs");
    assert_eq!(docs.seen, ["holds .claude, .codex, AGENTS.md"]);
    assert_eq!(docs.ais, ["claude", "codex"]);
    assert_eq!(found.problems.len(), 0, "{:?}", found.problems);
    let json = serde_json::to_string(&found).unwrap();
    assert!(!json.contains("the-token"), "{json}");
}

#[test]
fn the_ais_are_named_whether_volee_works_with_them_or_not() {
    let world = World::new();
    let api = world.repository("code/api");
    let cli = world.repository("code/cli");
    World::write(&api.join("CLAUDE.md"), "");
    World::write(&cli.join("GEMINI.md"), "");
    fs::write(world.home.join("bin/codex"), "").unwrap();
    let found = world.detect(&world.home, "2.1.347", &[]);
    let ai = |id: &str| found.ais.iter().find(|ai| ai.id == id).unwrap();
    assert!(ai("claude").usable && ai("claude").installed);
    assert_eq!(ai("claude").projects, 1);
    // Installed, so listed, and named as not supported yet.
    assert!(ai("codex").installed && !ai("codex").usable);
    assert_eq!(ai("codex").why_not.as_deref(), Some("not supported yet"));
    // Not installed, but a repository holds its mark.
    assert!(!ai("gemini").installed);
    assert_eq!(ai("gemini").projects, 1);
    assert!(found.ais.iter().all(|ai| ai.id != "aider"));
    assert_eq!(repo(&found, "cli").ais, ["gemini"]);

    let old = world.detect(&world.home, "2.1.329", &[]);
    let claude = old.ais.iter().find(|ai| ai.id == "claude").unwrap();
    assert!(!claude.usable);
    assert!(claude.why_not.as_deref().unwrap().contains("too old"));
}

#[test]
fn the_history_of_claude_code_names_repositories_by_its_folder_names_only() {
    let world = World::new();
    let api = world.repository("code/api");
    let tree = api.join(".claude/worktrees/fix");
    fs::create_dir_all(&tree).unwrap();
    let projects = world.home.join(".claude/projects");
    let name = |path: &Path| {
        path.to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
    };
    fs::create_dir_all(projects.join(name(&tree))).unwrap();
    fs::create_dir_all(projects.join(name(&world.home.join("gone")))).unwrap();
    // The work tree holds `.claude`, so the mark brings it too; the history
    // says the same of the place it names.
    let found = world.detect(&world.home, "2.1.347", &[]);
    let api = repo(&found, "api");
    assert_eq!(api.seen, ["holds .claude", "Claude Code worked there"]);
    assert_eq!(api.ais, ["claude"]);
    // One place still exists, one is gone.
    assert_eq!(found.ais[0].history, 1);
}

#[test]
fn a_detection_reads_the_home_it_is_given_and_no_other() {
    let world = World::new();
    let other = tempfile::tempdir().unwrap();
    let elsewhere = other.path().canonicalize().unwrap();
    let place = elsewhere.join("secret-project");
    fs::create_dir_all(place.join(".git")).unwrap();
    fs::create_dir_all(elsewhere.join(".claude/projects")).unwrap();
    fs::write(place.join("CLAUDE.md"), "").unwrap();
    let found = world.detect(&world.home, "2.1.347", &[]);
    assert!(found.repositories.is_empty(), "{:?}", found.repositories);
}

#[test]
fn the_home_directory_is_never_scanned_nor_proposed() {
    let world = World::new();
    let api = world.repository("api");
    world.repository("private");
    // The home itself under git, as a dotfiles repository is.
    world.git(&world.home, &["init", "--quiet"]);
    let found = world.detect(&world.home, "2.1.347", &[("a", &api), ("h", &world.home)]);
    let names: Vec<_> = found.repositories.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["api"]);
}

#[test]
fn a_session_in_a_worktree_counts_for_its_repository() {
    let world = World::new();
    let api = world.repository("code/api");
    World::write(&api.join(".claude/settings.local.json"), &hooks(47835));
    let tree = api.join(".claude/worktrees/fix");
    world.git(
        &api,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "fix",
            tree.to_str().unwrap(),
        ],
    );
    let found = world.detect(&world.home, "2.1.347", &[("fix", &tree)]);
    assert_eq!(repo(&found, "api").sessions, 1);
    assert_eq!(repo(&found, "api").path, api);
    // Claude Code reads the local settings of the main checkout for a session
    // of a work tree (measured: journeys/command_hooks.py).
    assert_eq!(found.sessions.list[0].hooks, "yes");
}

#[test]
fn an_old_or_missing_claude_code_is_said() {
    let mut world = World::new();
    let old = world.detect(&world.home, "2.1.329", &[]);
    assert!(!old.claude.supported);
    assert_eq!(old.claude.version.as_deref(), Some("2.1.329"));
    assert_eq!(old.claude.minimum, "2.1.330");

    world.env.insert("PATH".to_owned(), String::new());
    let missing = world.detect(&world.home, "2.1.347", &[]);
    assert_eq!(missing.claude.version, None);
    assert_eq!(missing.claude.how, "claude is not on the PATH");
    assert!(missing.sessions.problem.is_some());
}

#[test]
fn the_setup_expects_hooks_on_the_port_the_daemon_remembered() {
    let world = World::new();
    let api = world.repository("code/api");
    let state = world.home.join("state");
    World::write(&state.join("hook-port"), "51234 free\n");
    World::write(&api.join(".claude/settings.local.json"), &hooks(51234));
    let found = world.detect_in(&api, "2.1.400", &[], Some(state));
    assert_eq!(found.configuration.hook_port, 51234);
    assert!(found.configuration.hook_port_why.contains("taken"));
    let session = world.detect_in(
        &api,
        "2.1.400",
        &[("s", &api)],
        Some(world.home.join("state")),
    );
    assert_eq!(session.sessions.list[0].hooks, "yes");
}

fn role_line(session: &str, role: roles::Role) -> roles::RoleLine {
    roles::RoleLine {
        session: session.to_owned(),
        id: None,
        unsure: false,
        harness: String::new(),
        role,
        under: None,
        source: roles::Source::Ai,
        note: "because".to_owned(),
    }
}

fn registry_of(world: &World, json: &str) {
    let registry = world.home.join(".local/state/rex-cockpit/agents.json");
    fs::create_dir_all(registry.parent().unwrap()).unwrap();
    fs::write(&registry, json).unwrap();
}

#[test]
fn the_registry_is_matched_by_session_id_then_the_ai_proposed_roles() {
    use crate::roles::{Role, Source};
    let world = World::new();
    let state = tempfile::tempdir().unwrap();
    // The sessions are s0 (`api`) and s1 (`notes`).
    registry_of(
        &world,
        r#"{"workers": {"b": {"claude_name": "renamed", "claude_session": "s0",
                              "mission": "shop"}}}"#,
    );
    proposal::write(
        state.path(),
        &proposal::Proposal {
            roles: vec![
                role_line("s0", Role::Alone),
                role_line("notes", Role::Alone),
            ],
            ..Default::default()
        },
    )
    .unwrap();
    let found = world.detect_in(
        &world.home,
        "2.1.347",
        &[("api", &world.home), ("notes", &world.home)],
        Some(state.path().to_owned()),
    );
    let got: Vec<_> = found
        .roles
        .iter()
        .map(|l| (l.id.as_deref().unwrap(), l.role, l.source))
        .collect();
    // The registry holds s0 by its identifier, even though the name differs,
    // and has the last word on it; `notes` comes from the AI by its unique name.
    assert_eq!(
        got,
        vec![
            ("s0", Role::Worker, Source::Registry),
            ("s1", Role::Alone, Source::Ai)
        ]
    );
}

#[test]
fn two_sessions_of_one_name_are_never_ranged_by_it() {
    use roles::Role;
    let world = World::new();
    let state = tempfile::tempdir().unwrap();
    registry_of(
        &world,
        r#"{"workers": {"b": {"claude_name": "volee setup", "mission": "shop"}}}"#,
    );
    proposal::write(
        state.path(),
        &proposal::Proposal {
            roles: vec![role_line("volee setup", Role::Worker)],
            ..Default::default()
        },
    )
    .unwrap();
    let found = world.detect_in(
        &world.home,
        "2.1.347",
        &[("volee setup", &world.home), ("volee setup", &world.home)],
        Some(state.path().to_owned()),
    );
    assert_eq!(found.roles.len(), 2);
    for line in &found.roles {
        assert!(line.unsure, "{line:?}");
        assert_eq!(line.role, Role::Alone);
        assert_eq!(line.note, "2 sessions are named volee setup");
    }
    let ids: Vec<_> = found.roles.iter().map(|l| l.id.clone().unwrap()).collect();
    assert_eq!(ids, ["s0", "s1"]);
}
