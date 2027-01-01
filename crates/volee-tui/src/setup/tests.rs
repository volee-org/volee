//! The guided start against a machine of its own: no file, no program.

use crate::terminal::claude_there;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_proto::settings::{Line, Source};
use volee_setup::{
    Ai, Claude, Configuration, Detection, Multiplexer, Progress, Repository, Session, Sessions,
    SettingsFile, Tool,
};

use super::{AgentLink, Ask, Item, Launched, Reply, SetupHost, Step, Task};
use crate::app::{App, Effect, Overlay};
use crate::draw::draw;
use crate::fixture::{NOW, snapshot};
use crate::launch::Repo;
use crate::theme::settings::Settings;

pub(crate) const HOME: &str = "/home/ada";

/// A machine as the tests want it, and what was asked to be written.
#[derive(Debug, Default)]
pub(crate) struct Fake {
    pub(crate) first_run: bool,
    pub(crate) configured: Mutex<bool>,
    pub(crate) done: Mutex<Vec<String>>,
    /// Whether volee is connected to Claude Code already.
    pub(crate) connected: Mutex<bool>,
    /// Why the connection cannot be read, when it cannot.
    pub(crate) unreadable: Mutex<Option<String>>,
    /// The next looks at the AI's session, the last one repeated.
    pub(crate) progress: Mutex<Vec<(Option<&'static str>, Vec<&'static str>)>>,
    /// What the AI proposed, once it did.
    pub(crate) proposal: Mutex<Option<volee_setup::proposal::Proposal>>,
    /// The roles the registry and the AI give to the sessions.
    pub(crate) roles: Mutex<Vec<volee_setup::roles::RoleLine>>,
    /// A machine where no project was seen.
    pub(crate) bare: bool,
    /// Whether lazygit is installed.
    pub(crate) lazygit: Mutex<bool>,
}

impl Fake {
    fn did(&self, what: String) {
        self.done.lock().unwrap().push(what);
    }
}

