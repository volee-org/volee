//! tmux, over one control-mode client (`tmux -C`) that ignores its own size:
//! `%output` says that the pane changed, `capture-pane` reads it and
//! `send-keys -H` types into it. Verified against tmux 3.8.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use volee_mux::exec;

use crate::place::{Place, Wheel, kept};
use crate::presence::Processes;
use crate::rex::wheel;
use crate::screen::{self, Cursor, Frame, History, Page};
use crate::worker::{Backend, Fault, Message};
use crate::{Code, Input, Key};

const TIMEOUT: Duration = Duration::from_secs(3);
/// The paste buffer volee fills and empties.
const BUFFER: &str = "volee-live";

/// The answer to one command.
type Reply = Result<Vec<u8>, String>;

struct Tmux {
    program: PathBuf,
    socket: String,
    screen: Screen,
    control: Control,
}

/// The control-mode client.
struct Control {
    child: Child,
    commands: Option<ChildStdin>,
    replies: Receiver<Reply>,
}

fn command(program: &Path, socket: &str) -> Command {
    let mut command = Command::new(program);
    // Without these, tmux refuses to attach "inside" another one.
    command.env_remove("TMUX").env_remove("TMUX_PANE").arg("-u");
    if !socket.is_empty() {
        command.args(["-S", socket]);
    }
    command
}

pub(crate) fn connect(
    program: &Path,
    socket: &str,
    pane: &volee_mux::Pane,
    changes: Sender<Message>,
) -> Result<Box<dyn Backend>, Fault> {
    let unreachable = |why: String| Fault::Unreachable(format!("tmux does not answer: {why}"));
    let mut ask = command(program, socket);
    ask.args(["display-message", "-p", "-t", &pane.id, "#{session_id}"]);
    let session = exec::run(ask, "", TIMEOUT).map_err(unreachable)?;
    let session = session.trim();
    if !session.starts_with('$') {
        return Err(Fault::Gone(format!("tmux has no pane {}.", pane.id)));
    }
    // The session, not the pane: attaching to a pane would select it.
    let mut attach = command(program, socket);
    attach
        .args(["-C", "attach-session", "-f", "ignore-size", "-t", session])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = attach.spawn().map_err(|e| unreachable(e.to_string()))?;
    let (commands, output) = (child.stdin.take(), child.stdout.take());
    let (answered, replies) = mpsc::channel();
    if let Some(output) = output {
        let pane = pane.id.clone();
        thread::spawn(move || listen(output, &pane, &answered, &changes));
    }
    Ok(Box::new(Tmux {
        program: program.to_owned(),
        socket: socket.to_owned(),
        screen: Screen::new(pane.id.clone()),
        control: Control {
            child,
            commands,
            replies,
        },
    }))
}

/// What one line of control mode is about.
#[derive(Debug, PartialEq)]
enum Line<'a> {
    /// The start of a reply; whether it answers a command of this client.
    Begin {
        number: &'a str,
        ours: bool,
    },
    /// The pane wrote something.
    Output,
    /// Something changed around the pane: it may be resized, or gone.
    Changed,
    /// tmux ends the connection.
    Exit,
    Other,
}

fn classify<'a>(line: &'a str, pane: &str) -> Line<'a> {
    let mut words = line.split(' ');
    match words.next().unwrap_or_default() {
        "%begin" => {
            let number = words.nth(1).unwrap_or_default();
            Line::Begin {
                number,
                ours: words.next() == Some("1"),
            }
        }
        "%output" if words.next() == Some(pane) => Line::Output,
        "%window-close"
        | "%unlinked-window-close"
        | "%layout-change"
        | "%session-changed"
        | "%window-pane-changed" => Line::Changed,
        "%exit" => Line::Exit,
        _ => Line::Other,
    }
}

/// Whether `line` ends the reply `number`, and whether it failed.
fn end_of(line: &str, number: &str) -> Option<bool> {
    let mut words = line.split(' ');
    let failed = match words.next()? {
        "%end" => false,
        "%error" => true,
        _ => return None,
    };
    (words.nth(1) == Some(number)).then_some(failed)
}

