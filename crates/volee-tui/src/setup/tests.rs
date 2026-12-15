//! The setup against a machine of its own: no file, no program.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_setup::{
    Claude, Configuration, Detection, Multiplexer, Repository, Session, Sessions, SettingsFile,
    Tool,
};

use super::{Ask, Reply, SetupHost, Step, Task};
use crate::app::{App, Effect, Overlay};
use crate::draw::draw;
use crate::fixture::{NOW, snapshot};
use crate::launch::Repo;
use crate::theme::settings::Settings;

const HOME: &str = "/home/ada";

/// A machine as the tests want it, and what was asked to be written.
#[derive(Debug, Default)]
pub(crate) struct Fake {
    pub(crate) first_run: bool,
    pub(crate) configured: Mutex<bool>,
    pub(crate) done: Mutex<Vec<String>>,
    /// A session started in docs since, which reorders the repositories.
    pub(crate) moved: Mutex<bool>,
    /// The repository volee was started in, when it is one of the machine's.
    pub(crate) started_in: Mutex<Option<&'static str>>,
}

impl Fake {
    fn did(&self, what: String) {
        self.done.lock().unwrap().push(what);
    }
}

fn local(path: &str, exists: bool, others: usize) -> Vec<SettingsFile> {
    let file = |name: &str| SettingsFile {
        file: format!("{path}/.claude/{name}"),
        ..SettingsFile::default()
    };
    let mut mine = file("settings.local.json");
    mine.exists = exists;
    mine.others = others;
    vec![file("settings.json"), mine]
}

fn repository(
    name: &str,
    branch: &str,
    sessions: usize,
    listed_in: Option<&'static str>,
    others: usize,
) -> Repository {
    let path = format!("{HOME}/code/{name}");
    Repository {
        settings: local(&path, others > 0, others),
        name: name.to_owned(),
        path: PathBuf::from(path),
        exists: true,
        listed_in,
        seen: vec![if sessions > 0 {
            "a session runs there".to_owned()
        } else {
            "beside api".to_owned()
        }],
        sessions,
        started_here: false,
        default_branch: Some(branch.to_owned()),
        default_branch_from: Some("origin/HEAD"),
        hooks_file_ignored: Some(true),
    }
}

fn session(name: &str, directory: &str, status: &'static str, hooks: &'static str) -> Session {
    Session {
        name: Some(name.to_owned()),
        directory: format!("{HOME}/{directory}"),
        status,
        hooks,
    }
}

/// The machine of the mockups: two sessions in two repositories, one beside.
pub(crate) fn machine(configured: bool) -> Detection {
    let listed = |from: &'static str| configured.then_some(from);
    Detection {
        claude: Claude {
            program: "claude".to_owned(),
            version: Some("2.1.347".to_owned()),
            supported: true,
            minimum: "2.1.330".to_owned(),
            how: "`claude --version`".to_owned(),
            permission_mode: Some("auto".to_owned()),
        },
        multiplexers: vec![
            Multiplexer {
                name: "Rex",
                runs_in: true,
                installed: true,
                how: "REX_BLOCK is set".to_owned(),
            },
            Multiplexer {
                name: "tmux",
                runs_in: false,
                installed: true,
                how: "on the PATH".to_owned(),
            },
        ],
        tools: [("git", true), ("gh", false), ("delta", true)]
            .map(|(name, found)| Tool {
                name: name.to_owned(),
                found,
                version: None,
                how: String::new(),
            })
            .into(),
        editors: Vec::new(),
        configuration: Configuration {
            file: format!("{HOME}/.config/volee/config.lua"),
            exists: configured,
            repos_file: format!("{HOME}/.config/volee/repos.json"),
            hook_port: 47835,
            hook_port_why: "the default".to_owned(),
        },
        user_settings: SettingsFile::default(),
        sessions: Sessions {
            how: "`claude agents --json`".to_owned(),
            problem: None,
            list: vec![
                session("api-fix", "code/api", "working", "no"),
                session("web-ui", "code/web", "waits for you", "no"),
                session("notes", "notes", "idle", "not a repository"),
            ],
        },
        repositories: vec![
            repository("api", "main", 1, listed("config.lua"), 0),
            repository("web", "develop", 1, listed("repos.json"), 2),
            repository("docs", "main", 0, None, 0),
        ],
        problems: Vec::new(),
    }
}