fn repository(
    name: &str,
    sessions: usize,
    listed_in: Option<&'static str>,
    marks: &[&'static str],
    ais: &[&'static str],
) -> Repository {
    let path = format!("{HOME}/code/{name}");
    Repository {
        name: name.to_owned(),
        path: PathBuf::from(path),
        exists: true,
        listed_in,
        seen: if sessions > 0 {
            vec!["a session runs there".to_owned()]
        } else {
            Vec::new()
        }
        .into_iter()
        .chain((!marks.is_empty()).then(|| format!("holds {}", marks.join(", "))))
        .collect(),
        sessions,
        started_here: false,
        ais: ais.to_vec(),
        marks: marks.to_vec(),
    }
}

fn session(name: &str, directory: &str, status: &'static str, hooks: &'static str) -> Session {
    Session {
        id: format!("id-{name}"),
        name: Some(name.to_owned()),
        directory: format!("{HOME}/{directory}"),
        status,
        hooks,
    }
}

/// The machine of the mockups: Claude Code, two sessions in two projects,
/// a project that only Codex knows, one that only holds an `AGENTS.md`.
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
        ais: vec![
            Ai {
                id: "claude",
                name: "Claude Code",
                installed: true,
                projects: 2,
                history: 3,
                usable: true,
                why_not: None,
            },
            Ai {
                id: "codex",
                name: "Codex",
                installed: true,
                projects: 1,
                history: 0,
                usable: false,
                why_not: Some("not supported yet".to_owned()),
            },
        ],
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
            repository(
                "api",
                1,
                listed("config.lua"),
                &["CLAUDE.md", ".claude"],
                &["claude"],
            ),
            repository("web", 1, listed("repos.json"), &[".claude"], &["claude"]),
            repository("cli", 0, None, &[".codex"], &["codex"]),
            repository("docs", 0, None, &["AGENTS.md"], &[]),
        ],
        roles: Vec::new(),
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
    fn detect(&self) -> Detection {
        let mut found = machine(*self.configured.lock().unwrap());
        found.roles = self.roles.lock().unwrap().clone();
        if self.bare {
            found.repositories.clear();
        }
        if *self.lazygit.lock().unwrap() {
            let mut lazygit = found.tools[0].clone();
            "lazygit".clone_into(&mut lazygit.name);
            found.tools.push(lazygit);
        }
        found
    }
    fn write_roles(&self, roles: &[super::RoleChoice]) -> Result<String, String> {
        for role in roles {
            self.did(format!("role {} {}", role.session, role.role.word()));
        }
        Ok(format!("{} roles recorded", roles.len()))
    }
    fn start_lead(&self, name: &str, dir: &Path, model: Option<&str>) -> Result<Launched, String> {
        self.did(format!(
            "lead {name} in {} on {}",
            dir.display(),
            model.unwrap_or("the default")
        ));
        Ok(Launched {
            lines: vec![format!("lead {name} started")],
            attach: None,
        })
    }
    fn follow(&self) -> Progress {
        let mut script = self.progress.lock().unwrap();
        let (session, listed) = if script.len() > 1 {
            script.remove(0)
        } else {
            script.first().cloned().unwrap_or((None, Vec::new()))
        };
        Progress {
            proposal: self.proposal.lock().unwrap().clone(),
            session,
            listed: listed
                .into_iter()
                .map(|name| {
                    (
                        name.to_owned(),
                        PathBuf::from(format!("{HOME}/code/{name}")),
                    )
                })
                .collect(),
        }
    }
    fn home(&self) -> PathBuf {
        PathBuf::from(HOME)
    }
    fn open_claude(&self) -> Result<Launched, String> {
        self.did("claude".to_owned());
        Ok(Launched {
            lines: vec!["✓ started in a new Rex tab, \"volee setup\"".to_owned()],
            attach: None,
        })
    }
    fn ask_there(&self) -> Result<crate::terminal::Attach, String> {
        self.did("ask there".to_owned());
        Ok(claude_there("/bin/claude", Path::new("/state/first-start")))
    }
    fn command(&self) -> &'static str {
        "volee"
    }
    fn agents_status(&self) -> Result<Vec<AgentLink>, String> {
        if let Some(why) = self.unreadable.lock().unwrap().clone() {
            return Err(why);
        }
        Ok(vec![AgentLink {
            id: "claude".to_owned(),
            name: "Claude Code".to_owned(),
            connected: *self.connected.lock().unwrap(),
            file: Some(PathBuf::from(format!("{HOME}/.claude/settings.json"))),
        }])
    }
    fn agents_setup(&self) -> Result<String, String> {
        self.did("agents setup".to_owned());
        *self.connected.lock().unwrap() = true;
        Ok("Connected Claude Code".to_owned())
    }
    fn write_review(&self, on: bool) -> Result<(), String> {
        self.did(format!("review {on}"));
        Ok(())
    }
    fn write_practice(&self, position: volee_core::practice::Position) -> Result<(), String> {
        self.did(format!("practice {}", position.word()));
        Ok(())
    }
    fn write_language(&self, name: Option<&str>) -> Result<(), String> {
        self.did(format!("language {}", name.unwrap_or("skipped")));
        Ok(())
    }
    fn write_config(&self) -> Result<PathBuf, String> {
        self.did("config".to_owned());
        *self.configured.lock().unwrap() = true;
        Ok(PathBuf::from(HOME).join(".config/volee/config.lua"))
    }
    fn write_theme(&self, chosen: &Settings) -> Result<(), String> {
        let theme = chosen.theme.as_deref().unwrap_or("-");
        self.did(format!("theme {theme}"));
        Ok(())
    }
    fn write_lazygit(&self) -> Result<(), String> {
        self.did("lazygit".to_owned());
        Ok(())
    }
    fn add_repository(&self, path: &Path) -> Result<String, String> {
        self.did(format!("add {}", path.display()));
        Ok(format!("Added {}", path.display()))
    }
    fn ignore_project(&self, path: &Path, reason: &str) -> Result<String, String> {
        self.did(format!("ignore {} ({reason})", path.display()));
        Ok(format!("Ignored {}", path.display()))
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

pub(super) fn screen(app: &mut App, width: u16, height: u16) -> String {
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

pub(super) fn press(app: &mut App, keys: &[KeyCode]) -> Option<Effect> {
    keys.iter().fold(None, |_, key| {
        // A yes comes once its question was looked at.
        if *key == KeyCode::Char('y') {
            app.now += crate::act::GUARD_MS;
        }
        app.key(KeyEvent::new(*key, KeyModifiers::NONE))
    })
}

/// Does what the loop does with an effect of the setup, at once, and with the
/// next one it asks, until it asks nothing.
fn answer(app: &mut App, host: &Fake, effect: Option<Effect>) {
    let Some(Effect::Setup(ask)) = effect else {
        panic!("expected the setup to ask something, got {effect:?}");
    };
    let reply = match ask {
        Ask::Detect => Reply::Found(Box::new(host.detect()), host.agents_status()),
        Ask::Follow => Reply::Followed(Box::new(host.follow())),
        Ask::Write(tasks) => Reply::Wrote(
            tasks
                .into_iter()
                .map(|task| {
                    let done = match &task {
                        Task::Config => host.write_config().map(drop),
                        Task::Review(on) => host.write_review(*on),
                        Task::Practice(position) => host.write_practice(*position),
                        Task::Language(kept) => host.write_language(kept.as_deref()),
                        Task::Agents => host.agents_setup().map(drop),
                        Task::Theme(chosen) => host.write_theme(chosen),
                        Task::Lazygit => host.write_lazygit(),
                        Task::Project { path, .. } => host.add_repository(path).map(drop),
                        Task::Ignore { path, reason, .. } => {
                            host.ignore_project(path, reason).map(drop)
                        }
                        Task::Roles(roles) => host.write_roles(roles).map(drop),
                    };
                    (task, done)
                })
                .collect(),
        ),
        Ask::Claude => Reply::Claude(host.open_claude()),
        Ask::StartLead { name, dir, model } => {
            Reply::Lead(host.start_lead(&name, &dir, model.as_deref()))
        }
        Ask::Add(path) => Reply::Changed(host.add_repository(&path)),
        Ask::Forget(name) => Reply::Changed(host.forget_repository(&name)),
        Ask::Connect => Reply::Changed(host.agents_setup()),
    };
    if let Some(next) = app.setup_said(reply) {
        answer(app, host, Some(Effect::Setup(next_ask(next))));
    }
}

fn next_ask(effect: Effect) -> Ask {
    match effect {
        Effect::Setup(ask) => ask,
        other => panic!("{other:?}"),
    }
}

pub(super) fn opened(configured: bool) -> (App, Arc<Fake>) {
    let host = Arc::new(Fake {
        configured: Mutex::new(configured),
        ..Fake::default()
    });
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    (app, host)
}

fn done(host: &Fake) -> Vec<String> {
    host.done.lock().unwrap().clone()
}

pub(super) fn step(app: &App) -> Option<Step> {
    app.setup.as_ref().map(|s| s.step)
}

/// Through the colors, to the choices.
pub(super) fn to_choices(app: &mut App) {
    press(app, &[KeyCode::Enter, KeyCode::Esc]);
    assert_eq!(step(app), Some(Step::Choices));
}

/// `↵` then `y` on the choices, answered; the AI step is next.
pub(super) fn write_choices(app: &mut App, host: &Fake) {
    let effect = press(app, &[KeyCode::Enter, KeyCode::Char('y')]);
    answer(app, host, effect);
}

#[test]
fn the_first_run_from_what_was_found_to_the_ai() {
    let (mut app, host) = opened(false);
    let found = screen(&mut app, 100, 30);
    insta::assert_snapshot!("start_found_100x30", found);
    assert_eq!(done(&host), Vec::<String>::new());
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Theme));
    press(&mut app, &[KeyCode::Esc]);
    insta::assert_snapshot!("start_choices_100x30", screen(&mut app, 100, 30));
    assert_eq!(done(&host), Vec::<String>::new(), "nothing before `y`");
    let effect = press(&mut app, &[KeyCode::Enter]);
    assert_eq!(effect, None);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("Write 2 changes?"), "{shown}");
    // The question names the files it writes.
    assert!(shown.contains("config.lua"), "{shown}");
    assert!(shown.contains("~/.claude/settings.json"), "{shown}");
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    // The review is off already: nothing of it is written.
    assert!(!shown.contains("automatic review"), "{shown}");
    // An empty config.lua and the connection; no project.
    assert_eq!(done(&host), ["config", "agents setup"]);
    assert_eq!(step(&app), Some(Step::Ai));
    insta::assert_snapshot!("start_ai_100x30", screen(&mut app, 100, 30));
}

#[test]
fn the_ai_session_is_followed_then_its_result_is_shown() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    // Skipped: only the connection is asked of the AI step then.
    write_choices(&mut app, &host);
    *host.progress.lock().unwrap() = vec![
        (Some("working"), vec![]),
        (Some("working"), vec!["api"]),
        (None, vec!["api", "web"]),
    ];
    let effect = press(&mut app, &[KeyCode::Enter]);
    assert!(matches!(effect, Some(Effect::Setup(Ask::Claude))));
    let Some(Effect::Setup(ask)) = effect else {
        unreachable!()
    };
    // The session opens: volee follows it, the first look is working.
    let Some(next) = app.setup_said(Reply::Claude(host.open_claude())) else {
        panic!("it should look at the session");
    };
    assert_eq!(ask, Ask::Claude);
    assert_eq!(step(&app), Some(Step::Following));
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("starting"), "{shown}");
    let reply = Reply::Followed(Box::new(host.follow()));
    assert_eq!(next, Effect::Setup(Ask::Follow));
    assert!(app.setup_said(reply).is_some());
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("working"), "{shown}");
    let reply = Reply::Followed(Box::new(host.follow()));
    app.setup_said(reply);
    insta::assert_snapshot!("start_following_100x30", screen(&mut app, 100, 30));
    // It ends: the result, from a new look at the machine.
    let reply = Reply::Followed(Box::new(host.follow()));
    let Some(next) = app.setup_said(reply) else {
        panic!("the end should ask for a new look");
    };
    assert_eq!(next, Effect::Setup(Ask::Detect));
    assert_eq!(step(&app), Some(Step::Done));
    answer(&mut app, &host, Some(next));
    accept_sessions(&mut app, &host);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("WHAT IS SET"), "{shown}");
}

