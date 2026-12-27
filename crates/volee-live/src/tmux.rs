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

use crate::presence::Processes;
use crate::screen::{Cursor, Frame, render};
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
    pane: String,
    child: Child,
    commands: Option<ChildStdin>,
    replies: Receiver<Reply>,
    mouse: bool,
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
        pane: pane.id.clone(),
        child,
        commands,
        replies,
        mouse: false,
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

impl Drop for Tmux {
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

impl Tmux {
    /// Sends one command and waits for its reply.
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

    fn type_bytes(&mut self, bytes: &[u8]) -> Result<(), Fault> {
        // In chunks: a command line has a limit.
        for chunk in bytes.chunks(256) {
            let mut line = format!("send-keys -t {} -H", self.pane);
            for byte in chunk {
                let _ = write!(line, " {byte:02x}");
            }
            self.ask(&line)?;
        }
        Ok(())
    }

    fn paste(&mut self, text: &str) -> Result<(), Fault> {
        let mut load = command(&self.program, &self.socket);
        load.args(["load-buffer", "-b", BUFFER, "-"]);
        exec::run(load, text, TIMEOUT)
            .map_err(|why| Fault::Unreachable(format!("tmux did not take the paste: {why}")))?;
        let line = format!("paste-buffer -p -d -b {BUFFER} -t {}", self.pane);
        self.ask(&line).map(drop)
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

impl Backend for Tmux {
    fn tty(&mut self, _: &dyn Processes) -> Result<Option<String>, Fault> {
        let line = format!("display-message -p -t {} \"#{{pane_tty}}\"", self.pane);
        let tty = String::from_utf8_lossy(&self.ask(&line)?).trim().to_owned();
        Ok((!tty.is_empty()).then_some(tty))
    }

    fn read(&mut self) -> Result<Frame, Fault> {
        let about = format!(
            "display-message -p -t {} \"#{{pane_width}} #{{pane_height}} #{{cursor_x}} #{{cursor_y}} \
             #{{cursor_flag}} #{{mouse_any_flag}} #{{mouse_sgr_flag}}\"",
            self.pane
        );
        let about = String::from_utf8_lossy(&self.ask(&about)?).into_owned();
        let numbers: Vec<u16> = about
            .split_whitespace()
            .filter_map(|word| word.parse().ok())
            .collect();
        let &[columns, rows, x, y, shown, mouse, sgr] = numbers.as_slice() else {
            return Err(Fault::Gone(format!("tmux has no pane {}.", self.pane)));
        };
        self.mouse = mouse == 1 && sgr == 1;
        let capture = self.ask(&format!("capture-pane -p -e -N -t {}", self.pane))?;
        let mut screen = Vec::with_capacity(capture.len() + usize::from(rows));
        let body = capture.strip_suffix(b"\n").unwrap_or(&capture);
        for (row, line) in body.split(|b| *b == b'\n').enumerate() {
            if row > 0 {
                screen.extend_from_slice(b"\r\n");
            }
            screen.extend_from_slice(line);
        }
        let cursor = if shown == 1 {
            Cursor::At(x, y)
        } else {
            Cursor::Hidden
        };
        let mut frame = render(&screen, columns, rows, cursor);
        frame.mouse = self.mouse;
        // Asked only when a line may go on: a second look at the pane.
        if (0..rows).any(|row| full(&frame, row)) {
            let joined = self.ask(&format!("capture-pane -p -J -t {}", self.pane))?;
            frame.wrapped = wrapped(&frame, &String::from_utf8_lossy(&joined));
        }
        Ok(frame)
    }

    fn send(&mut self, input: &Input) -> Result<(), Fault> {
        match input {
            Input::Key(key) => match encode(*key) {
                Encoded::Bytes(bytes) => self.type_bytes(&bytes),
                Encoded::Name(name) => {
                    let line = format!("send-keys -t {} {name}", self.pane);
                    self.ask(&line).map(drop)
                }
            },
            Input::Paste(text) => self.paste(text),
            Input::Wheel { up, column, row } => {
                if !self.mouse {
                    return Ok(());
                }
                let button = if *up { 64 } else { 65 };
                let report = format!(
                    "\x1b[<{button};{};{}M",
                    u32::from(*column) + 1,
                    u32::from(*row) + 1
                );
                self.type_bytes(report.as_bytes())
            }
            Input::Scroll { .. } | Input::Follow => Ok(()),
        }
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

    #[test]
    fn a_wrapped_line_is_told_from_two_full_ones() {
        let frame = render(b"abcd\r\nefgh\r\nij\r\nabcd", 4, 5, Cursor::Hidden);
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