impl SetupHost for Fake {
    fn first_run(&self) -> bool {
        self.first_run
    }
    fn mark_seen(&self) {
        self.did("seen".to_owned());
    }
    fn detect(&self, typed: &[PathBuf]) -> Detection {
        let mut found = machine(*self.configured.lock().unwrap());
        for path in typed {
            let name = path.file_name().unwrap().to_str().unwrap();
            found
                .repositories
                .push(repository(name, "main", 0, None, 0));
        }
        if let Some(name) = *self.started_in.lock().unwrap() {
            for repository in &mut found.repositories {
                repository.started_here = repository.name == name;
            }
        }
        if *self.moved.lock().unwrap() {
            found.repositories.reverse();
            for repository in &mut found.repositories {
                if repository.name == "docs" {
                    repository.sessions = 1;
                }
            }
        }
        found
    }
    fn home(&self) -> PathBuf {
        PathBuf::from(HOME)
    }
    fn open_claude(&self) -> Result<Vec<String>, String> {
        self.did("claude".to_owned());
        Ok(vec!["started in a new tab".to_owned()])
    }
    fn command(&self) -> &'static str {
        "volee"
    }
    fn hook_events(&self) -> usize {
        16
    }
    fn hooks_preview(&self, _: &Path) -> Result<String, String> {
        Ok("{\n  \"hooks\": {}\n}".to_owned())
    }
    fn write_config(
        &self,
        repositories: &[(String, PathBuf)],
        auto_review: bool,
    ) -> Result<PathBuf, String> {
        let names: Vec<_> = repositories.iter().map(|r| r.0.as_str()).collect();
        self.did(format!("config {} review={auto_review}", names.join(",")));
        Ok(PathBuf::from(HOME).join(".config/volee/config.lua"))
    }
    fn write_theme(&self, chosen: &Settings) -> Result<(), String> {
        let theme = chosen.theme.as_deref().unwrap_or("-");
        self.did(format!("theme {theme}"));
        Ok(())
    }
    fn write_hooks(&self, repository: &Path) -> Result<(), String> {
        self.did(format!("hooks on {}", repository.display()));
        Ok(())
    }
    fn remove_hooks(&self, repository: &Path) -> Result<(), String> {
        self.did(format!("hooks off {}", repository.display()));
        Ok(())
    }
    fn add_repository(&self, path: &Path) -> Result<String, String> {
        self.did(format!("add {}", path.display()));
        Ok(format!("Added {}", path.display()))
    }
    fn forget_repository(&self, name: &str) -> Result<String, String> {
        self.did(format!("forget {name}"));
        Ok(format!("Removed {name}"))
    }
    fn repositories(&self) -> Vec<Repo> {
        Vec::new()
    }
    fn main_checkout(&self, path: &Path) -> Result<PathBuf, String> {
        if path.starts_with(format!("{HOME}/code")) {
            Ok(path.to_owned())
        } else {
            Err(format!("{} is not in a git repository", path.display()))
        }
    }
}