#[test]
fn a_session_not_yet_listed_is_waited_for_and_enter_shows_the_result_now() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    press(&mut app, &[KeyCode::Enter]);
    // Never listed (the default script says nothing): it does not end by itself.
    assert!(app.setup_said(Reply::Claude(host.open_claude())).is_some());
    let reply = Reply::Followed(Box::new(host.follow()));
    assert!(app.setup_said(reply).is_some());
    assert_eq!(step(&app), Some(Step::Following));
    let effect = press(&mut app, &[KeyCode::Enter]);
    assert_eq!(effect, Some(Effect::Setup(Ask::Follow)));
    // One last look, then the result.
    let reply = Reply::Followed(Box::new(host.follow()));
    assert_eq!(app.setup_said(reply), Some(Effect::Setup(Ask::Detect)));
}

#[test]
fn what_is_unticked_is_not_written_and_the_review_needs_a_yes() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    let setup = app.setup.as_ref().unwrap();
    assert_eq!(setup.items.len(), 2);
    let review = (Item::Review, false);
    assert!(
        setup.items.contains(&review),
        "the review is off until the person says yes"
    );
    // The connection first, then the review: both ticked or not as asked.
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')],
    );
    let setup = app.setup.as_ref().unwrap();
    assert!(setup.items.contains(&(Item::Review, true)));
    write_choices(&mut app, &host);
    assert_eq!(done(&host), ["config", "review true"]);
}

#[test]
fn config_lua_holds_no_choice_and_no_project() {
    // volee writes no line there that the person did not.
    let text = super::view::config_text(Path::new(HOME), "volee");
    assert!(!text.contains("review"), "{text}");
    assert!(!text.contains("repos = {"), "{text}");
    assert!(!text.contains("path ="), "{text}");
}

/// The setup on its choices, once the daemon said what the review is.
fn choices_when(value: bool, source: Source) -> (App, Arc<Fake>) {
    let host = Arc::new(Fake::default());
    let mut app = app(&host);
    let mut settings = crate::settings::invented();
    let review = settings.iter_mut().find(|s| s.key == "review.auto");
    let review = review.unwrap();
    review.value = value.into();
    review.source = source;
    if source == Source::ConfigLua {
        review.lines = vec![Line {
            number: 3,
            text: "review = { auto = false },".to_owned(),
        }];
    }
    app.snapshot.settings = settings;
    let effect = app.open_setup();
    answer(&mut app, &host, effect);
    to_choices(&mut app);
    (app, host)
}

#[test]
fn the_review_of_config_lua_is_kept_and_the_setup_says_so() {
    let (mut app, _) = choices_when(false, Source::ConfigLua);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("config.lua says review.auto = false, line 3: kept"),
        "{shown}"
    );
    let setup = app.setup.as_ref().unwrap();
    assert!(setup.items.iter().all(|(item, _)| *item != Item::Review));
    let review = |task: &Task| matches!(task, Task::Review(_));
    assert!(!setup.tasks().iter().any(review));
}

#[test]
fn a_review_chosen_before_is_shown_as_it_is_and_written_when_it_changes() {
    for before in [false, true] {
        let (mut app, _) = choices_when(before, Source::Chosen);
        let setup = app.setup.as_ref().unwrap();
        assert!(setup.items.contains(&(Item::Review, before)));
        let review = |task: &Task| matches!(task, Task::Review(_));
        assert!(!setup.tasks().iter().any(review), "nothing changes");
        press(&mut app, &[KeyCode::Down, KeyCode::Char(' ')]);
        let setup = app.setup.as_ref().unwrap();
        assert!(setup.tasks().contains(&Task::Review(!before)));
    }
}

#[test]
fn esc_writes_nothing_at_any_step() {
    for steps in 0..3 {
        let (mut app, host) = opened(false);
        for _ in 0..steps {
            press(&mut app, &[KeyCode::Enter]);
        }
        for _ in 0..3 {
            press(&mut app, &[KeyCode::Esc]);
        }
        assert_eq!(step(&app), None);
        assert_eq!(done(&host), ["seen"]);
    }
}

#[test]
fn q_leaves_volee_without_marking_the_setup_as_seen() {
    let (mut app, host) = opened(false);
    let effect = press(&mut app, &[KeyCode::Char('q')]);
    assert_eq!(effect, Some(Effect::Quit));
    assert_eq!(done(&host), Vec::<String>::new(), "q must not mark it seen");
}

#[test]
fn a_connected_volee_is_said_and_offers_nothing_to_connect() {
    let host = Arc::new(Fake::default());
    *host.connected.lock().unwrap() = true;
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    to_choices(&mut app);
    assert_eq!(app.setup.as_ref().unwrap().items.len(), 1);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("✓ volee is connected to the AIs it works with already"),
        "{shown}"
    );
    assert!(!shown.contains("connect volee to"), "{shown}");
}

#[test]
fn a_connection_that_cannot_be_read_is_said_and_still_offered() {
    let host = Arc::new(Fake::default());
    *host.unreadable.lock().unwrap() = Some("no such command".to_owned());
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    to_choices(&mut app);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("could not read whether it is connected: no such command"),
        "{shown}"
    );
    assert_eq!(app.setup.as_ref().unwrap().items.len(), 2);
}

#[test]
fn the_ais_are_named_and_only_claude_code_opens_a_session() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("Claude Code"), "{shown}");
    assert!(shown.contains("Codex"), "{shown}");
    assert!(shown.contains("not supported yet"), "{shown}");
    // The cursor starts on the AI volee works with.
    assert_eq!(app.setup.as_ref().unwrap().cursor, 0);
    press(&mut app, &[KeyCode::Down]);
    let effect = press(&mut app, &[KeyCode::Enter]);
    assert_eq!(effect, None, "Codex opens nothing");
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("Codex: not supported yet."), "{shown}");
    assert!(!done(&host).contains(&"claude".to_owned()));
}

