//! The third backend of the live view (ADR 0036): a terminal of our own.
//!
//! There is no pane to read here. volee starts a program on a pseudo-terminal
//! that the interface's process holds, **only while the view is open**: the
//! program is whatever the caller names (a program, its arguments, a
//! directory, an environment), the screen is the same emulator as the other
//! backends, and the terminal is exactly the size of the view. Closing the
//! view closes the master side of the terminal, and the program gets a hangup.
//!
//! Nothing here knows Claude Code. A program that lives somewhere else, and
//! that the one started only attaches to, survives the hangup.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::Update;
use crate::worker::Message;

/// A program to run on a terminal of ours.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// The program, then its arguments.
    pub argv: Vec<String>,
    /// Where it runs.
    pub cwd: PathBuf,
    /// Variables to set, on top of what volee's own process has.
    pub env: Vec<(String, String)>,
    /// Variables of volee's own process the program must not inherit.
    pub unset: Vec<String>,
}

/// The size of a terminal, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Columns.
    pub columns: u16,
    /// Rows.
    pub rows: u16,
}

/// The shortest time between two frames said: thirty a second.
const GAP: Duration = Duration::from_millis(33);
/// How long to wait for what the program prints while it is busy, and when it
/// has been silent for a while.
const BUSY: Duration = Duration::from_millis(2);
const QUIET: Duration = Duration::from_millis(12);

/// The command that actually runs: `env` first, to drop what the program must
/// not inherit (what the terminal library sets for its own windows, and the
/// variables the caller listed).
fn command(program: &Program) -> Vec<String> {
    let mut words = vec!["/usr/bin/env".to_owned()];
    for name in ["ALACRITTY_WINDOW_ID", "WINDOWID"]
        .into_iter()
        .map(str::to_owned)
        .chain(program.unset.iter().cloned())
    {
        words.push("-u".to_owned());
        words.push(name);
    }
    words.extend(program.argv.iter().cloned());
    words
}

#[cfg(unix)]
pub(crate) fn serve(
    program: &Program,
    size: Size,
    receiver: &Receiver<Message>,
    emit: &mut dyn FnMut(Update),
) {
    if let Err(why) = unix::serve(program, size, receiver, emit) {
        emit(Update::Gone(why));
    }
}

#[cfg(not(unix))]
pub(crate) fn serve(
    _program: &Program,
    _size: Size,
    _receiver: &Receiver<Message>,
    emit: &mut dyn FnMut(Update),
) {
    emit(Update::Gone(
        "a terminal inside volee is not available on this system".to_owned(),
    ));
}

#[cfg(unix)]
mod unix {
    use std::collections::HashMap;
    use std::io::{ErrorKind, Read, Write};

    use alacritty_terminal::Term;
    use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
    use alacritty_terminal::term::Config;
    use alacritty_terminal::tty::{
        self, ChildEvent, EventedPty, EventedReadWrite, Options, Pty, Shell,
    };
    use alacritty_terminal::vte::ansi::{Processor, Rgb, StdSyncHandler};

    use super::{BUSY, GAP, Instant, Message, Program, QUIET, Receiver, RecvTimeoutError, Size};
    use super::{Sender, Update, command, mpsc};
    use crate::encode;
    use crate::screen::{self, Cursor};

    /// What the emulator asks of the terminal it sits in, handed over to the
    /// loop, which owns the pseudo-terminal.
    struct Questions(Sender<Event>);

    impl EventListener for Questions {
        fn send_event(&self, event: Event) {
            let _ = self.0.send(event);
        }
    }

    fn window(size: Size) -> WindowSize {
        WindowSize {
            num_lines: size.rows,
            num_cols: size.columns,
            cell_width: 0,
            cell_height: 0,
        }
    }