fn app(host: &Arc<Fake>) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.inside = Some("rex");
    app.take(snapshot());
    app.host = Some(Arc::clone(host) as Arc<dyn SetupHost>);
    app.launching.env.insert("HOME".to_owned(), HOME.to_owned());
    app
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    draw(app, &mut buffer);
    (0..height)
        .map(|y| {
            let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn press(app: &mut App, keys: &[KeyCode]) -> Option<Effect> {
    keys.iter().fold(None, |_, key| {
        app.key(KeyEvent::new(*key, KeyModifiers::NONE))
    })
}

/// Does what the loop does with an effect of the setup, at once.
fn answer(app: &mut App, host: &Fake, effect: Option<Effect>) {
    let Some(Effect::Setup(ask)) = effect else {
        panic!("expected the setup to ask something, got {effect:?}");
    };
    let reply = match ask {
        Ask::Detect(typed) => Reply::Found(Box::new(host.detect(&typed))),
        Ask::Write(tasks) => Reply::Wrote(
            tasks
                .into_iter()
                .map(|task| {
                    let done = match &task {
                        Task::Config {
                            repositories,
                            auto_review,
                        } => host.write_config(repositories, *auto_review).map(drop),
                        Task::Hooks { path, .. } => host.write_hooks(path),
                        Task::Theme(chosen) => host.write_theme(chosen),
                    };
                    (task, done)
                })
                .collect(),
        ),
        Ask::Claude => Reply::Claude(host.open_claude()),
        Ask::Add(path) => Reply::Changed(host.add_repository(&path)),
        Ask::Forget(name) => Reply::Changed(host.forget_repository(&name)),
        Ask::Hooks(path, on) => Reply::Changed(
            if on {
                host.write_hooks(&path)
            } else {
                host.remove_hooks(&path)
            }
            .map(|()| "done".to_owned()),
        ),
    };
    if let Some(next) = app.setup_said(reply) {
        answer(app, host, Some(next));
    }
}

fn opened(configured: bool) -> (App, Arc<Fake>) {
    let host = Arc::new(Fake {
        configured: Mutex::new(configured),
        ..Fake::default()
    });
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = press(&mut app, &[KeyCode::Char('S')]);
    answer(&mut app, &host, effect);
    (app, host)
}

fn done(host: &Fake) -> Vec<String> {
    host.done.lock().unwrap().clone()
}

fn step(app: &App) -> Option<Step> {
    app.setup.as_ref().map(|s| s.step)
}

#[test]
fn the_first_run_from_what_was_found_to_what_was_written() {
    let (mut app, host) = opened(false);
    insta::assert_snapshot!("setup_found_100x30", screen(&mut app, 100, 30));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    insta::assert_snapshot!("setup_proposal_100x30", screen(&mut app, 100, 30));
    // `↵` then `y`: nothing is written by the first one.
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
    assert_eq!(done(&host), Vec::<String>::new());
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    insta::assert_snapshot!("setup_done_100x30", screen(&mut app, 100, 30));
    // The review was left unticked; no session runs in docs, which is
    // neither listed nor hooked.
    assert_eq!(
        done(&host),
        [
            "config api,web review=false",
            "hooks on /home/ada/code/api",
            "hooks on /home/ada/code/web",
        ]
    );
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), None);
}

#[test]
fn what_is_unticked_is_not_written_and_the_review_needs_a_yes() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    // Lines: config, the repositories api, web, docs (one tick each for its
    // listing and its hooks), then the review. Leave web, take docs, take
    // the review.
    let down = |app: &mut App, lines: usize| {
        for _ in 0..lines {
            press(app, &[KeyCode::Down]);
        }
        press(app, &[KeyCode::Char(' ')]);
    };
    down(&mut app, 2);
    down(&mut app, 1);
    down(&mut app, 1);
    // Back and forth, and a new look, keep what was chosen.
    press(&mut app, &[KeyCode::Left]);
    let effect = press(&mut app, &[KeyCode::Char('c')]);
    answer(&mut app, &host, effect);
    press(&mut app, &[KeyCode::Enter]);
    let effect = press(&mut app, &[KeyCode::Enter, KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert_eq!(
        done(&host),
        [
            "config api,docs review=true",
            "hooks on /home/ada/code/api",
            "hooks on /home/ada/code/docs",
        ]
    );
}

#[test]
fn esc_writes_nothing_at_any_step() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(step(&app), None);
    let (mut app, _) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter, KeyCode::Enter]);
    // Any key but `y` leaves the question, `esc` then leaves the setup.
    press(&mut app, &[KeyCode::Char('n')]);
    assert_eq!(step(&app), Some(Step::Proposal));
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(step(&app), Some(Step::Theme));
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(step(&app), Some(Step::Found));
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(step(&app), None);
    assert_eq!(done(&host), Vec::<String>::new());
}

