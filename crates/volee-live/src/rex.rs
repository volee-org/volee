//! Rex, over its Unix socket (`/llms.txt` of the server documents it): a
//! control connection for requests, and a data connection whose bytes only
//! say that the screen changed. The screen itself is asked for, as escape
//! sequences. Verified against Rex 0.1.0 (API revision 19).

use std::io::ErrorKind;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::{Message as Ws, WebSocket};

use crate::presence::Processes;
use crate::screen::{Cursor, Frame, render};
use crate::worker::{Backend, Fault, Message};
use crate::{Code, Input, Key, Size};

const CONTROL: &str = "rex.control.v1";
const DATA: &str = "rex.data.terminal.v1";
const REVISION: u32 = 19;
const TIMEOUT: Duration = Duration::from_secs(3);
/// The most one reply carries; the rest is read with `blob_read`.
const PART: usize = 960 * 1024;

type Socket = WebSocket<UnixStream>;

fn unreachable(socket: &Path, why: impl std::fmt::Display) -> Fault {
    Fault::Unreachable(format!(
        "Rex does not answer on its socket {}: {why}",
        socket.display()
    ))
}

fn open(socket: &Path, path: &str, protocol: &'static str) -> Result<(Socket, UnixStream), Fault> {
    let fail = |why: String| unreachable(socket, why);
    let stream = UnixStream::connect(socket).map_err(|e| fail(e.to_string()))?;
    stream
        .set_read_timeout(Some(TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(TIMEOUT)))
        .map_err(|e| fail(e.to_string()))?;
    let raw = stream.try_clone().map_err(|e| fail(e.to_string()))?;
    let mut request = format!("ws://localhost{path}")
        .into_client_request()
        .map_err(|e| fail(e.to_string()))?;
    request
        .headers_mut()
        .insert("Sec-WebSocket-Protocol", HeaderValue::from_static(protocol));
    let (ws, _) = tungstenite::client(request, stream).map_err(|e| fail(e.to_string()))?;
    Ok((ws, raw))
}

/// The next message that carries something.
fn receive(ws: &mut Socket) -> Result<Vec<u8>, tungstenite::Error> {
    loop {
        match ws.read()? {
            Ws::Text(text) => return Ok(text.as_bytes().to_vec()),
            Ws::Binary(bytes) => return Ok(bytes.to_vec()),
            _ => {}
        }
    }
}

struct Control {
    socket: PathBuf,
    ws: Socket,
    raw: UnixStream,
    requests: u64,
}

impl Control {
    fn open(socket: &Path, session: &str) -> Result<Self, Fault> {
        let (ws, raw) = open(socket, "/api/control", CONTROL)?;
        let mut control = Self {
            socket: socket.to_owned(),
            ws,
            raw,
            requests: 0,
        };
        control.send(&json!({
            "type": "hello",
            "api_revision": REVISION,
            "client": {"kind": "other", "name": "volee"},
        }))?;
        receive(&mut control.ws).map_err(|e| unreachable(socket, e))?;
        control.call("session.attach", &json!({ "session_id": session }))?;
        Ok(control)
    }

    fn send(&mut self, message: &Value) -> Result<(), Fault> {
        self.ws
            .send(Ws::text(message.to_string()))
            .map_err(|e| unreachable(&self.socket, e))
    }

    fn call(&mut self, method: &str, payload: &Value) -> Result<Value, Fault> {
        self.requests += 1;
        let id = self.requests.to_string();
        self.send(&json!({"type": "request", "id": id, "method": method, "payload": payload}))?;
        loop {
            let bytes = receive(&mut self.ws).map_err(|e| unreachable(&self.socket, e))?;
            let Ok(mut reply) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            // Events of the session arrive in between: ignored.
            if reply["type"] != "response" || reply["id"] != id.as_str() {
                continue;
            }
            if let Some(error) = reply.get("error").filter(|e| !e.is_null()) {
                return Err(fault_of(method, error));
            }
            return Ok(reply["payload"].take());
        }
    }

    /// Reads what the server sent on its own, which answers its pings.
    fn drain(&mut self) -> Result<(), Fault> {
        let lost = |socket: &Path, why: String| unreachable(socket, why);
        self.raw
            .set_nonblocking(true)
            .map_err(|e| lost(&self.socket, e.to_string()))?;
        let ended = loop {
            match self.ws.read() {
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => break Ok(()),
                Err(e) => break Err(lost(&self.socket, e.to_string())),
            }
        };
        self.raw
            .set_nonblocking(false)
            .map_err(|e| lost(&self.socket, e.to_string()))?;
        ended
    }
}