#[test]
fn by_hand_the_projects_with_a_mark_of_a_usable_ai_are_ticked() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    press(&mut app, &[KeyCode::Char('m')]);
    assert_eq!(step(&app), Some(Step::Projects));
    insta::assert_snapshot!("start_projects_100x30", screen(&mut app, 100, 30));
    let setup = app.setup.as_ref().unwrap();
    let names: Vec<_> = setup
        .project_tasks()
        .into_iter()
        .map(|task| match task {
            Task::Project { name, .. } => name,
            other => panic!("{other:?}"),
        })
        .collect();
    // api and web: Claude Code marks and a session. cli: Codex, not ticked.
    assert_eq!(names, ["api", "web"]);
    // docs holds only an AGENTS.md, which no AI claims: not even listed.
    assert!(!screen(&mut app, 100, 30).contains("docs"));
    // The person leaves one and takes the one only Codex knows.
    press(
        &mut app,
        &[
            KeyCode::Char(' '),
            KeyCode::Down,
            KeyCode::Down,
            KeyCode::Char(' '),
        ],
    );
    let before = done(&host).len();
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    let added: Vec<String> = done(&host)[before..].to_vec();
    assert_eq!(
        added,
        [
            format!("add {HOME}/code/web"),
            format!("add {HOME}/code/cli")
        ]
    );
    accept_sessions(&mut app, &host);
    assert_eq!(step(&app), Some(Step::Done));
}

#[test]
fn nothing_ticked_writes_nothing() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    press(&mut app, &[KeyCode::Char('m')]);
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')],
    );
    let effect = press(&mut app, &[KeyCode::Enter]);
    assert_eq!(effect, None);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("Nothing is ticked"), "{shown}");
}

#[test]
fn with_a_configuration_the_setup_is_the_list_of_projects() {
    let (mut app, host) = opened(true);
    assert_eq!(step(&app), Some(Step::Known));
    insta::assert_snapshot!("start_known_100x30", screen(&mut app, 100, 30));
    // A seen project is listed on a yes.
    press(
        &mut app,
        &[KeyCode::Down, KeyCode::Down, KeyCode::Char(' ')],
    );
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("List cli?"), "{shown}");
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert_eq!(done(&host), [format!("add {HOME}/code/cli")]);
    // Only a project of repos.json can be forgotten.
    press(&mut app, &[KeyCode::Up, KeyCode::Up, KeyCode::Char('x')]);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("config.lua, which volee never rewrites"),
        "{shown}"
    );
    press(
        &mut app,
        &[KeyCode::Down, KeyCode::Char('x'), KeyCode::Char('y')],
    );
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    let _ = effect;
}

#[test]
fn g_connects_when_something_is_not_and_s_goes_to_the_ais() {
    let (mut app, host) = opened(true);
    let effect = press(&mut app, &[KeyCode::Char('g'), KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert_eq!(done(&host), ["agents setup"]);
    // Connected now: g says so and asks nothing.
    press(&mut app, &[KeyCode::Char('g')]);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("volee is connected to the AIs it works with."),
        "{shown}"
    );
    press(&mut app, &[KeyCode::Char('s')]);
    assert_eq!(step(&app), Some(Step::Ai));
}

#[test]
fn an_old_claude_code_is_said_and_nothing_is_proposed() {
    let (mut app, host) = opened(false);
    let found = app.setup.as_mut().unwrap().found.as_mut().unwrap();
    found.claude.supported = false;
    found.claude.version = Some("2.1.1".to_owned());
    for ai in &mut found.ais {
        ai.usable = false;
    }
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Found));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("2.1.330 or later"), "{shown}");
    assert_eq!(done(&host), Vec::<String>::new());
}

#[test]
fn nothing_in_the_setup_says_to_add_a_path() {
    let (mut app, host) = opened(false);
    let mut shown = vec![screen(&mut app, 100, 30)];
    press(&mut app, &[KeyCode::Enter]);
    shown.push(screen(&mut app, 100, 30));
    press(&mut app, &[KeyCode::Esc]);
    shown.push(screen(&mut app, 100, 30));
    write_choices(&mut app, &host);
    shown.push(screen(&mut app, 100, 30));
    press(&mut app, &[KeyCode::Char('m')]);
    shown.push(screen(&mut app, 100, 30));
    let (mut known, _) = opened(true);
    shown.push(screen(&mut known, 100, 30));
    for screen in shown {
        assert!(!screen.contains("add a path"), "{screen}");
        assert!(!screen.contains("+ add"), "{screen}");
    }
}

#[test]
fn the_first_screen_opens_the_demo_and_stays_under_it() {
    let (mut app, host) = opened(false);
    assert_eq!(press(&mut app, &[KeyCode::Char('D')]), Some(Effect::Demo));
    assert_eq!(step(&app), Some(Step::Found));
    assert_eq!(done(&host), Vec::<String>::new());
}

#[test]
fn the_setup_at_a_small_size_keeps_its_keys() {
    let (mut app, host) = opened(false);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("esc skip"), "{shown}");
    to_choices(&mut app);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("esc none"), "{shown}");
    insta::assert_snapshot!("start_choices_80x24", shown);
    write_choices(&mut app, &host);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("esc skip"), "{shown}");
    insta::assert_snapshot!("start_ai_80x24", shown);
}

#[test]
fn the_theme_step_previews_and_writes_only_with_the_rest() {
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Theme));
    insta::assert_snapshot!("start_theme_100x30", screen(&mut app, 100, 30));
    insta::assert_snapshot!("start_theme_80x24", screen(&mut app, 80, 24));
    press(&mut app, &[KeyCode::Down, KeyCode::Down]);
    assert_eq!(app.look.theme, "catppuccin-latte");
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Choices));
    assert_eq!(app.look.theme, "catppuccin-latte");
    insta::assert_snapshot!("start_choices_theme_100x30", screen(&mut app, 100, 30));
    assert_eq!(done(&host), Vec::<String>::new(), "nothing before `y`");
    write_choices(&mut app, &host);
    assert_eq!(done(&host).last().unwrap(), "theme catppuccin-latte");
    // The colors stay on the steps that follow.
    assert_eq!(app.look.theme, "catppuccin-latte");
}

#[test]
fn a_theme_that_is_not_written_is_given_back() {
    // `esc` on the step: nothing chosen.
    let (mut app, _) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Down, KeyCode::Esc]);
    assert_eq!(step(&app), Some(Step::Choices));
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
    // Only the mark that it was seen: nothing else is written.
    assert_eq!(done(&host), ["seen"]);

    // Kept, then its line unticked: the colors and the task follow.
    let (mut app, host) = opened(false);
    press(&mut app, &[KeyCode::Enter, KeyCode::Down, KeyCode::Enter]);
    press(
        &mut app,
        &[KeyCode::Down, KeyCode::Down, KeyCode::Char(' ')],
    );
    assert_eq!(app.look.theme, "auto");
    assert!(!theme(&app));
    write_choices(&mut app, &host);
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
    assert_eq!(effect, Some(Effect::Setup(Ask::Detect)));
}

#[test]
fn the_whole_file_popup_says_it_only_reads() {
    let (mut app, _host) = opened(false);
    to_choices(&mut app);
    press(&mut app, &[KeyCode::Char('o')]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("any key closes"), "{shown}");
    assert!(
        !shown.contains("review.auto"),
        "off already: nothing to write: {shown}"
    );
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
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('w')],
    );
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
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('w')],
    );
    // With no repository listed, the path is what is asked.
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("‹ a path ›"), "{shown}");
    for c in "Write the intro".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Tab; 2]);
    for c in "~/code/blog".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    insta::assert_snapshot!("new_path_100x30", screen(&mut app, 100, 30));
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
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('m')],
    );
    press(&mut app, &[KeyCode::Tab]);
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