#[test]
fn a_hooks_file_git_would_commit_is_unticked_and_said() {
    let (mut app, _) = opened(false);
    let wizard = app.setup.as_mut().unwrap();
    wizard.found.as_mut().unwrap().repositories[0].hooks_file_ignored = Some(false);
    wizard.step = Step::Looking;
    let found = wizard.found.take().unwrap();
    app.setup_said(Reply::Found(found));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("hooks off (!)"), "{shown}");
    // On the line the arrows are on, the reason is written out.
    press(&mut app, &[KeyCode::Down]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("git does not ignore this file"), "{shown}");
    let tasks = app.setup.as_ref().unwrap().tasks();
    assert!(
        !tasks
            .iter()
            .any(|t| matches!(t, Task::Hooks { name, .. } if name == "api")),
        "{tasks:?}"
    );
}

#[test]
fn a_typed_path_joins_the_proposal_and_a_wrong_one_is_refused() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Char('+')]);
    for c in "/tmp/x".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Enter]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("is not in a git repository"), "{shown}");
    for _ in 0..6 {
        press(&mut app, &[KeyCode::Backspace]);
    }
    for c in "~/code/shop".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    assert_eq!(app.setup.as_ref().unwrap().listed().len(), 3);
    assert_eq!(done(&host), Vec::<String>::new(), "nothing is written yet");
}

#[test]
fn with_a_configuration_the_setup_is_the_list_of_repositories() {
    let (mut app, host) = opened(true);
    assert_eq!(step(&app), Some(Step::Repositories));
    insta::assert_snapshot!("setup_repositories_100x30", screen(&mut app, 100, 30));
    // api is in config.lua: volee never takes it out.
    press(&mut app, &[KeyCode::Char('x')]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("never rewrites"), "{shown}");
    // web was added here: `x` asks first.
    press(&mut app, &[KeyCode::Down, KeyCode::Char('x')]);
    assert_eq!(done(&host), Vec::<String>::new());
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    // The hooks of a line are shown before they are written.
    press(&mut app, &[KeyCode::Char(' ')]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("Write volee's hooks of web"), "{shown}");
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    // docs is seen and not listed: `+` offers its path.
    press(&mut app, &[KeyCode::Down, KeyCode::Char('+')]);
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    assert_eq!(
        done(&host),
        [
            "forget web",
            "hooks on /home/ada/code/web",
            "add /home/ada/code/docs"
        ]
    );
}

#[test]
fn an_old_claude_code_is_said_and_nothing_is_proposed() {
    let (mut app, host) = opened(false);
    let claude = &mut app.setup.as_mut().unwrap().found.as_mut().unwrap().claude;
    claude.supported = false;
    claude.version = Some("2.1.1".to_owned());
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Found));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("2.1.330 or later"), "{shown}");
    assert_eq!(done(&host), Vec::<String>::new());
}

#[test]
fn plus_takes_only_the_repository_of_the_selected_card() {
    let host = Arc::new(Fake::default());
    let mut app = app(&host);
    app.launching.repos = ["api", "web", "zoo"]
        .map(|name| Repo::at(Path::new(&format!("{HOME}/code/{name}"))))
        .into();
    screen(&mut app, 100, 30);
    // A card in no listed repository: nothing is chosen.
    app.selected = None;
    press(&mut app, &[KeyCode::Char('+')]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("‹ choose ›"), "{shown}");
    press(&mut app, &[KeyCode::Tab]);
    for c in "cart".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Tab]);
    for c in "Do it".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("choose a repository"), "{shown}");
}

