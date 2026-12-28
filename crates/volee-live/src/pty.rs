//! The third backend of the live view (ADR 0024): a terminal of our own.
//!
//! There is no pane to read here. volee starts a program on a pseudo-terminal
//! that the interface's process holds, **only while the view is open**: the
//! program is whatever the caller names (a program, its arguments, a
//! directory, an environment), the screen is the same emulator as the other
//! backends, and the terminal is exactly the size of the view. Closing the
//! view closes the master side of the terminal, and the program gets a hangup.
//!
//! The program may also be the viewer of a pane: the command of a multiplexer
//! that shows one of its panes in a terminal (ADR 0037). The pane has an agent,
//! then, and keys go to it only while it is in front ([`Watch`]).
//!
//! Nothing here knows Claude Code. A program that lives somewhere else, and
//! that the one started only attaches to, survives the hangup.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::Update;
use crate::presence::Watch;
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
    /// It gets what is typed at once, even in line mode: a tool the person
    /// uses. A conversation holds a text until its program reads it (ADR 0064),
    /// and says so.
    pub at_once: bool,
    /// What it is told when it asks for the colours of its terminal.
    pub colours: Colours,
}

/// The text and the ground a program is drawn with where it chooses none: many ask
/// (OSC 10 and 11), and choose their own after the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// Red, green and blue of the text.
    pub text: (u8, u8, u8),
    /// Red, green and blue of the ground.
    pub ground: (u8, u8, u8),
}

/// A dark terminal.
impl Default for Colours {
    fn default() -> Self {
        Self {
            text: (0xd0, 0xd0, 0xd0),
            ground: (0x1e, 0x1e, 0x2e),
        }
    }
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
/// How long a program may print nothing before its blank screen is said, and
/// may leave its terminal in line mode before it gets what was typed: some
/// programs wait for a key, and some read lines. Not sooner: one that starts
/// slowly is not ready to read, and its terminal would change what it gets.
const SILENT: Duration = Duration::from_secs(3);
/// How long after it left line mode a program may still ask for pastes to be
/// marked: many never do.
const SETTLED: Duration = Duration::from_millis(500);
/// The most a viewer has to pass on the last turns of the wheel before it is
/// hung up on, and how long without a word means that it did.
const LEAVING: Duration = Duration::from_millis(300);
const PASSED: Duration = Duration::from_millis(60);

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

/// What the program's environment gets on top of volee's own, of which `has`
/// tells the names.
fn environment(
    program: &Program,
    has: impl Fn(&str) -> bool,
) -> std::collections::HashMap<String, String> {
    let mut env: std::collections::HashMap<_, _> = program.env.iter().cloned().collect();
    for (name, value) in [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")] {
        env.entry(name.to_owned())
            .or_insert_with(|| value.to_owned());
    }
    // This terminal reads the target of a link: with it, volee can tell that
    // an address broken over two rows is one. Whoever set it chose already.
    if !has("FORCE_HYPERLINK") {
        env.entry("FORCE_HYPERLINK".to_owned())
            .or_insert_with(|| "1".to_owned());
    }
    env
}

#[cfg(unix)]
pub(crate) fn serve(
    program: &Program,
    size: Size,
    watch: Option<Watch<'_>>,
    receiver: &Receiver<Message>,
    emit: &mut dyn FnMut(Update),
) {
    if let Err(end) = unix::serve(program, size, watch, receiver, emit) {
        emit(end);
    }
}

#[cfg(not(unix))]
pub(crate) fn serve(
    _program: &Program,
    _size: Size,
    _watch: Option<Watch<'_>>,
    _receiver: &Receiver<Message>,
    emit: &mut dyn FnMut(Update),
) {
    emit(Update::Gone(
        "a terminal inside volee is not available on this system".to_owned(),
    ));
}

#[cfg(unix)]
mod unix {
    use std::collections::VecDeque;
    use std::io::{ErrorKind, Read, Write};

    use alacritty_terminal::Term;
    use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
    use alacritty_terminal::grid::{Dimensions, Scroll};
    use alacritty_terminal::term::{Config, TermMode};
    use alacritty_terminal::tty::{
        self, ChildEvent, EventedPty, EventedReadWrite, Options, Pty, Shell,
    };
    use alacritty_terminal::vte::ansi::{NamedColor, Processor, Rgb, StdSyncHandler};
    use rustix::termios::{LocalModes, tcgetattr};