#[test]
fn what_the_ai_proposes_is_shown_whole_and_one_enter_validates_it() {
    use volee_setup::proposal::{Proposal, Proposed};
    let dir = tempfile::tempdir().unwrap();
    let (api, web, trial) = (
        dir.path().join("api"),
        dir.path().join("web"),
        dir.path().join("trial"),
    );
    for path in [&api, &web, &trial] {
        std::fs::create_dir_all(path).unwrap();
    }
    let proposed = |path: &PathBuf, note: &str| Proposed {
        path: path.clone(),
        note: note.to_owned(),
    };
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    *host.proposal.lock().unwrap() = Some(Proposal {
        projects: vec![proposed(&api, "an API"), proposed(&web, "a front")],
        ignore: vec![proposed(&trial, "a trial")],
        roles: Vec::new(),
    });
    *host.progress.lock().unwrap() = vec![(Some("working"), vec![]), (None, vec![])];
    press(&mut app, &[KeyCode::Enter]);
    assert!(app.setup_said(Reply::Claude(host.open_claude())).is_some());
    // The first look shows a session that works: nothing yet.
    app.setup_said(Reply::Followed(Box::new(host.follow())));
    assert_eq!(
        step(&app),
        Some(Step::Projects),
        "the list is shown at once"
    );
    // Nothing was written by the proposal alone.
    assert_eq!(done(&host), ["config", "agents setup", "claude"]);
    let next = Effect::Setup(Ask::Detect);
    answer(&mut app, &host, Some(next));
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("an API") && shown.contains("a trial"),
        "{shown}"
    );
    assert!(shown.contains("[✗] trial"), "{shown}");
    // Leaving a line unticked and one more ignored, then ONE Enter.
    press(&mut app, &[KeyCode::Char(' ')]);
    press(&mut app, &[KeyCode::Down, KeyCode::Char('Z')]);
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    assert_eq!(
        done(&host)[3..],
        [
            format!("ignore {} (a front)", web.display()),
            format!("ignore {} (a trial)", trial.display()),
        ]
    );
    accept_sessions(&mut app, &host);
    assert_eq!(step(&app), Some(Step::Done));
}

#[test]
fn the_preview_names_the_account_file_the_connection_touches() {
    let (mut app, _host) = opened(false);
    to_choices(&mut app);
    press(&mut app, &[KeyCode::Char('o')]);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains(&format!("{HOME}/.claude/settings.json")),
        "{shown}"
    );
    assert!(
        !shown.contains("hooks in the settings of each AI"),
        "{shown}"
    );
}

#[test]
fn an_ignored_folder_says_it_takes_every_project_under_it() {
    use volee_setup::proposal::{Proposal, Proposed};
    let dir = tempfile::tempdir().unwrap();
    let (sandbox, alpha, shop) = (
        dir.path().join("sandbox"),
        dir.path().join("sandbox").join("alpha"),
        dir.path().join("shop"),
    );
    for path in [&alpha, &shop] {
        std::fs::create_dir_all(path).unwrap();
    }
    let proposed = |path: &PathBuf, note: &str| Proposed {
        path: path.clone(),
        note: note.to_owned(),
    };
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    *host.proposal.lock().unwrap() = Some(Proposal {
        projects: vec![proposed(&shop, "a shop"), proposed(&alpha, "a trial")],
        ignore: vec![proposed(&sandbox, "test folder")],
        roles: Vec::new(),
    });
    *host.progress.lock().unwrap() = vec![(Some("working"), vec![]), (None, vec![])];
    press(&mut app, &[KeyCode::Enter]);
    assert!(app.setup_said(Reply::Claude(host.open_claude())).is_some());
    app.setup_said(Reply::Followed(Box::new(host.follow())));
    answer(&mut app, &host, Some(Effect::Setup(Ask::Detect)));
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("sandbox/ and every project under it (1 known)"),
        "{shown}"
    );
    // A repository with nothing under it says what the AI said, and no more.
    assert!(!shown.contains("shop/ and every"), "{shown}");
    let name = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    insta::assert_snapshot!("start_ignored_folder_100x30", portable_paths(&shown, &name));
}

/// The screen with each path that runs through the temporary directory `name` reduced to
/// `TMP/<what follows>`, and the spaces of those lines squeezed: how much of a path the
/// screen abbreviates, and what comes before the name, depend on the system's temporary
/// folder (`/tmp`, `/var/folders/...`, `/private/var/...`), so no part of it may be kept.
fn portable_paths(shown: &str, name: &str) -> String {
    shown
        .lines()
        .map(|line| {
            if !line.contains(name) {
                return line.to_owned();
            }
            let mut out = Vec::new();
            for word in line.split(' ').filter(|word| !word.is_empty()) {
                match word.find(name) {
                    Some(at) => out.push(format!("TMP{}", &word[at + name.len()..])),
                    None => out.push(word.to_owned()),
                }
            }
            let indent = &line[..line.len() - line.trim_start().len()];
            format!("{indent}{}", out.join(" "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_setup_session_started_in_the_background_opens_in_volee_and_is_still_followed() {
    use crate::terminal::attach_background;

    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    press(&mut app, &[KeyCode::Enter]);
    let attach = attach_background("/bin/claude", "1a2b3c4d", Path::new("/code"), "setup", None);
    let launched = Launched {
        lines: vec!["✓ started in Claude Code's background, 1a2b3c4d".to_owned()],
        attach: Some(attach.clone()),
    };
    let effect = app.setup_said(Reply::Claude(Ok(launched)));
    // Its terminal opens over everything, and the setup goes on following it.
    assert_eq!(
        effect,
        Some(Effect::Terminal(
            Box::new(attach.clone()),
            Some(Ask::Follow)
        ))
    );
    assert_eq!(step(&app), Some(Step::Following));
    assert!(app.live.as_ref().is_some_and(|view| view.own));
    // Leaving the view gives the setup back.
    let back = app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
    assert_eq!(back, None);
    assert!(app.live.is_none());
    assert_eq!(step(&app), Some(Step::Following));
    // The way back says where it leads, and Enter goes back into the session
    // instead of jumping to the next step.
    let again = press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        again,
        Some(Effect::Terminal(Box::new(attach), Some(Ask::Follow)))
    );
    assert_eq!(step(&app), Some(Step::Following));
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("back to the setup"), "{shown}");
    assert!(!shown.contains("back to volee"), "{shown}");
}

#[test]
fn a_session_that_is_not_listed_yet_is_not_said_to_be_starting_forever() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    press(&mut app, &[KeyCode::Enter]);
    assert!(app.setup_said(Reply::Claude(host.open_claude())).is_some());
    *host.progress.lock().unwrap() = vec![(None, vec![])];
    for _ in 0..3 {
        app.setup_said(Reply::Followed(Box::new(host.follow())));
    }
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("running: Claude Code does not list it yet"),
        "{shown}"
    );
}

/// What `volee setup` in a terminal does after it wrote the list: the machine
/// is read and the last screen comes at once.
fn finished() -> (App, Arc<Fake>) {
    let host = Arc::new(Fake {
        configured: Mutex::new(true),
        ..Fake::default()
    });
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = app.open_finish();
    answer(&mut app, &host, effect);
    accept_sessions(&mut app, &host);
    (app, host)
}

/// The sessions step, as a person who agrees with what is proposed: one Enter.
fn accept_sessions(app: &mut App, host: &Fake) {
    assert_eq!(step(app), Some(Step::Sessions), "the sessions come first");
    let effect = press(app, &[KeyCode::Enter]);
    answer(app, host, effect);
}

#[test]
fn a_list_written_elsewhere_ends_on_the_last_screen() {
    let (mut app, _) = finished();
    assert_eq!(step(&app), Some(Step::Done));
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let shown = screen(&mut app, width, height);
        for needle in [
            "you're set",
            "WHAT IS SET",
            "FOUR GESTURES",
            "↵ go to volee",
        ] {
            assert!(shown.contains(needle), "{needle}\n{shown}");
        }
        insta::assert_snapshot!(format!("finish_{width}x{height}"), shown);
    }
    // One ↵ goes to the main screen.
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), None);
}

