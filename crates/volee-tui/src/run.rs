//! The terminal, the connection to the daemon and the loop. No async runtime:
//! one thread reads the keyboard, one reads the socket, one channel feeds the
//! loop. The loop wakes on its own for the ages, and at a frame rate only
//! while something on screen is animated.

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, Event,
};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use volee_mux::{How, MuxError, Run, Whereabouts};
use volee_proto::act::{
    Acted, AgentRef, Decide, DecideParams, EditorCommand, EditorParams, Extend, Fix, FixParams,
    IdParams, JournalList, JournalParams, ListWorktrees, Merge, MergeParams, ReviewRequest,
    RiskParams, RunIn, SetRisk, TidyWorktree, UiSettings, WorkGet, WorktreeList, WorktreesList,
    WorktreesSetAside, WorktreesTidy,
};
use volee_proto::blocking;
use volee_proto::disk::{CleanParams, DiskClean, DiskRead, DiskView};
use volee_proto::letters::{LetterRef, LettersSend, LettersTakeBack, SendLetter};
use volee_proto::methods::{Empty, Method};
use volee_proto::questions::{AnswerFeedback, FeedbackRef, SetFeedbackAside};
use volee_proto::records::EndingParams;
use volee_proto::rpc::{Id, Incoming, Outcome, Request, Version2};
use volee_proto::tune::{CancelParams, TuneAsk, TuneCancel, TuneRead};
use volee_proto::ui::{AgentPanes, PaneParams, Snapshot, UI_SNAPSHOT, UiSubscribe};

use crate::act::{Call, Open, Reply};
use crate::app::{App, Effect, Report};
use crate::close::programs;
use crate::idle::After;
use crate::launch::{self, Repo, Setup};
use crate::leaving::{self, Carrier, Closed, Deed, Way};
use crate::saver::{self, Saver, Waits};
use crate::select::{self, Act, Select};
use crate::setup::{Ask, Reply as SetupReply, SetupHost, Task};
use crate::terminal::Attach;
use crate::theme::{self, Look};
use crate::{act, draw, end, live, see};
use volee_config::BirdsAfter;

/// How often the loop wakes to move the ages, which are in minutes: one may
/// lag by this much. Nothing is written when none of them moved, and each
/// wake costs a few milliseconds, which adds up over hours.
const TICK: Duration = Duration::from_secs(30);
/// How long between two tries to reach a daemon that went away.
const RECONNECT: Duration = Duration::from_millis(500);
/// How long between two looks at the versions: a window can stay open for days.
const VERSIONS: Duration = Duration::from_secs(30);
/// How long `--version` of the installed program may take.
const PROGRAM: Duration = Duration::from_secs(5);
/// How long the setup waits between two looks at the AI's session.
const FOLLOW: Duration = Duration::from_secs(3);

/// How the interface is started.
#[derive(Debug)]
pub struct Options {
    /// The daemon's socket.
    pub socket: PathBuf,
    /// How the person calls this program.
    pub command: String,
    /// What launching needs; the socket and the variables are filled here.
    pub launching: Setup,
    /// `tui.json`, where the theme chosen is kept.
    pub settings: PathBuf,
    /// The `theme` of `config.lua`.
    pub theme: Option<String>,
    /// The `birds_after` of `config.lua`, which wins over what `tui.json` keeps.
    pub birds_after: Option<BirdsAfter>,
    /// `sound.json`, where the sound chosen is kept.
    pub sound_file: PathBuf,
    /// `view.json`, where what is folded is kept.
    pub view_file: PathBuf,
    /// The `sound` of `config.lua`, which wins.
    pub sound: volee_config::Sound,
    /// The `mouse` of `config.lua`.
    pub mouse: volee_config::MouseSettings,
    /// What the setup reads and writes; `None` in the demo, which has none.
    pub host: Option<Arc<dyn SetupHost>>,
    /// Open the setup at start, first run or not.
    pub setup: bool,
    /// Open its last screen at start: the list was just written elsewhere.
    pub finish: bool,
}

/// Why the interface stopped on its own.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The terminal could not be set up or written to.
    #[error("cannot use this terminal: {0}")]
    Terminal(#[from] io::Error),
}

/// How many seconds the interface reads again an explanation being written.
const FOLLOWS_AN_EXPLANATION: u32 = 600;

pub(crate) enum Message {
    Input(Event),
    /// What a look asked by `p` found.
    Answered(String, Result<live::Sight, String>),
    Snapshot(Box<Snapshot>),
    Lost,
    Refused(String),
    Saw(Report),
    /// What the launch of this agent said, and its task when it did not start.
    Launched(String, Report, Option<String>),
    /// A session started in Claude Code's background: it opens in volee's own
    /// terminal.
    Opened(Box<Attach>),
    Reply(Box<Reply>),
    /// From the view opened with this number.
    Live(u64, live::Said),
    /// From the tool opened with this number.
    Tool(u64, live::Said),
    /// Whether this session can be gone to, and in what.
    There(String, live::Sight),
    /// Whether this session can be ended, and how.
    CanEnd(String, Result<end::Target, String>),
    /// What closing a mission would do, or why it cannot be closed.
    CanClose(String, Box<Result<crate::close::Plan, Vec<String>>>),
    /// The same for each mission that is over.
    CanCloseOver(u32, Vec<(String, Result<crate::close::Plan, Vec<String>>)>),
    /// What the setup asked for.
    Setup(Box<SetupReply>),
    /// The repositories after a change of the list.
    Repositories(Vec<Repo>),
    /// The connection to this settings file is outdated.
    Outdated(PathBuf),
    /// What became of a selection, or of a web address.
    Handed(select::desk::Done),
    /// What was left to do after the last effect.
    Then(Box<Effect>),
    /// What a look at the versions found: `None` when they all agree.
    Versions(Option<crate::stale::Stale>),
    /// The answer to what the person did, by its number (see [`crate::leaving`]);
    /// nothing when it stopped without one.
    Came(u64, Option<Box<Message>>),
}

/// A program that takes this terminal: the interface steps aside for it.
struct Here {
    argv: Vec<String>,
    cwd: PathBuf,
}

/// The terminal, with the mouse and pastes reported.
fn capture() -> bool {
    // The birds are drawn seldom while the terminal is not looked at.
    execute!(
        io::stdout(),
        EnableMouseCapture,
        EnableBracketedPaste,
        EnableFocusChange
    )
    .is_ok()
}

fn release() {
    let _ = execute!(
        io::stdout(),
        DisableFocusChange,
        DisableMouseCapture,
        DisableBracketedPaste
    );
}

pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Runs the interface until the person quits.
pub fn run(options: &Options) -> Closed {
    interface(options, false)
}

/// Runs the demo: the interface on an invented machine, with no daemon.
/// The theme is the person's own, read from `settings` and `theme` as in
/// [`Options`]; nothing is written.
pub fn demo(
    command: &str,
    settings: PathBuf,
    theme: Option<String>,
    mouse: volee_config::MouseSettings,
    birds_after: Option<BirdsAfter>,
) -> Closed {
    let nothing = Options {
        socket: PathBuf::new(),
        command: command.to_owned(),
        launching: Setup::default(),
        settings,
        theme,
        birds_after,
        sound_file: PathBuf::new(),
        view_file: PathBuf::new(),
        sound: volee_config::Sound::default(),
        mouse,
        host: None,
        setup: false,
        finish: false,
    };
    interface(&nothing, true)
}