/// What a refused request means for the view.
fn fault_of(method: &str, error: &Value) -> Fault {
    let code = error["code"].as_str().unwrap_or_default();
    let message = error["message"].as_str().unwrap_or(code);
    match code {
        "not_found" | "session_not_found" => {
            Fault::Gone(format!("Rex no longer has this pane ({message})."))
        }
        _ => Fault::Unreachable(format!("Rex refused {method}: {message}")),
    }
}

/// What Rex is asked, and answers: the control connection, or a fake in tests.
trait Api {
    fn call(&mut self, method: &str, payload: &Value) -> Result<Value, Fault>;
}

impl Api for Control {
    fn call(&mut self, method: &str, payload: &Value) -> Result<Value, Fault> {
        Control::call(self, method, payload)
    }
}

/// A pane as it was before the view took its size (ADR 0026).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Original {
    columns: u32,
    rows: u32,
}

/// The size volee gives a pane while its view is open, and the way back.
/// Rex applies a size at once only to the owner of a block (or when nobody
/// owns it), so the view takes the block, and gives both back.
#[derive(Default)]
struct Sizing {
    original: Option<Original>,
    current: Option<Size>,
}

impl Sizing {
    fn apply(&mut self, api: &mut dyn Api, at: &Where, size: Size) -> Result<(), Fault> {
        if self.current == Some(size) {
            return Ok(());
        }
        if self.original.is_none() {
            let grid = at.terminal(api, "size", &json!({}))?;
            let number = |name: &str| grid[name].as_u64().and_then(|n| u32::try_from(n).ok());
            // Recorded before the block is taken: whatever happens next, the
            // way back is known.
            self.original = Some(Original {
                columns: number("columns").unwrap_or(0),
                rows: number("rows").unwrap_or(0),
            });
            api.call(
                "session.own_block",
                &json!({"session_id": at.session, "block_ids": [at.block], "mode": "take"}),
            )?;
        }
        at.terminal(
            api,
            "resize",
            &json!({"columns": size.columns, "rows": size.rows}),
        )?;
        self.current = Some(size);
        Ok(())
    }

    /// Gives the block back at its size. Best effort: Rex also lets go of a
    /// block whose owner's connection closes.
    fn restore(&mut self, api: &mut dyn Api, at: &Where) {
        self.current = None;
        let Some(original) = self.original.take() else {
            return;
        };
        if original.columns > 0 && original.rows > 0 {
            let _ = at.terminal(
                api,
                "resize",
                &json!({"columns": original.columns, "rows": original.rows}),
            );
        }
        let _ = api.call(
            "session.disown_block",
            &json!({"session_id": at.session, "block_ids": [at.block]}),
        );
    }
}

/// Where a pane is.
struct Where {
    session: String,
    block: String,
}

impl Where {
    fn terminal(&self, api: &mut dyn Api, method: &str, args: &Value) -> Result<Value, Fault> {
        api.call(
            &format!("com.superlogical.terminal.{method}"),
            &json!({"session_id": self.session, "block_id": self.block, "args": args}),
        )
    }
}

struct Rex {
    control: Control,
    sizing: Sizing,
    session: String,
    block: String,
    /// The data connection, closed to stop its reader.
    stream: UnixStream,
    stopping: Arc<AtomicBool>,
    mouse: bool,
}

pub(crate) fn connect(
    socket: &Path,
    pane: &volee_mux::Pane,
    changes: Sender<Message>,
) -> Result<Box<dyn Backend>, Fault> {
    let mut control = Control::open(socket, &pane.session)?;
    let ticket = control.call(
        "data.connect",
        &json!({
            "session_id": pane.session,
            "block_id": pane.id,
            "data_ref_id": "terminal",
            "subprotocol": DATA,
        }),
    )?;
    let ticket = ticket["ticket"]
        .as_str()
        .and_then(base64url)
        .ok_or_else(|| unreachable(socket, "no ticket for the pane's stream"))?;
    let (mut data, stream) = open(socket, "/api/data", DATA)?;
    let mut hello = vec![1];
    hello.extend(ticket);
    data.send(Ws::binary(hello))
        .map_err(|e| unreachable(socket, e))?;
    let welcome = receive(&mut data).map_err(|e| unreachable(socket, e))?;
    if welcome.first() != Some(&0x81) {
        return Err(unreachable(socket, "the pane's stream was rejected"));
    }
    // A quiet agent sends nothing for as long as it is quiet.
    stream
        .set_read_timeout(None)
        .map_err(|e| unreachable(socket, e))?;
    let stopping = Arc::new(AtomicBool::new(false));
    let (stop, path) = (Arc::clone(&stopping), socket.to_owned());
    thread::spawn(move || watch(&mut data, &path, &stop, &changes));
    Ok(Box::new(Rex {
        control,
        sizing: Sizing::default(),
        session: pane.session.clone(),
        block: pane.id.clone(),
        stream,
        stopping,
        mouse: false,
    }))
}