#[test]
fn a_worker_is_launched_in_a_typed_repository_that_is_remembered() {
    let host = Arc::new(Fake::default());
    let mut app = app(&host);
    // A machine with no agent and no repository listed.
    app.take(volee_proto::ui::Snapshot::default());
    screen(&mut app, 100, 30);
    press(&mut app, &[KeyCode::Char('+')]);
    // With no repository listed, the path is what is asked.
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("‹ a path ›"), "{shown}");
    for c in "~/code/blog".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    insta::assert_snapshot!("new_path_100x30", screen(&mut app, 100, 30));
    press(&mut app, &[KeyCode::Tab]);
    for c in "intro".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Tab]);
    for c in "Write it".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    let Some(Effect::Launch(request)) = press(&mut app, &[KeyCode::Enter]) else {
        panic!("not launched: {}", screen(&mut app, 100, 30));
    };
    let path = PathBuf::from(format!("{HOME}/code/blog"));
    assert_eq!(request.repos, [Repo::at(&path)]);
    assert_eq!(request.remember, [path]);
}

#[test]
fn a_mission_adds_a_repository_by_its_path_and_ticks_it() {
    let host = Arc::new(Fake::default());
    let mut app = app(&host);
    app.launching.repos = ["api", "web"]
        .map(|name| Repo::at(Path::new(&format!("{HOME}/code/{name}"))))
        .into();
    screen(&mut app, 100, 30);
    app.selected = None;
    press(&mut app, &[KeyCode::Char('+')]);
    // From the repository to the kind, then a mission.
    press(&mut app, &[KeyCode::BackTab, KeyCode::Right]);
    press(&mut app, &[KeyCode::Tab; 4]);
    // Past api and web: "+ a path".
    press(
        &mut app,
        &[KeyCode::Right, KeyCode::Right, KeyCode::Char(' ')],
    );
    for c in "~/code/shop".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Enter]);
    let Some(Overlay::New(form)) = &app.overlay else {
        panic!("the dialog closed");
    };
    let request = form.request();
    let path = PathBuf::from(format!("{HOME}/code/shop"));
    assert_eq!(request.repos, [Repo::at(&path)]);
    assert_eq!(request.remember, [path]);
}

/// Four neighbours with sessions: the proposal says one line per repository.
fn crowded() -> (App, Arc<Fake>) {
    let (mut app, host) = opened(false);
    let wizard = app.setup.as_mut().unwrap();
    let mut found = wizard.found.take().unwrap();
    let api = found.repositories[0].clone();
    for n in 0..9 {
        let mut more = api.clone();
        more.name = format!("extra-{n}");
        more.path = PathBuf::from(format!("{HOME}/code/extra-{n}"));
        found.repositories.push(more);
    }
    wizard.step = Step::Looking;
    app.setup_said(Reply::Found(found));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    (app, host)
}

#[test]
fn a_repository_is_one_line_and_the_list_says_what_is_out_of_sight() {
    let (mut app, _) = crowded();
    for (width, height, name) in [
        (80, 24, "setup_crowded_80x24"),
        (100, 30, "setup_crowded_100x30"),
        (190, 50, "setup_crowded_190x50"),
    ] {
        let shown = screen(&mut app, width, height);
        // Once per repository, never twice.
        assert!(shown.matches("] extra-3 ").count() <= 1, "{shown}");
        assert!(!shown.contains("Hooks:"), "{shown}");
        insta::assert_snapshot!(name, shown);
    }
    // Down to the last line: it is reached, and the list says more is above.
    for _ in 0..20 {
        press(&mut app, &[KeyCode::Down]);
    }
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("extra-8"), "{shown}");
    assert!(shown.contains("more above"), "{shown}");
}

#[test]
fn the_line_under_the_arrows_says_where_its_hooks_go() {
    let (mut app, _) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter, KeyCode::Down]);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("~/code/api/.claude/settings.local.json"),
        "{shown}"
    );
    assert!(shown.contains("ignored ✓"), "{shown}");
    insta::assert_snapshot!("setup_selected_hooks_100x30", shown);
}