/// The loop, on the daemon of `options`; `alone`, on the demo and no daemon.
#[allow(clippy::too_many_lines)] // One loop, read from top to bottom.
fn interface(options: &Options, alone: bool) -> Closed {
    let (sender, receiver) = mpsc::channel();
    // What the person did and did not see the answer of.
    let way = Way::default();
    let env = volee_mux::process_env();
    let home = PathBuf::from(env.get("HOME").cloned().unwrap_or_default());
    let mut app = App::new(&options.command);
    let adapters = volee_mux::detect(&home, &env);
    app.inside = volee_mux::current(&adapters, &env).map(volee_mux::Multiplexer::name);
    app.zoom.sheet.shift = shift(now());
    app.launching = Setup {
        socket: options.socket.clone(),
        env: env.clone(),
        ..options.launching.clone()
    };

    // Asked before anything reads the terminal.
    let (terminal_is, its_own) = theme::detect(env.get("COLORFGBG").map(String::as_str));
    let colorless = env.get("NO_COLOR").is_some_and(|set| !set.is_empty());
    app.look = Look::new(
        options.theme.clone(),
        &theme::settings::load(&options.settings),
        theme::rex::installed(&home),
        terminal_is,
    );
    app.look.colorless = colorless;
    app.look.told = its_own;
    app.note = app.look.refused();
    let last = theme::settings::load_diff(&options.settings);
    app.act.shown = act::diff::Shown::read(last.as_deref());
    app.sound = crate::SoundSetup {
        config: options.sound.clone(),
        chosen: volee_sound::load_chosen(&options.sound_file),
        names: volee_sound::available(&home),
    };
    app.changing.folder = options.settings.parent().map(Path::to_path_buf);
    app.aviary.taste = theme::settings::load_birds(&options.settings);
    app.aviary.terminal = crate::aviary::Terminal::of(&env);
    app.saver = Saver::new(
        Waits {
            config: options.birds_after.map(|after| match after {
                BirdsAfter::Never => After::Never,
                BirdsAfter::Minutes(minutes) => After::Minutes(minutes),
            }),
            chosen: theme::settings::load_birds_after(&options.settings),
            trial: env.get(saver::TRIAL).and_then(|wait| wait.parse().ok()),
        },
        now(),
    );
    // The film of the birds starts where the person left.
    app.aviary.seen = crate::aviary::seen(&options.view_file, now());
    app.aviary.begin(crate::aviary::shape(&options.view_file));
    crate::trunk::sides::begin(&mut app, &options.view_file);
    app.kept = crate::kept::load(&options.view_file);
    let mut kept = app.kept.clone();
    let drafts_file = options.view_file.with_file_name(crate::write::FILE);
    app.drafts = crate::write::load(&drafts_file);
    let mut drafts = app.drafts.clone();
    // Shown over the interface while it is there.
    let mut demo = alone.then(|| over(&app));

    // Connected before the terminal is taken, so that the first frame drawn
    // is nearly always the full one.
    let first = if alone {
        None
    } else {
        let socket = options.socket.clone();
        let feed = sender.clone();
        thread::spawn(move || follow(&socket, &feed));
        receiver.recv_timeout(Duration::from_millis(300)).ok()
    };

    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(error) => {
            return Closed {
                result: Err(error.into()),
                unconfirmed: Vec::new(),
            };
        }
    };
    let mouse = capture();
    // `shift+enter` is a key of the interface, and of an agent's own prompt.
    let tmux = app.inside == Some("tmux") && volee_mux::tmux::tells_keys_apart(&env);
    live::io::tell_keys_apart(true, tmux);
    let input = sender.clone();
    // The keyboard is read again only once the last key is handled: a
    // program started here then has the keys to itself.
    let (go_on, wait) = mpsc::channel::<()>();
    thread::spawn(move || {
        while let Ok(event) = event::read() {
            if input.send(Message::Input(event)).is_err() || wait.recv().is_err() {
                break;
            }
        }
    });
    if !alone {
        call(&Call::Journal, &options.socket, way.carry(None, &sender));
        app.host.clone_from(&options.host);
        // Once, at the first run without a `config.lua`.
        if let Some(host) = &options.host
            && (options.setup || options.finish || host.first_run())
            && let Some(Effect::Setup(ask)) = if options.finish {
                app.open_finish()
            } else {
                app.open_setup()
            }
        {
            set_up(host, ask, &way, &sender);
        } else if let Some(host) = &options.host {
            offer_update(host, &sender);
        }
        fetch_settings(&options.socket, &sender);
        watch_versions(&options.socket, &options.command, &env, &sender);
    }

    let mut viewed = Viewed::default();
    // The tabs `p` opened, for agents with no pane.
    let tabs = see::Tabs::default();
    // The tool in the popup, numbered the same way.
    let mut tool: Option<volee_live::Handle> = None;
    let mut tools = 0u64;
    let mut kept_diff = app.act.shown;
    // "view in Rex/tmux" is asked about the selection, only where it can apply.
    let locator = app.inside.is_some().then(|| {
        let feed = sender.clone();
        live::io::locator(
            &options.socket,
            &home,
            Arc::clone(&tabs),
            move |session, sight| {
                let _ = feed.send(Message::There(session, sight));
            },
        )
    });
    let mut looked_at: Option<String> = None;
    // The fresh agents this interface was asked to start, each once.
    let mut taken: std::collections::HashSet<volee_proto::fresh::Next> =
        std::collections::HashSet::new();
    let mut on_screen: Option<Buffer> = None;
    let mut selection = Select::default();
    let mut focus = crate::focus::Focus::new(options.socket.clone());
    let copies = clipboard(&options.mouse, &env, &sender);
    let mut cursor: Option<(u16, u16)> = None;
    let mut pending = first;
    let mut here_queue: Option<Here> = None;
    let mut refreshed = now();
    // Which agent the live view shows, as the daemon was told (ADR 0050).
    let mut looked: Option<String> = None;
    let result = 'interface: loop {
        app.now = now();
        let shown = app.live.as_ref();
        let shown = shown.map(|view| view.agent_session().to_owned());
        let shown = shown.filter(|session| !session.is_empty());
        if shown != looked {
            looked.clone_from(&shown);
            let socket = options.socket.clone();
            thread::spawn(move || crate::release::look(&socket, shown));
        }
        for message in pending.into_iter().chain(receiver.try_iter()) {
            let message = match message {
                Message::Came(id, said) => {
                    way.heard(id);
                    match said {
                        Some(message) => *message,
                        None => continue,
                    }
                }
                message => message,
            };
            let app_now = now();
            app.now = app_now;
            focus.heard(&message);
            let typed = matches!(message, Message::Input(_));
            // What is typed goes to the demo while it is open.
            if let Some(demo) = demo.as_deref_mut() {
                demo.now = app_now;
            }
            if let Message::Input(event) = &message {
                if demo.is_some() {
                    app.saver.elsewhere(app_now);
                }
                if front(&mut demo, &mut app).touched(event) {
                    let _ = go_on.send(());
                    continue;
                }
            }
            if matches!(message, Message::Input(Event::Resize(..))) {
                on_screen = None;
                selection.resized();
            }
            if let Message::Input(Event::Mouse(mouse)) = &message {
                front(&mut demo, &mut app).pressed(*mouse);
            }
            let hand = |act| hand(act, &copies, &options.mouse, &env, &sender);
            let typed_now = matches!(message, Message::Input(Event::Key(_) | Event::Paste(_)));
            let Some(message) = selected(&mut selection, message, app_now, hand) else {
                if typed_now {
                    front(&mut demo, &mut app).typed_while_held();
                }
                let _ = go_on.send(());
                continue;
            };
            if let Message::Handed(done) = message {
                handed(front(&mut demo, &mut app), done);
                continue;
            }
            let snapshot = matches!(message, Message::Snapshot(_));
            let effect = received(&mut app, &mut demo, message, (viewed.number, tools));
            if let Some(then) = app.then.take() {
                let _ = sender.send(Message::Then(Box::new(then)));
            }
            if snapshot {
                let asked = &app.snapshot.practice.starts;
                taken.retain(|next| asked.contains(next));
                for next in asked {
                    if taken.insert(next.clone()) {
                        start_instead(&app, next.clone(), &home, &way, &sender);
                    }
                }
            }
            if snapshot && app.act.settings.editors.is_empty() {
                fetch_settings(&options.socket, &sender);
            }
            // Which programs are installed is asked at each diff.
            let effect = match effect {
                Some(Effect::Open(Open::Diff {
                    dir,
                    base,
                    branch,
                    name,
                })) => {
                    let installed = act::shades::installed(&dir);
                    app.diff_asked(
                        act::diff::Compared {
                            dir,
                            base,
                            branch,
                            name,
                        },
                        installed,
                    )
                }
                other => other,
            };
            match effect {
                // In the demo, `q` leaves it and not volee.
                Some(Effect::Quit) if demo.is_some() && !alone => {
                    demo = None;
                    on_screen = None;
                }
                Some(Effect::Quit) => break 'interface Ok(()),
                Some(Effect::Demo) => {
                    demo = Some(over(&app));
                }
                Some(Effect::See(session)) => {
                    go(&app, session, &options.socket, &home, &tabs, &sender);
                }
                Some(Effect::Where(session)) => {
                    let (socket, home) = (options.socket.clone(), home.clone());
                    let (feed, tabs) = (sender.clone(), Arc::clone(&tabs));
                    thread::spawn(move || {
                        let sight = live::io::look(&socket, &home, &session, &tabs);
                        let _ = feed.send(Message::Answered(session, sight));
                    });
                }
                Some(Effect::View(session)) => {
                    let name = app
                        .live
                        .as_ref()
                        .map(|view| view.name.clone())
                        .unwrap_or_default();
                    let size = view_size(terminal.size().ok(), app.kept.full);
                    let (number, feed) = (viewed.next(app.live.as_mut(), size), sender.clone());
                    viewed.handle = Some(live::io::open(
                        &options.socket,
                        &home,
                        live::io::Opening {
                            session,
                            name,
                            claude: app.launching.claude.clone(),
                            size,
                            colours: app.look.colours(false),
                        },
                        move |said| {
                            let _ = feed.send(Message::Live(number, said));
                        },
                    ));
                }
                Some(Effect::Terminal(mut attach, then)) => {
                    attach.program.colours = app.look.colours(false);
                    let size = view_size(terminal.size().ok(), app.kept.full);
                    let (number, feed) = (viewed.next(app.live.as_mut(), size), sender.clone());
                    viewed.handle =
                        Some(live::io::open_program(attach.program, size, move |said| {
                            let _ = feed.send(Message::Live(number, said));
                        }));
                    if let (Some(ask), Some(host)) = (then, &options.host) {
                        set_up(host, ask, &way, &sender);
                    }
                }
                Some(Effect::Relay(input)) => viewed.early.push(input),
                Some(Effect::Tool(started)) => {
                    // The choice made is remembered with the tool it opened.
                    let shown = app.act.shown;
                    if shown != kept_diff {
                        kept_diff = shown;
                        if let Err(error) =
                            theme::settings::save_diff(&options.settings, shown.word())
                        {
                            app.note = Some(format!(
                                "choice not kept: {}: {error}",
                                options.settings.display()
                            ));
                        }
                    }
                    tools += 1;
                    let (number, feed) = (tools, sender.clone());
                    let screen = terminal
                        .size()
                        .unwrap_or(ratatui::layout::Size::new(80, 24));
                    tool = Some(live::io::open_program(
                        started.program,
                        crate::popup::size(screen.width, screen.height),
                        move |said| {
                            let _ = feed.send(Message::Tool(number, said));
                        },
                    ));
                }
                Some(Effect::ToTool(input)) => {
                    if let Some(tool) = &tool {
                        tool.send(input);
                    }
                }
                Some(Effect::Launch(request)) => {
                    start(&app, *request, &home, &way, &sender);
                }
                Some(Effect::ForAction(agent)) => {
                    start_for_action(&app, *agent, &home, &way, &sender);
                }
                Some(Effect::Beside(waiting)) => {
                    open_beside(&app, *waiting, &home, &way, &sender);
                }
                Some(Effect::Prepare(ask)) => {
                    let deed = ask.changes().then(|| Deed::here("a launch being prepared"));
                    let (setup, sender) = (app.launching.clone(), way.carry(deed, &sender));
                    thread::spawn(move || {
                        let said = crate::prepare::perform(&setup, ask);
                        let reply = crate::prepare::reply(said);
                        let _ = sender.send(Message::Reply(Box::new(reply)));
                    });
                }
                Some(Effect::Setup(ask)) => {
                    if let Some(host) = &options.host {
                        set_up(host, ask, &way, &sender);
                    }
                }
                Some(Effect::UpdateConnection) => {
                    if let Some(host) = &options.host {
                        update_connection(host, &way, &sender);
                    }
                }
                Some(Effect::KeepConnection) => {
                    if let Some(host) = &options.host {
                        host.keep_connection();
                    }
                }
                Some(Effect::CheckEnd(session)) => {
                    check_end(&app, session, &options.socket, &home, &sender);
                }
                Some(Effect::End(session, target)) => {
                    let sender = way.carry(Some(app.ending(&session)), &sender);
                    finish(&app, &session, target, &options.socket, &home, sender);
                }
                Some(Effect::Again(these, all)) => {
                    let deed = Some(Deed::here(again_words(&these)));
                    let (setup, sender) = (app.launching.clone(), way.carry(deed, &sender));
                    thread::spawn(move || {
                        let acted = crate::again::resume_all(&setup, &these, all, None);
                        let _ = sender.send(Message::Reply(Box::new(Reply::Acted {
                            title: "resume",
                            acted,
                        })));
                    });
                }
                Some(Effect::PlanClose(mission)) => {
                    plan_close(&app, mission, &options.socket, &home, &sender);
                }
                Some(Effect::Close(plan, text)) => {
                    let deed = Deed::here(format!("the close of {}", plan.named()));
                    let sender = way.carry(Some(deed.with_text(&text)), &sender);
                    close_mission(&app, *plan, text, &options.socket, &home, sender);
                }
                Some(Effect::PlanOver(look, missions)) => {
                    plan_over(&app, look, missions, &options.socket, &home, &sender);
                }
                Some(Effect::CloseOver(plans, left)) => {
                    let deed = Deed::here("the close of the missions that are over");
                    let sender = way.carry(Some(deed), &sender);
                    close_over(&app, (plans, left), &options.socket, &home, sender);
                }
                Some(Effect::Call(asked)) => {
                    let sender = way.carry(app.deed(&asked), &sender);
                    call(&asked, &options.socket, sender);
                }
                Some(Effect::KeepLook(chosen)) => {
                    if let Err(error) =
                        theme::settings::save(&options.settings, &chosen, held(options, &home))
                    {
                        app.note = Some(format!(
                            "theme not kept: {}: {error}",
                            options.settings.display()
                        ));
                    }
                }
                Some(Effect::KeepBirds(taste)) => {
                    if let Err(error) = theme::settings::save_birds(&options.settings, taste) {
                        app.note = Some(format!(
                            "birds not kept: {}: {error}",
                            options.settings.display()
                        ));
                    }
                }
                Some(Effect::KeepWait(after)) => {
                    app.note = Some(
                        match theme::settings::save_birds_after(
                            &options.settings,
                            after,
                            held(options, &home),
                        ) {
                            Ok(()) => "kept: when the birds come by themselves".to_owned(),
                            Err(error) => {
                                format!("not kept: {}: {error}", options.settings.display())
                            }
                        },
                    );
                }
                Some(Effect::Setting(params)) => {
                    ask_setting(params, &options.socket, &way, &sender);
                }
                Some(Effect::Practice(crate::settings::practice::Ask::Does(params, does))) => {
                    let (setup, snapshot) = (app.launching.clone(), app.snapshot.clone());
                    let deed = Some(Deed::here("a coordinator being started"));
                    let sender = way.carry(deed, &sender);
                    thread::spawn(move || {
                        let said = launch::grow::on_yes(&setup, &snapshot, params, &does);
                        let reply = Reply::Practice(said);
                        let _ = sender.send(Message::Reply(Box::new(reply)));
                    });
                }
                Some(Effect::Practice(ask)) => {
                    crate::settings::practice::send(ask, &options.socket, way.carry(None, &sender));
                }
                Some(Effect::SkipLanguage) => {
                    let (socket, sender) = (options.socket.clone(), way.carry(None, &sender));
                    thread::spawn(move || {
                        let reply = Reply::Language(crate::language::once::skip(&socket));
                        let _ = sender.send(Message::Reply(Box::new(reply)));
                    });
                }
                Some(Effect::KeepSound(kept)) => {
                    let file = &options.sound_file;
                    let held = held(options, &home);
                    let saved = volee_sound::save_changes(file, &kept.before, &kept.after, held);
                    if let Err(error) = saved {
                        app.note = Some(format!(
                            "sound not kept: {}: {error}",
                            options.sound_file.display()
                        ));
                    } else {
                        app.sound.chosen = volee_sound::load_chosen(file);
                        app.sound.config = volee_sound::under(&app.sound.config, file);
                        app.note =
                            Some("sound kept: the daemon uses it at the next one".to_owned());
                    }
                }
                Some(Effect::PlaySound {
                    name,
                    volume,
                    player,
                }) => match volee_sound::play(player.as_deref(), &name, volume, &home) {
                    Ok(()) => {}
                    Err(volee_sound::PlayError::NoPlayer) => {
                        // This is a terminal program: it may ring its terminal.
                        let _ = Write::write_all(&mut io::stdout(), volee_sound::BELL.as_bytes());
                        app.note = Some("no sound player: rang the terminal bell".to_owned());
                    }
                    Err(error) => app.note = Some(error.to_string()),
                },
                Some(Effect::Look(what)) => {
                    let act = Act::Open(what);
                    hand(act);
                }
                Some(Effect::Copy(text)) => hand(Act::Copy(text)),
                Some(Effect::Open(open)) => {
                    here_queue = open_program(&mut app, &open, &options.socket, &home);
                }
                None => {}
            }
            keep(&mut app, &mut kept, &mut drafts, options, &drafts_file);
            if viewed.settle(app.live.as_ref()) {
                looked_at = None;
            }
            if app.popup.is_none() {
                tool = None;
            }
            // A program that takes the terminal does so before the keyboard
            // is read again.
            if let Some(here) = here_queue.take() {
                live::io::tell_keys_apart(false, tmux);
                if mouse {
                    release();
                }
                ratatui::restore();
                let ran = app.step_aside(
                    |app, asked| {
                        let sender = way.carry(app.deed(asked), &sender);
                        call(asked, &options.socket, sender);
                    },
                    || {
                        Command::new(&here.argv[0])
                            .args(&here.argv[1..])
                            .current_dir(&here.cwd)
                            .status()
                    },
                );
                terminal = match ratatui::try_init() {
                    Ok(terminal) => terminal,
                    Err(error) => break 'interface Err(error.into()),
                };
                if mouse {
                    capture();
                }
                live::io::tell_keys_apart(true, tmux);
                on_screen = None;
                // The person was there all along.
                app.saver.elsewhere(now());
                if let Err(error) = ran {
                    told(
                        &mut app,
                        &here.argv[0],
                        &format!("could not start: {error}"),
                    );
                }
            }
            if typed {
                let _ = go_on.send(());
            }
        }
        // What is on screen is read again now and then: more often while a
        // review runs.
        let every = if app.reviewing() {
            2_000
        } else {
            i64::try_from(TICK.as_millis()).unwrap_or(30_000)
        };
        if app.now - refreshed >= every {
            refreshed = app.now;
            if let Some(Effect::Call(asked)) = app.refresh() {
                call(
                    &asked,
                    &options.socket,
                    way.carry(app.deed(&asked), &sender),
                );
            }
        }
        let nexts = [
            app.next_read(),
            app.next_work(),
            app.answer_due(),
            app.next_output(),
            app.next_tails(),
            app.next_subject(),
        ];
        for next in nexts {
            if let Some(Effect::Call(asked)) = next {
                call(
                    &asked,
                    &options.socket,
                    way.carry(app.deed(&asked), &sender),
                );
            }
        }
        let shown = front(&mut demo, &mut app);
        shown.now = now();
        let due = shown.answer_due();
        let asked = [shown.idles(), shown.played(due)];
        for next in asked {
            if let Some(Effect::Call(asked)) = next {
                call(
                    &asked,
                    &options.socket,
                    way.carry(app.deed(&asked), &sender),
                );
            }
        }
        let shown = front(&mut demo, &mut app);
        shown.sample();
        let size = match terminal.size() {
            Ok(size) => size,
            Err(error) => break Err(error.into()),
        };
        if let Some(locator) = &locator
            && !alone
            && app.live.is_none()
            && looked_at != app.selected
        {
            looked_at.clone_from(&app.selected);
            if let Some(session) = &app.selected {
                let _ = locator.send(session.clone());
            }
        }
        // A terminal of volee's own is as big as the view, and follows it;
        // so does a Rex pane while the view is open (ADR 0026).
        let wanted = view_size(Some(size), app.kept.full);
        if let (Some(handle), Some(live)) = (&viewed.handle, app.live.as_mut())
            && let Some(new) = live.new_size(wanted)
        {
            handle.resize(new);
        }
        if let (Some(handle), Some(popup)) = (&tool, app.popup.as_mut()) {
            let wanted = crate::popup::size(size.width, size.height);
            if popup.sized != Some(wanted) {
                popup.sized = Some(wanted);
                handle.resize(wanted);
            }
        }
        let mut next = Buffer::empty(Rect::new(0, 0, size.width, size.height));
        let shown = front(&mut demo, &mut app);
        draw::draw(shown, &mut next);
        selection.show(&mut next, select::map::taken());
        let at = match &shown.popup {
            Some(popup) => popup.cursor,
            None => shown.live.as_ref().and_then(|view| view.cursor),
        };
        // Nothing is written while nothing changes.
        if on_screen.as_ref() != Some(&next) || cursor != at {
            if let Err(error) = terminal.draw(|frame| {
                let area = frame.area().intersection(next.area);
                for y in area.y..area.bottom() {
                    for x in area.x..area.right() {
                        frame.buffer_mut()[(x, y)] = next[(x, y)].clone();
                    }
                }
                // The terminal's own cursor where the pane has its own.
                if let Some(at) = at {
                    frame.set_cursor_position(at);
                }
            }) {
                break Err(error.into());
            }
            on_screen = Some(next);
            cursor = at;
        }
        shown.saver.drawn(now());
        way.shown();
        let wait = if shown.reviewing() {
            Duration::from_secs(2)
        } else {
            shown.pace_ms().map_or(TICK, Duration::from_millis)
        };
        let wait = shown
            .idle_ms()
            .map_or(wait, |ms| wait.min(Duration::from_millis(ms)));
        // A frame clock only while something on screen moves.
        let wait = shown
            .frame()
            .map_or(wait, |ms| wait.min(Duration::from_millis(ms)));
        if !alone {
            crate::aviary::keep_tree(&mut app, &options.view_file, false);
            crate::trunk::sides::keep(&mut app, &options.view_file, false);
        }
        pending = match receiver.recv_timeout(wait) {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break Ok(()),
        };
    };
    // What this program keeps is written first: the person may close the
    // terminal during the wait below, and nothing of it may be lost then.
    keep(&mut app, &mut kept, &mut drafts, options, &drafts_file);
    if !alone && let Err(error) = crate::aviary::leave(&options.view_file, now()) {
        tracing::warn!("{}: {error}", options.view_file.display());
    }
    if !alone {
        crate::aviary::keep_tree(&mut app, &options.view_file, true);
        crate::trunk::sides::keep(&mut app, &options.view_file, true);
    }
    // Then what the person did, while the screen is still there to say it: the
    // answers of the last seconds leave, and nothing goes before its answer came.
    for asked in app.last_answers() {
        call(
            &asked,
            &options.socket,
            way.carry(app.deed(&asked), &sender),
        );
    }
    let _ = go_on.send(());
    // What an answer lets go: one setting after the other, the next of the worktrees
    // the person agreed to at once, the agent an action needs. The rest are reads.
    let heard = |answer| match received(&mut app, &mut None, answer, (0, 0)) {
        Some(Effect::Setting(params)) => ask_setting(params, &options.socket, &way, &sender),
        Some(Effect::ForAction(agent)) => start_for_action(&app, *agent, &home, &way, &sender),
        Some(Effect::Beside(waiting)) => open_beside(&app, *waiting, &home, &way, &sender),
        Some(Effect::Call(asked)) => {
            if let Some(deed) = app.deed(&asked) {
                call(&asked, &options.socket, way.carry(Some(deed), &sender));
            }
        }
        _ => {}
    };
    let show = |words: &str| {
        let mut last = on_screen.clone().unwrap_or_default();
        leaving::draw(words, &mut last);
        let _ = terminal.draw(|frame| {
            let area = frame.area().intersection(last.area);
            for y in area.y..area.bottom() {
                for x in area.x..area.right() {
                    frame.buffer_mut()[(x, y)] = last[(x, y)].clone();
                }
            }
        });
    };
    let patience = leaving::PATIENCE;
    let mut unconfirmed = leaving::last_word(&way, &receiver, &go_on, patience, heard, show);
    unconfirmed.extend(app.never_left());
    live::io::tell_keys_apart(false, tmux);
    drop(viewed);
    drop(tool);
    if mouse {
        release();
    }
    ratatui::restore();
    Closed {
        result,
        unconfirmed,
    }
}

