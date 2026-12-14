//! The terminal, the connection to the daemon and the loop. No async runtime:
//! one thread reads the keyboard, one reads the socket, one channel feeds the
//! loop.

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use volee_proto::blocking;
use volee_proto::methods::{Empty, Method};
use volee_proto::rpc::{Id, Incoming, Outcome, Request, Version2};
use volee_proto::ui::{AgentPanes, PaneParams, Snapshot, UI_SNAPSHOT, UiSubscribe};

use crate::app::{App, Effect, Overlay, Report};
use crate::launch::{self, Setup};
use crate::{draw, see};

/// How often the loop wakes to move the ages, which are in minutes: one may
/// lag by this much. Nothing is written when none of them moved, and each
/// wake costs a few milliseconds, which adds up over hours.
const TICK: Duration = Duration::from_secs(30);
/// How long between two tries to reach a daemon that went away.
const RECONNECT: Duration = Duration::from_millis(500);

/// How the interface is started.
#[derive(Debug)]
pub struct Options {
    /// The daemon's socket.
    pub socket: PathBuf,
    /// How the person calls this program.
    pub command: String,
    /// What launching needs; the socket and the variables are filled here.
    pub launching: Setup,
}

/// Why the interface stopped on its own.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The terminal could not be set up or written to.
    #[error("cannot use this terminal: {0}")]
    Terminal(#[from] io::Error),
}

enum Message {
    Input(Event),
    Snapshot(Box<Snapshot>),
    Lost,
    Refused(String),
    Saw(Report),
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Runs the interface until the person quits.
pub fn run(options: &Options) -> Result<(), RunError> {
    let (sender, receiver) = mpsc::channel();
    let env = volee_mux::process_env();
    let home = PathBuf::from(env.get("HOME").cloned().unwrap_or_default());
    let mut app = App::new(&options.command);
    let adapters = volee_mux::detect(&home, &env);
    app.inside = volee_mux::current(&adapters, &env).map(volee_mux::Multiplexer::name);
    app.launching = Setup {
        socket: options.socket.clone(),
        env: env.clone(),
        ..options.launching.clone()
    };

    // Connected before the terminal is taken, so that the first frame drawn
    // is nearly always the full one.
    let socket = options.socket.clone();
    let feed = sender.clone();
    thread::spawn(move || follow(&socket, &feed));
    let first = receiver.recv_timeout(Duration::from_millis(300)).ok();

    let mut terminal = ratatui::try_init()?;
    let mouse = execute!(io::stdout(), EnableMouseCapture).is_ok();
    let input = sender.clone();
    thread::spawn(move || {
        while let Ok(event) = event::read() {
            if input.send(Message::Input(event)).is_err() {
                break;
            }
        }
    });

    let mut on_screen: Option<Buffer> = None;
    let mut pending = first;
    let result = loop {
        app.now = now();
        let mut quit = false;
        for message in pending.into_iter().chain(receiver.try_iter()) {
            match message {
                Message::Snapshot(snapshot) => app.take(*snapshot),
                Message::Lost => app.lost(),
                Message::Refused(why) => {
                    app.overlay = Some(Overlay::Told(Report {
                        title: "the daemon".to_owned(),
                        lines: vec![
                            why,
                            format!(
                                "Restart it: `{} daemon stop`, then start this again.",
                                app.command
                            ),
                        ],
                    }));
                }
                Message::Saw(report) => app.overlay = Some(Overlay::Told(report)),
                Message::Input(Event::Key(key)) => match app.key(key) {
                    Some(Effect::Quit) => quit = true,
                    Some(Effect::See(session)) => {
                        go(&app, session, &options.socket, &home, &sender);
                    }
                    Some(Effect::Launch(request)) => start(&app, *request, &home, &sender),
                    None => {}
                },
                Message::Input(Event::Mouse(mouse)) => app.mouse(mouse),
                Message::Input(Event::Resize(..)) => on_screen = None,
                Message::Input(_) => {}
            }
        }
        if quit {
            break Ok(());
        }
        let size = match terminal.size() {
            Ok(size) => size,
            Err(error) => break Err(error.into()),
        };
        let mut next = Buffer::empty(Rect::new(0, 0, size.width, size.height));
        draw::draw(&mut app, &mut next);
        // Nothing is written while nothing changes.
        if on_screen.as_ref() != Some(&next) {
            if let Err(error) = terminal.draw(|frame| {
                let area = frame.area().intersection(next.area);
                for y in area.y..area.bottom() {
                    for x in area.x..area.right() {
                        frame.buffer_mut()[(x, y)] = next[(x, y)].clone();
                    }
                }
            }) {
                break Err(error.into());
            }
            on_screen = Some(next);
        }
        pending = match receiver.recv_timeout(TICK) {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break Ok(()),
        };
    };
    if mouse {
        let _ = execute!(io::stdout(), DisableMouseCapture);
    }
    ratatui::restore();
    result
}

/// `see`, off the loop: the daemon says where the agent is, then the
/// adapters look for its pane.
fn go(app: &App, session: String, socket: &Path, home: &Path, sender: &Sender<Message>) {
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
                see::see(&name, &session, &info, &adapters, &env, &see::terminal_of)
            }
            Err(error) => Report {
                title: format!("see {name}"),
                lines: vec![error.to_string()],
            },
        };
        let _ = sender.send(Message::Saw(report));
    });
}

/// A launch, off the loop: it talks to the multiplexer, git and the daemon.
fn start(app: &App, request: launch::Request, home: &Path, sender: &Sender<Message>) {
    let (setup, place) = (app.launching.clone(), app.launches_in());
    let (home, sender) = (home.to_owned(), sender.clone());
    thread::spawn(move || {
        let adapters = volee_mux::detect(&home, &setup.env);
        let report = match launch::plan(&request, &setup, &launch::new_session_id(), place) {
            Ok(plan) => launch::launch(&plan, &setup, &adapters).report,
            Err(why) => Report {
                title: format!("new {}", request.kind.word()),
                lines: vec![why],
            },
        };
        let _ = sender.send(Message::Saw(report));
    });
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