/// Says that the screen changed, for as long as the stream lasts.
fn watch(data: &mut Socket, socket: &Path, stopping: &AtomicBool, changes: &Sender<Message>) {
    let lost = loop {
        match data.read() {
            Ok(Ws::Binary(_)) => {
                if changes.send(Message::Changed).is_err() {
                    return;
                }
            }
            Ok(Ws::Close(Some(close))) if close.code == CloseCode::Library(4000) => {
                break Fault::Gone("Rex closed the pane (block closed).".to_owned());
            }
            Ok(Ws::Close(close)) => {
                let why = close.map_or_else(String::new, |c| c.reason.to_string());
                break unreachable(socket, format!("the pane's stream closed: {why}"));
            }
            Ok(_) => {}
            Err(error) => break unreachable(socket, error),
        }
    };
    // The closing handshake, so that the server drops the stream at once.
    let _ = data.flush();
    if !stopping.load(Ordering::SeqCst) {
        let _ = changes.send(Message::Lost(lost));
    }
}

impl Drop for Rex {
    fn drop(&mut self) {
        // The pane goes back to its size and its owner before anything is
        // closed: the view ends by this drop on every way out.
        let at = Where {
            session: self.session.clone(),
            block: self.block.clone(),
        };
        self.sizing.restore(&mut self.control, &at);
        self.stopping.store(true, Ordering::SeqCst);
        let _ = self.stream.shutdown(Shutdown::Both);
        let _ = self.control.ws.close(None);
        let _ = self.control.ws.flush();
    }
}

impl Rex {
    fn terminal(&mut self, method: &str, args: &Value) -> Result<Value, Fault> {
        self.control.call(
            &format!("com.superlogical.terminal.{method}"),
            &json!({"session_id": self.session, "block_id": self.block, "args": args}),
        )
    }

    fn event(&mut self, kind: &str, payload: &Value) -> Result<(), Fault> {
        self.control
            .call(
                "block.event",
                &json!({
                    "session_id": self.session,
                    "block_id": self.block,
                    "event": {"type": kind, "payload": payload},
                }),
            )
            .map(drop)
    }

    fn write(&mut self, data: &str) -> Result<(), Fault> {
        self.terminal("write", &json!({ "data": data })).map(drop)
    }

    /// The screen as escape sequences, the cursor's position last. A program
    /// that is not on the alternate screen comes with its whole scrollback.
    fn format(&mut self) -> Result<String, Fault> {
        let mut reply = self.terminal(
            "format",
            &json!({"format": "vt", "extra_cursor": true, "max_bytes": PART}),
        )?;
        let mut content = match reply["content"].take() {
            Value::String(content) => content,
            _ => String::new(),
        };
        let Some(id) = reply["id"].as_u64() else {
            return Ok(content);
        };
        loop {
            let part = self.terminal(
                "blob_read",
                &json!({"id": id, "offset": content.len(), "max_bytes": PART}),
            )?;
            let data = part["data"].as_str().unwrap_or_default();
            content.push_str(data);
            if data.is_empty() || part["eof"] == true {
                return Ok(content);
            }
        }
    }
}

impl Backend for Rex {
    fn tty(&mut self, processes: &dyn Processes) -> Result<Option<String>, Fault> {
        let process = self.terminal("process", &json!({}))?;
        Ok(process
            .pointer("/child/pid")
            .and_then(Value::as_u64)
            .and_then(|pid| u32::try_from(pid).ok())
            .and_then(|pid| processes.tty_of(pid)))
    }

    fn read(&mut self) -> Result<Frame, Fault> {
        let grid = self.terminal("size", &json!({}))?;
        let side = |name: &str| {
            grid[name]
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .unwrap_or(0)
        };
        let (columns, rows) = (side("columns"), side("rows"));
        let modes = self.terminal("modes", &json!({}))?;
        let on = |number: u64| {
            modes["modes"].as_array().is_some_and(|all| {
                all.iter()
                    .any(|m| m["number"] == number && m["ansi"] != true && m["set"] == true)
            })
        };
        // The wheel is written only as the program reads it.
        self.mouse = on(1006) && (on(1000) || on(1002) || on(1003));
        let cursor = if on(25) {
            Cursor::InBytes
        } else {
            Cursor::Hidden
        };
        let content = self.format()?;
        Ok(Frame {
            mouse: self.mouse,
            ..render(content.as_bytes(), columns, rows, cursor)
        })
    }