/// Writes how the views are arranged and what is being written, when they
/// changed.
fn keep(
    app: &mut App,
    kept: &mut crate::kept::Kept,
    drafts: &mut crate::write::Drafts,
    options: &Options,
    drafts_file: &Path,
) {
    if app.kept != *kept {
        app.prune_folds();
        kept.clone_from(&app.kept);
        if let Err(error) = crate::kept::save(&options.view_file, kept) {
            app.note = Some(format!(
                "view not kept: {}: {error}",
                options.view_file.display()
            ));
        }
    }
    if app.drafts != *drafts {
        if let Err(error) = crate::write::save(drafts_file, drafts, &app.drafts) {
            app.note = Some(format!(
                "your text is not on disk: {}: {error}",
                drafts_file.display()
            ));
        }
        drafts.clone_from(&app.drafts);
    }
}

/// What is left of a message once the selection took its part: a drag is not
/// a click, and no key acts on a panel held still.
fn selected(
    selection: &mut Select,
    message: Message,
    now: i64,
    hand: impl FnOnce(Act),
) -> Option<Message> {
    match message {
        Message::Input(Event::Mouse(mouse)) => match selection.mouse(mouse, now) {
            Act::Pass(mouse) => Some(Message::Input(Event::Mouse(mouse))),
            Act::Kept => None,
            act => {
                hand(act);
                None
            }
        },
        Message::Input(Event::Key(_) | Event::Paste(_)) if selection.typed() => None,
        message => Some(message),
    }
}

type Env = std::collections::BTreeMap<String, String>;

/// Copies one text after another, off the loop: a triple click copies its
/// word, then its line, and what stays in the clipboard is the last.
fn clipboard(
    settings: &volee_config::MouseSettings,
    env: &Env,
    sender: &Sender<Message>,
) -> Sender<String> {
    let (settings, env, sender) = (settings.clone(), env.clone(), sender.clone());
    let (copies, texts) = mpsc::channel::<String>();
    thread::spawn(move || {
        for text in texts {
            let done = select::desk::copy(&settings, &env, &text);
            if sender.send(Message::Handed(done)).is_err() {
                return;
            }
        }
    });
    copies
}

/// Gives a selection to the clipboard or an address to the browser, off the
/// loop.
fn hand(
    act: Act,
    copies: &Sender<String>,
    settings: &volee_config::MouseSettings,
    env: &Env,
    sender: &Sender<Message>,
) {
    let (settings, env, sender) = (settings.clone(), env.clone(), sender.clone());
    match act {
        Act::Copy(text) => {
            let _ = copies.send(text);
        }
        Act::Open(address) => {
            thread::spawn(move || {
                let done = select::desk::open(&settings, &env, &address);
                let _ = sender.send(Message::Handed(done));
            });
        }
        Act::Say(why) => {
            let _ = sender.send(Message::Handed(select::desk::Done::Said(why.into_owned())));
        }
        Act::Kept | Act::Pass(_) => {}
    }
}

/// Says what became of it. The sequence for the terminal is written here, by
/// the only thread that writes to it.
fn handed(app: &mut App, done: select::desk::Done) {
    let said = match done {
        select::desk::Done::Said(said) => said,
        select::desk::Done::Write(bytes, said) => {
            let mut out = io::stdout();
            match out.write_all(bytes.as_bytes()).and_then(|()| out.flush()) {
                Ok(()) => said,
                Err(error) => format!("not copied: {error}"),
            }
        }
    };
    app.mention(said);
}

/// The view that is open, on the side of the loop.
#[derive(Default)]
struct Viewed {
    /// Its number: a closed one is not heard.
    number: u64,
    handle: Option<volee_live::Handle>,
    early: live::Early,
}

impl Viewed {
    /// Another view opens, at `size`: its number. Nothing typed for the one
    /// before goes to it.
    fn next(&mut self, live: Option<&mut live::LiveView>, size: volee_live::Size) -> u64 {
        if let Some(live) = live {
            live.started(size);
        }
        self.early.clear();
        self.number += 1;
        self.number
    }

