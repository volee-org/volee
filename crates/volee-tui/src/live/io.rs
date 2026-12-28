//! What the view does outside: find the agent's pane, read and type through
//! `volee-live`, and tell whether "view in Rex/tmux" applies. All off the
//! interface's loop.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use ratatui::crossterm::event::{
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use volee_live::Update;
use volee_mux::{How, Multiplexer, MuxError, Whereabouts};
use volee_proto::blocking;
use volee_proto::ui::{AgentPanes, PaneInfo, PaneParams};

use super::{Said, Sight, label};
use crate::app::Report;
use crate::see;

/// Asks the terminal to tell `shift+enter` and the like from `enter`. A
/// terminal that cannot ignores it. tmux has its own way, asked for only when
/// `tmux` says it passes such a key on in a form volee reads.
pub(crate) fn tell_keys_apart(on: bool, tmux: bool) {
    let mut out = std::io::stdout();
    let _ = if on {
        execute!(
            out,
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        )
    } else {
        execute!(out, PopKeyboardEnhancementFlags)
    };
    if tmux {
        // xterm's modifyOtherKeys, at its first level.
        let ask: &[u8] = if on { b"\x1b[>4;1m" } else { b"\x1b[>4;0m" };
        let _ = out.write_all(ask).and_then(|()| out.flush());
    }
}

fn ask(socket: &Path, session: &str) -> Result<PaneInfo, String> {
    let params = PaneParams {
        session_id: session.to_owned(),
    };
    blocking::call::<AgentPanes>(socket, params, Duration::from_secs(5))
        .map_err(|error| error.to_string())
}

fn whereabouts(info: &PaneInfo) -> Whereabouts {
    Whereabouts {
        pid: info.pid,
        parent_pid: info.parent_pid,
        cwd: info.cwd.clone(),
        env: info.env.clone(),
    }
}

/// What a view of an agent needs to open.
pub(crate) struct Opening {
    /// The agent's session.
    pub(crate) session: String,
    /// What it is called.
    pub(crate) name: String,
    /// The `claude` program, to attach to a session of the background.
    pub(crate) claude: String,
    /// The size of the view, for a terminal of volee's own.
    pub(crate) size: volee_live::Size,
    /// What it is told of its colors there.
    pub(crate) colours: volee_live::Colours,
}

/// Why there is no pane to view.
enum Not {
    /// There is no pane, and the session lives in Claude Code's background:
    /// it opens in a terminal of volee's own, with `claude attach`.
    Attach(volee_live::Program),
    /// A multiplexer did not answer: the view says so and can try again.
    Unreachable(String),
    /// There is no view of this agent: what to tell instead.
    Instead(Report),
}

/// The pane to view, or why not.
fn target(
    opening: &Opening,
    info: &PaneInfo,
    adapters: &[Box<dyn Multiplexer>],
) -> Result<(volee_live::Target, &'static str), Not> {
    let (name, session) = (opening.name.as_str(), opening.session.as_str());
    let instead = |lines: Vec<String>| {
        Not::Instead(Report {
            title: format!("view {name}"),
            lines,
        })
    };
    // Without a pane, or in one volee cannot read, today's answer: go there
    // (herdr), or say where the agent is.
    let go = || see::see(name, session, info, adapters, &see::terminal_of);
    // A session of Claude Code's background has no pane: it is opened here, as
    // a client of the session (ADR 0024), with or without a multiplexer. No
    // adapter is asked: a pane found by directory is a guess, and the session
    // is not in it.
    if info.background {
        let short = info.attach_id(session);
        return Err(Not::Attach(
            crate::terminal::attach_background(
                &opening.claude,
                &short,
                &info.cwd,
                name,
                Some(session.to_owned()),
            )
            .program,
        ));
    }
    let (found, failures) = volee_mux::locate(adapters, &whereabouts(info));
    let Some((adapter, found)) = found else {
        let silent = failures
            .iter()
            .find(|why| matches!(why, MuxError::Program(_)));
        return Err(silent.map_or_else(
            || Not::Instead(go()),
            |why| Not::Unreachable(why.to_string()),
        ));
    };
    let (Some(multiplexer), Some(endpoint)) =
        (label(adapter.name()), adapter.endpoint(&found.pane))
    else {
        let mut report = go();
        report
            .lines
            .push(format!("volee has no live view in {} yet.", adapter.name()));
        return Err(Not::Instead(report));
    };
    if found.how == How::Directory {
        return Err(instead(vec![
            format!("{name} was opened by hand, in a terminal of its own."),
            String::new(),
            see::MOVE_TO_BACKGROUND[0].to_owned(),
            see::MOVE_TO_BACKGROUND[1].to_owned(),
        ]));
    }
    let Some(agent_pid) = info.pid else {
        return Err(instead(vec![format!(
            "Claude Code names no process for {name}: volee could not tell that it is still there."
        )]));
    };
    let target = volee_live::Target {
        endpoint,
        pane: found.pane,
        agent_pid,
        colours: opening.colours,
    };
    Ok((target, multiplexer))
}