fn role(
    session: &str,
    harness: &str,
    role: volee_setup::roles::Role,
    under: Option<&str>,
    source: volee_setup::roles::Source,
    note: &str,
) -> volee_setup::roles::RoleLine {
    volee_setup::roles::RoleLine {
        session: session.to_owned(),
        id: Some(format!("id-{session}")),
        unsure: false,
        harness: harness.to_owned(),
        role,
        under: under.map(str::to_owned),
        source,
        note: note.to_owned(),
    }
}

/// The last screen of `volee setup` with these roles known, stopped on the
/// sessions step.
fn on_sessions(roles: Vec<volee_setup::roles::RoleLine>) -> (App, Arc<Fake>) {
    let host = Arc::new(Fake {
        configured: Mutex::new(true),
        roles: Mutex::new(roles),
        ..Fake::default()
    });
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = app.open_finish();
    answer(&mut app, &host, effect);
    assert_eq!(step(&app), Some(Step::Sessions));
    (app, host)
}

fn mixed_roles() -> Vec<volee_setup::roles::RoleLine> {
    use volee_setup::roles::{Role, Source};
    vec![
        role(
            "api-fix",
            "claude",
            Role::Coordinator,
            Some("shop"),
            Source::Registry,
            "rex-cockpit coordinator",
        ),
        role(
            "web-ui",
            "claude",
            Role::Worker,
            Some("shop"),
            Source::Registry,
            "rex-cockpit worker",
        ),
        role(
            "codex-forever",
            "codex",
            Role::Alone,
            None,
            Source::Ai,
            "Codex in druid-forever, no mission there",
        ),
        role(
            "opencode-sandbox",
            "opencode",
            Role::Worker,
            Some("shop"),
            Source::Ai,
            "its folder is a worktree of the shop mission",
        ),
    ]
}

#[test]
fn your_sessions_show_the_registry_ticked_the_ai_with_its_reason_and_an_offered_lead() {
    let (mut app, _host) = on_sessions(mixed_roles());
    for (width, height) in [(100, 30), (190, 50)] {
        let shown = screen(&mut app, width, height);
        for needle in [
            "your sessions",
            "Create your lead",
            "ALREADY STATED BY YOUR TOOLS",
            "PROPOSED BY THE AI",
            "[x] api-fix",
            "why: Codex in druid-forever",
        ] {
            assert!(shown.contains(needle), "{needle}\n{shown}");
        }
        insta::assert_snapshot!(format!("sessions_{width}x{height}"), shown);
    }
}

#[test]
fn without_a_registry_everything_comes_from_the_ai_and_a_lead_in_the_list_is_not_offered_twice() {
    use volee_setup::roles::{Role, Source};
    let (mut app, _host) = on_sessions(vec![
        role(
            "api-fix",
            "claude",
            Role::Lead,
            None,
            Source::Ai,
            "it started 3 sessions and edits nothing",
        ),
        role(
            "web-ui",
            "claude",
            Role::Worker,
            Some("shop"),
            Source::Ai,
            "its branch belongs to the shop mission",
        ),
    ]);
    let shown = screen(&mut app, 100, 30);
    assert!(!shown.contains("Create your lead"), "{shown}");
    assert!(!shown.contains("ALREADY STATED"), "{shown}");
    assert!(shown.contains("it started 3 sessions"), "{shown}");
    insta::assert_snapshot!("sessions_without_registry_100x30", shown);
}

#[test]
fn one_enter_records_every_ticked_role_then_starts_the_lead() {
    let (mut app, host) = on_sessions(mixed_roles());
    // Change one line first: the opencode session stays on its own.
    press(
        &mut app,
        &[KeyCode::Down, KeyCode::Down, KeyCode::Down, KeyCode::Down],
    );
    press(&mut app, &[KeyCode::Right]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("the AI said worker"), "{shown}");
    let before = done(&host).len();
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    let added: Vec<String> = done(&host)[before..].to_vec();
    assert_eq!(
        added,
        [
            "role api-fix coordinator".to_owned(),
            "role web-ui worker".to_owned(),
            "role codex-forever on its own".to_owned(),
            "role opencode-sandbox on its own".to_owned(),
            format!("lead lead in {HOME}/code on the default"),
        ]
    );
    assert_eq!(step(&app), Some(Step::Done));
}

#[test]
fn an_unticked_lead_is_not_started_and_a_line_left_is_not_recorded() {
    let (mut app, host) = on_sessions(mixed_roles());
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')],
    );
    let before = done(&host).len();
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    let added: Vec<String> = done(&host)[before..].to_vec();
    assert_eq!(added.len(), 3, "{added:?}");
    assert!(
        added.iter().all(|line| line.starts_with("role ")),
        "{added:?}"
    );
    assert!(
        !added.iter().any(|line| line.contains("api-fix")),
        "{added:?}"
    );
}