fn listen(output: ChildStdout, pane: &str, answered: &Sender<Reply>, changes: &Sender<Message>) {
    let mut output = BufReader::new(output);
    let mut line = Vec::new();
    // The reply being read: its number, whether it is ours, its lines.
    let mut reply: Option<(String, bool, Vec<u8>)> = None;
    loop {
        line.clear();
        match output.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        let text = String::from_utf8_lossy(&line);
        if let Some((number, ours, body)) = &mut reply {
            // Inside a reply every line is content, `%` included, until its
            // own end.
            let Some(failed) = end_of(&text, number) else {
                body.extend_from_slice(&line);
                body.push(b'\n');
                continue;
            };
            if *ours {
                let body = std::mem::take(body);
                let _ = answered.send(if failed {
                    Err(String::from_utf8_lossy(&body).trim().to_owned())
                } else {
                    Ok(body)
                });
            }
            reply = None;
            continue;
        }
        match classify(&text, pane) {
            Line::Begin { number, ours } => reply = Some((number.to_owned(), ours, Vec::new())),
            Line::Output | Line::Changed => {
                if changes.send(Message::Changed).is_err() {
                    break;
                }
            }
            Line::Exit => {
                let gone = Fault::Gone("tmux closed the pane's session.".to_owned());
                let _ = changes.send(Message::Lost(gone));
                break;
            }
            Line::Other => {}
        }
    }
    let lost = Fault::Unreachable("The connection to tmux ended.".to_owned());
    let _ = changes.send(Message::Lost(lost));
}