/// Starts the view of `session`: its handle takes keys at once, and `said`
/// hears what happens, until the handle is dropped.
pub(crate) fn open(
    socket: &Path,
    home: &Path,
    opening: Opening,
    said: impl Fn(Said) + Send + 'static,
) -> volee_live::Handle {
    let (handle, inbox) = volee_live::channel();
    let (socket, home): (PathBuf, PathBuf) = (socket.to_owned(), home.to_owned());
    thread::spawn(move || {
        let env = volee_mux::process_env();
        let adapters = volee_mux::detect(&home, &env);
        let found = ask(&socket, &opening.session)
            .map_err(|error| {
                Not::Instead(Report {
                    title: format!("view {}", opening.name),
                    lines: vec![error],
                })
            })
            .and_then(|info| target(&opening, &info, &adapters));
        match found {
            Err(Not::Attach(mut program)) => {
                program.colours = opening.colours;
                said(Said::Own);
                volee_live::run_program(inbox, &program, opening.size, &mut |update| {
                    said(Said::Update(update));
                });
            }
            Ok((target, multiplexer)) => {
                said(Said::Found(multiplexer));
                volee_live::run(inbox, &target, opening.size, &mut |update| {
                    said(Said::Update(update));
                });
            }
            Err(Not::Unreachable(why)) => said(Said::Update(Update::Unreachable(why))),
            Err(Not::Instead(report)) => said(Said::Instead(report)),
        }
    });
    handle
}

/// Starts the view of a program in a terminal of volee's own: its handle takes
/// keys at once, and `said` hears what happens, until the handle is dropped.
pub(crate) fn open_program(
    program: volee_live::Program,
    size: volee_live::Size,
    said: impl Fn(Said) + Send + 'static,
) -> volee_live::Handle {
    let (handle, inbox) = volee_live::channel();
    thread::spawn(move || {
        said(Said::Own);
        volee_live::run_program(inbox, &program, size, &mut |update| {
            said(Said::Update(update));
        });
    });
    handle
}

/// How long the selection must rest before its pane is looked for.
const REST: Duration = Duration::from_millis(150);

/// Looks for the pane of `session`: where it is, and whether it can be gone to
/// in the multiplexer volee runs in.
pub(crate) fn look(
    socket: &Path,
    home: &Path,
    session: &str,
    tabs: &see::Tabs,
) -> Result<Sight, String> {
    let env = volee_mux::process_env();
    let adapters = volee_mux::detect(home, &env);
    let info = ask(socket, session)?;
    let going = see::Going {
        name: "",
        session,
        info: &info,
        adapters: &adapters,
        env: &env,
        claude: "claude",
        tabs,
    };
    Ok(going.look())
}

/// Looks, for the agent selected last. It sleeps until asked.
pub(crate) fn locator(
    socket: &Path,
    home: &Path,
    tabs: see::Tabs,
    said: impl Fn(String, Sight) + Send + 'static,
) -> Sender<String> {
    let (asks, asked) = mpsc::channel::<String>();
    let (socket, home): (PathBuf, PathBuf) = (socket.to_owned(), home.to_owned());
    thread::spawn(move || {
        while let Ok(mut session) = asked.recv() {
            while let Ok(newer) = asked.recv_timeout(REST) {
                session = newer;
            }
            if let Ok(sight) = look(&socket, &home, &session, &tabs) {
                said(session, sight);
            }
        }
    });
    asks
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use volee_mux::{Found, Pane, Vars};

    use super::*;

    /// A multiplexer that finds a pane by directory, as Rex does for the only
    /// pane of a folder.
    #[derive(Debug)]
    struct Guess;

    impl Multiplexer for Guess {
        fn name(&self) -> &'static str {
            "rex"
        }
        fn available(&self) -> bool {
            true
        }
        fn current(&self, _: &Vars) -> bool {
            false
        }
        fn locate(&self, _: &Whereabouts) -> Result<Option<Found>, MuxError> {
            Ok(Some(Found {
                pane: Pane {
                    server: "s".into(),
                    session: "main".into(),
                    session_label: "main".into(),
                    window: "w".into(),
                    id: "p1".into(),
                },
                how: How::Directory,
            }))
        }
        fn show(&self, _: &Pane) -> Result<volee_mux::Shown, MuxError> {
            Err(MuxError::Unsupported("rex"))
        }
    }

    fn opening() -> Opening {
        Opening {
            session: "7c31e0b2-aaaa".into(),
            name: "volee-docs".into(),
            claude: "/bin/claude".into(),
            size: volee_live::Size {
                columns: 80,
                rows: 24,
            },
            colours: volee_live::Colours::default(),
        }
    }

    fn info(background: bool) -> PaneInfo {
        PaneInfo {
            pid: Some(42),
            parent_pid: None,
            cwd: PathBuf::from("/code/volee"),
            env: BTreeMap::new(),
            background,
            handle: None,
        }
    }

    #[test]
    fn a_background_session_opens_by_attach_even_when_a_pane_is_found_by_directory() {
        let adapters: Vec<Box<dyn Multiplexer>> = vec![Box::new(Guess)];
        let result = target(&opening(), &info(true), &adapters);
        let Err(Not::Attach(program)) = result else {
            panic!("a background session must open by claude attach");
        };
        assert_eq!(program.argv, ["/bin/claude", "attach", "7c31e0b2"]);
        // A session that is not in the background keeps the guess refused.
        let result = target(&opening(), &info(false), &adapters);
        assert!(matches!(result, Err(Not::Instead(_))));
    }
}