#[test]
fn a_second_list_from_the_session_replaces_the_first_one_shown() {
    use volee_setup::proposal::{Proposal, Proposed};
    let dir = tempfile::tempdir().unwrap();
    let (wide, one) = (dir.path().join("wide"), dir.path().join("one"));
    for path in [&wide, &one] {
        std::fs::create_dir_all(path).unwrap();
    }
    let proposed = |path: &PathBuf, note: &str| Proposed {
        path: path.clone(),
        note: note.to_owned(),
    };
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    *host.proposal.lock().unwrap() = Some(Proposal {
        projects: vec![proposed(&wide, "a wide list")],
        ..Proposal::default()
    });
    *host.progress.lock().unwrap() = vec![(Some("working"), vec![])];
    press(&mut app, &[KeyCode::Enter]);
    assert!(app.setup_said(Reply::Claude(host.open_claude())).is_some());
    let next = app.setup_said(Reply::Followed(Box::new(host.follow())));
    assert_eq!(step(&app), Some(Step::Projects));
    assert!(next.is_some());
    // The session goes on working and hands over one project only.
    *host.proposal.lock().unwrap() = Some(Proposal {
        projects: vec![proposed(&one, "the only one")],
        ..Proposal::default()
    });
    let mut effect = next;
    let mut guard = 0;
    while let Some(Effect::Setup(ask)) = effect.take() {
        guard += 1;
        assert!(guard < 6, "the looking never stops");
        let reply = match ask {
            Ask::Detect => Reply::Found(Box::new(host.detect()), host.agents_status()),
            Ask::Follow => Reply::Followed(Box::new(host.follow())),
            other => panic!("{other:?}"),
        };
        effect = app.setup_said(reply);
        if guard == 3 {
            // It ends.
            *host.progress.lock().unwrap() = vec![(None, vec![])];
        }
    }
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("the only one"), "{shown}");
    assert!(!shown.contains("a wide list"), "{shown}");
}

/// A5-A14: what the new person met in the first trial.
#[test]
fn the_lead_model_is_chosen_with_m_and_shown_on_its_line() {
    let (mut app, host) = on_sessions(mixed_roles());
    assert!(screen(&mut app, 100, 30).contains("model default"));
    press(&mut app, &[KeyCode::Char('m')]);
    assert!(screen(&mut app, 100, 30).contains("model opus"));
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    assert!(
        done(&host).iter().any(|line| line.ends_with(" on opus")),
        "{:?}",
        done(&host)
    );
    // The last screen says the lead works and where to talk to it.
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("takes stock: write to it in its terminal"),
        "{shown}"
    );
}

#[test]
fn what_the_person_linked_is_kept_never_proposed_to_undo_nor_written() {
    use volee_setup::roles::{Role, Source};
    let mut kept = role(
        "api-fix",
        "claude",
        Role::Worker,
        Some("shop"),
        Source::Linked,
        "linked by you",
    );
    kept.id = Some("id-api-fix".to_owned());
    let (mut app, host) = on_sessions(vec![kept]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("LINKED BY YOU"), "{shown}");
    // Neither space nor the arrows change it, and Enter writes no role for it.
    press(
        &mut app,
        &[KeyCode::Down, KeyCode::Char(' '), KeyCode::Right],
    );
    let before = done(&host).len();
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    let added: Vec<String> = done(&host)[before..].to_vec();
    assert!(
        !added.iter().any(|line| line.contains("api-fix")),
        "{added:?}"
    );
}

#[test]
fn esc_on_your_sessions_still_ends_on_the_last_screen() {
    let (mut app, host) = on_sessions(mixed_roles());
    let effect = press(&mut app, &[KeyCode::Esc]);
    answer(&mut app, &host, effect);
    assert_eq!(step(&app), Some(Step::Done));
    assert!(screen(&mut app, 100, 30).contains("you're set"));
}

#[test]
fn an_empty_list_of_projects_goes_on_with_enter_and_wraps_its_command() {
    let host = Arc::new(Fake {
        bare: true,
        ..Fake::default()
    });
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    // By hand, with nothing seen: the command is whole on 80 columns.
    press(&mut app, &[KeyCode::Char('m')]);
    assert_eq!(step(&app), Some(Step::Projects));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("No project seen"), "{shown}");
    assert!(shown.contains("repos add <path>"), "{shown}");
    assert!(!shown.contains('…'), "{shown}");
    let effect = press(&mut app, &[KeyCode::Enter]);
    answer(&mut app, &host, effect);
    assert_ne!(step(&app), Some(Step::Projects));
}

#[test]
fn the_welcome_wraps_its_sentences_at_80_columns() {
    let (mut app, _host) = opened(false);
    let shown = screen(&mut app, 80, 24);
    for line in shown.lines().filter(|l| l.contains('┃')) {
        assert!(!line.contains("…  ┃"), "cut: {line}");
    }
}

#[test]
fn the_last_screen_names_the_keys_of_the_leader_menu() {
    let (mut app, _host) = finished();
    let shown = screen(&mut app, 100, 30);
    assert!(!shown.contains(" S lists"), "{shown}");
    assert!(!shown.contains("S, on any screen"), "{shown}");
}

#[test]
fn lazygit_is_offered_when_it_is_there_and_never_chosen_for_the_person() {
    let host = Arc::new(Fake::default());
    *host.lazygit.lock().unwrap() = true;
    let mut app = app(&host);
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    let found = screen(&mut app, 100, 30);
    assert!(found.contains("d can open it"), "{found}");
    to_choices(&mut app);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("[ ] lazygit is here"), "{shown}");
    insta::assert_snapshot!("start_choices_lazygit_100x30", shown);
    let small = screen(&mut app, 80, 24);
    insta::assert_snapshot!("start_choices_lazygit_80x24", small);
    let place = app.setup.as_ref().unwrap().items.iter();
    let row = place
        .clone()
        .position(|(i, _)| *i == Item::Lazygit)
        .unwrap();
    for _ in 0..row {
        press(&mut app, &[KeyCode::Down]);
    }
    press(&mut app, &[KeyCode::Char(' ')]);
    write_choices(&mut app, &host);
    assert!(
        done(&host).contains(&"lazygit".to_owned()),
        "{:?}",
        done(&host)
    );
    // The diff follows at once, without a restart.
    assert_eq!(app.act.shown, crate::act::diff::Shown::Lazygit);
}

/// A setup opened while the daemon knows the setting of good practice and
/// nobody answered it.
fn opened_unanswered() -> (App, Arc<Fake>) {
    let host = Arc::new(Fake::default());
    let mut app = app(&host);
    app.snapshot.practice.known = true;
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    (app, host)
}

#[test]
fn good_practice_is_asked_once_with_propose_preselected() {
    let (mut app, host) = opened_unanswered();
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("1 of 5"), "{shown}");
    press(&mut app, &[KeyCode::Enter, KeyCode::Esc]);
    assert_eq!(step(&app), Some(Step::Practice));
    for (width, height) in [(80, 24), (120, 40), (190, 50)] {
        insta::assert_snapshot!(
            format!("start_practice_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
    let shown = screen(&mut app, 120, 40);
    // Pressing Enter is not a choice made on purpose: the cursor starts on
    // "volee proposes", never on "volee looks after it".
    assert!(shown.contains("▸ volee proposes"), "{shown}");
    assert!(!shown.contains("▸ volee looks after it"), "{shown}");
    assert!(shown.contains("3 of 5"), "{shown}");
    // `←` goes back to the colors, and the choices come back to it.
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(step(&app), Some(Step::Theme));
    press(&mut app, &[KeyCode::Esc, KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Choices));
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(step(&app), Some(Step::Practice));
    // Another line is kept when the person comes back to the question.
    press(&mut app, &[KeyCode::Up, KeyCode::Enter, KeyCode::Left]);
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("▸ volee looks after it"), "{shown}");
    // `↵` alone on the line the question started on keeps "volee proposes";
    // nothing is written before `y`.
    press(&mut app, &[KeyCode::Down, KeyCode::Enter]);
    assert_eq!(done(&host), Vec::<String>::new());
    press(&mut app, &[KeyCode::Enter]);
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("settings.json: good practice, volee proposes"),
        "{shown}"
    );
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert!(
        done(&host).contains(&"practice propose".to_owned()),
        "{:?}",
        done(&host)
    );
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("✓ good practice: volee proposes"), "{shown}");
}