#[test]
fn one_key_takes_or_leaves_both_the_listing_and_the_hooks() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    // api: down once, then leave it.
    press(&mut app, &[KeyCode::Down, KeyCode::Char(' ')]);
    let effect = press(&mut app, &[KeyCode::Enter, KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert_eq!(
        done(&host),
        ["config web review=false", "hooks on /home/ada/code/web"]
    );
}

#[test]
fn the_setup_at_a_small_size_keeps_its_keys() {
    let (mut app, _) = opened(false);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("esc skip"), "{shown}");
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("esc none"), "{shown}");
    insta::assert_snapshot!("setup_proposal_80x24", shown);
}

#[test]
fn a_typed_path_already_listed_is_not_remembered_again() {
    let host = Arc::new(Fake::default());
    let mut app = app(&host);
    app.take(volee_proto::ui::Snapshot::default());
    app.launching.repos = vec![Repo::at(Path::new(&format!("{HOME}/code/api")))];
    screen(&mut app, 100, 30);
    press(&mut app, &[KeyCode::Char('+')]);
    // Nothing chosen: the focus is on the repository, past api is a path.
    press(&mut app, &[KeyCode::Left, KeyCode::Tab]);
    for c in "~/code/api".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    let shown = screen(&mut app, 100, 30);
    assert!(!shown.contains("remember this repository"), "{shown}");
    let Some(Overlay::New(form)) = &app.overlay else {
        panic!("the dialog closed");
    };
    assert_eq!(form.request().remember, Vec::<PathBuf>::new());
}

#[test]
fn the_first_screen_opens_the_demo_and_stays_under_it() {
    let (mut app, host) = opened(false);
    assert_eq!(press(&mut app, &[KeyCode::Char('D')]), Some(Effect::Demo));
    assert_eq!(step(&app), Some(Step::Found));
    assert_eq!(done(&host), Vec::<String>::new());
}

#[test]
fn s_opens_the_session_of_claude_and_says_so() {
    for configured in [false, true] {
        let (mut app, host) = opened(configured);
        let effect = press(&mut app, &[KeyCode::Char('s')]);
        answer(&mut app, &host, effect);
        assert_eq!(step(&app), None);
        let shown = screen(&mut app, 100, 30);
        assert!(shown.contains("started in a new tab"), "{shown}");
        assert_eq!(done(&host), ["claude"]);
    }
}

#[test]
fn the_theme_step_previews_and_writes_only_with_the_rest() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Theme));
    insta::assert_snapshot!("setup_theme_100x30", screen(&mut app, 100, 30));
    insta::assert_snapshot!("setup_theme_80x24", screen(&mut app, 80, 24));
    press(&mut app, &[KeyCode::Down, KeyCode::Down]);
    assert_eq!(app.look.theme, "catppuccin-latte");
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Proposal));
    assert_eq!(app.look.theme, "catppuccin-latte");
    insta::assert_snapshot!("setup_proposal_theme_100x30", screen(&mut app, 100, 30));
    assert_eq!(done(&host), Vec::<String>::new(), "nothing before `y`");
    let effect = press(&mut app, &[KeyCode::Enter, KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert_eq!(done(&host).last().unwrap(), "theme catppuccin-latte");
    insta::assert_snapshot!("setup_done_theme_100x30", screen(&mut app, 100, 30));
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.look.theme, "catppuccin-latte");
}