    use super::Watch;
    use super::{
        BUSY, Colours, GAP, Instant, Message, Program, QUIET, Receiver, RecvTimeoutError, Size,
    };
    use super::{LEAVING, PASSED, SETTLED, SILENT, Sender, Update, command, environment, mpsc};
    use crate::Input;
    use crate::encode;
    use crate::place::{self, Wheel};
    use crate::presence;
    use crate::screen::{self, Cursor};
    use crate::worker::{CLOSING, FRESH_FOR_A_FRAME, FRESH_FOR_A_KEY};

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

    /// The colours a program asks for: `index` is one of the emulator's own palette,
    /// not the number of the question (OSC 10 is 256 there, and OSC 11 is 257). The
    /// sixteen of the terminal are not known, and a grey stands for them.
    fn colour(index: usize, told: Colours) -> Rgb {
        const TEXT: usize = NamedColor::Foreground as usize;
        const GROUND: usize = NamedColor::Background as usize;
        const CURSOR: usize = NamedColor::Cursor as usize;
        let (r, g, b) = match index {
            TEXT | CURSOR => told.text,
            GROUND => told.ground,
            _ => (0x80, 0x80, 0x80),
        };
        Rgb { r, g, b }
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
        let options = Options {
            shell: Some(Shell::new(first, words.collect())),
            working_directory: Some(program.cwd.clone()),
            drain_on_exit: false,
            env: environment(program, |name| std::env::var_os(name).is_some()),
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

    /// The agent of the pane that is viewed, if there is a pane.
    struct Guard<'a> {
        watch: Option<Watch<'a>>,
        /// When to make sure it is still there after a frame.
        confirm: Option<Instant>,
    }

    impl Guard<'_> {
        /// Before a frame is said: one said on an earlier look is confirmed.
        fn frame(&mut self, now: Instant) -> Result<(), &'static str> {
            if let Some(watch) = &mut self.watch
                && !watch.check(FRESH_FOR_A_FRAME)?
            {
                self.confirm = Some(now + FRESH_FOR_A_FRAME);
            }
            Ok(())
        }

        /// Before a key is passed on.
        fn key(&mut self) -> Result<(), &'static str> {
            self.watch
                .as_mut()
                .map_or(Ok(()), |watch| watch.check(FRESH_FOR_A_KEY).map(|_| ()))
        }