    fn send(&mut self, input: &Input) -> Result<(), Fault> {
        match input {
            Input::Key(key) => match encode(*key) {
                Encoded::Text(text) => self.write(&text),
                Encoded::Event(payload) => {
                    for action in ["press", "release"] {
                        let mut payload = payload.clone();
                        payload["action"] = action.into();
                        self.event("key", &payload)?;
                    }
                    Ok(())
                }
            },
            Input::Paste(text) => self.event("paste", &json!({ "text": text })),
            Input::Wheel { up, column, row } => {
                if !self.mouse {
                    return Ok(());
                }
                let button = if *up { 64 } else { 65 };
                self.write(&format!(
                    "\x1b[<{button};{};{}M",
                    u32::from(*column) + 1,
                    u32::from(*row) + 1
                ))
            }
            Input::Scroll { .. } | Input::Follow => Ok(()),
        }
    }

    fn idle(&mut self) -> Result<(), Fault> {
        self.control.drain()
    }

    fn resize(&mut self, size: Size) -> Result<(), Fault> {
        let at = Where {
            session: self.session.clone(),
            block: self.block.clone(),
        };
        self.sizing.apply(&mut self.control, &at, size)
    }
}

#[derive(Debug, PartialEq)]
enum Encoded {
    /// Written as it is.
    Text(String),
    /// A key event, without its action: Rex encodes it for the keyboard modes
    /// the program asked for.
    Event(Value),
}

/// The name of the physical key that types `c` on a US keyboard.
fn physical(c: char) -> Option<String> {
    let c = c.to_ascii_lowercase();
    Some(match c {
        'a'..='z' => format!("key_{c}"),
        '0'..='9' => format!("digit_{c}"),
        ' ' => "space".to_owned(),
        '`' => "backquote".to_owned(),
        '\\' => "backslash".to_owned(),
        '[' => "bracket_left".to_owned(),
        ']' => "bracket_right".to_owned(),
        ',' => "comma".to_owned(),
        '=' => "equal".to_owned(),
        '-' => "minus".to_owned(),
        '.' => "period".to_owned(),
        '\'' => "quote".to_owned(),
        ';' => "semicolon".to_owned(),
        '/' => "slash".to_owned(),
        _ => return None,
    })
}

fn encode(key: Key) -> Encoded {
    let (name, codepoint) = match key.code {
        Code::Char(c) => {
            if !key.ctrl && !key.alt {
                return Encoded::Text(c.to_string());
            }
            match physical(c) {
                Some(name) => (name, u32::from(c.to_ascii_lowercase())),
                None => ("unidentified".to_owned(), u32::from(c)),
            }
        }
        Code::Enter => ("enter".to_owned(), 13),
        Code::Esc => ("escape".to_owned(), 27),
        Code::Backspace => ("backspace".to_owned(), 8),
        Code::Tab => ("tab".to_owned(), 9),
        Code::Up => ("arrow_up".to_owned(), 0),
        Code::Down => ("arrow_down".to_owned(), 0),
        Code::Left => ("arrow_left".to_owned(), 0),
        Code::Right => ("arrow_right".to_owned(), 0),
        Code::Home => ("home".to_owned(), 0),
        Code::End => ("end".to_owned(), 0),
        Code::PageUp => ("page_up".to_owned(), 0),
        Code::PageDown => ("page_down".to_owned(), 0),
        Code::Delete => ("delete".to_owned(), 0),
        Code::Insert => ("insert".to_owned(), 0),
        Code::F(n) => (format!("f{n}"), 0),
    };
    let mods = [(key.shift, "shift"), (key.ctrl, "ctrl"), (key.alt, "alt")]
        .iter()
        .filter_map(|(held, name)| held.then_some(*name))
        .collect::<Vec<_>>()
        .join("+");
    Encoded::Event(json!({
        "key": name,
        "mods": mods,
        "consumed_mods": "",
        "text": "",
        "unshifted_codepoint": codepoint,
        "composing": false,
    }))
}