#[test]
fn a_theme_that_is_not_written_is_given_back() {
    // `esc` on the step: nothing chosen.
    let (mut app, _) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Down, KeyCode::Esc]);
    assert_eq!(step(&app), Some(Step::Proposal));
    assert_eq!(app.look.theme, "auto");
    let theme = |app: &App| {
        app.setup
            .as_ref()
            .unwrap()
            .tasks()
            .iter()
            .any(|t| matches!(t, Task::Theme(_)))
    };
    assert!(!theme(&app));

    // Kept, then the setup left without writing.
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Down, KeyCode::Enter]);
    assert_eq!(app.look.theme, "classic");
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(step(&app), None);
    assert_eq!(app.look.theme, "auto");
    assert_eq!(done(&host), Vec::<String>::new());

    // Kept, then its line unticked: the colors and the task follow.
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Down, KeyCode::Enter]);
    for _ in 0..9 {
        press(&mut app, &[KeyCode::Down]);
    }
    press(&mut app, &[KeyCode::Char(' ')]);
    assert_eq!(app.look.theme, "auto");
    assert!(!theme(&app));
    let effect = press(&mut app, &[KeyCode::Enter, KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert!(!done(&host).iter().any(|d| d.starts_with("theme")));
    assert_eq!(app.look.theme, "auto");
}

#[test]
fn back_to_the_theme_step_shows_what_was_kept() {
    let (mut app, _) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Down, KeyCode::Enter]);
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(step(&app), Some(Step::Theme));
    assert_eq!(app.look.theme, "classic");
    // And back to the first screen, what was there.
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(app.look.theme, "auto");
    // Forward again, the cursor and the colors still agree.
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.look.theme, "classic");
    // Skipped, then back: the cursor is on the colors shown.
    press(&mut app, &[KeyCode::Down, KeyCode::Esc, KeyCode::Left]);
    assert_eq!(app.look.theme, "auto");
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("▸ Follow the terminal"), "{shown}");
    // Checking the machine again keeps the choice.
    let effect = press(&mut app, &[KeyCode::Char('c')]);
    let Some(Effect::Setup(Ask::Detect(_))) = effect else {
        panic!("{effect:?}");
    };
}

#[test]
fn a_typed_repository_is_ticked_and_no_other_without_a_session() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Char('+')]);
    for c in "~/code/shop".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    let listed: Vec<String> = app
        .setup
        .as_ref()
        .unwrap()
        .listed()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(listed, ["api", "web", "shop"]);
}

#[test]
fn a_new_look_keeps_the_changes_and_follows_the_rest() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    // Leave api, then look again once a session started in docs.
    press(&mut app, &[KeyCode::Down, KeyCode::Char(' ')]);
    *host.moved.lock().unwrap() = true;
    let effect = press(&mut app, &[KeyCode::Char('c')]);
    answer(&mut app, &host, effect);
    let listed: Vec<String> = app
        .setup
        .as_ref()
        .unwrap()
        .listed()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(listed, ["docs", "web"]);
}

#[test]
fn a_neighbour_that_is_then_typed_is_ticked_in_the_proposal() {
    let (mut app, host) = opened(false);
    // docs is only beside api: found, not ticked.
    press(&mut app, &[KeyCode::Char('+')]);
    for c in "~/code/docs".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Proposal));
    let shown = screen(&mut app, 100, 30);
    let docs = shown.lines().find(|l| l.contains("docs")).unwrap_or("");
    assert!(!docs.contains("[ ]"), "{shown}");
}

#[test]
fn the_repository_volee_was_started_in_is_ticked_with_its_hooks() {
    let host = Arc::new(Fake {
        started_in: Mutex::new(Some("docs")),
        ..Fake::default()
    });
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = press(&mut app, &[KeyCode::Char('S')]);
    answer(&mut app, &host, effect);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter, KeyCode::Enter]);
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert_eq!(
        done(&host),
        [
            "config api,web,docs review=false",
            "hooks on /home/ada/code/api",
            "hooks on /home/ada/code/web",
            "hooks on /home/ada/code/docs",
        ]
    );
}

#[test]
fn the_whole_file_popup_says_it_only_reads() {
    let (mut app, _host) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    press(&mut app, &[KeyCode::Char('o')]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("any key closes"), "{shown}");
    assert!(!shown.contains("↵ write   esc write nothing"), "{shown}");
}