#[test]
fn good_practice_is_not_asked_of_somebody_who_answered_or_by_an_older_daemon() {
    // An older daemon: four steps, as before.
    let (mut app, _host) = opened(false);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("1 of 4"), "{shown}");
    to_choices(&mut app);
    // Somebody who answered.
    let host = Arc::new(Fake::default());
    let mut app = self::app(&host);
    app.snapshot.practice = crate::settings::practice::invented();
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    assert!(!done(&host).iter().any(|did| did.starts_with("practice")));
}

/// A setup opened while the daemon says the language of the AI as `language`.
fn opened_with_language(language: volee_proto::language::AiLanguage) -> (App, Arc<Fake>) {
    let host = Arc::new(Fake::default());
    let mut app = app(&host);
    app.snapshot.language = Some(Box::new(language));
    screen(&mut app, 100, 30);
    let effect = press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('s')],
    );
    answer(&mut app, &host, effect);
    (app, host)
}

#[test]
fn the_language_of_the_ai_is_asked_first_filled_with_the_guess() {
    use volee_proto::language::Asked;
    let guess = crate::language::tests::guessed("français", Asked::Never);
    let (mut app, host) = opened_with_language(guess);
    // The very first step, before what volee found.
    assert_eq!(step(&app), Some(Step::Language));
    // No letter leaves from there: ctrl+c does, as everywhere, and the keys say so.
    assert!(screen(&mut app, 100, 30).contains("esc pass   ctrl+c quit"));
    let leave = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(app.key(leave), Some(Effect::Quit));
    assert_eq!(done(&host), Vec::<String>::new());
    for (width, height) in [(200, 60), (100, 30)] {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("▸ français▏"), "{shown}");
        assert!(shown.contains("↵ keep “français”"), "{shown}");
        assert!(shown.contains("1 of 5 · the language of the AI"), "{shown}");
        assert!(shown.contains("asked first"), "{shown}");
        insta::assert_snapshot!(format!("start_language_{width}x{height}"), shown);
    }
    let shown = screen(&mut app, 200, 60);
    assert!(
        shown.contains("a guess: the language setting of Claude Code says “français”"),
        "{shown}"
    );
    // Every letter is text: neither `q` nor `c` nor `D` leaves the field.
    for _ in 0.."français".chars().count() {
        press(&mut app, &[KeyCode::Backspace]);
    }
    // An empty name is not kept.
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Language));
    for c in "qcD".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    assert_eq!(step(&app), Some(Step::Language));
    assert!(screen(&mut app, 200, 60).contains("▸ qcD▏"));
    for _ in 0..3 {
        press(&mut app, &[KeyCode::Backspace]);
    }
    for c in "Deutsch".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Found));
    assert!(screen(&mut app, 100, 30).contains("2 of 5 · found"));
    // `←` comes back to the field, which kept what was typed.
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(step(&app), Some(Step::Language));
    assert!(screen(&mut app, 200, 60).contains("▸ Deutsch▏"));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Theme));
    assert!(screen(&mut app, 100, 30).contains("3 of 5 · colors"));
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(step(&app), Some(Step::Found));
    press(&mut app, &[KeyCode::Enter, KeyCode::Esc]);
    assert_eq!(step(&app), Some(Step::Choices));
    // Nothing is written before `y`, and what is asked names it.
    assert_eq!(done(&host), Vec::<String>::new());
    press(&mut app, &[KeyCode::Enter]);
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("settings.json: the language of the AI, “Deutsch”"),
        "{shown}"
    );
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert!(
        done(&host).contains(&"language Deutsch".to_owned()),
        "{:?}",
        done(&host)
    );
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("✓ language of the AI: Deutsch, your choice"),
        "{shown}"
    );
}

#[test]
fn esc_on_the_language_passes_the_step_and_the_guess_stays_a_guess() {
    use volee_proto::language::Asked;
    let guess = crate::language::tests::guessed("français", Asked::Never);
    let (mut app, host) = opened_with_language(guess);
    press(&mut app, &[KeyCode::Esc]);
    // The setup is still there: only the step was passed.
    assert_eq!(step(&app), Some(Step::Found));
    // Checking the machine again does not ask twice.
    let effect = press(&mut app, &[KeyCode::Char('c')]);
    answer(&mut app, &host, effect);
    assert_eq!(step(&app), Some(Step::Found));
    press(&mut app, &[KeyCode::Enter, KeyCode::Esc, KeyCode::Enter]);
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("settings.json: the language of the AI stays a guess, not asked again"),
        "{shown}"
    );
    let effect = press(&mut app, &[KeyCode::Char('y')]);
    answer(&mut app, &host, effect);
    assert!(
        done(&host).contains(&"language skipped".to_owned()),
        "{:?}",
        done(&host)
    );
}

#[test]
fn the_language_is_not_asked_once_chosen_once_passed_or_by_an_older_daemon() {
    use volee_proto::language::Asked;
    for language in [
        crate::language::tests::chosen("Deutsch"),
        crate::language::tests::guessed("français", Asked::Skipped),
    ] {
        let (mut app, host) = opened_with_language(language);
        let shown = screen(&mut app, 100, 30);
        assert!(shown.contains("1 of 4"), "{shown}");
        to_choices(&mut app);
        write_choices(&mut app, &host);
        assert!(!done(&host).iter().any(|did| did.starts_with("language")));
    }
    // An older daemon says nothing of it.
    let (mut app, _host) = opened(false);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(step(&app), Some(Step::Theme));
}

#[test]
fn a_setup_that_asks_the_language_keeps_the_window_asked_once_away() {
    use volee_proto::language::Asked;
    let guess = crate::language::tests::guessed("français", Asked::Never);
    let (mut app, _host) = opened_with_language(guess.clone());
    // The step is passed and the setup closed with nothing written: this run
    // does not ask again.
    press(&mut app, &[KeyCode::Esc, KeyCode::Esc]);
    assert!(app.setup.is_none());
    let mut next = snapshot();
    next.decisions.clear();
    next.language = Some(Box::new(guess));
    app.take(next);
    assert!(!matches!(app.overlay, Some(Overlay::LanguageQuestion(_))));
}