impl Drop for Control {
    fn drop(&mut self) {
        // With no more commands, the control client detaches and ends.
        drop(self.commands.take());
        for _ in 0..50 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What tmux is asked, and answers: the control-mode client, or a fake in
/// tests.
trait Ask {
    /// Sends one command and waits for its reply.
    fn ask(&mut self, line: &str) -> Result<Vec<u8>, Fault>;
}

impl Ask for Control {
    fn ask(&mut self, line: &str) -> Result<Vec<u8>, Fault> {
        let ended = || Fault::Unreachable("The connection to tmux ended.".to_owned());
        let commands = self.commands.as_mut().ok_or_else(ended)?;
        writeln!(commands, "{line}")
            .and_then(|()| commands.flush())
            .map_err(|_| ended())?;
        match self.replies.recv_timeout(TIMEOUT) {
            Ok(Ok(body)) => Ok(body),
            Ok(Err(why)) => Err(Fault::Gone(format!("tmux: {why}"))),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Fault::Unreachable(
                "tmux did not answer within 3 s.".to_owned(),
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(ended()),
        }
    }
}

/// Whether the row is written up to its last column, by anything but a rule.
fn full(frame: &Frame, row: u16) -> bool {
    frame
        .row(row)
        .last()
        .is_some_and(|cell| !matches!(cell.text.as_str(), " " | "─" | "━" | "│" | "┃"))
}

/// The rows that go on under themselves, told from the pane's text with its
/// wrapped lines joined (`capture-pane -J`).
fn wrapped(frame: &Frame, joined: &str) -> Vec<u16> {
    let mut wrapped = Vec::new();
    let mut row = 0;
    for line in joined.lines() {
        let mut rest = line;
        while row < frame.rows {
            let shown: String = frame.row(row).iter().map(|c| c.text.as_str()).collect();
            row += 1;
            match rest.strip_prefix(shown.as_str()) {
                Some(more) if !more.is_empty() && row < frame.rows => {
                    wrapped.push(row - 1);
                    rest = more;
                }
                _ => break,
            }
        }
    }
    wrapped
}

/// What a view reads of a pane and types into it. It never enters copy mode,
/// which would change the pane for whoever looks at it in tmux.
struct Screen {
    pane: String,
    mouse: bool,
    size: (u16, u16),
    place: Place,
    wheel: Wheel,
}

/// What tmux says of a pane.
struct About {
    columns: u16,
    rows: u16,
    cursor: Option<(u16, u16)>,
    /// The program reads the wheel, in the encoding volee writes.
    mouse: bool,
    /// It draws the alternate screen: the history is not its own.
    whole_screen: bool,
    /// The rows of history.
    above: usize,
}

impl Screen {
    fn new(pane: String) -> Self {
        Self {
            pane,
            mouse: false,
            size: (0, 0),
            place: Place::default(),
            wheel: Wheel::default(),
        }
    }

    fn about(&self, tmux: &mut dyn Ask) -> Result<About, Fault> {
        let line = format!(
            "display-message -p -t {} \"#{{pane_width}} #{{pane_height}} #{{cursor_x}} #{{cursor_y}} \
             #{{cursor_flag}} #{{mouse_any_flag}} #{{mouse_sgr_flag}} #{{alternate_on}} \
             #{{history_size}}\"",
            self.pane
        );
        let about = String::from_utf8_lossy(&tmux.ask(&line)?).into_owned();
        let numbers: Vec<u32> = about
            .split_whitespace()
            .filter_map(|word| word.parse().ok())
            .collect();
        let &[columns, rows, x, y, shown, any, sgr, alternate, above] = numbers.as_slice() else {
            return Err(Fault::Gone(format!("tmux has no pane {}.", self.pane)));
        };
        let short = |n: u32| u16::try_from(n).unwrap_or(u16::MAX);
        Ok(About {
            columns: short(columns),
            rows: short(rows),
            cursor: (shown == 1).then(|| (short(x), short(y))),
            mouse: any == 1 && sgr == 1,
            whole_screen: alternate == 1,
            above: usize::try_from(above).unwrap_or(0),
        })
    }

    /// The rows of the pane from `top` above its screen down to `bottom` above
    /// its end.
    fn capture(
        &self,
        tmux: &mut dyn Ask,
        about: &About,
        top: usize,
        bottom: usize,
    ) -> Result<Page, Fault> {
        let capture = tmux.ask(&format!(
            "capture-pane -p -e -N{} -t {}",
            region(about, top, bottom),
            self.pane
        ))?;
        let mut bytes = Vec::with_capacity(capture.len() + usize::from(about.rows));
        let body = capture.strip_suffix(b"\n").unwrap_or(&capture);
        for (row, line) in body.split(|b| *b == b'\n').enumerate() {
            if row > 0 {
                bytes.extend_from_slice(b"\r\n");
            }
            bytes.extend_from_slice(line);
        }
        Ok(Page::new(&bytes, about.columns, about.rows, top - bottom))
    }

    /// The rows the view is on, and how many rows above the end that is.
    fn settle(&mut self, tmux: &mut dyn Ask, about: &About) -> Result<(Frame, usize), Fault> {
        let above = about.above;
        if self.place.at_the_end() {
            self.place.follow();
            let mut page = self.capture(tmux, about, 0, 0)?;
            return Ok((page.frame(0, Cursor::Hidden), 0));
        }
        // Both where the view was and where it goes, in one look.
        let guess = self.place.guess(above);
        let mut offset = self.place.target(guess, above);
        let (top, bottom) = (guess.max(offset), guess.min(offset));
        let mut page = self.capture(tmux, about, top, bottom)?;
        let first = above - top;
        let same = |n: usize, row: &[_]| n >= first && page.same(n - first, row);
        let mut below = bottom;
        if !self.place.is_at(guess, above, &same) {
            // The history lost rows at its top, or grew meanwhile: what was
            // read is looked for in all of it.
            page = self.capture(tmux, about, above.min(kept(about.columns)), 0)?;
            let all = page.above();
            let found = self.place.find(all, &|n, row| page.same(n, row));
            offset = self.place.target(found, all);
            below = 0;
        }
        let frame = page.frame(offset - below, Cursor::Hidden);
        self.place
            .shown(offset, above, (0..frame.rows).map(|row| frame.row(row)));
        Ok((frame, offset))
    }

    fn read(&mut self, tmux: &mut dyn Ask) -> Result<Frame, Fault> {
        let about = self.about(tmux)?;
        self.mouse = about.mouse;
        self.size = (about.columns, about.rows);
        if about.columns == 0 || about.rows == 0 {
            return Ok(Frame::default());
        }
        if about.mouse || about.whole_screen {
            self.place.follow();
        }
        let (mut frame, offset) = self.settle(tmux, &about)?;
        frame.mouse = about.mouse;
        frame.history = if about.mouse {
            History::Program
        } else if about.whole_screen {
            History::None(screen::WHOLE_SCREEN)
        } else {
            screen::kept(about.above.saturating_sub(offset), offset)
        };
        frame.cursor = about.cursor.and_then(|(x, y)| {
            let y = usize::from(y.min(about.rows - 1)) + offset;
            let y = u16::try_from(y).ok().filter(|y| *y < about.rows)?;
            Some((x.min(about.columns - 1), y))
        });
        // Asked only when a line may go on: a second look at the pane.
        if (0..frame.rows).any(|row| full(&frame, row)) {
            let joined = tmux.ask(&format!(
                "capture-pane -p -J{} -t {}",
                region(&about, offset, offset),
                self.pane
            ))?;
            frame.wrapped = wrapped(&frame, &String::from_utf8_lossy(&joined));
        }
        Ok(frame)
    }

    fn type_bytes(&self, tmux: &mut dyn Ask, bytes: &[u8]) -> Result<(), Fault> {
        // In chunks: a command line has a limit.
        for chunk in bytes.chunks(256) {
            let mut line = format!("send-keys -t {} -H", self.pane);
            for byte in chunk {
                let _ = write!(line, " {byte:02x}");
            }
            tmux.ask(&line)?;
        }
        Ok(())
    }

    /// Turns the wheel over the conversation.
    fn turn(&self, tmux: &mut dyn Ask, up: bool, turns: u32) -> Result<(), Fault> {
        let (column, row) = Wheel::cell(self.size.0, self.size.1);
        let turns = usize::try_from(turns).unwrap_or(0);
        self.type_bytes(tmux, wheel(up, column, row).repeat(turns).as_bytes())
    }

    /// Everything but a paste, which goes through a buffer.
    fn send(&mut self, tmux: &mut dyn Ask, input: &Input) -> Result<(), Fault> {
        match input {
            Input::Key(key) => {
                self.place.follow();
                match encode(*key) {
                    Encoded::Bytes(bytes) => self.type_bytes(tmux, &bytes),
                    Encoded::Name(name) => {
                        let line = format!("send-keys -t {} {name}", self.pane);
                        tmux.ask(&line).map(drop)
                    }
                }
            }
            Input::Paste(_) => {
                self.place.follow();
                let line = format!("paste-buffer -p -d -b {BUFFER} -t {}", self.pane);
                tmux.ask(&line).map(drop)
            }
            Input::Wheel { up, column, row } => {
                // Asked again, as for a move: see below.
                if !self.mouse || !self.about(tmux)?.mouse {
                    return Ok(());
                }
                self.wheel.turned(*up, 1);
                self.type_bytes(tmux, wheel(*up, *column, *row).as_bytes())
            }
            Input::Scroll { up, lines } => {
                // Asked again: a program that stopped reading the mouse since
                // would take the turns for keys.
                if self.mouse && self.about(tmux)?.mouse {
                    let turns = self.wheel.turns(*up, *lines);
                    return self.turn(tmux, *up, turns);
                }
                if !self.mouse {
                    self.place.scroll(*up, *lines);
                }
                Ok(())
            }
            Input::Follow => {
                self.place.follow();
                let turns = self.wheel.back();
                if turns > 0 && self.about(tmux)?.mouse {
                    return self.turn(tmux, false, turns);
                }
                Ok(())
            }
        }
    }
}

/// The options of `capture-pane` for the rows from `top` above the screen down
/// to `bottom` above its end; none for the screen itself.
fn region(about: &About, top: usize, bottom: usize) -> String {
    if top == 0 && bottom == 0 {
        return String::new();
    }
    let signed = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    format!(
        " -S {} -E {}",
        -signed(top),
        i64::from(about.rows) - 1 - signed(bottom)
    )
}

/// The terminal of the pane. tmux answers for a pane it no longer has too, with
/// nothing in place of what was asked: the pane is asked who it is as well.
fn tty(tmux: &mut dyn Ask, pane: &str) -> Result<Option<String>, Fault> {
    let line = format!("display-message -p -t {pane} \"#{{pane_id}} #{{pane_tty}}\"");
    let said = String::from_utf8_lossy(&tmux.ask(&line)?).into_owned();
    let mut words = said.split_whitespace();
    if words.next() != Some(pane) {
        return Err(Fault::Gone(format!("tmux has no pane {pane}.")));
    }
    Ok(words.next().map(str::to_owned))
}

impl Backend for Tmux {
    fn tty(&mut self, _: &dyn Processes) -> Result<Option<String>, Fault> {
        tty(&mut self.control, &self.screen.pane)
    }

    fn read(&mut self) -> Result<Frame, Fault> {
        self.screen.read(&mut self.control)
    }

    fn send(&mut self, input: &Input) -> Result<(), Fault> {
        if let Input::Paste(text) = input {
            let mut load = command(&self.program, &self.socket);
            load.args(["load-buffer", "-b", BUFFER, "-"]);
            exec::run(load, text, TIMEOUT)
                .map_err(|why| Fault::Unreachable(format!("tmux did not take the paste: {why}")))?;
        }
        self.screen.send(&mut self.control, input)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Encoded {
    /// Typed byte for byte.
    Bytes(Vec<u8>),
    /// A key tmux names, encoded for the pane by tmux.
    Name(String),
}

fn encode(key: Key) -> Encoded {
    // The number of a modifier set in `CSI code ; n u`.
    let number = 1 + u8::from(key.shift) + 2 * u8::from(key.alt) + 4 * u8::from(key.ctrl);
    let prefix = format!(
        "{}{}{}",
        if key.ctrl { "C-" } else { "" },
        if key.alt { "M-" } else { "" },
        if key.shift { "S-" } else { "" },
    );
    let named = |name: &str| Encoded::Name(format!("{prefix}{name}"));
    match key.code {
        Code::Char(c) if !key.ctrl && !key.alt => Encoded::Bytes(c.to_string().into_bytes()),
        // A character's own shift is already in the character.
        Code::Char(c) => {
            let name = match c {
                ' ' => "Space".to_owned(),
                c => c.to_ascii_lowercase().to_string(),
            };
            let key = format!("{}{name}", prefix.trim_end_matches("S-"));
            // Quoted, tmux reads `;`, `#` and the like as they are.
            let quote = if c == '\'' { '"' } else { '\'' };
            Encoded::Name(format!("{quote}{key}{quote}"))
        }
        // `send-keys S-Enter` submits unless the server's extended keys were
        // on before the program started: the bytes work either way.
        Code::Enter if number > 1 => Encoded::Bytes(format!("\x1b[13;{number}u").into_bytes()),
        Code::Enter => named("Enter"),
        Code::Esc => named("Escape"),
        Code::Backspace => named("BSpace"),
        Code::Tab if key.shift => Encoded::Name("BTab".to_owned()),
        Code::Tab => named("Tab"),
        Code::Up => named("Up"),
        Code::Down => named("Down"),
        Code::Left => named("Left"),
        Code::Right => named("Right"),
        Code::Home => named("Home"),
        Code::End => named("End"),
        Code::PageUp => named("PPage"),
        Code::PageDown => named("NPage"),
        Code::Delete => named("DC"),
        Code::Insert => named("IC"),
        Code::F(n) => named(&format!("F{n}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: Code, shift: bool, ctrl: bool) -> Key {
        Key {
            code,
            shift,
            ctrl,
            alt: false,
        }
    }

    /// A pane of 10 by 4 whose program printed `lines`.
    struct Printed {
        lines: Vec<String>,
        mouse: bool,
        alternate: bool,
        asked: Vec<String>,
    }

    impl Ask for Printed {
        fn ask(&mut self, line: &str) -> Result<Vec<u8>, Fault> {
            self.asked.push(line.to_owned());
            let above = self.lines.len() - 4;
            if line.starts_with("display-message") {
                let (mouse, alternate) = (u8::from(self.mouse), u8::from(self.alternate));
                let about = format!("10 4 2 3 1 {mouse} {mouse} {alternate} {above}\n");
                return Ok(about.into_bytes());
            }
            if !line.starts_with("capture-pane") {
                return Ok(Vec::new());
            }
            let words: Vec<&str> = line.split(' ').collect();
            let option = |name: &str, default: i64| {
                words
                    .iter()
                    .position(|w| *w == name)
                    .map_or(default, |at| words[at + 1].parse().expect("a number"))
            };
            let at = |n: i64| usize::try_from(n + i64::try_from(above).unwrap()).unwrap();
            let lines = &self.lines[at(option("-S", 0))..=at(option("-E", 3))];
            Ok(format!("{}\n", lines.join("\n")).into_bytes())
        }
    }

    #[test]
    fn a_pane_tmux_no_longer_has_is_gone_though_it_answers() {
        struct Says(&'static str);
        impl Ask for Says {
            fn ask(&mut self, _: &str) -> Result<Vec<u8>, Fault> {
                Ok(self.0.as_bytes().to_vec())
            }
        }
        let there = tty(&mut Says("%3 /dev/ttys004\n"), "%3");
        assert!(matches!(there, Ok(Some(tty)) if tty == "/dev/ttys004"));
        assert!(matches!(tty(&mut Says("%3 \n"), "%3"), Ok(None)));
        // What tmux 3.8 prints, with success, for a pane that closed.
        for nothing in [" \n", ""] {
            let gone = tty(&mut Says(nothing), "%3");
            assert!(matches!(gone, Err(Fault::Gone(why)) if why.contains("no pane %3")));
        }
    }

    fn printed(lines: std::ops::Range<u32>) -> (Printed, Screen) {
        (
            Printed {
                lines: lines.map(|n| format!("line {n}")).collect(),
                mouse: false,
                alternate: false,
                asked: Vec::new(),
            },
            Screen::new("%3".into()),
        )
    }

    /// The first line shown, and where that is.
    fn look(tmux: &mut Printed, screen: &mut Screen) -> (String, History) {
        let frame = screen.read(tmux).expect("read");
        let row: String = frame.row(0).iter().map(|c| c.text.as_str()).collect();
        (row.trim_end().to_owned(), frame.history)
    }

    fn at(top: &str, above: usize, below: usize) -> (String, History) {
        (top.to_owned(), screen::kept(above, below))
    }

    fn scroll(up: bool, lines: u16) -> Input {
        Input::Scroll { up, lines }
    }

    #[test]
    fn the_history_is_captured_and_new_lines_do_not_move_it() {
        let (mut tmux, mut screen) = printed(0..20);
        assert_eq!(look(&mut tmux, &mut screen), at("line 16", 16, 0));
        screen.send(&mut tmux, &scroll(true, 6)).expect("moved");
        assert_eq!(look(&mut tmux, &mut screen), at("line 10", 10, 6));
        tmux.lines.extend((20..25).map(|n| format!("line {n}")));
        assert_eq!(look(&mut tmux, &mut screen), at("line 10", 10, 11));
        // Lines printed since, and a move: it counts from what is read.
        tmux.lines.extend((25..30).map(|n| format!("line {n}")));
        screen.send(&mut tmux, &scroll(true, 3)).expect("moved");
        assert_eq!(look(&mut tmux, &mut screen), at("line 7", 7, 19));
        // The history was full: tmux drops its first lines at once.
        tmux.lines.drain(..5);
        tmux.lines.extend((30..32).map(|n| format!("line {n}")));
        assert_eq!(look(&mut tmux, &mut screen), at("line 7", 2, 21));
        screen.send(&mut tmux, &scroll(true, 50)).expect("moved");
        assert_eq!(look(&mut tmux, &mut screen), at("line 5", 0, 23));
        screen.send(&mut tmux, &Input::Follow).expect("moved");
        assert_eq!(look(&mut tmux, &mut screen), at("line 28", 23, 0));
        // The pane itself was only read.
        assert!(
            tmux.asked
                .iter()
                .all(|a| a.starts_with("capture-pane") || a.starts_with("display-message")),
            "{:?}",
            tmux.asked
        );
    }

    #[test]
    fn a_cursor_scrolled_out_of_sight_is_not_shown() {
        let (mut tmux, mut screen) = printed(0..20);
        assert_eq!(screen.read(&mut tmux).expect("read").cursor, Some((2, 3)));
        screen.send(&mut tmux, &scroll(true, 1)).expect("moved");
        assert_eq!(screen.read(&mut tmux).expect("read").cursor, None);
    }

    #[test]
    fn a_program_that_reads_the_mouse_gets_only_the_wheel() {
        let (mut tmux, mut screen) = printed(0..20);
        (tmux.mouse, tmux.alternate) = (true, true);
        assert_eq!(look(&mut tmux, &mut screen).1, History::Program);
        // What a view that closes does, when nobody moved in the history.
        screen.send(&mut tmux, &Input::Follow).expect("nothing");
        assert!(tmux.asked.iter().all(|a| !a.starts_with("send-keys")));
        screen.send(&mut tmux, &scroll(true, 3)).expect("turned");
        let sent = tmux.asked.last().cloned().unwrap_or_default();
        // ESC [ < 6 4 ; 6 ; 2 M
        assert_eq!(sent, "send-keys -t %3 -H 1b 5b 3c 36 34 3b 36 3b 32 4d");
        // A turn made with the mouse, over a cell.
        let turn = Input::Wheel {
            up: true,
            column: 2,
            row: 1,
        };
        screen.send(&mut tmux, &turn).expect("turned");
        let sent = tmux.asked.last().cloned().unwrap_or_default();
        assert_eq!(sent, "send-keys -t %3 -H 1b 5b 3c 36 34 3b 33 3b 32 4d");
        // It stopped reading the mouse since the last frame.
        tmux.mouse = false;
        tmux.asked.clear();
        screen.send(&mut tmux, &scroll(true, 3)).expect("nothing");
        screen.send(&mut tmux, &turn).expect("nothing");
        screen.send(&mut tmux, &Input::Follow).expect("nothing");
        assert!(tmux.asked.iter().all(|a| a.starts_with("display-message")));
    }

    #[test]
    fn the_alternate_screen_has_no_history_and_says_so() {
        let (mut tmux, mut screen) = printed(0..20);
        tmux.alternate = true;
        screen.send(&mut tmux, &scroll(true, 3)).expect("nothing");
        let none = History::None(screen::WHOLE_SCREEN);
        assert_eq!(look(&mut tmux, &mut screen), ("line 16".into(), none));
    }

    #[test]
    fn a_wrapped_line_is_told_from_two_full_ones() {
        let frame = screen::render(b"abcd\r\nefgh\r\nij\r\nabcd", 4, 5, Cursor::Hidden);
        assert_eq!(wrapped(&frame, "abcd\nefghij\nabcd\n\n"), [1]);
        assert_eq!(wrapped(&frame, "abcdefghij\nabcd\n"), [0, 1]);
        assert_eq!(wrapped(&frame, "something else\n"), [0; 0]);
    }

    #[test]
    fn text_is_typed_as_bytes_and_other_keys_by_name() {
        let bytes = |b: &[u8]| Encoded::Bytes(b.to_vec());
        let name = |n: &str| Encoded::Name(n.to_owned());
        assert_eq!(encode(key(Code::Char(';'), false, false)), bytes(b";"));
        assert_eq!(
            encode(key(Code::Char('é'), false, false)),
            bytes("é".as_bytes())
        );
        assert_eq!(encode(key(Code::Char('c'), false, true)), name("'C-c'"));
        assert_eq!(encode(key(Code::Char(';'), false, true)), name("'C-;'"));
        assert_eq!(encode(key(Code::Enter, false, false)), name("Enter"));
        assert_eq!(encode(key(Code::Enter, true, false)), bytes(b"\x1b[13;2u"));
        assert_eq!(encode(key(Code::Tab, true, false)), name("BTab"));
        assert_eq!(encode(key(Code::Left, false, true)), name("C-Left"));
    }

    #[test]
    fn a_line_of_control_mode_is_told_apart() {
        let begin = classify("%begin 1765700000 268 1", "%3");
        assert_eq!(
            begin,
            Line::Begin {
                number: "268",
                ours: true
            }
        );
        assert_eq!(classify("%output %3 hello", "%3"), Line::Output);
        assert_eq!(classify("%output %31 hello", "%3"), Line::Other);
        assert_eq!(classify("%window-close @1", "%3"), Line::Changed);
        assert_eq!(classify("%exit", "%3"), Line::Exit);
        assert_eq!(end_of("%end 1765700000 268 1", "268"), Some(false));
        assert_eq!(end_of("%error 1765700000 268 1", "268"), Some(true));
        assert_eq!(end_of("%end is text the pane shows", "268"), None);
    }
}