    /// After each message: gives the agent what can go now, and closes a view
    /// that was left, with its connection. Whether it closed one.
    fn settle(&mut self, live: Option<&live::LiveView>) -> bool {
        for input in self.early.ready(live) {
            if let Some(handle) = &self.handle {
                handle.send(input);
            }
        }
        live.is_none() && self.handle.take().is_some()
    }
}

/// Whether `config.lua` holds a setting as something is kept: it may have changed
/// since the interface opened.
fn held(options: &Options, home: &Path) -> impl Fn(&volee_config::settings::Spec) -> bool {
    let file = options.settings.with_file_name("config.lua");
    let written = volee_config::Config::load(&file, home).ok();
    let written = written.map(|config| config.written);
    move |spec| volee_config::chosen::holds(written.as_ref(), spec)
}

/// The size of a terminal of volee's own: the room of a conversation, exactly.
fn view_size(screen: Option<ratatui::layout::Size>, full: bool) -> volee_live::Size {
    let screen = screen.unwrap_or(ratatui::layout::Size::new(80, 24));
    let room = live::draw::room(Rect::new(0, 0, screen.width, screen.height), full);
    volee_live::Size {
        columns: room.width.max(2),
        rows: room.height.max(1),
    }
}

/// A demo to show over `app`, which looks like it: its settings say so too.
fn over(app: &App) -> Box<App> {
    let mut demo = crate::demo::app(&app.command, now());
    demo.look = app.look.clone();
    for setting in &mut demo.snapshot.settings {
        match setting.key.as_str() {
            "theme" => setting.value = app.look.theme.clone().into(),
            "birds.feathers" => setting.value = app.aviary.taste.plumage.name().into(),
            "birds_after" => setting.value = app.saver.waits.after().written(),
            _ => {}
        }
    }
    demo.aviary.taste = app.aviary.taste;
    demo.aviary.terminal = app.aviary.terminal;
    demo.saver = Saver::new(app.saver.waits, now());
    Box::new(demo)
}

/// The interface on screen: the demo while it is open.
/// What one message changes. Only what the person types may act on what it
/// finds: anything else holds their keys when it changes what those act on.
/// `views` and `tools` are the numbers of the view and of the tool open now.
fn received(
    app: &mut App,
    demo: &mut Option<Box<App>>,
    message: Message,
    (views, tools): (u64, u64),
) -> Option<Effect> {
    let before = (!matches!(message, Message::Input(_))).then(|| app.before());
    let effect = match message {
        Message::Input(Event::Key(key)) => front(demo, app).key(key),
        Message::Input(Event::Paste(text)) => front(demo, app).paste(&text),
        Message::Input(Event::Mouse(mouse)) => front(demo, app).mouse(mouse),
        // The loop takes what the mouse gave away.
        Message::Input(_) | Message::Handed(_) | Message::Came(..) => None,
        Message::Snapshot(snapshot) => app.take(*snapshot),
        Message::Then(effect) => Some(*effect),
        Message::Reply(reply) => app.reply(*reply),
        Message::Lost => {
            app.lost();
            None
        }
        Message::Refused(why) => {
            app.hear(Report {
                title: "the daemon".to_owned(),
                lines: vec![
                    why,
                    format!(
                        "Restart it: `{} daemon stop`, then start this again.",
                        app.command
                    ),
                ],
            });
            None
        }
        Message::Live(number, said) => {
            if number == views {
                app.live_said(said);
            }
            None
        }
        Message::Tool(number, said) => {
            if number == tools {
                app.popup_said(said);
            }
            None
        }
        Message::Setup(reply) => app.setup_said(*reply),
        Message::Outdated(file) => {
            app.offer_update(file);
            None
        }
        Message::Versions(stale) => {
            app.stale = stale;
            None
        }
        Message::Repositories(repos) => {
            app.launching.repos = repos;
            None
        }
        Message::There(session, sight) => {
            app.seen(&session, sight);
            None
        }
        Message::Answered(session, sight) => app.located(&session, sight),
        Message::CanEnd(session, found) => {
            app.can_end(session, found);
            None
        }
        Message::CanClose(mission, found) => app.can_close(&mission, *found),
        Message::CanCloseOver(look, found) => {
            app.can_close_over(look, found);
            None
        }
        Message::Saw(report) => {
            app.hear(report);
            None
        }
        Message::Launched(name, report, unsent) => {
            app.launch_said(&name, report, unsent);
            None
        }
        Message::Opened(attach) => app.launched_here(*attach),
    };
    if let Some(before) = before {
        app.arrived(&before);
    }
    effect
}

fn front<'a>(demo: &'a mut Option<Box<App>>, app: &'a mut App) -> &'a mut App {
    demo.as_deref_mut().unwrap_or(app)
}

fn told(app: &mut App, title: &str, line: &str) {
    app.hear(Report {
        title: title.to_owned(),
        lines: vec![line.to_owned()],
    });
}

fn fetch_settings(socket: &Path, sender: &Sender<Message>) {
    let (socket, sender) = (socket.to_owned(), sender.clone());
    thread::spawn(move || {
        if let Ok(settings) =
            blocking::call::<UiSettings>(&socket, Empty {}, Duration::from_secs(5))
        {
            let _ = sender.send(Message::Reply(Box::new(Reply::Settings(settings))));
        }
    });
}

fn not_done(error: &blocking::BlockingError) -> Acted {
    Acted {
        ok: false,
        message: error.to_string(),
    }
}