    /// The colours a program asks for (OSC 10, 11 and the rest): a dark
    /// terminal, since volee draws the default colours with the real
    /// terminal's own.
    fn colour(index: usize) -> Rgb {
        match index {
            10 => Rgb {
                r: 0xd0,
                g: 0xd0,
                b: 0xd0,
            },
            11 => Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            },
            _ => Rgb {
                r: 0x80,
                g: 0x80,
                b: 0x80,
            },
        }
    }

    /// Writes all of `bytes` to a pseudo-terminal that never blocks.
    fn write(pty: &mut Pty, mut bytes: &[u8]) -> Result<(), String> {
        let started = Instant::now();
        while !bytes.is_empty() {
            match pty.writer().write(bytes) {
                Ok(0) => return Err("the program stopped reading".to_owned()),
                Ok(n) => bytes = &bytes[n..],
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if started.elapsed() > std::time::Duration::from_secs(2) {
                        return Err("the program does not read what is typed".to_owned());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(())
    }

    /// How long a program has to leave after the hangup before its whole
    /// process group is killed.
    const GRACE: std::time::Duration = std::time::Duration::from_secs(2);

    /// A pseudo-terminal that hangs up on its program when it is dropped,
    /// without ever making the view wait for it.
    ///
    /// Dropping a [`Pty`] sends the hangup, then waits for the program, and
    /// only then closes the terminal: a program that holds on to its hangup
    /// would hold the view too. Here the wait happens on a thread of its own,
    /// and a program still there after [`GRACE`] is killed, with what it
    /// started (it leads its own process group).
    struct Held(Option<Pty>);

    impl std::ops::Deref for Held {
        type Target = Pty;
        fn deref(&self) -> &Pty {
            self.0
                .as_ref()
                .expect("a held terminal is only taken on drop")
        }
    }

    impl std::ops::DerefMut for Held {
        fn deref_mut(&mut self) -> &mut Pty {
            self.0
                .as_mut()
                .expect("a held terminal is only taken on drop")
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            let Some(pty) = self.0.take() else {
                return;
            };
            let pid = pty.child().id();
            let gone = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let reaped = std::sync::Arc::clone(&gone);
            std::thread::spawn(move || {
                // The hangup, the wait, then the terminal closes.
                drop(pty);
                reaped.store(true, std::sync::atomic::Ordering::SeqCst);
            });
            std::thread::spawn(move || {
                std::thread::sleep(GRACE);
                // Until the program is reaped its process id is its own.
                if !gone.load(std::sync::atomic::Ordering::SeqCst) {
                    let _ = std::process::Command::new("kill")
                        .args(["-KILL", "--", &format!("-{pid}")])
                        .status();
                }
            });
        }
    }

    /// The program on a new pseudo-terminal of `size`.
    fn spawn(program: &Program, size: Size) -> Result<Pty, String> {
        let mut words = command(program).into_iter();
        let first = words.next().unwrap_or_default();
        let mut env: HashMap<String, String> = program.env.iter().cloned().collect();
        env.entry("TERM".to_owned())
            .or_insert_with(|| "xterm-256color".to_owned());
        env.entry("COLORTERM".to_owned())
            .or_insert_with(|| "truecolor".to_owned());
        let options = Options {
            shell: Some(Shell::new(first, words.collect())),
            working_directory: Some(program.cwd.clone()),
            drain_on_exit: false,
            env,
        };
        tty::new(&options, window(size), 0)
            .map_err(|error| format!("cannot start {}: {error}", program.argv[0]))
    }

    /// What the program printed, into the emulator; why it ended, when it did.
    fn read_all<L: EventListener>(
        pty: &mut Pty,
        term: &mut Term<L>,
        parser: &mut Processor<StdSyncHandler>,
        buffer: &mut [u8],
    ) -> (bool, Option<String>) {
        let mut printed = false;
        loop {
            match pty.reader().read(buffer) {
                Ok(0) => return (printed, Some(CLOSED.to_owned())),
                Ok(n) => {
                    parser.advance(term, &buffer[..n]);
                    printed = true;
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return (printed, None),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                // Linux says so when the other side is gone.
                Err(_) => return (printed, Some(CLOSED.to_owned())),
            }
        }
    }

    const CLOSED: &str = "the program closed its terminal";

    pub(super) fn serve(
        program: &Program,
        size: Size,
        receiver: &Receiver<Message>,
        emit: &mut dyn FnMut(Update),
    ) -> Result<(), String> {
        if program.argv.is_empty() || size.columns == 0 || size.rows == 0 {
            return Err("there is nothing to run".to_owned());
        }
        let mut pty = Held(Some(spawn(program, size)?));

        let (questions, asked) = mpsc::channel();
        let grid = screen::Size(usize::from(size.columns), usize::from(size.rows));
        let config = Config {
            scrolling_history: 0,
            kitty_keyboard: true,
            ..Config::default()
        };
        let mut term = Term::new(config, &grid, Questions(questions));
        let mut parser: Processor<StdSyncHandler> = Processor::new();

        let mut shown: Option<crate::Frame> = None;
        let mut dirty = false;
        let mut next_frame = Instant::now();
        let mut last_output = Instant::now();
        let mut buffer = vec![0u8; 64 * 1024];
        let mut ended: Option<String> = None;
        loop {
            let (printed, over) = read_all(&mut pty, &mut term, &mut parser, &mut buffer);
            if printed {
                dirty = true;
                last_output = Instant::now();
            }
            ended = ended.or(over);
            // What the terminal is asked: the answers go back to the program.
            for event in asked.try_iter() {
                let answer = match event {
                    Event::PtyWrite(text) => text,
                    Event::ColorRequest(index, format) => format(colour(index)),
                    Event::TextAreaSizeRequest(format) => format(window(size_now(&term))),
                    _ => continue,
                };
                write(&mut pty, answer.as_bytes())?;
            }
            if let Some(ChildEvent::Exited(status)) = pty.next_child_event() {
                // What it printed last is read once more, then it is over.
                if ended.is_none() {
                    ended = Some(status.map_or_else(
                        || "the program ended".to_owned(),
                        |status| format!("the program ended ({status})"),
                    ));
                    continue;
                }
            }
            let now = Instant::now();
            if (dirty && next_frame <= now) || ended.is_some() {
                dirty = false;
                next_frame = now + GAP;
                let frame = screen::frame_of(&term, cursor_of(&term));
                if shown.as_ref() != Some(&frame) {
                    emit(Update::Frame(Box::new(frame.clone())));
                    shown = Some(frame);
                }
            }
            if let Some(why) = ended {
                emit(Update::Gone(why));
                return Ok(());
            }
            let wait = if dirty {
                next_frame.saturating_duration_since(now).min(BUSY)
            } else if last_output.elapsed() < std::time::Duration::from_secs(1) {
                BUSY
            } else {
                QUIET
            };
            match receiver.recv_timeout(wait) {
                Ok(Message::Input(input)) => {
                    let bytes = encode::bytes(&input, *term.mode());
                    write(&mut pty, &bytes)?;
                }
                Ok(Message::Resize(size)) => {
                    if size.columns > 0 && size.rows > 0 {
                        term.resize(screen::Size(
                            usize::from(size.columns),
                            usize::from(size.rows),
                        ));
                        pty.on_resize(window(size));
                        dirty = true;
                    }
                }
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Ok(Message::Changed | Message::Lost(_)) | Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn size_now<L: EventListener>(term: &Term<L>) -> Size {
        use alacritty_terminal::grid::Dimensions;
        Size {
            columns: u16::try_from(term.columns()).unwrap_or(u16::MAX),
            rows: u16::try_from(term.screen_lines()).unwrap_or(u16::MAX),
        }
    }

    fn cursor_of<L: EventListener>(term: &Term<L>) -> Cursor {
        if term
            .mode()
            .contains(alacritty_terminal::term::TermMode::SHOW_CURSOR)
        {
            Cursor::InBytes
        } else {
            Cursor::Hidden
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::mpsc::Receiver as Rx;

    use super::*;
    use crate::{Code, Handle, Input, Key};

    /// A terminal running `script` in `sh`, and what it says.
    fn start(script: &str, size: Size) -> (Handle, Rx<Update>, std::thread::JoinHandle<()>) {
        let (handle, inbox) = crate::channel();
        let (said, heard) = mpsc::channel();
        let program = Program {
            argv: vec!["/bin/sh".into(), "-c".into(), script.into()],
            cwd: std::env::temp_dir(),
            ..Program::default()
        };
        let thread = std::thread::spawn(move || {
            crate::run_program(inbox, &program, size, &mut |update| {
                let _ = said.send(update);
            });
        });
        (handle, heard, thread)
    }

    fn text(frame: &crate::Frame) -> String {
        (0..frame.rows)
            .map(|row| {
                frame
                    .row(row)
                    .iter()
                    .map(|cell| cell.text.as_str())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Waits for a frame whose text holds `wanted`; returns the last text
    /// seen when it never does.
    fn until(heard: &Rx<Update>, wanted: &str) -> Result<String, String> {
        let mut last = String::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            match heard.recv_timeout(Duration::from_millis(200)) {
                Ok(Update::Frame(frame)) => {
                    last = text(&frame);
                    if last.contains(wanted) {
                        return Ok(last);
                    }
                }
                Ok(other) => return Err(format!("{other:?} after {last:?}")),
                Err(_) => {}
            }
        }
        Err(last)
    }

    const SMALL: Size = Size {
        columns: 40,
        rows: 10,
    };

    #[test]
    fn the_program_prints_on_a_screen_of_the_size_of_the_view() {
        let (handle, heard, _thread) = start("printf 'hello\\nworld'; sleep 30", SMALL);
        let screen = until(&heard, "world").unwrap();
        assert!(screen.starts_with("hello\nworld"), "{screen:?}");
        drop(handle);
    }

    #[test]
    fn keys_reach_the_program_as_a_terminal_sends_them() {
        let (handle, heard, _thread) = start("cat", SMALL);
        for c in "hi".chars() {
            handle.send(Input::Key(Key {
                code: Code::Char(c),
                shift: false,
                ctrl: false,
                alt: false,
            }));
        }
        handle.send(Input::Key(Key {
            code: Code::Enter,
            shift: false,
            ctrl: false,
            alt: false,
        }));
        // The line discipline echoes it, and cat prints it again.
        let screen = until(&heard, "hi\nhi").unwrap();
        assert!(screen.starts_with("hi\nhi"), "{screen:?}");
        drop(handle);
    }

    #[test]
    fn the_terminal_follows_the_size_of_the_view() {
        let (handle, heard, _thread) = start("while :; do stty size; sleep 0.1; done", SMALL);
        until(&heard, "10 40").unwrap();
        handle.resize(Size {
            columns: 20,
            rows: 5,
        });
        until(&heard, "5 20").unwrap();
        drop(handle);
    }

    #[test]
    fn what_the_program_asks_the_terminal_is_answered() {
        // The cursor position, which Claude Code and others wait for.
        let script = "stty raw -echo; printf '\\033[6n'; r=$(dd bs=1 count=6 2>/dev/null); \
                      stty sane; echo \"GOT:$r\" | cat -v; sleep 30";
        let (handle, heard, _thread) = start(script, SMALL);
        let screen = until(&heard, "GOT:").unwrap();
        assert!(screen.contains("GOT:^[[1;1R"), "{screen:?}");
        drop(handle);
    }

    #[test]
    fn the_program_gets_a_hangup_when_the_view_closes() {
        let marker = std::env::temp_dir().join(format!("volee-pty-{}", std::process::id()));
        let script = format!("echo $$ > {}; sleep 60", marker.display());
        let (handle, heard, thread) = start(&script, SMALL);
        // Something on screen means the program runs.
        let deadline = Instant::now() + Duration::from_secs(10);
        let pid = loop {
            if let Ok(text) = std::fs::read_to_string(&marker)
                && let Ok(pid) = text.trim().parse::<u32>()
            {
                break pid;
            }
            assert!(Instant::now() < deadline, "the program did not start");
            std::thread::sleep(Duration::from_millis(50));
        };
        drop(handle);
        thread.join().unwrap();
        drop(heard);
        let alive = || {
            std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .output()
                .is_ok_and(|out| out.status.success())
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        while alive() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_file(&marker);
        assert!(!alive(), "the program is still running");
    }

    #[test]
    fn a_program_that_ignores_the_hangup_is_killed_after_a_grace() {
        let marker =
            std::env::temp_dir().join(format!("volee-pty-stubborn-{}", std::process::id()));
        let script = format!(
            "trap '' HUP; echo $$ > {}; while :; do sleep 1; done",
            marker.display()
        );
        let (handle, _heard, thread) = start(&script, SMALL);
        let deadline = Instant::now() + Duration::from_secs(10);
        let pid = loop {
            if let Ok(text) = std::fs::read_to_string(&marker)
                && let Ok(pid) = text.trim().parse::<u32>()
            {
                break pid;
            }
            assert!(Instant::now() < deadline, "the program did not start");
            std::thread::sleep(Duration::from_millis(50));
        };
        drop(handle);
        // The view does not wait for the program.
        let closing = Instant::now();
        thread.join().unwrap();
        assert!(
            closing.elapsed() < Duration::from_secs(1),
            "the view waited"
        );
        let alive = || {
            std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .output()
                .is_ok_and(|out| out.status.success())
        };
        let deadline = Instant::now() + Duration::from_secs(15);
        while alive() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = std::fs::remove_file(&marker);
        assert!(!alive(), "the stubborn program is still running");
    }

    #[test]
    fn a_program_that_ends_says_so_after_its_last_screen() {
        let (_handle, heard, _thread) = start("printf bye", SMALL);
        let mut screens = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        let ended = loop {
            assert!(Instant::now() < deadline, "never ended: {screens:?}");
            match heard.recv_timeout(Duration::from_millis(200)) {
                Ok(Update::Frame(frame)) => screens.push(text(&frame)),
                Ok(Update::Gone(why)) => break why,
                _ => {}
            }
        };
        assert!(ended.starts_with("the program"), "{ended}");
        assert!(
            screens.last().is_some_and(|s| s.contains("bye")),
            "{screens:?}"
        );
    }

    #[test]
    fn a_program_that_cannot_start_is_said_not_hidden() {
        let (_handle, inbox) = crate::channel();
        let program = Program {
            argv: vec!["/nonexistent/volee-test".into()],
            cwd: std::env::temp_dir(),
            ..Program::default()
        };
        let mut said = Vec::new();
        crate::run_program(inbox, &program, SMALL, &mut |update| said.push(update));
        // `env` starts, then fails to find the program: it prints, then ends.
        assert!(
            said.iter().any(|u| matches!(u, Update::Gone(_))),
            "{said:?}"
        );
    }
}