        /// Confirms the last frame, once its time has come.
        fn confirm(&mut self, now: Instant) -> Result<(), &'static str> {
            if self.confirm.is_none_or(|at| at > now) {
                return Ok(());
            }
            self.confirm = None;
            self.watch.as_mut().map_or(Ok(()), |watch| {
                watch.check(std::time::Duration::ZERO).map(|_| ())
            })
        }
    }

    fn gone(why: impl Into<String>) -> Update {
        Update::Gone(why.into())
    }

    fn left(why: &str) -> Update {
        Update::Left(why.to_owned())
    }

    /// What ends the view of a pane whose agent is not in front any more. A
    /// pane that was the agent's own command closes a moment after it, and its
    /// viewer ends with it: that is a pane that is gone, not one it left.
    fn settled(why: &'static str, pty: &mut Pty) -> Update {
        let until = Instant::now() + CLOSING;
        while why == presence::ENDED && Instant::now() < until {
            // What the viewer still prints would block it.
            let mut rest = [0u8; 4096];
            while matches!(pty.reader().read(&mut rest), Ok(n) if n > 0) {}
            if matches!(pty.next_child_event(), Some(ChildEvent::Exited(_))) {
                return gone("the pane closed");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        left(why)
    }

    const CLOSED: &str = "the program closed its terminal";

    /// Whether the program reads its terminal yet. Until it leaves line mode,
    /// `enter` would be another character, `ctrl+c` would kill it, and a paste
    /// would lose its marks.
    struct Ear {
        open: bool,
        /// Since when it is out of line mode.
        raw: Option<Instant>,
    }

    impl Ear {
        /// Looks again, until it reads once; `true` when that is now.
        fn opens(&mut self, pty: &Pty, mode: TermMode, started: Instant) -> bool {
            if self.open {
                return false;
            }
            let lines = |modes: LocalModes| modes.contains(LocalModes::ICANON);
            let raw = tcgetattr(pty.file()).is_ok_and(|now| !lines(now.local_modes));
            self.raw = if raw {
                self.raw.or_else(|| Some(Instant::now()))
            } else {
                None
            };
            let settled = self.raw.is_some_and(|since| {
                mode.contains(TermMode::BRACKETED_PASTE) || since.elapsed() >= SETTLED
            });
            self.open = settled || started.elapsed() >= SILENT;
            self.open
        }

        /// What goes to the program now, in the order it came. A move in the
        /// history is no text: it waits only behind one.
        fn next(&self, queue: &mut VecDeque<Input>) -> Option<Input> {
            let text = matches!(queue.front()?, Input::Key(_) | Input::Paste(_));
            if text && !self.open {
                return None;
            }
            queue.pop_front()
        }
    }

    /// The end of a view whose program was moved in its own history: it is left
    /// at its end, as it was found. A viewer has to pass the turns on to its
    /// pane, so it is given a moment before the hangup.
    fn leave<L: EventListener>(
        guard: &mut Guard<'_>,
        wheel: &mut Wheel,
        pty: &mut Pty,
        term: &mut Term<L>,
        parser: &mut Processor<StdSyncHandler>,
    ) {
        let turns = wheel.back();
        if turns == 0
            || !term.mode().intersects(TermMode::MOUSE_MODE)
            || guard.key().is_err()
            || write(pty, &turned(term, false, turns)).is_err()
        {
            return;
        }
        let mut buffer = [0u8; 4096];
        let until = Instant::now() + LEAVING;
        let mut answered: Option<Instant> = None;
        while Instant::now() < until && answered.is_none_or(|at| at.elapsed() < PASSED) {
            let (printed, over) = read_all(pty, term, parser, &mut buffer);
            if over.is_some() {
                return;
            }
            if printed {
                answered = Some(Instant::now());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    pub(super) fn serve(
        program: &Program,
        size: Size,
        watch: Option<Watch<'_>>,
        receiver: &Receiver<Message>,
        emit: &mut dyn FnMut(Update),
    ) -> Result<(), Update> {
        if program.argv.is_empty() || size.columns == 0 || size.rows == 0 {
            return Err(gone("there is nothing to run"));
        }
        // Nothing of a pane is read before the agent is seen in it.
        let mut guard = Guard {
            watch,
            confirm: None,
        };
        guard.frame(Instant::now()).map_err(left)?;
        let mut pty = Held(Some(spawn(program, size).map_err(gone)?));

        let (questions, asked) = mpsc::channel();
        let grid = screen::Size(usize::from(size.columns), usize::from(size.rows));
        let mut term = Term::new(config(size), &grid, Questions(questions));
        let mut wheel = Wheel::default();
        let mut parser: Processor<StdSyncHandler> = Processor::new();

        let mut shown: Option<crate::Frame> = None;
        let mut dirty = false;
        let mut wrote = false;
        let mut ear = Ear {
            open: program.at_once,
            raw: None,
        };
        let mut queue: VecDeque<Input> = VecDeque::new();
        let mut next_frame = Instant::now();
        let started = Instant::now();
        let mut last_output = started;
        let mut buffer = vec![0u8; 64 * 1024];
        let mut ended: Option<String> = None;
        loop {
            let (printed, over) = read_all(&mut pty, &mut term, &mut parser, &mut buffer);
            if printed {
                (dirty, wrote) = (true, true);
                last_output = Instant::now();
            }
            dirty |= ear.opens(&pty, *term.mode(), started);
            dirty |= shown.is_none() && started.elapsed() >= SILENT;
            // Nothing is said of a program that printed nothing: it is still
            // being reached, whatever the size of its view does.
            let there = wrote || started.elapsed() >= SILENT;
            ended = ended.or(over);
            answer(&asked, program.colours, &term, &mut pty).map_err(gone)?;
            if let Some(ChildEvent::Exited(status)) = pty.next_child_event() {
                // What it printed last is read once more, then it is over.
                if ended.is_none() {
                    ended = Some(over_with(status));
                    continue;
                }
            }
            let now = Instant::now();
            if ended.is_none()
                && let Err(why) = guard.confirm(now)
            {
                return Err(settled(why, &mut pty));
            }
            while ended.is_none()
                && let Some(input) = ear.next(&mut queue)
            {
                if let Err(why) = guard.key() {
                    return Err(settled(why, &mut pty));
                }
                let bytes = typed(&input, &mut term, &mut wheel, &mut dirty);
                write(&mut pty, &bytes).map_err(gone)?;
            }
            let due = if ended.is_some() {
                wrote
            } else {
                dirty && there && next_frame <= now
            };
            if due {
                dirty = false;
                next_frame = now + GAP;
                if term.mode().intersects(TermMode::MOUSE_MODE) {
                    // The program moves in its own history from now on.
                    term.scroll_display(Scroll::Bottom);
                }
                let mut frame = screen::frame_of(&term, cursor_of(&term));
                frame.waits = !ear.open;
                if shown.as_ref() != Some(&frame) {
                    if ended.is_none()
                        && let Err(why) = guard.frame(now)
                    {
                        return Err(settled(why, &mut pty));
                    }
                    emit(Update::Frame(Box::new(frame.clone())));
                    shown = Some(frame);
                }
            }
            if let Some(why) = ended {
                emit(Update::Gone(why));
                return Ok(());
            }
            let next = (dirty && there).then(|| next_frame.saturating_duration_since(now));
            match receiver.recv_timeout(pause(next, last_output)) {
                Ok(Message::Input(input)) => queue.push_back(input),
                Ok(Message::Resize(size)) => {
                    dirty |= resized(&mut term, &mut pty, size);
                }
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => {
                    leave(&mut guard, &mut wheel, &mut pty, &mut term, &mut parser);
                    return Ok(());
                }
                Ok(Message::Changed | Message::Lost(_)) | Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// How long to wait for a message, `next` being when a frame is due.
    fn pause(next: Option<std::time::Duration>, last_output: Instant) -> std::time::Duration {
        match next {
            Some(next) => next.min(BUSY),
            None if last_output.elapsed() < std::time::Duration::from_secs(1) => BUSY,
            None => QUIET,
        }
    }

    fn over_with(status: Option<std::process::ExitStatus>) -> String {
        status.map_or_else(
            || "the program ended".to_owned(),
            |status| format!("the program ended ({status})"),
        )
    }

    /// What the terminal is asked: the answers go back to the program.
    fn answer<L: EventListener>(
        asked: &Receiver<Event>,
        told: Colours,
        term: &Term<L>,
        pty: &mut Pty,
    ) -> Result<(), String> {
        for event in asked.try_iter() {
            let answer = match event {
                Event::PtyWrite(text) => text,
                Event::ColorRequest(index, format) => format(colour(index, told)),
                Event::TextAreaSizeRequest(format) => format(window(size_now(term))),
                _ => continue,
            };
            write(pty, answer.as_bytes())?;
        }
        Ok(())
    }

    fn config(size: Size) -> Config {
        Config {
            scrolling_history: place::kept(size.columns),
            kitty_keyboard: true,
            ..Config::default()
        }
    }

    /// Turns of the wheel over the conversation, as the program reads them.
    fn turned<L: EventListener>(term: &Term<L>, up: bool, turns: u32) -> Vec<u8> {
        let size = size_now(term);
        let (column, row) = Wheel::cell(size.columns, size.rows);
        let turn = encode::bytes(&Input::Wheel { up, column, row }, *term.mode());
        turn.repeat(usize::try_from(turns).unwrap_or(0))
    }

    /// What the program gets for `input`. A move in the history kept here is
    /// not for it, and marks the screen `dirty`.
    fn typed<L: EventListener>(
        input: &Input,
        term: &mut Term<L>,
        wheel: &mut Wheel,
        dirty: &mut bool,
    ) -> Vec<u8> {
        let mode = *term.mode();
        let reads_the_mouse = mode.intersects(TermMode::MOUSE_MODE);
        match input {
            Input::Scroll { up, lines } if reads_the_mouse => {
                let turns = wheel.turns(*up, *lines);
                turned(term, *up, turns)
            }
            Input::Scroll { up, lines } => {
                let lines = i32::from(*lines);
                term.scroll_display(Scroll::Delta(if *up { lines } else { -lines }));
                *dirty = true;
                Vec::new()
            }
            Input::Follow if reads_the_mouse => {
                let turns = wheel.back();
                turned(term, false, turns)
            }
            Input::Follow | Input::Key(_) | Input::Paste(_) => {
                if term.grid().display_offset() > 0 {
                    term.scroll_display(Scroll::Bottom);
                    *dirty = true;
                }
                encode::bytes(input, mode)
            }
            Input::Wheel { up, .. } => {
                if reads_the_mouse {
                    wheel.turned(*up, 1);
                }
                encode::bytes(input, mode)
            }
        }
    }

    /// Gives the program's terminal the size of the view.
    fn resized<L: EventListener>(term: &mut Term<L>, pty: &mut Pty, size: Size) -> bool {
        if size.columns == 0 || size.rows == 0 {
            return false;
        }
        // The bound first: a wider terminal keeps fewer rows.
        term.set_options(config(size));
        term.resize(screen::Size(
            usize::from(size.columns),
            usize::from(size.rows),
        ));
        pty.on_resize(window(size));
        true
    }

    fn size_now<L: EventListener>(term: &Term<L>) -> Size {
        Size {
            columns: u16::try_from(term.columns()).unwrap_or(u16::MAX),
            rows: u16::try_from(term.screen_lines()).unwrap_or(u16::MAX),
        }
    }

    fn cursor_of<L: EventListener>(term: &Term<L>) -> Cursor {
        if term.mode().contains(TermMode::SHOW_CURSOR) {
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
        run(sh(script), size)
    }

    fn sh(script: &str) -> Program {
        Program {
            argv: vec!["/bin/sh".into(), "-c".into(), script.into()],
            cwd: std::env::temp_dir(),
            ..Program::default()
        }
    }

    fn run(program: Program, size: Size) -> (Handle, Rx<Update>, std::thread::JoinHandle<()>) {
        let (handle, inbox) = crate::channel();
        let (said, heard) = mpsc::channel();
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

    /// Asks for the text and the ground (OSC 10 and 11), and shows the two answers.
    const ASKS_ITS_COLOURS: &str = "stty raw -echo; printf '\\033]10;?\\007\\033]11;?\\007'; \
        r=$(dd bs=1 count=48 2>/dev/null); stty sane; echo \"GOT:$r\" | cat -v; sleep 30";

    #[test]
    fn a_program_is_told_the_colours_it_is_drawn_with() {
        let wide = Size {
            columns: 80,
            rows: 4,
        };
        let light = Colours {
            text: (0x4c, 0x4f, 0x69),
            ground: (0xef, 0xf1, 0xf5),
        };
        for (colours, text, ground) in [
            (Colours::default(), "d0d0/d0d0/d0d0", "1e1e/1e1e/2e2e"),
            (light, "4c4c/4f4f/6969", "efef/f1f1/f5f5"),
        ] {
            let program = Program {
                colours,
                ..sh(ASKS_ITS_COLOURS)
            };
            let (handle, heard, _thread) = run(program, wide);
            let screen = until(&heard, "GOT:").unwrap();
            let told = format!("GOT:^[]10;rgb:{text}^G^[]11;rgb:{ground}^G");
            assert!(screen.contains(&told), "{screen:?}");
            drop(handle);
        }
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

    /// An agent that is in front of `ttys001`, until it is told otherwise.
    struct Agent(std::sync::atomic::AtomicBool);

    impl crate::presence::Processes for Agent {
        fn agent(&self) -> Option<crate::presence::Process> {
            let front = self.0.load(std::sync::atomic::Ordering::SeqCst);
            Some(crate::presence::Process {
                group: 1,
                foreground: if front { 1 } else { 2 },
                tty: "ttys001".into(),
            })
        }
        fn tty_of(&self, _: u32) -> Option<String> {
            None
        }
    }

    #[test]
    fn a_viewer_takes_no_key_once_the_agent_is_not_in_front() {
        let agent = Agent(std::sync::atomic::AtomicBool::new(true));
        let (handle, crate::Inbox { receiver, .. }) = crate::channel();
        let (said, heard) = mpsc::channel();
        let program = Program {
            argv: vec!["/bin/cat".into()],
            cwd: std::env::temp_dir(),
            ..Program::default()
        };
        let press = |c| {
            handle.send(Input::Key(Key {
                code: Code::Char(c),
                shift: false,
                ctrl: false,
                alt: false,
            }));
        };
        std::thread::scope(|scope| {
            let (agent, program) = (&agent, &program);
            scope.spawn(move || {
                let watch = Watch::new(agent, "/dev/ttys001".into());
                serve(program, SMALL, Some(watch), &receiver, &mut |update| {
                    let _ = said.send(update);
                });
            });
            press('a');
            until(&heard, "a").unwrap();
            agent.0.store(false, std::sync::atomic::Ordering::SeqCst);
            // Past the time an earlier look is trusted for.
            std::thread::sleep(Duration::from_millis(150));
            press('b');
            let end = until(&heard, "b").unwrap_err();
            assert!(end.starts_with("Left("), "{end}");
            assert!(!end.contains("ab"), "{end}");
        });
    }

    /// Waits for a frame that `wanted` accepts.
    fn frame_where(heard: &Rx<Update>, wanted: impl Fn(&crate::Frame) -> bool) -> crate::Frame {
        let mut last = None;
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if let Ok(Update::Frame(frame)) = heard.recv_timeout(Duration::from_millis(200)) {
                if wanted(&frame) {
                    return *frame;
                }
                last = Some((text(&frame), frame.history));
            }
        }
        panic!("never seen; the last one: {last:?}");
    }

    /// The screen once `seq 1 30` is whole on it. The last row is the empty one
    /// the cursor is on: Linux writes a line and its end apart.
    fn all_thirty(heard: &Rx<Update>) -> crate::Frame {
        let whole = crate::History::Kept {
            above: 21,
            below: 0,
        };
        frame_where(heard, |f| f.history == whole)
    }

    fn scroll(up: bool, lines: u16) -> Input {
        Input::Scroll { up, lines }
    }

    fn typed(handle: &Handle, text: &str) {
        for c in text.chars() {
            handle.send(Input::Key(Key {
                code: if c == '\n' {
                    Code::Enter
                } else {
                    Code::Char(c)
                },
                shift: false,
                ctrl: false,
                alt: false,
            }));
        }
    }

    #[test]
    fn the_history_is_read_without_the_program_and_stays_under_the_eyes() {
        // 30 lines, then one more for each line typed.
        let script = "stty -echo; seq 1 30; while read l; do echo \"got $l\"; done";
        let (handle, heard, _thread) = start(script, SMALL);
        let end = all_thirty(&heard);
        assert!(text(&end).contains("30"), "{}", text(&end));
        handle.send(scroll(true, 5));
        let up = frame_where(&heard, |f| text(f).starts_with("17\n"));
        assert_eq!(
            up.history,
            crate::History::Kept {
                above: 16,
                below: 5
            }
        );
        assert_eq!(up.cursor, None);
        // Past the top, then one line down: nothing is owed.
        handle.send(scroll(true, 100));
        handle.send(scroll(false, 1));
        frame_where(&heard, |f| text(f).starts_with("2\n"));
        // A key goes back to the end, and reaches the program whole.
        typed(&handle, "abc\n");
        let end = frame_where(&heard, |f| text(f).contains("got abc"));
        assert!(matches!(end.history, crate::History::Kept { below: 0, .. }));
        drop(handle);
    }

    #[test]
    fn new_output_does_not_move_what_is_read() {
        let script = "seq 1 30; sleep 2; seq 31 40; sleep 30";
        let (handle, heard, _thread) = start(script, SMALL);
        all_thirty(&heard);
        handle.send(scroll(true, 5));
        frame_where(&heard, |f| text(f).starts_with("17\n"));
        let later = frame_where(&heard, |f| {
            matches!(f.history, crate::History::Kept { below: 15, .. })
        });
        assert!(text(&later).starts_with("17\n"), "{}", text(&later));
        handle.send(Input::Follow);
        frame_where(&heard, |f| text(f).contains("40"));
        drop(handle);
    }

    #[test]
    fn a_program_that_reads_the_mouse_gets_turns_of_the_wheel_and_no_key() {
        // Button tracking with SGR reports, and what comes in shown as is.
        let script = "stty raw -echo; printf '\\033[?1000h\\033[?1006h'; cat -v";
        let (handle, heard, _thread) = start(script, SMALL);
        frame_where(&heard, |f| f.history == crate::History::Program);
        handle.send(scroll(true, 4));
        frame_where(&heard, |f| {
            text(f).starts_with("^[[<64;21;4M^[[<64;21;4M") && !text(f).contains("<65")
        });
        // Back down before the first key, in this order.
        handle.send(Input::Follow);
        typed(&handle, "x");
        let end = frame_where(&heard, |f| text(f).trim_end().ends_with('x'));
        assert!(text(&end).contains("<65;21;4M"), "{}", text(&end));
        drop(handle);
    }

    #[test]
    fn a_program_that_draws_the_whole_screen_has_no_history_to_show() {
        let script = "seq 1 30; printf '\\033[?1049hfull'; sleep 30";
        let (handle, heard, _thread) = start(script, SMALL);
        let frame = frame_where(&heard, |f| text(f).contains("full"));
        assert!(matches!(frame.history, crate::History::None(_)));
        handle.send(scroll(true, 5));
        assert!(heard.recv_timeout(Duration::from_millis(300)).is_err());
        drop(handle);
    }

    #[test]
    fn a_program_that_waits_for_a_key_before_it_prints_has_a_blank_screen() {
        let (handle, heard, _thread) = start("read -r x; echo GOT:$x; sleep 30", SMALL);
        let first = heard.recv_timeout(Duration::from_secs(10)).unwrap();
        let Update::Frame(frame) = first else {
            panic!("{first:?}")
        };
        assert!(text(&frame).trim().is_empty(), "{frame:?}");
        for code in [Code::Char('o'), Code::Char('k'), Code::Enter] {
            handle.send(Input::Key(Key {
                code,
                shift: false,
                ctrl: false,
                alt: false,
            }));
        }
        until(&heard, "GOT:ok").unwrap();
        drop(handle);
    }

    #[test]
    fn a_program_that_printed_nothing_has_no_screen_whatever_its_size() {
        let wider = |columns| Size { columns, rows: 10 };
        let (handle, heard, _thread) = start("sleep 2; echo hi; sleep 30", SMALL);
        for columns in [50, 60] {
            handle.resize(wider(columns));
            let said = heard.recv_timeout(Duration::from_millis(250));
            assert!(said.is_err(), "{said:?}");
        }
        until(&heard, "hi").unwrap();
        drop(handle);
        // Nor when it ends.
        let (handle, heard, _thread) = start("sleep 0.3; exit 1", SMALL);
        handle.resize(wider(50));
        let first = heard.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(first, Update::Gone(_)), "{first:?}");
    }

    #[test]
    fn what_is_typed_waits_until_the_program_reads_its_terminal() {
        // Its first word comes before it left line mode, as many programs do.
        let script = "printf 'hello '; sleep 0.5; stty raw -echo; printf '\\033[?2004h'; cat -v";
        let (handle, heard, _thread) = start(script, SMALL);
        typed(&handle, "a\n");
        handle.send(Input::Paste("b".into()));
        typed(&handle, "c");
        let first = frame_where(&heard, |f| text(f).contains("hello"));
        assert!(first.waits, "{first:?}");
        let end = frame_where(&heard, |f| text(f).contains('c'));
        assert_eq!(text(&end).trim_end(), "hello a^M^[[200~b^[[201~c");
        assert!(!end.waits);
        drop(handle);
        // One that reads lines gets them all the same, later.
        let (handle, heard, _thread) = start("read -r x; echo \"got $x\"; sleep 30", SMALL);
        typed(&handle, "it\n");
        until(&heard, "got it").unwrap();
        drop(handle);
    }

    #[test]
    fn a_resize_while_a_text_waits_changes_the_size_and_not_the_text() {
        let script = "sleep 0.7; stty raw -echo; printf '\\033[?2004h'; stty size; cat -v";
        let (handle, heard, _thread) = start(script, SMALL);
        typed(&handle, "a");
        handle.resize(Size {
            columns: 30,
            rows: 8,
        });
        typed(&handle, "b");
        let end = frame_where(&heard, |f| text(f).contains("ab"));
        assert!(text(&end).starts_with("8 30\n"), "{}", text(&end));
        assert_eq!((end.columns, end.rows), (30, 8));
        drop(handle);
    }

    #[test]
    fn a_tool_gets_its_keys_at_once_in_line_mode_too() {
        let tool = |script| Program {
            at_once: true,
            ..sh(script)
        };
        let started = Instant::now();
        let (handle, heard, _thread) = run(tool("read -r x; echo \"got $x\"; sleep 30"), SMALL);
        typed(&handle, "it\n");
        until(&heard, "got it").unwrap();
        assert!(started.elapsed() < SILENT, "{:?}", started.elapsed());
        // `ctrl+c` ends one that reads nothing.
        let started = Instant::now();
        let (handle, heard, _thread) = run(tool("echo busy; sleep 30"), SMALL);
        assert!(!frame_where(&heard, |f| text(f).contains("busy")).waits);
        handle.send(Input::Key(Key {
            code: Code::Char('c'),
            shift: false,
            ctrl: true,
            alt: false,
        }));
        let end = until(&heard, "never").unwrap_err();
        assert!(end.starts_with("Gone("), "{end}");
        assert!(started.elapsed() < SILENT, "{:?}", started.elapsed());
    }

    #[test]
    fn a_program_that_fails_at_once_says_that_it_read_nothing() {
        let (handle, heard, _thread) = start("echo no such session; exit 1", SMALL);
        typed(&handle, "yes\n");
        let mut screens = Vec::new();
        while let Ok(update) = heard.recv_timeout(Duration::from_secs(10)) {
            match update {
                Update::Frame(frame) => screens.push(frame),
                Update::Gone(_) => break,
                other => panic!("{other:?}"),
            }
        }
        assert!(screens.iter().all(|f| f.waits), "{screens:?}");
        assert!(
            screens
                .last()
                .is_some_and(|f| text(f).contains("no such session"))
        );
    }

    #[test]
    fn a_program_moved_in_its_history_is_left_at_its_end() {
        let marker = std::env::temp_dir().join(format!("volee-pty-wheel-{}", std::process::id()));
        // It says nothing back: what it read is in the file.
        let script = format!(
            "stty raw -echo; printf '\\033[?1000h\\033[?1006h'; cat > {}",
            marker.display()
        );
        let (handle, heard, thread) = start(&script, SMALL);
        frame_where(&heard, |f| f.history == crate::History::Program);
        handle.send(scroll(true, 6));
        // `cat` may start later than the screen: it has read once before the end.
        let first = "\u{1b}[<64;21;4M";
        let read = || std::fs::read_to_string(&marker).unwrap_or_default();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !read().starts_with(first) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(handle);
        thread.join().unwrap();
        let read = read();
        let _ = std::fs::remove_file(&marker);
        assert!(read.starts_with(first), "{read:?}");
        assert!(read.matches("[<65;").count() >= 2, "{read:?}");
    }

    #[test]
    fn the_targets_of_links_are_asked_for_unless_somebody_chose() {
        let mut program = Program::default();
        let of = |program: &Program, has: bool| {
            environment(program, |name| has && name == "FORCE_HYPERLINK").remove("FORCE_HYPERLINK")
        };
        assert_eq!(of(&program, false).as_deref(), Some("1"));
        // The person has a value: the program inherits it.
        assert_eq!(of(&program, true), None);
        program.env = vec![("FORCE_HYPERLINK".into(), "0".into())];
        assert_eq!(of(&program, false).as_deref(), Some("0"));
        assert_eq!(of(&program, true).as_deref(), Some("0"));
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