/// Decodes unpadded base64url.
fn base64url(text: &str) -> Option<Vec<u8>> {
    let (mut bytes, mut held, mut bits) = (Vec::new(), 0u32, 0u32);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from((held >> bits) & 0xff).ok()?);
        }
    }
    Some(bytes)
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

    fn event(encoded: Encoded) -> (String, String, u64) {
        let Encoded::Event(payload) = encoded else {
            panic!("not an event: {encoded:?}");
        };
        let text = |name: &str| payload[name].as_str().unwrap_or_default().to_owned();
        (
            text("key"),
            text("mods"),
            payload["unshifted_codepoint"].as_u64().unwrap_or_default(),
        )
    }

    #[test]
    fn text_is_written_and_other_keys_are_events() {
        assert_eq!(
            encode(key(Code::Char('É'), true, false)),
            Encoded::Text("É".into())
        );
        assert_eq!(
            event(encode(key(Code::Char('c'), false, true))),
            ("key_c".into(), "ctrl".into(), 99)
        );
        assert_eq!(
            event(encode(key(Code::Enter, true, false))),
            ("enter".into(), "shift".into(), 13)
        );
        assert_eq!(
            event(encode(key(Code::Tab, true, false))),
            ("tab".into(), "shift".into(), 9)
        );
    }

    /// Answers like Rex, and remembers what it was asked.
    struct Fake {
        calls: Vec<(String, Value)>,
        refuse: Option<&'static str>,
    }

    impl Api for Fake {
        fn call(&mut self, method: &str, payload: &Value) -> Result<Value, Fault> {
            self.calls.push((method.to_owned(), payload.clone()));
            if self.refuse == Some(method) {
                return Err(Fault::Unreachable("refused".into()));
            }
            Ok(if method == "com.superlogical.terminal.size" {
                json!({"columns": 80, "rows": 24, "owner": "app"})
            } else {
                json!({})
            })
        }
    }

    fn fake() -> (Fake, Where) {
        (
            Fake {
                calls: Vec::new(),
                refuse: None,
            },
            Where {
                session: "s".into(),
                block: "b".into(),
            },
        )
    }

    fn names(fake: &Fake) -> Vec<&str> {
        fake.calls.iter().map(|(m, _)| m.as_str()).collect()
    }

    const BIG: Size = Size {
        columns: 190,
        rows: 48,
    };

    #[test]
    fn the_block_is_taken_then_resized_and_given_back_as_it_was() {
        let (mut api, at) = fake();
        let mut sizing = Sizing::default();
        sizing.apply(&mut api, &at, BIG).expect("applied");
        assert_eq!(
            names(&api),
            [
                "com.superlogical.terminal.size",
                "session.own_block",
                "com.superlogical.terminal.resize"
            ]
        );
        assert_eq!(api.calls[1].1["mode"], "take");
        assert_eq!(api.calls[2].1["args"], json!({"columns": 190, "rows": 48}));
        api.calls.clear();
        sizing.restore(&mut api, &at);
        assert_eq!(
            names(&api),
            ["com.superlogical.terminal.resize", "session.disown_block"]
        );
        assert_eq!(api.calls[0].1["args"], json!({"columns": 80, "rows": 24}));
    }

    #[test]
    fn a_new_size_only_resizes_and_the_same_size_asks_nothing() {
        let (mut api, at) = fake();
        let mut sizing = Sizing::default();
        sizing.apply(&mut api, &at, BIG).expect("applied");
        api.calls.clear();
        sizing.apply(&mut api, &at, BIG).expect("same");
        assert_eq!(api.calls.len(), 0);
        let smaller = Size {
            columns: 100,
            rows: 28,
        };
        sizing.apply(&mut api, &at, smaller).expect("smaller");
        assert_eq!(names(&api), ["com.superlogical.terminal.resize"]);
    }

    #[test]
    fn nothing_is_given_back_when_nothing_was_taken() {
        let (mut api, at) = fake();
        Sizing::default().restore(&mut api, &at);
        assert_eq!(api.calls.len(), 0);
    }

    #[test]
    fn a_refused_take_is_still_undone() {
        let (mut api, at) = fake();
        api.refuse = Some("session.own_block");
        let mut sizing = Sizing::default();
        assert!(sizing.apply(&mut api, &at, BIG).is_err());
        api.calls.clear();
        sizing.restore(&mut api, &at);
        assert_eq!(
            names(&api),
            ["com.superlogical.terminal.resize", "session.disown_block"]
        );
    }

    #[test]
    fn a_ticket_is_sixteen_bytes() {
        assert_eq!(base64url("AAEC_w").as_deref(), Some(&[0, 1, 2, 255][..]));
        assert_eq!(
            base64url("AAAAAAAAAAAAAAAAAAAAAA").map(|b| b.len()),
            Some(16)
        );
        assert_eq!(base64url("a b"), None);
    }
}