/// Asks the daemon, off the loop.
#[allow(clippy::too_many_lines)]
pub(crate) fn call(asked: &Call, socket: &Path, sender: Carrier) {
    let (asked, socket) = (asked.clone(), socket.to_owned());
    thread::spawn(move || {
        let quick = Duration::from_secs(10);
        // A merge asks the forge, a fix request may resume a session.
        let slow = Duration::from_secs(180);
        let acted = |title, result: Result<_, blocking::BlockingError>| {
            result.map(|acted| Reply::Acted { title, acted })
        };
        let session = |session_id| AgentRef { session_id };
        let writing = match &asked {
            Call::Decide(id, _) => Some(("decision", id.clone())),
            Call::Opinion(answer) => {
                Some(("opinion", crate::messages::opinion_numbered(answer.id)))
            }
            Call::OpinionAside(id) => Some(("opinion", crate::messages::opinion_numbered(*id))),
            Call::Fix(_, text) => Some(("fix request", text.clone())),
            _ => None,
        };
        let reply = match asked {
            Call::Decide(id, decision) => acted(
                "decision",
                blocking::call::<Decide>(&socket, DecideParams { id, decision }, quick),
            ),
            Call::Opinion(answer) => acted(
                "opinion",
                blocking::call::<AnswerFeedback>(&socket, answer, quick),
            ),
            Call::OpinionAside(id) => acted(
                "opinion",
                blocking::call::<SetFeedbackAside>(&socket, FeedbackRef { id }, quick),
            ),
            Call::Extend(id) => {
                // A hold that cannot be extended runs out and says so.
                let _ = blocking::call::<Extend>(&socket, IdParams { id }, quick);
                return;
            }
            Call::Work(id) => blocking::call::<WorkGet>(&socket, session(id), slow)
                .map(|work| Reply::Work(Box::new(work))),
            Call::Review(id) => {
                blocking::call::<ReviewRequest>(&socket, session(id.clone()), quick)
                    .map(|review| Reply::Review(id, review))
            }
            Call::Merge(session_id, tip, base) => acted(
                "merge",
                blocking::call::<Merge>(
                    &socket,
                    MergeParams {
                        session_id,
                        tip,
                        base,
                        ..MergeParams::default()
                    },
                    slow,
                ),
            ),
            Call::Fix(session_id, text) => acted(
                "fix request",
                blocking::call::<Fix>(&socket, FixParams { session_id, text }, slow),
            ),
            Call::Risk(session_id, level) => acted(
                "risk",
                blocking::call::<SetRisk>(&socket, RiskParams { session_id, level }, quick),
            )
            .map(|reply| match reply {
                Reply::Acted { title, acted } if acted.ok => Reply::Acted {
                    title,
                    acted: Acted {
                        ok: true,
                        message: String::new(),
                    },
                },
                other => other,
            }),
            Call::Past(name, closed_at) => {
                let params = volee_proto::history::PastParams {
                    name: name.clone(),
                    closed_at,
                };
                let read =
                    blocking::call::<volee_proto::history::MissionPast>(&socket, params, quick);
                Ok(Reply::Past(
                    name,
                    closed_at,
                    read.map_err(|e| e.to_string()),
                ))
            }
            Call::Journal => blocking::call::<JournalList>(
                &socket,
                JournalParams {
                    before: None,
                    limit: 200,
                },
                quick,
            )
            .map(|page| Reply::Journal(page.entries)),
            Call::Between(limit) => {
                let _ = sender.send(Message::Reply(Box::new(Reply::Between(between(
                    &socket,
                    Some(limit),
                    None,
                    quick,
                )))));
                return;
            }
            Call::Tails(params) => {
                let read =
                    blocking::call::<volee_proto::output::LaunchedTails>(&socket, params, quick)
                        .map_err(|error| error.to_string());
                let _ = sender.send(Message::Reply(Box::new(Reply::Tails(read))));
                return;
            }
            Call::Output(params) => {
                let (session, id) = (params.session.clone(), params.id.clone());
                let read =
                    blocking::call::<volee_proto::output::LaunchedOutput>(&socket, params, quick)
                        .map_err(|error| error.to_string());
                let reply = Reply::Output(session, id, read);
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::ChangeTree(params) => {
                let session = params.session_id.clone();
                let read = blocking::call::<volee_proto::change::Tree>(&socket, params, slow)
                    .map(Box::new)
                    .map_err(|error| error.to_string());
                let reply = Reply::ChangeTree(session, read);
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::Summary(session) => {
                let params = volee_proto::change::SummaryParams {
                    session_id: session.clone(),
                };
                let read = blocking::call::<volee_proto::change::Summary>(&socket, params, slow)
                    .map(Box::new)
                    .map_err(|error| error.to_string());
                let reply = Reply::Summary(session, read);
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::Approve(params) => {
                let session = params.session_id.clone();
                let answer = blocking::call::<volee_proto::change::Approve>(&socket, *params, slow)
                    .map_err(|error| error.to_string());
                let reply = Reply::Approved(session, answer);
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::Explain(session) => {
                let params = volee_proto::explain::ExplainRef {
                    session_id: session.clone(),
                };
                let read =
                    blocking::call::<volee_proto::explain::ExplainGet>(&socket, params, slow)
                        .map(Box::new)
                        .map_err(|error| error.to_string());
                let _ = sender.send(Message::Reply(Box::new(Reply::Explained(session, read))));
                return;
            }
            Call::ExplainStop(session) => {
                let params = volee_proto::explain::ExplainRef {
                    session_id: session.clone(),
                };
                let read =
                    blocking::call::<volee_proto::explain::ExplainStop>(&socket, params, slow)
                        .map(Box::new)
                        .map_err(|error| error.to_string());
                let _ = sender.send(Message::Reply(Box::new(Reply::Explained(session, read))));
                return;
            }
            // While the session writes: what the daemon holds, every second,
            // until it is written, failed or stopped. Bounded: a session that
            // never ends is not followed for ever.
            Call::ExplainFollow(session) => {
                for _ in 0..FOLLOWS_AN_EXPLANATION {
                    thread::sleep(Duration::from_secs(1));
                    let params = volee_proto::explain::ExplainRef {
                        session_id: session.clone(),
                    };
                    let read =
                        blocking::call::<volee_proto::explain::ExplainGet>(&socket, params, slow)
                            .map(Box::new)
                            .map_err(|error| error.to_string());
                    let over = !matches!(
                        &read,
                        Ok(view) if view.state == volee_proto::explain::State::Writing
                    );
                    let reply = Reply::Explained(session.clone(), read);
                    if sender.send(Message::Reply(Box::new(reply))).is_err() || over {
                        break;
                    }
                }
                return;
            }
            Call::ExplainAsk(params) => {
                let session = params.session_id.clone();
                let read =
                    blocking::call::<volee_proto::explain::ExplainRequest>(&socket, *params, slow)
                        .map(Box::new)
                        .map_err(|error| error.to_string());
                let _ = sender.send(Message::Reply(Box::new(Reply::Explained(session, read))));
                return;
            }
            Call::Parts(params) => {
                let session = params.session_id.clone();
                let read =
                    blocking::call::<volee_proto::change::TouchedParts>(&socket, *params, slow)
                        .map(Box::new)
                        .map_err(|error| error.to_string());
                let _ = sender.send(Message::Reply(Box::new(Reply::Parts(session, read))));
                return;
            }
            Call::ApproveBack(session) => {
                let params = volee_proto::change::ApproveBackParams {
                    session_id: session.clone(),
                };
                let answer =
                    blocking::call::<volee_proto::change::ApproveBack>(&socket, params, slow)
                        .map_err(|error| error.to_string());
                let reply = Reply::Approved(session, answer);
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::ChangeFile(params) => {
                let read =
                    blocking::call::<volee_proto::change::File>(&socket, (*params).clone(), slow)
                        .map(Box::new)
                        .map_err(|error| error.to_string());
                let reply = Reply::ChangeFile(params, read);
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::Remarks(asked) => {
                use crate::review::{Answer, Asked};
                use volee_proto::change::{RemarkWrite, RemarksRead, RemarksSend};
                let answer = match &*asked {
                    Asked::Read(params) => Answer::Remarks(
                        blocking::call::<RemarksRead>(&socket, params.clone(), slow)
                            .map_err(|error| error.to_string()),
                    ),
                    Asked::Write(params) => Answer::Remarks(
                        blocking::call::<RemarkWrite>(&socket, params.clone(), slow)
                            .map_err(|error| error.to_string()),
                    ),
                    Asked::Send(params) => Answer::Sending(
                        blocking::call::<RemarksSend>(&socket, params.clone(), slow)
                            .map_err(|error| error.to_string()),
                    ),
                };
                let reply = Reply::Remarks(asked, Box::new(answer));
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::ChangeMark(params) => {
                let marked = blocking::call::<volee_proto::change::MarkRead>(
                    &socket,
                    (*params).clone(),
                    slow,
                )
                .map_err(|error| error.to_string());
                let reply = Reply::ChangeMark(params, marked);
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::Message(id) => {
                let read = between(&socket, None, Some(id.clone()), slow);
                let _ = sender.send(Message::Reply(Box::new(Reply::Message(id, read))));
                return;
            }
            Call::Film(since) => {
                let read = crate::aviary::read_film(&socket, since, slow);
                let _ = sender.send(Message::Reply(Box::new(Reply::Film(read))));
                return;
            }
            Call::Act(asked) => {
                let said = blocking::call::<volee_proto::work::MissionAct>(
                    &socket,
                    (*asked).clone(),
                    slow,
                );
                // Refused or unreachable: the words are given back.
                let answer = said.unwrap_or_else(|error| volee_proto::work::Answer {
                    message: error.to_string(),
                    ..volee_proto::work::Answer::default()
                });
                let reply = Reply::Changed(asked, Box::new(answer));
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::Judge(params) => {
                // Enter may wait for it: a daemon that does not answer is not waited for.
                let within = Duration::from_secs(4);
                let asked = params.clone();
                let said =
                    blocking::call::<volee_proto::subject::SubjectJudge>(&socket, params, within);
                let judged = said.unwrap_or_default();
                let _ = sender.send(Message::Reply(Box::new(Reply::Judged(asked, judged))));
                return;
            }
            Call::Beside(params) => {
                let said =
                    blocking::call::<volee_proto::subject::SubjectAnswer>(&socket, params, slow);
                let answer = said.unwrap_or_else(|error| volee_proto::work::Answer {
                    message: error.to_string(),
                    ..volee_proto::work::Answer::default()
                });
                let _ = sender.send(Message::Reply(Box::new(Reply::Beside(Box::new(answer)))));
                return;
            }
            Call::Rename(asked) => {
                let said = blocking::call::<volee_proto::work::MissionRename>(
                    &socket,
                    (*asked).clone(),
                    slow,
                );
                let answer = said.unwrap_or_else(|error| volee_proto::work::Answer {
                    message: error.to_string(),
                    ..volee_proto::work::Answer::default()
                });
                let reply = Reply::Renamed(asked, Box::new(answer));
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::RenameLead(asked) => {
                let said = blocking::call::<volee_proto::work::LeadRename>(
                    &socket,
                    (*asked).clone(),
                    slow,
                );
                let answer = said.unwrap_or_else(|error| volee_proto::work::Answer {
                    message: error.to_string(),
                    ..volee_proto::work::Answer::default()
                });
                let reply = Reply::LeadRenamed(asked, Box::new(answer));
                let _ = sender.send(Message::Reply(Box::new(reply)));
                return;
            }
            Call::MergeRead(id) => blocking::call::<WorkGet>(&socket, session(id), slow)
                .map(|work| Reply::MergeWork(Box::new(work))),
            Call::Worktrees => {
                let shown = |list| sender.send(Message::Reply(Box::new(Reply::Worktrees(list))));
                follow_worktrees(&socket, quick, shown).map(Reply::Worktrees)
            }
            Call::Link(session, role, told) => blocking::call::<volee_proto::roles::RolesLink>(
                &socket,
                volee_proto::roles::LinkParams {
                    session,
                    role,
                    source: volee_proto::roles::RoleSource::Linked,
                    by: None,
                },
                quick,
            )
            .map(|linked| {
                // The text of its role, once, in the notice that waits for it.
                let text = told.clone().map(|text| {
                    let params = volee_proto::notice::InstructParams {
                        session_id: linked.session_id.clone(),
                        text,
                    };
                    blocking::call::<volee_proto::notice::RolesInstruct>(&socket, params, quick)
                });
                let text = match text {
                    Some(Ok(done)) if done.ok => {
                        " With it, once, the whole text of its role, your own instructions first."
                    }
                    Some(_) => " The whole text of its role is not given with it.",
                    None => "",
                };
                Reply::Acted {
                    title: "link",
                    acted: Acted {
                        ok: true,
                        message: format!(
                            "{} is now {}. It stays where it is and is not typed in. Its role: \
                             {}.{text}",
                            linked.name.as_deref().unwrap_or(&linked.session_id),
                            linked.said,
                            linked.told
                        ),
                    },
                }
            }),
            Call::SendReports(session) => blocking::call::<volee_proto::report::ReportsSendNow>(
                &socket,
                volee_proto::report::SendNowParams { agent: session },
                Duration::from_secs(10),
            )
            .map(|done| Reply::Acted {
                title: "send held reports",
                acted: Acted {
                    ok: done.reports > 0,
                    message: done.message,
                },
            }),
            Call::TellRole(session) => blocking::call::<volee_proto::notice::RolesTell>(
                &socket,
                volee_proto::notice::TellParams {
                    session_id: session,
                },
                Duration::from_secs(40),
            )
            .map(|done| Reply::Acted {
                title: "tell its role",
                acted: Acted {
                    ok: done.ok,
                    message: done.message,
                },
            }),
            Call::Write(session, text, key) => {
                let sent = blocking::call::<LettersSend>(
                    &socket,
                    SendLetter {
                        to: session.clone(),
                        text,
                        key: key.clone(),
                        by: None,
                    },
                    quick,
                )
                .map_err(|error| error.to_string());
                Ok(Reply::Letter(session, key, sent))
            }
            Call::NotWaiting(session_id, since) => acted(
                "wait",
                blocking::call::<volee_proto::waits::WaitsSetAside>(
                    &socket,
                    volee_proto::waits::SetWaitAside { session_id, since },
                    quick,
                ),
            ),
            Call::TakeBack(session, id, text) => {
                blocking::call::<LettersTakeBack>(&socket, LetterRef { id, by: None }, quick)
                    .map(|acted| Reply::LetterBack(session, text, acted))
            }
            Call::Tuning(id) => {
                let read = blocking::call::<TuneRead>(&socket, session(id.clone()), quick);
                Ok(Reply::Tuning(id, read.map_err(|error| error.to_string())))
            }
            Call::Tune(params) => {
                let id = params.session_id.clone();
                let said = blocking::call::<TuneAsk>(&socket, *params, quick);
                Ok(Reply::Tuned(
                    id,
                    said.unwrap_or_else(|error| not_done(&error)),
                ))
            }
            Call::TuneCancel(id) => {
                let params = CancelParams {
                    session_id: id.clone(),
                    by: None,
                };
                let said = blocking::call::<TuneCancel>(&socket, params, quick);
                Ok(Reply::Tuned(
                    id,
                    said.unwrap_or_else(|error| not_done(&error)),
                ))
            }
            Call::Fresh(session_id, back) => {
                let params = volee_proto::fresh::LeadParams {
                    session_id,
                    by: None,
                };
                acted(
                    "a fresh conversation",
                    if back {
                        blocking::call::<volee_proto::fresh::FreshBack>(&socket, params, quick)
                    } else {
                        blocking::call::<volee_proto::fresh::FreshReplace>(&socket, params, quick)
                    },
                )
            }
            Call::LeaveEnded(session) => acted("leave", Ok(crate::again::leave(&socket, &session))),
            Call::Projects => {
                blocking::call::<volee_proto::act::ProjectsList>(&socket, Empty {}, quick)
                    .map(Reply::Projects)
            }
            Call::Ignore(path) => acted(
                "ignore",
                blocking::call::<volee_proto::act::ProjectsIgnore>(
                    &socket,
                    volee_proto::act::IgnoreProject { path, reason: None },
                    quick,
                ),
            ),
            Call::Restore(path) => acted(
                "restore",
                blocking::call::<volee_proto::act::ProjectsRestore>(
                    &socket,
                    volee_proto::act::ProjectRef { path },
                    quick,
                ),
            ),
            Call::Disk => {
                let shown = |view| sender.send(Message::Reply(Box::new(Reply::Disk(view))));
                // An older daemon does not know: the weights are left out.
                let view = follow_disk(&socket, quick, shown).unwrap_or_default();
                Ok(Reply::Disk(view))
            }
            Call::Clean(one) => acted("free room", Ok(cleaned(&socket, one))),
            Call::Aside(asked) => {
                let doing = asked.tip.is_some();
                let said = blocking::call::<WorktreesSetAside>(&socket, asked, slow);
                if doing {
                    let done = said.map(|aside| Acted {
                        ok: aside.ok,
                        message: aside.message,
                    });
                    acted("set aside", done)
                } else {
                    said.map(Reply::Aside)
                }
            }
            Call::Tidy(repo, path, agreed) => {
                acted("tidy", tidied(&socket, (repo, path, agreed), slow))
            }
        };
        let reply = match (writing, reply) {
            // What was written is given back with the reason.
            (Some((title, about)), reply) => Reply::Sent {
                title,
                about,
                acted: match reply {
                    Ok(Reply::Acted { acted, .. }) => acted,
                    Ok(other) => {
                        let _ = sender.send(Message::Reply(Box::new(other)));
                        return;
                    }
                    Err(error) => Acted {
                        ok: false,
                        message: error.to_string(),
                    },
                },
            },
            (None, Ok(reply)) => reply,
            (None, Err(error)) => Reply::Failed(error.to_string()),
        };
        let _ = sender.send(Message::Reply(Box::new(reply)));
    });
}

/// How often a list being read is asked for.
const COMPLETING: Duration = Duration::from_millis(150);

/// Asks for the worktrees and shows each step of the list with `shown`, until
/// it is read whole: that one is returned.
fn follow_worktrees<E>(
    socket: &Path,
    quick: Duration,
    shown: impl Fn(WorktreeList) -> Result<(), E>,
) -> Result<WorktreeList, blocking::BlockingError> {
    let mut before = None;
    loop {
        let params = ListWorktrees {
            now: true,
            again: before.is_none(),
            ..ListWorktrees::default()
        };
        let list = blocking::call::<WorktreesList>(socket, params, quick)?;
        if !list.reading {
            return Ok(list);
        }
        if before.as_ref() != Some(&list) && shown(list.clone()).is_err() {
            return Ok(list); // The interface is gone.
        }
        before = Some(list);
        thread::sleep(COMPLETING);
    }
}

/// How often the weights are asked for while volee weighs.
const WEIGHING: Duration = Duration::from_secs(1);

/// Asks what the worktrees weigh and shows each step with `shown`, until all of
/// them are weighed.
fn follow_disk<E>(
    socket: &Path,
    quick: Duration,
    shown: impl Fn(DiskView) -> Result<(), E>,
) -> Result<DiskView, blocking::BlockingError> {
    let mut before = None;
    loop {
        let view = blocking::call::<DiskRead>(socket, Empty {}, quick)?;
        if !view.weighing {
            return Ok(view);
        }
        if before.as_ref() != Some(&view) && shown(view.clone()).is_err() {
            return Ok(view); // The interface is gone.
        }
        before = Some(view);
        thread::sleep(WEIGHING);
    }
}

/// How long the builds of one worktree may take to go: hundreds of thousands
/// of files, removed one by one.
const REMOVING: Duration = Duration::from_secs(600);

/// Removes the builds of a worktree, and says what came of it.
fn cleaned(socket: &Path, one: CleanParams) -> Acted {
    let name = one.path.file_name().unwrap_or_default().to_owned();
    let acted = blocking::call::<DiskClean>(socket, one, REMOVING);
    acted.unwrap_or_else(|error| Acted {
        ok: false,
        message: format!("{}: {error}", name.to_string_lossy()),
    })
}

/// Removes a worktree. The daemon refuses one a program works in; asked here
/// too, for a daemon that is older than this interface.
fn tidied(
    socket: &Path,
    (repo, path, not_noted): (PathBuf, PathBuf, bool),
    slow: Duration,
) -> Result<Acted, blocking::BlockingError> {
    if let Some(why) = programs::why_occupied(&path, programs::read_machine) {
        return Ok(Acted {
            ok: false,
            message: format!("Kept: {why}"),
        });
    }
    let params = TidyWorktree {
        repo,
        path,
        not_noted,
        ..TidyWorktree::default()
    };
    blocking::call::<WorktreesTidy>(socket, params, slow).map(|tidied| Acted {
        ok: tidied.ok,
        message: tidied.message,
    })
}

/// Seconds to add to UTC at `at`, on the clock of this machine.
pub(crate) fn shift(at: i64) -> i32 {
    use chrono::{Local, Offset, TimeZone};
    let local = Local.timestamp_millis_opt(at).earliest();
    local.map_or(0, |t| t.offset().fix().local_minus_utc())
}

/// The messages between agents, or the one of this id, with the clock of this
/// machine.
fn between(
    socket: &Path,
    limit: Option<u32>,
    id: Option<String>,
    patience: Duration,
) -> Result<crate::talk::Page, String> {
    let params = volee_proto::between::BetweenParams { limit, id };
    let said = blocking::call::<volee_proto::between::Between>(socket, params, patience)
        .map_err(|error| error.to_string())?;
    let shifts = said.messages.iter().map(|m| shift(m.at));
    let shifts = shifts.chain([shift(now())]).collect();
    Ok(crate::talk::Page { said, shifts })
}

pub(crate) fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// Opens an editor: in a floating pane beside volee's own,
/// or in this terminal (returned, for the loop to step aside); a graphical
/// editor as an application.
fn open_program(app: &mut App, open: &Open, socket: &Path, home: &Path) -> Option<Here> {
    let (argv, cwd, place) = match open {
        // Opened in a popup before it gets here.
        Open::Diff { .. } => return None,
        Open::Editor(params) => {
            let params: EditorParams = params.clone();
            match blocking::call::<EditorCommand>(socket, params, Duration::from_secs(5)) {
                Ok(run) => match run.error {
                    Some(why) => {
                        told(app, "editor", &why);
                        return None;
                    }
                    None => (run.argv, run.cwd, run.run_in),
                },
                Err(error) => {
                    told(app, "editor", &error.to_string());
                    return None;
                }
            }
        }
    };
    let program = argv.first()?.clone();
    if place == RunIn::App {
        let spawned = Command::new(&program)
            .args(&argv[1..])
            .current_dir(&cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match spawned {
            // Waited for, so that it leaves no zombie.
            Ok(mut child) => {
                thread::spawn(move || child.wait());
                told(app, &program, "Opened.");
            }
            Err(error) => told(app, &program, &format!("could not start: {error}")),
        }
        return None;
    }
    match float(home, &cwd, &argv) {
        Ok(true) => None,
        Ok(false) => Some(Here { argv, cwd }),
        Err(why) => {
            told(app, &program, &why);
            None
        }
    }
}

/// A floating pane beside volee's own; `false` when volee runs in no
/// multiplexer that can do it.
fn float(home: &Path, cwd: &Path, argv: &[String]) -> Result<bool, String> {
    let env = volee_mux::process_env();
    let adapters = volee_mux::detect(home, &env);
    let Some(adapter) = volee_mux::current(&adapters, &env) else {
        return Ok(false);
    };
    let own = Whereabouts {
        pid: Some(std::process::id()),
        parent_pid: None,
        cwd: std::env::current_dir().unwrap_or_default(),
        env,
    };
    let pane = match adapter.locate(&own) {
        // A pane only guessed from the directory may be someone else's.
        Ok(Some(found)) if found.how != How::Directory => found.pane,
        _ => return Ok(false),
    };
    match adapter.float(&pane, cwd, argv, Run::Now) {
        Ok(_) => Ok(true),
        Err(MuxError::Unsupported(_)) => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

/// `see`, off the loop: the daemon says where the agent is, then the
/// adapters look for its pane.
fn go(
    app: &App,
    session: String,
    socket: &Path,
    home: &Path,
    tabs: &see::Tabs,
    sender: &Sender<Message>,
) {
    let (claude, tabs) = (app.launching.claude.clone(), Arc::clone(tabs));
    let name = app
        .agent(&session)
        .map_or_else(|| session.clone(), App::name);
    let (socket, home, sender) = (socket.to_owned(), home.to_owned(), sender.clone());
    thread::spawn(move || {
        let params = PaneParams {
            session_id: session.clone(),
        };
        let report = match blocking::call::<AgentPanes>(&socket, params, Duration::from_secs(5)) {
            Ok(info) => {
                let env = volee_mux::process_env();
                let adapters = volee_mux::detect(&home, &env);
                see::Going {
                    name: &name,
                    session: &session,
                    info: &info,
                    adapters: &adapters,
                    env: &env,
                    claude: &claude,
                    tabs: &tabs,
                }
                .go()
            }
            Err(error) => Report {
                title: format!("see {name}"),
                lines: vec![error.to_string()],
            },
        };
        let _ = sender.send(Message::Saw(report));
    });
}

/// Whether `session` can be ended, off the loop: the daemon says where it
/// runs, Claude Code which process it is, the adapters whether its pane is
/// known for sure.
fn check_end(app: &App, session: String, socket: &Path, home: &Path, sender: &Sender<Message>) {
    let claude = app.launching.claude.clone();
    let (socket, home, sender) = (socket.to_owned(), home.to_owned(), sender.clone());
    thread::spawn(move || {
        let found = look_to_end(&session, &claude, &socket, &home);
        let _ = sender.send(Message::CanEnd(session, found));
    });
}

/// How one agent can be ended. The daemon says where it runs, so none is found
/// without it.
pub(crate) fn look_to_end(
    session: &str,
    claude: &str,
    socket: &Path,
    home: &Path,
) -> Result<end::Target, String> {
    let params = PaneParams {
        session_id: session.to_owned(),
    };
    let info = blocking::call::<AgentPanes>(socket, params, Duration::from_secs(5))
        .map_err(|error| end::no_word(&error))?;
    let env = volee_mux::process_env();
    let adapters = volee_mux::detect(home, &env);
    end::find(session, &end::listing(claude)?, &info, &adapters)
}

/// What the client needs to reach the machine for a mission's close.
fn reach(app: &App, socket: &Path, home: &Path) -> crate::close::Reach {
    crate::close::Reach {
        socket: socket.to_owned(),
        home: home.to_owned(),
        claude: app.launching.claude.clone(),
        env: volee_mux::process_env(),
        machine: programs::read_machine,
    }
}

/// Looks at what closing a mission does, off the loop.
fn plan_close(app: &App, mission: String, socket: &Path, home: &Path, sender: &Sender<Message>) {
    let (snapshot, reach, sender) = (
        crate::missions::facts::without_nodes(&app.snapshot),
        reach(app, socket, home),
        sender.clone(),
    );
    thread::spawn(move || {
        let found = crate::close::plan_for(&snapshot, &mission, None, &[], &reach);
        let _ = sender.send(Message::CanClose(mission, Box::new(found)));
    });
}

/// Closes a mission as confirmed, off the loop: stops what is done, tidies
/// what landed, then records the close.
fn close_mission(
    app: &App,
    plan: crate::close::Plan,
    text: String,
    socket: &Path,
    home: &Path,
    sender: Carrier,
) {
    let reach = reach(app, socket, home);
    let mission = plan.mission.clone();
    thread::spawn(move || {
        let closing = crate::close::Closing {
            summary: text,
            by: None,
            // The window said it, and Enter confirmed.
            frozen: true,
            undone: plan.undone.iter().map(|action| action.id).collect(),
            finished: None,
        };
        let acted = match crate::close::run(&plan, &closing, &reach, &|_| {}) {
            Ok(report) => Acted {
                ok: true,
                message: report.lines().join("\n"),
            },
            Err(why) => Acted {
                ok: false,
                message: why,
            },
        };
        let _ = sender.send(Message::Reply(Box::new(Reply::Sent {
            title: "close",
            about: mission,
            acted,
        })));
    });
}

/// Looks at what closing each of these would do, off the loop.
fn plan_over(
    app: &App,
    look: u32,
    missions: Vec<String>,
    socket: &Path,
    home: &Path,
    sender: &Sender<Message>,
) {
    let (snapshot, reach) = (
        crate::missions::facts::without_nodes(&app.snapshot),
        reach(app, socket, home),
    );
    let sender = sender.clone();
    thread::spawn(move || {
        let one = |mission: String| {
            let found = crate::close::plan_for(&snapshot, &mission, None, &[], &reach);
            (mission, found)
        };
        let found = missions.into_iter().map(one).collect();
        let _ = sender.send(Message::CanCloseOver(look, found));
    });
}

/// Closes these one after the other, off the loop, each judged again right
/// before. One that fails or went on does not hold the next. `left` says which
/// ones went on already.
fn close_over(
    app: &App,
    (plans, left): (Vec<crate::close::Plan>, Vec<String>),
    socket: &Path,
    home: &Path,
    sender: Carrier,
) {
    let reach = reach(app, socket, home);
    thread::spawn(move || {
        let closing = crate::close::Closing {
            summary: String::new(),
            by: None,
            // Nothing of that was in what the person agreed to.
            frozen: false,
            undone: Vec::new(),
            finished: None,
        };
        let mut ok = true;
        let mut said = left;
        for plan in &plans {
            let name = &plan.mission;
            let quick = Duration::from_secs(5);
            let judged = blocking::call::<UiSubscribe>(&reach.socket, Empty {}, quick)
                .map_err(|error| end::no_word(&error))
                .and_then(|now| {
                    let found = crate::close::plan_for(&now, name, None, &[], &reach);
                    act::over::again(&now, plan, found)
                });
            let plan = match judged {
                Ok(plan) => plan,
                Err(why) => {
                    said.push(act::over::stays_open(plan.named(), &why));
                    continue;
                }
            };
            match crate::close::run(&plan, &closing, &reach, &|_| {}) {
                Ok(report) => said.extend(report.lines()),
                Err(why) => {
                    ok = false;
                    said.push(format!("{} is not closed: {why}", plan.named()));
                }
            }
        }
        let message = said.join("\n");
        let _ = sender.send(Message::Reply(Box::new(Reply::Acted {
            title: "close",
            acted: Acted { ok, message },
        })));
    });
}

/// Ends what was confirmed, off the loop.
fn finish(
    app: &App,
    session: &str,
    target: end::Target,
    socket: &Path,
    home: &Path,
    sender: Carrier,
) {
    let agent = app.agent(session);
    let cwd = agent.map(|agent| agent.cwd.clone()).unwrap_or_default();
    let name = agent.map_or_else(|| session.to_owned(), App::name);
    let (claude, session) = (app.launching.claude.clone(), session.to_owned());
    let reach = reach(app, socket, home);
    thread::spawn(move || {
        let socket = reach.socket.clone();
        // The confirmation may have waited: the process is read again, so
        // that nothing else is ever signalled.
        let still =
            end::listing(&claude).is_ok_and(|listed| end::still(&session, &listed, &target));
        let ended = if still {
            // The daemon must not start it again for a report (ADR 0030).
            let unheard = end::announce(&socket, EndingParams::ends(&session));
            let ended = end::end(&target, &claude, &cwd);
            if ended.is_err() {
                let _ = end::announce(&socket, EndingParams::kept(&session));
            }
            ended.map(|said| end::without_word(said, unheard.as_deref()))
        } else {
            Err("it changed since you were asked: nothing was done.".to_owned())
        };
        let acted = match ended {
            Ok(said) => Acted {
                ok: true,
                message: if let Some(lines) = crate::release::after_the_end(&session, &reach) {
                    format!(
                        "✓ ended {name}. {said}\n{}\nIts conversation stays: claude --resume \
                         {session}",
                        lines.join("\n")
                    )
                } else {
                    format!(
                        "✓ ended {name}. {said}\nIts worktree and branch stay. To take the \
                     conversation up again, in {}:\n  claude --resume {session}",
                        cwd.display()
                    )
                },
            },
            Err(why) => Acted {
                ok: false,
                message: why,
            },
        };
        let _ = sender.send(Message::Reply(Box::new(Reply::Acted {
            title: "end",
            acted,
        })));
    });
}

/// A launch, off the loop: it talks to the multiplexer, git and the daemon.
fn start(app: &App, request: launch::Request, home: &Path, way: &Way, sender: &Sender<Message>) {
    let setup = app.launching.clone();
    let deed = Deed::here(format!("the launch of {}", request.name)).with_text(&request.task);
    let (home, sender) = (home.to_owned(), way.carry(Some(deed), sender));
    let host = app.host.clone();
    thread::spawn(move || {
        let adapters = volee_mux::detect(&home, &setup.env);
        // Listed before the launch, so that the daemon knows the repository
        // of the new session.
        let mut said = Vec::new();
        if let Some(host) = host {
            for path in &request.remember {
                said.push(host.add_repository(path).unwrap_or_else(|why| why));
            }
            if !request.remember.is_empty() {
                sender.aside(Message::Repositories(host.repositories()));
            }
        }
        let mut open = None;
        let mut started = false;
        let mut report = match launch::plan(
            &request,
            &setup,
            &launch::new_session_id(),
            launch::Where::Background,
        ) {
            Ok(plan) => {
                let done = launch::launch(&plan, &setup, &adapters);
                // One that joined a mission is not the agent that was asked: what
                // became of it is read first.
                open = done.open.filter(|_| !done.elsewhere);
                started = done.ok;
                done.report
            }
            Err(why) => Report {
                title: format!("new {}", request.kind.word()),
                lines: vec![why],
            },
        };
        report.lines.extend(
            said.iter()
                .filter_map(|line| line.lines().next().map(str::to_owned)),
        );
        let unsent = Some(request.task).filter(|task| !started && !task.is_empty());
        // A session started in Claude Code's background opens at once, as a
        // multiplexer switches to the new tab: no report to read first.
        let _ = if let Some(attach) = open {
            sender.send(Message::Opened(Box::new(attach)))
        } else {
            let why = (!started).then(|| report.lines.join("\n"));
            sender.answer(Message::Launched(request.name, report, unsent), why)
        };
    });
}

/// Launches the agent an action of a mission needs, off the loop.
fn start_for_action(
    app: &App,
    agent: volee_proto::work::NewAgent,
    home: &Path,
    way: &Way,
    sender: &Sender<Message>,
) {
    let deed = Deed::here(format!("the launch of {}", agent.record.name));
    let sender = way.carry(Some(deed), sender);
    let (setup, home) = (app.launching.clone(), home.to_owned());
    thread::spawn(move || {
        let adapters = volee_mux::detect(&home, &setup.env);
        let done = launch::for_action(&agent, &setup, &adapters, launch::Where::Background);
        // It does not open: the person is at the mission, not at the agent.
        let why = (!done.ok).then(|| done.report.lines.join("\n"));
        let _ = sender.answer(Message::Launched(agent.record.name, done.report, None), why);
    });
}

/// Starts a fresh agent for a next action, off the loop, as the daemon asks an open
/// interface to (ADR 0094, point 3). Nothing opens over what the person does: the
/// Journal says what became of it, and the agent is in the list.
fn start_instead(
    app: &App,
    next: volee_proto::fresh::Next,
    home: &Path,
    way: &Way,
    sender: &Sender<Message>,
) {
    let (setup, home) = (app.launching.clone(), home.to_owned());
    let (way, sender) = (way.clone(), sender.clone());
    thread::spawn(move || {
        // Another interface may have it: then there is nothing to wait for here.
        let Some(agent) = launch::take(&setup, &next) else {
            return;
        };
        let deed = Deed::here(format!("the launch of {}", agent.record.name));
        let sender = way.carry(Some(deed), &sender);
        let adapters = volee_mux::detect(&home, &setup.env);
        let done = launch::for_action(&agent, &setup, &adapters, launch::Where::Background);
        // Nobody waits for it on a screen: what failed went back to the daemon, which
        // wrote it in the Journal.
        let reply = Reply::Practice(Acted {
            ok: true,
            message: done.report.lines.join("\n"),
        });
        let _ = sender.send(Message::Reply(Box::new(reply)));
    });
}

/// Opens the launch that waits beside the others, off the loop, as `volee mission
/// beside` does.
fn open_beside(
    app: &App,
    waiting: volee_proto::subject::Waiting,
    home: &Path,
    way: &Way,
    sender: &Sender<Message>,
) {
    let deed = Deed::here(format!("the launch of {}", waiting.record.name));
    let sender = way.carry(Some(deed), sender);
    let (setup, home, snapshot) = (app.launching.clone(), home.to_owned(), app.snapshot.clone());
    thread::spawn(move || {
        let adapters = volee_mux::detect(&home, &setup.env);
        let place = launch::Where::Background;
        let done = launch::open_beside(&waiting, None, &setup, &snapshot, &adapters, place);
        // It does not open: it is the agent of whoever launched it.
        let answer = match done {
            Ok(done) => volee_proto::work::Answer {
                ok: done.ok,
                message: done.report.lines.join("\n"),
                ..volee_proto::work::Answer::default()
            },
            Err(why) => volee_proto::work::Answer {
                message: why,
                ..volee_proto::work::Answer::default()
            },
        };
        let _ = sender.send(Message::Reply(Box::new(Reply::Beside(Box::new(answer)))));
    });
}

/// Looks, off the loop, whether the connection to Claude Code was written by
/// an earlier version, and says so. Read only.
fn offer_update(host: &Arc<dyn SetupHost>, sender: &Sender<Message>) {
    let (host, sender) = (Arc::clone(host), sender.clone());
    thread::spawn(move || {
        if let Some(file) = host.connection_outdated() {
            let _ = sender.send(Message::Outdated(file));
        }
    });
}

/// Writes the connection to Claude Code again, as the person agreed, and
/// tells them what it did.
fn update_connection(host: &Arc<dyn SetupHost>, way: &Way, sender: &Sender<Message>) {
    let deed = Deed::here("the connection to Claude Code");
    let (host, sender) = (Arc::clone(host), way.carry(Some(deed), sender));
    thread::spawn(move || {
        let (lines, why) = match host.agents_setup() {
            Ok(said) => (said.lines().map(str::to_owned).collect(), None),
            Err(why) => (vec![why.clone()], Some(why)),
        };
        let title = "Claude Code connection".to_owned();
        let _ = sender.answer(Message::Saw(Report { title, lines }), why);
    });
}

/// Asks the daemon for a change of the settings, off the loop.
fn ask_setting(
    params: volee_proto::settings::SetParams,
    socket: &Path,
    way: &Way,
    sender: &Sender<Message>,
) {
    let deed = Deed::asked(format!("the setting {}", params.key));
    let (socket, sender) = (socket.to_owned(), way.carry(Some(deed), sender));
    thread::spawn(move || {
        let said = crate::settings::ask(&socket, params);
        let _ = sender.send(Message::Reply(Box::new(Reply::Setting(said))));
    });
}

/// What the setup asked for, off the loop: it runs programs and writes.
fn set_up(host: &Arc<dyn SetupHost>, ask: Ask, way: &Way, sender: &Sender<Message>) {
    let (host, sender) = (Arc::clone(host), way.carry(setup_deed(&ask), sender));
    thread::spawn(move || {
        let changes = !matches!(
            ask,
            Ask::Detect | Ask::Claude | Ask::Follow | Ask::StartLead { .. }
        );
        let first_line = |said: Result<String, String>| {
            said.map(|said| said.lines().next().unwrap_or_default().to_owned())
        };
        let reply = match ask {
            Ask::Detect => {
                let found = host.detect();
                SetupReply::Found(Box::new(found), host.agents_status())
            }
            // Often enough to follow, rarely enough to cost nothing.
            Ask::Follow => {
                thread::sleep(FOLLOW);
                SetupReply::Followed(Box::new(host.follow()))
            }
            Ask::Write(tasks) => SetupReply::Wrote(
                tasks
                    .into_iter()
                    .map(|task| {
                        let outcome = match &task {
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
                        (task, outcome)
                    })
                    .collect(),
            ),
            Ask::Claude => SetupReply::Claude(host.open_claude()),
            Ask::StartLead { name, dir, model } => {
                SetupReply::Lead(host.start_lead(&name, &dir, model.as_deref()))
            }
            Ask::Add(path) => SetupReply::Changed(first_line(host.add_repository(&path))),
            Ask::Forget(name) => SetupReply::Changed(first_line(host.forget_repository(&name))),
            Ask::Connect => SetupReply::Changed(first_line(host.agents_setup())),
        };
        if changes {
            sender.aside(Message::Repositories(host.repositories()));
        }
        let _ = sender.send(Message::Setup(Box::new(reply)));
    });
}

/// What the person did in the setup; `None` for a look.
fn setup_deed(ask: &Ask) -> Option<Deed> {
    let folder = |path: &Path| path.display().to_string();
    Some(Deed::here(match ask {
        Ask::Detect | Ask::Follow => return None,
        Ask::Write(_) => "what the setup writes".to_owned(),
        Ask::Claude => "the session of the setup".to_owned(),
        Ask::StartLead { name, .. } => format!("the launch of {name}"),
        Ask::Add(path) => format!("{} added to the list", folder(path)),
        Ask::Forget(name) => format!("{name} taken off the list"),
        Ask::Connect => "the connection to Claude Code".to_owned(),
    }))
}

/// Who is started again.
fn again_words(these: &[act::Named]) -> String {
    match these {
        [(_, name)] => format!("the start of {name} again"),
        these => format!("the start of {} agents again", these.len()),
    }
}

/// Reads snapshots for as long as the interface runs, reconnecting when the
/// daemon goes away. It never starts one.
fn follow(socket: &Path, sender: &Sender<Message>) {
    loop {
        if let Ok(stream) = UnixStream::connect(socket)
            && (read(stream, sender).is_err() || sender.send(Message::Lost).is_err())
        {
            return;
        }
        thread::sleep(RECONNECT);
    }
}

/// Reads one connection until it closes; `Err` when nobody listens any more.
fn read(stream: UnixStream, sender: &Sender<Message>) -> Result<(), ()> {
    let request = Request {
        jsonrpc: Version2,
        id: Some(Id::Number(1)),
        method: UiSubscribe::NAME.to_owned(),
        params: serde_json::to_value(Empty {}).unwrap_or_default(),
    };
    let Ok(mut line) = serde_json::to_string(&request) else {
        return Ok(());
    };
    line.push('\n');
    if (&stream).write_all(line.as_bytes()).is_err() {
        return Ok(());
    }
    let mut reader = BufReader::new(stream);
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return Ok(()),
            Ok(_) => {}
        }
        let value = match serde_json::from_str::<Incoming>(line.trim_end()) {
            Ok(Incoming::Response(response)) => match response.outcome {
                Outcome::Result(value) => value,
                Outcome::Error(error) => {
                    let _ = sender.send(Message::Refused(error.message));
                    return Err(());
                }
            },
            Ok(Incoming::Notification(n)) if n.method == UI_SNAPSHOT => n.params,
            _ => continue,
        };
        match serde_json::from_value::<Snapshot>(value) {
            Ok(snapshot) => sender
                .send(Message::Snapshot(Box::new(snapshot)))
                .map_err(drop)?,
            // Said on screen: the interface would otherwise wait for ever.
            Err(error) => sender
                .send(Message::Refused(format!(
                    "this volee cannot read the daemon's snapshot: {error}"
                )))
                .map_err(drop)?,
        }
    }
}

/// What a look at the versions asks: the daemon over the socket, the installed
/// program with `--version`. It starts and changes nothing.
struct Real {
    socket: PathBuf,
    program: Option<PathBuf>,
}

impl crate::stale::Versions for Real {
    fn daemon(&self) -> Option<String> {
        blocking::call::<volee_proto::methods::Status>(
            &self.socket,
            volee_proto::methods::StatusParams { protocol: 0 },
            Duration::from_secs(5),
        )
        .ok()
        .map(|info| info.version)
    }

    fn installed(&self) -> Option<String> {
        let mut child = Command::new(self.program.as_ref()?)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // A program that hangs is not waited for.
        let started = std::time::Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) | Err(_) => return None,
                Ok(None) if started.elapsed() > PROGRAM => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                Ok(None) => thread::sleep(Duration::from_millis(20)),
            }
        }
        let mut text = String::new();
        io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
        crate::stale::parse_version(&text)
    }
}

/// Looks at the versions now and every [`VERSIONS`] after, for as long as the
/// interface runs, and says what it finds. The window never closes itself.
fn watch_versions(
    socket: &Path,
    command: &str,
    env: &std::collections::BTreeMap<String, String>,
    sender: &Sender<Message>,
) {
    let program = crate::stale::installed_program(
        command,
        env.get("PATH").map_or("", String::as_str),
        std::env::current_exe().ok(),
    );
    let real = Real {
        socket: socket.to_owned(),
        program,
    };
    let feed = sender.clone();
    thread::spawn(move || {
        loop {
            let stale = crate::stale::look(volee_core::LONG_VERSION, &real);
            if feed.send(Message::Versions(stale)).is_err() {
                return;
            }
            thread::sleep(VERSIONS);
        }
    });
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use volee_live::Update;

    use super::*;
    use crate::fixture::{NOW, snapshot};

    /// Asked right before the removal: the list may be minutes old. No daemon
    /// is there to ask, and none is.
    /// The first copy is the slow one, as `pbcopy` is at times.
    #[test]
    fn the_last_copy_is_the_one_that_stays() {
        let dir = tempfile::tempdir().unwrap();
        let (program, kept) = (dir.path().join("copy.sh"), dir.path().join("kept"));
        let script = "text=$(cat); [ \"$text\" = word ] && sleep 0.3; printf %s \"$text\" > \"$1\"";
        std::fs::write(&program, script).unwrap();
        let settings = volee_config::MouseSettings {
            copy: Some(format!("sh '{}' '{}'", program.display(), kept.display())),
            ..volee_config::MouseSettings::default()
        };
        let (sender, receiver) = mpsc::channel();
        let env = Env::new();
        let copies = clipboard(&settings, &env, &sender);
        for text in ["word", "the whole line"] {
            let act = Act::Copy(text.to_owned());
            hand(act, &copies, &settings, &env, &sender);
        }
        for _ in 0..2 {
            let done = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(matches!(done, Message::Handed(select::desk::Done::Said(s)) if s == "copied"));
        }
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "the whole line");
    }

    /// The settings of the demo say what is on screen: the look of the interface it is
    /// shown over.
    #[test]
    fn the_settings_of_the_demo_say_what_the_person_sees() {
        let mut app = App::new("volee");
        app.look.theme = "nord".to_owned();
        app.aviary.taste.plumage = crate::birds::Plumage::Pompon;
        app.saver.waits.chosen = Some(After::Never);
        let demo = over(&app);
        assert_eq!(demo.aviary.taste, app.aviary.taste);
        let says = |key: &str| {
            let mut settings = demo.snapshot.settings.iter();
            settings.find(|s| s.key == key).unwrap().value.clone()
        };
        assert_eq!(says("theme"), "nord");
        assert_eq!(says("birds.feathers"), app.aviary.taste.plumage.name());
        assert_ne!(says("birds.feathers"), "swallow");
        assert_eq!(says("birds_after"), "never");
    }

    #[test]
    fn a_worktree_where_a_program_runs_is_not_removed() {
        let dir = tempfile::tempdir().unwrap();
        let mut sleep = Command::new("sleep")
            .arg("60")
            .current_dir(dir.path())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let socket = dir.path().join("none.sock");
        let tidy = || {
            let tree = dir.path().to_owned();
            tidied(&socket, (tree.clone(), tree, false), Duration::from_secs(1))
        };
        // lsof needs a moment to see the new process.
        let kept = (0..50).find_map(|_| {
            thread::sleep(Duration::from_millis(100));
            tidy().ok()
        });
        sleep.kill().unwrap();
        sleep.wait().unwrap();
        let kept = kept.expect("the program was not seen");
        assert!(!kept.ok);
        assert!(kept.message.contains("runs in it"), "{}", kept.message);
        assert!(tidy().is_err(), "then the daemon is asked");
    }

    fn viewing() -> App {
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(snapshot());
        app.view_agent("lead-shop".to_owned(), live::ViewMode::Insert);
        app.live_said(live::Said::Own);
        app
    }

    fn key(code: KeyCode) -> Message {
        Message::Input(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    fn ctrl_q() -> Message {
        let key = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        Message::Input(Event::Key(key))
    }

    #[test]
    fn the_loop_drops_the_keys_and_pastes_that_follow_a_change_by_itself() {
        let gone = || Message::Live(3, live::Said::Update(Update::Gone("closed".to_owned())));
        let mut app = viewing();
        let to_agent = received(&mut app, &mut None, key(KeyCode::Char('a')), (3, 0));
        assert!(matches!(to_agent, Some(Effect::Relay(_))));
        // An older view is not heard, and holds nothing.
        received(&mut app, &mut None, gone(), (4, 0));
        assert!(!app.guarded());
        // In NORMAL what follows its end is held.
        received(&mut app, &mut None, ctrl_q(), (3, 0));
        app.now += 1_000;
        received(&mut app, &mut None, gone(), (3, 0));
        assert!(app.guarded());
        let typed = || {
            [
                key(KeyCode::Enter),
                key(KeyCode::Char('q')),
                Message::Input(Event::Paste("text".to_owned())),
            ]
        };
        for typed in typed() {
            assert_eq!(received(&mut app, &mut None, typed, (3, 0)), None);
            assert!(app.live.is_some() && app.dropped_words().is_some());
        }
        // The person's own key holds nothing.
        received(&mut app, &mut None, key(KeyCode::Esc), (3, 0));
        assert!(app.live.is_none());
        // In INSERT it is kept as the text it is, whenever it comes.
        let mut app = viewing();
        received(&mut app, &mut None, gone(), (3, 0));
        for pause in [0, 10_000] {
            app.now += pause;
            for typed in typed() {
                assert_eq!(received(&mut app, &mut None, typed, (3, 0)), None);
            }
        }
        assert_eq!(app.live.as_ref().unwrap().text.text(), "\nqtext\nqtext");
        let mut app = viewing();
        app.live = None;
        received(&mut app, &mut None, key(KeyCode::Char('/')), (3, 0));
        assert!(app.filtering && !app.guarded());
    }

    /// A program that shows `ready`, then writes what it is typed in `kept`.
    fn keeps(kept: &Path) -> volee_live::Program {
        let script = "stty raw -echo; printf ready; exec cat > \"$1\"";
        let kept = kept.display().to_string();
        let argv = ["sh", "-c", script, "sh", &kept];
        volee_live::Program {
            argv: argv.map(str::to_owned).to_vec(),
            cwd: std::env::temp_dir(),
            env: Vec::new(),
            unset: Vec::new(),
            at_once: false,
            colours: volee_live::Colours::default(),
        }
    }

    /// An answer to a question of the agent, then the way back twice: its terminal gets
    /// the bytes of the answer, and no other, not even when the view closes.
    #[test]
    fn the_way_back_after_an_answer_sends_no_byte_to_the_agent() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("kept");
        let (sender, receiver) = mpsc::channel();
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(snapshot());
        app.view_agent("lead-shop".to_owned(), live::ViewMode::Insert);
        let mut viewed = Viewed::default();
        let size = view_size(None, false);
        let number = viewed.next(app.live.as_mut(), size);
        viewed.handle = Some(live::io::open_program(keeps(&kept), size, move |said| {
            let _ = sender.send(Message::Live(number, said));
        }));
        let hears = |app: &mut App, viewed: &mut Viewed, message: Message| {
            app.now += 400;
            if let Some(Effect::Relay(input)) = received(app, &mut None, message, (number, 0)) {
                viewed.early.push(input);
            }
            viewed.settle(app.live.as_ref())
        };
        let live = |app: &App| app.live.as_ref().map(|view| view.phase.clone());
        while live(&app) != Some(live::Phase::Live) {
            let message = receiver.recv_timeout(Duration::from_secs(10)).unwrap();
            hears(&mut app, &mut viewed, message);
        }
        for code in [KeyCode::Down, KeyCode::Enter] {
            hears(&mut app, &mut viewed, key(code));
        }
        let read = || std::fs::read(&kept).unwrap_or_default();
        let answer = b"\x1b[B\r";
        let came = (0..500).any(|_| {
            thread::sleep(Duration::from_millis(20));
            read() == answer
        });
        assert!(came, "{:?}", read());
        assert!(!hears(&mut app, &mut viewed, ctrl_q()), "still open");
        thread::sleep(Duration::from_millis(300));
        assert_eq!(read(), answer, "the first one");
        assert!(hears(&mut app, &mut viewed, ctrl_q()), "closed");
        thread::sleep(Duration::from_millis(300));
        assert_eq!(read(), answer, "the second one");
    }

    /// The hand-over as the loop does it, with programs on real terminals.
    #[test]
    fn what_is_typed_reaches_the_program_of_its_view_whole_and_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let (first, second) = (dir.path().join("first"), dir.path().join("second"));
        let (sender, receiver) = mpsc::channel();
        let mut viewed = Viewed::default();
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(snapshot());
        let open = |app: &mut App, viewed: &mut Viewed, session: &str, kept: &Path| {
            app.view_agent(session.to_owned(), live::ViewMode::Insert);
            let size = view_size(None, false);
            let number = viewed.next(app.live.as_mut(), size);
            let feed = sender.clone();
            viewed.handle = Some(live::io::open_program(keeps(kept), size, move |said| {
                let _ = feed.send(Message::Live(number, said));
            }));
        };
        // What the loop does of a message.
        let hears = |app: &mut App, viewed: &mut Viewed, message: Message| {
            app.now += 20;
            let effect = received(app, &mut None, message, (viewed.number, 0));
            match effect {
                Some(Effect::Relay(input)) => viewed.early.push(input),
                None => {}
                other => panic!("{other:?}"),
            }
            viewed.settle(app.live.as_ref())
        };
        let next = || receiver.recv_timeout(Duration::from_secs(10)).unwrap();
        let wait = Duration::from_millis(20);
        let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();

        // Typed before its screen is there, then after: all of it, in order.
        open(&mut app, &mut viewed, "lead-shop", &first);
        for c in "before ".chars() {
            hears(&mut app, &mut viewed, key(KeyCode::Char(c)));
        }
        while app
            .live
            .as_ref()
            .is_some_and(|view| view.phase != live::Phase::Live)
        {
            let message = next();
            assert_eq!(read(&first), "", "nothing goes before the screen");
            hears(&mut app, &mut viewed, message);
        }
        for c in "after".chars() {
            hears(&mut app, &mut viewed, key(KeyCode::Char(c)));
        }
        let came = (0..500).any(|_| {
            thread::sleep(wait);
            read(&first) == "before after"
        });
        assert!(came, "{:?}", read(&first));

        // The next one, left before it is reached though its program is there:
        // nothing goes, neither to it nor to the first.
        open(&mut app, &mut viewed, "api-orders", &second);
        for c in "lost".chars() {
            hears(&mut app, &mut viewed, key(KeyCode::Char(c)));
        }
        while !matches!(
            next(),
            Message::Live(2, live::Said::Update(Update::Frame(_)))
        ) {}
        for _ in 0..2 {
            let back = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
            let back = Message::Input(Event::Key(back));
            hears(&mut app, &mut viewed, back);
        }
        assert!(app.live.is_none() && viewed.handle.is_none());
        assert_eq!(app.note.as_deref(), Some(live::NOT_SENT));
        thread::sleep(Duration::from_millis(300));
        assert_eq!(read(&second), "");
        assert_eq!(read(&first), "before after");
    }
}
