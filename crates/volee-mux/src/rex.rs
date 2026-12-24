//! The Rex adapter. Commands verified against Rex 0.1.0 (build 2181): there
//! is no `REX_SESSION` any more, a pane is named by `REX_BLOCK`.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::exec::{self, TIMEOUT};
use crate::owned::Owned;
use crate::shell;
use crate::{Endpoint, Found, How, Multiplexer, MuxError, Pane, Run, Shown, Vars, Whereabouts};

/// Runs the Rex command line. A trait so that tests need no Rex.
pub trait RexRunner: Send + Sync + Debug {
    /// Runs `rex <args>` with `input` on its standard input and returns its
    /// standard output.
    fn run(&self, args: &[String], input: &str) -> Result<String, String>;
}

/// The real command line.
#[derive(Debug)]
struct RexCli {
    bin: PathBuf,
    server: String,
}

impl RexRunner for RexCli {
    fn run(&self, args: &[String], input: &str) -> Result<String, String> {
        let mut command = Command::new(&self.bin);
        // Asked about a server that is gone, `rex` would start one.
        command
            .arg("-S")
            .arg(&self.server)
            .arg("--autostart=false")
            .args(args);
        exec::run(command, input, TIMEOUT)
            .map_err(|why| format!("rex {}: {why}", args.first().map_or("", String::as_str)))
    }
}

/// The Rex adapter.
#[derive(Debug)]
pub struct Rex {
    runner: Box<dyn RexRunner>,
    /// The socket file of the Rex server: its absence means Rex is not
    /// running.
    socket: Option<PathBuf>,
    bin: Option<PathBuf>,
    /// The server address, to tell whether a pane variable is about it.
    server: Option<String>,
    /// The pane volee runs in, for the tabs it opens beside it.
    block: Option<String>,
    owned: Owned,
}

impl Rex {
    /// Looks for Rex on this machine: `REX_BIN`, else the app's `Current`
    /// build, else its highest numbered one; the server is `REX_SERVER`, else
    /// the app's default socket. `None` when either is missing.
    pub fn detect(home: &Path, env: &dyn Fn(&str) -> Option<String>) -> Option<Self> {
        let bin = find_binary(home, env)?;
        let (server, socket) = if let Some(server) = env("REX_SERVER") {
            let socket = server.strip_prefix("unix://").map(unescape)?;
            (server, PathBuf::from(socket))
        } else {
            let socket = home.join("Library/Application Support/rex/server.sock");
            (format!("unix://{}", escape(&socket)), socket)
        };
        let runner = Box::new(RexCli {
            bin: bin.clone(),
            server: server.clone(),
        });
        Some(Self {
            runner,
            socket: Some(socket),
            bin: Some(bin),
            server: Some(server),
            block: env("REX_BLOCK"),
            owned: Owned::default(),
        })
    }

    /// An adapter over `runner`, for tests.
    pub fn with_runner(runner: Box<dyn RexRunner>) -> Self {
        Self {
            runner,
            socket: None,
            bin: None,
            server: None,
            block: None,
            owned: Owned::default(),
        }
    }

    /// The same adapter, for a client that runs in the pane `block`.
    #[must_use]
    pub fn inside(mut self, block: &str) -> Self {
        self.block = Some(block.to_owned());
        self
    }

    fn call(&self, args: &[&str], input: &str) -> Result<String, MuxError> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        self.runner.run(&args, input).map_err(MuxError::Program)
    }

    fn json(&self, args: &[&str]) -> Result<Value, MuxError> {
        let out = self.call(args, "")?;
        serde_json::from_str(&out)
            .map_err(|error| MuxError::Program(format!("rex answered with bad JSON: {error}")))
    }

    /// Whether the pane this client runs in belongs to `session`.
    fn holds_own_pane(&self, session: &str) -> bool {
        let Some(own) = self.block.as_deref() else {
            return false;
        };
        self.json(&["block", "ls", "-s", session, "--json"])
            .is_ok_and(|listed| {
                array(&listed, "blocks")
                    .iter()
                    .any(|block| text(block, "block_id").as_deref() == Some(own))
            })
    }

    /// Every terminal pane of every session.
    fn panes(&self) -> Result<Vec<Pane>, MuxError> {
        let sessions = self.json(&["ls", "--json"])?;
        let mut panes = Vec::new();
        for session in array(&sessions, "sessions") {
            let Some(session_id) = text(session, "session_id") else {
                continue;
            };
            let label = text(session, "label").unwrap_or_else(|| session_id.clone());
            let Ok(windows) = self.json(&["window", "ls", "-s", &session_id, "--json"]) else {
                continue;
            };
            for window in array(&windows, "windows") {
                let window_id = text(window, "window_id").unwrap_or_default();
                for layer in array(window, "layers") {
                    for block in array(layer, "blocks") {
                        if !is_terminal(block) {
                            continue;
                        }
                        let Some(block_id) = text(block, "block_id") else {
                            continue;
                        };
                        panes.push(Pane {
                            server: String::new(),
                            session: session_id.clone(),
                            session_label: label.clone(),
                            window: window_id.clone(),
                            id: block_id,
                        });
                    }
                }
            }
        }
        Ok(panes)
    }

    /// The process ids and the directories Rex knows for a pane.
    fn inspect(&self, pane: &Pane) -> (Vec<u64>, Vec<String>) {
        let (mut pids, mut cwds) = (Vec::new(), Vec::new());
        let call =
            |name: &str| self.json(&["block", "call", "-s", &pane.session, "-b", &pane.id, name]);
        if let Ok(status) = call("program_status") {
            for record in array(&status, "records") {
                if let Some(pid) = record.pointer("/owner/pid").and_then(Value::as_u64) {
                    pids.push(pid);
                }
            }
        }
        if let Ok(process) = call("process") {
            let mut procs: Vec<&Value> = Vec::new();
            procs.extend(process.get("child"));
            procs.extend(process.get("foreground"));
            procs.extend(array(&process, "ancestors"));
            for proc in procs {
                if let Some(pid) = proc.get("pid").and_then(Value::as_u64) {
                    pids.push(pid);
                }
                if let Some(cwd) = text(proc, "cwd") {
                    cwds.push(cwd);
                }
            }
        }
        (pids, cwds)
    }

    /// The process Rex started in a pane.
    fn shell_of(&self, pane: &Pane) -> Option<u32> {
        let process = self
            .json(&[
                "block",
                "call",
                "-s",
                &pane.session,
                "-b",
                &pane.id,
                "process",
            ])
            .ok()?;
        process
            .pointer("/child/pid")
            .and_then(Value::as_u64)
            .and_then(|pid| u32::try_from(pid).ok())
    }

    /// Asks a connected Rex app to show the pane's session. Rex only does it
    /// with Remote Control on.
    fn show_session(&self, pane: &Pane) -> Result<(), MuxError> {
        let clients = self.json(&["client", "ls", "--json"])?;
        let app = array(&clients, "clients")
            .iter()
            .find(|client| {
                client.pointer("/info/kind").and_then(Value::as_str) == Some("app")
                    && text(client, "connection_state").as_deref() == Some("connected")
                    && client
                        .get("session_ids")
                        .and_then(Value::as_array)
                        .is_none_or(|ids| ids.iter().any(|id| id.as_str() == Some(&pane.session)))
            })
            .and_then(|client| text(client, "client_id"))
            .ok_or_else(|| MuxError::Program("no Rex app shows this session".to_owned()))?;
        let session = format!("session_id={}", pane.session);
        let window = format!("window_id={}", pane.window);
        let mut args = vec![
            "do",
            "-C",
            &app,
            "--timeout",
            "2s",
            "session.select",
            &session,
        ];
        if !pane.window.is_empty() {
            args.push(&window);
        }
        self.call(&args, "").map(|_| ())
    }
}

impl Multiplexer for Rex {
    fn name(&self) -> &'static str {
        "rex"
    }

    fn available(&self) -> bool {
        self.bin.as_ref().is_none_or(|bin| bin.is_file())
            && self.socket.as_ref().is_none_or(|socket| socket.exists())
    }

    fn current(&self, env: &Vars) -> bool {
        env.contains_key("REX_BLOCK")
    }

    fn endpoint(&self, _pane: &Pane) -> Option<Endpoint> {
        self.socket.clone().map(|socket| Endpoint::Rex { socket })
    }

    fn locate(&self, whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError> {
        let panes = self.panes()?;
        // The pane the session named, if it still exists on this server.
        let named = whereabouts.env.get("REX_BLOCK").filter(|_| {
            match (whereabouts.env.get("REX_SERVER"), &self.server) {
                (Some(theirs), Some(ours)) => unescape(theirs) == unescape(ours),
                _ => true,
            }
        });
        if let Some(pane) = named.and_then(|block| panes.iter().find(|pane| &pane.id == block)) {
            return Ok(Some(Found {
                pane: pane.clone(),
                how: How::Variable,
            }));
        }
        // Rex's own record of the process wins over the directory: pids are
        // exact.
        let pids: Vec<u64> = [whereabouts.pid, whereabouts.parent_pid]
            .into_iter()
            .flatten()
            .map(u64::from)
            .collect();
        let cwd = whereabouts.cwd.to_string_lossy();
        let mut same_directory = Vec::new();
        for pane in &panes {
            let (pane_pids, cwds) = self.inspect(pane);
            if pids.iter().any(|pid| pane_pids.contains(pid)) {
                return Ok(Some(Found {
                    pane: pane.clone(),
                    how: How::Process,
                }));
            }
            if cwds.iter().any(|dir| *dir == cwd) {
                same_directory.push(pane.clone());
            }
        }
        if same_directory.len() > 1 {
            return Err(MuxError::Ambiguous("Rex"));
        }
        Ok(same_directory.pop().map(|pane| Found {
            pane,
            how: How::Directory,
        }))
    }

    fn show(&self, pane: &Pane) -> Result<Shown, MuxError> {
        self.call(&["focus", "-s", &pane.session, &pane.id], "")?;
        Ok(match self.show_session(pane) {
            Ok(()) => Shown::OnScreen,
            // In the client's own session, focusing was enough to see it.
            Err(_) if self.holds_own_pane(&pane.session) => Shown::OnScreen,
            Err(why) => Shown::PaneOnly(why.to_string()),
        })
    }

    fn float(&self, near: &Pane, cwd: &Path, argv: &[String], run: Run) -> Result<Pane, MuxError> {
        if argv.is_empty() {
            return Err(MuxError::Program("nothing to run".to_owned()));
        }
        // Refused before anything opens: a line break would run it.
        let typed = match run {
            Run::Typed => Some(shell::line(argv)?),
            Run::Now => None,
        };
        let inspected =
            self.json(&["block", "inspect", "-s", &near.session, &near.id, "--json"])?;
        let window = inspected
            .pointer("/block/window_id")
            .and_then(Value::as_str)
            .ok_or_else(|| MuxError::Program("Rex did not say the window of the pane".to_owned()))?
            .to_owned();
        let cwd = cwd.to_string_lossy();
        // Typed: the person's shell, with the line at its prompt. Run: the
        // program itself, `env PATH=...` first since the Rex server's own
        // PATH has neither Homebrew nor the person's tools.
        let (label, options) = if let Some(line) = typed {
            (
                format!("run: {line}"),
                serde_json::json!({ "cwd": cwd, "initial_input": line }),
            )
        } else {
            let mut command = vec!["/usr/bin/env".to_owned(), path_variable()];
            command.extend(argv.iter().cloned());
            (
                format!("edit {}", argv.last().map_or("", String::as_str)),
                serde_json::json!({ "cwd": cwd, "command": command }),
            )
        };
        let layer = serde_json::json!({
            "window_id": window,
            "bounds": [0.05, 0.08, 0.9, 0.84],
            "focus": matches!(run, Run::Now),
            "layout": { "block": {
                "flavor": "com.superlogical.terminal.shell",
                "label": short_label(&label),
                "options": options,
            } },
        });
        let answer = self.call(
            &["api", "call", "-s", &near.session, "session.new_layer", "-"],
            &layer.to_string(),
        )?;
        let id = serde_json::from_str::<Value>(&answer)
            .ok()
            .and_then(|a| a.pointer("/block_ids/0")?.as_str().map(str::to_owned))
            .unwrap_or_default();
        // Best effort: bring the session to the person, as `show` does.
        if run == Run::Now {
            let _ = self.show_session(near);
        }
        let pane = Pane {
            server: String::new(),
            session: near.session.clone(),
            session_label: near.session_label.clone(),
            window,
            id,
        };
        if !pane.id.is_empty() {
            self.owned.add(&pane, self.shell_of(&pane));
        }
        Ok(pane)
    }

    fn open_tab(
        &self,
        group: &str,
        name: &str,
        cwd: &Path,
        argv: &[String],
    ) -> Result<Pane, MuxError> {
        if argv.is_empty() {
            return Err(MuxError::Program("nothing to run".to_owned()));
        }
        let panes = self.panes()?;
        // `group` is a session's name; empty, the session volee runs in.
        let near = panes
            .iter()
            .find(|pane| {
                if group.is_empty() {
                    Some(&pane.id) == self.block.as_ref()
                } else {
                    pane.session_label == group
                }
            })
            .ok_or_else(|| {
                MuxError::Program(if group.is_empty() {
                    "volee is not in a Rex pane".to_owned()
                } else {
                    format!("no Rex session {group}")
                })
            })?;
        let cwd = cwd.to_string_lossy();
        let mut words = vec![
            "window",
            "new",
            "-s",
            &near.session,
            "--cwd",
            &cwd,
            "--focus=false",
            "--json",
            name,
            "--",
        ];
        words.extend(argv.iter().map(String::as_str));
        let answer = self.json(&words)?;
        let (Some(window), Some(id)) = (
            text(&answer, "window_id"),
            answer.pointer("/block_ids/0").and_then(Value::as_str),
        ) else {
            return Err(MuxError::Program("Rex did not say the new pane".to_owned()));
        };
        let pane = Pane {
            server: String::new(),
            session: near.session.clone(),
            session_label: near.session_label.clone(),
            window,
            id: id.to_owned(),
        };
        self.owned.add(&pane, self.shell_of(&pane));
        Ok(pane)
    }

    fn exists(&self, pane: &Pane) -> Result<bool, MuxError> {
        Ok(self.panes()?.iter().any(|p| p.id == pane.id))
    }

    fn process(&self, pane: &Pane) -> Option<u32> {
        self.shell_of(pane)
    }

    fn close(&self, pane: &Pane) -> Result<(), MuxError> {
        self.owned.check(pane, self.shell_of(pane))?;
        self.call(&["block", "close", "-s", &pane.session, &pane.id], "")
            .map(|_| ())
    }
}

/// The longest label Rex takes for a block, in bytes; a longer one refuses
/// the whole layer.
const LABEL: usize = 128;

/// `label`, cut with an ellipsis to what Rex takes.
fn short_label(label: &str) -> String {
    if label.len() <= LABEL {
        return label.to_owned();
    }
    let ellipsis = '…';
    let mut end = LABEL - ellipsis.len_utf8();
    while !label.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{ellipsis}", &label[..end])
}

/// `PATH=...` of this process, for a program the Rex server starts.
fn path_variable() -> String {
    format!(
        "PATH={}",
        std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_owned())
    )
}

fn is_terminal(block: &Value) -> bool {
    text(block, "creator_name")
        .or_else(|| text(block, "flavor"))
        .is_some_and(|name| name.starts_with("com.superlogical.terminal"))
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

const APP_BIN: &str = "Rex Server.app/Contents/MacOS/rex";

fn find_binary(home: &Path, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(explicit) = env("REX_BIN") {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    let versions = home.join("Library/Application Support/com.superlogical.rex/RexServer/Versions");
    let current = versions.join("Current").join(APP_BIN);
    if current.is_file() {
        return Some(current);
    }
    let mut builds: Vec<u64> = std::fs::read_dir(&versions)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .collect();
    builds.sort_unstable_by(|a, b| b.cmp(a));
    builds
        .into_iter()
        .map(|build| versions.join(build.to_string()).join(APP_BIN))
        .find(|path| path.is_file())
        .or_else(|| on_path(env))
}

/// The `rex` command of the `PATH`: where the home is not the one Rex was
/// installed under (a client started with a home of its own) but the pane
/// still has the command.
fn on_path(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    std::env::split_paths(&env("PATH")?)
        .map(|dir| dir.join("rex"))
        .find(|path| path.is_file())
}

/// A path as it appears in a `unix://` address: spaces and `%` escaped.
fn escape(path: &Path) -> String {
    path.to_string_lossy()
        .replace('%', "%25")
        .replace(' ', "%20")
}

fn unescape(address: &str) -> String {
    address.replace("%20", " ").replace("%25", "%")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    fn at(pid: Option<u32>, cwd: &str) -> Whereabouts {
        Whereabouts {
            pid,
            cwd: cwd.into(),
            ..Whereabouts::default()
        }
    }

    /// Locates then shows, as a client does.
    fn open(rex: &Rex, whereabouts: &Whereabouts) -> Result<Option<(Found, Shown)>, MuxError> {
        let Some(found) = rex.locate(whereabouts)? else {
            return Ok(None);
        };
        let shown = rex.show(&found.pane)?;
        Ok(Some((found, shown)))
    }

    /// Answers `rex` calls from a table keyed by the arguments, and records
    /// every call.
    #[derive(Debug, Default)]
    struct Fake {
        answers: HashMap<String, Result<String, String>>,
        calls: Mutex<Vec<String>>,
    }

    impl Fake {
        fn on(mut self, args: &str, answer: &str) -> Self {
            self.answers.insert(args.to_owned(), Ok(answer.to_owned()));
            self
        }
        fn failing(mut self, args: &str, why: &str) -> Self {
            self.answers.insert(args.to_owned(), Err(why.to_owned()));
            self
        }
    }

    #[derive(Debug)]
    struct Shared(std::sync::Arc<Fake>);

    impl RexRunner for Shared {
        fn run(&self, args: &[String], input: &str) -> Result<String, String> {
            if !input.is_empty() {
                self.0
                    .calls
                    .lock()
                    .unwrap()
                    .push(format!("{} <<{input}", args.join(" ")));
                return Ok("{}".to_owned());
            }
            let key = args.join(" ");
            self.0.calls.lock().unwrap().push(key.clone());
            self.0
                .answers
                .get(&key)
                .cloned()
                .unwrap_or_else(|| Err(format!("no answer for {key}")))
        }
    }

    const SESSIONS: &str = r#"{"sessions":[{"session_id":"S1","label":"Work"}]}"#;
    const WINDOWS: &str = r#"{"windows":[{"window_id":"W1","layers":[{"blocks":[
        {"block_id":"B1","creator_name":"com.superlogical.terminal"},
        {"block_id":"B2","creator_name":"com.superlogical.terminal"},
        {"block_id":"X","creator_name":"com.superlogical.editor"}]}]}]}"#;

    fn rex(fake: Fake) -> (Rex, std::sync::Arc<Fake>) {
        let fake = std::sync::Arc::new(fake);
        (
            Rex::with_runner(Box::new(Shared(std::sync::Arc::clone(&fake)))),
            fake,
        )
    }

    fn base() -> Fake {
        Fake::default()
            .on("ls --json", SESSIONS)
            .on("window ls -s S1 --json", WINDOWS)
    }

    #[test]
    fn the_pane_whose_program_has_the_agents_pid_is_focused() {
        let fake = base()
            .on(
                "block call -s S1 -b B1 program_status",
                r#"{"records":[{"owner":{"pid":10}}]}"#,
            )
            .on(
                "block call -s S1 -b B1 process",
                r#"{"foreground":{"pid":10,"cwd":"/a"}}"#,
            )
            .on(
                "block call -s S1 -b B2 program_status",
                r#"{"records":[{"owner":{"pid":77}}]}"#,
            )
            .on(
                "block call -s S1 -b B2 process",
                r#"{"foreground":{"pid":77,"cwd":"/b"}}"#,
            )
            .on("focus -s S1 B2", "")
            .failing("client ls --json", "no clients");
        let (rex, fake) = rex(fake);
        let (found, shown) = open(&rex, &at(Some(77), "/elsewhere")).unwrap().unwrap();
        assert_eq!((found.pane.id.as_str(), found.how), ("B2", How::Process));
        assert_eq!(shown, Shown::PaneOnly("no clients".into()));
        assert!(
            fake.calls
                .lock()
                .unwrap()
                .contains(&"focus -s S1 B2".to_owned())
        );
    }

    #[test]
    fn a_pane_of_the_clients_own_session_is_on_screen_once_focused() {
        let fake = base()
            .on("focus -s S1 B2", "")
            .failing("client ls --json", "no clients")
            .on("block ls -s S1 --json", r#"{"blocks":[{"block_id":"B1"}]}"#);
        let fake = std::sync::Arc::new(fake);
        let rex = Rex::with_runner(Box::new(Shared(std::sync::Arc::clone(&fake)))).inside("B1");
        let mut whereabouts = at(Some(5), "/a");
        whereabouts.env.insert("REX_BLOCK".into(), "B2".into());
        let (_, shown) = open(&rex, &whereabouts).unwrap().unwrap();
        assert_eq!(shown, Shown::OnScreen);
    }

    #[test]
    fn the_pane_the_session_named_is_used_without_reading_any_process() {
        let fake = base().on("focus -s S1 B2", "").on(
            "client ls --json",
            r#"{"clients":[{"client_id":"C1","info":{"kind":"app"},"connection_state":"connected"}]}"#,
        )
        .on("do -C C1 --timeout 2s session.select session_id=S1 window_id=W1", "");
        let (rex, fake) = rex(fake);
        let mut whereabouts = at(Some(5), "/a");
        whereabouts.env.insert("REX_BLOCK".into(), "B2".into());
        let (found, shown) = open(&rex, &whereabouts).unwrap().unwrap();
        assert_eq!((found.how, shown), (How::Variable, Shown::OnScreen));
        assert!(
            !fake
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|call| call.starts_with("block call"))
        );
    }

    #[test]
    fn a_named_pane_that_is_gone_is_not_believed() {
        let fake = base()
            .on(
                "block call -s S1 -b B1 program_status",
                r#"{"records":[{"owner":{"pid":5}}]}"#,
            )
            .on("block call -s S1 -b B1 process", r"{}");
        let (rex, _) = rex(fake);
        let mut whereabouts = at(Some(5), "/a");
        whereabouts.env.insert("REX_BLOCK".into(), "B9".into());
        let found = rex.locate(&whereabouts).unwrap().unwrap();
        assert_eq!((found.pane.id.as_str(), found.how), ("B1", How::Process));
    }

    #[test]
    fn without_a_pid_match_a_single_pane_in_the_directory_is_a_guess() {
        let fake = base()
            .on("block call -s S1 -b B1 program_status", r#"{"records":[]}"#)
            .on(
                "block call -s S1 -b B1 process",
                r#"{"foreground":{"pid":1,"cwd":"/a"}}"#,
            )
            .on("block call -s S1 -b B2 program_status", r#"{"records":[]}"#)
            .on(
                "block call -s S1 -b B2 process",
                r#"{"foreground":{"pid":2,"cwd":"/b"}}"#,
            );
        let (rex, _) = rex(fake);
        let found = rex.locate(&at(None, "/a")).unwrap().unwrap();
        assert_eq!((found.pane.id.as_str(), found.how), ("B1", How::Directory));
    }

    #[test]
    fn a_command_opens_in_a_floating_pane_with_its_exact_argv() {
        let fake = base().on(
            "block inspect -s S1 B1 --json",
            r#"{"block":{"window_id":"W1"}}"#,
        );
        let (rex, fake) = rex(fake);
        let near = Pane {
            server: String::new(),
            session: "S1".into(),
            session_label: "Work".into(),
            window: "W1".into(),
            id: "B1".into(),
        };
        rex.float(
            &near,
            Path::new("/work/tree"),
            &[
                "nvim".to_owned(),
                "+12".to_owned(),
                "/work/tree/a b.rs".to_owned(),
            ],
            Run::Now,
        )
        .unwrap();
        let calls = fake.calls.lock().unwrap();
        let call = calls
            .iter()
            .find(|call| call.contains("api call -s S1 session.new_layer -"))
            .expect("the layer is created");
        let (_, input) = call.split_once("<<").unwrap();
        let layer: Value = serde_json::from_str(input).unwrap();
        assert_eq!(layer["window_id"], "W1");
        let options = &layer["layout"]["block"]["options"];
        assert_eq!(options["cwd"], "/work/tree");
        let command = options["command"].as_array().unwrap();
        assert_eq!(command[0], "/usr/bin/env");
        assert!(command[1].as_str().unwrap().starts_with("PATH="));
        assert_eq!(command[2], "nvim");
        assert_eq!(
            command[4], "/work/tree/a b.rs",
            "a path with a space stays one argument"
        );
    }

    #[test]
    fn a_typed_command_waits_at_the_prompt_of_a_shell() {
        let fake = base().on(
            "block inspect -s S1 B1 --json",
            r#"{"block":{"window_id":"W1"}}"#,
        );
        let (rex, fake) = rex(fake);
        let near = Pane {
            session: "S1".into(),
            id: "B1".into(),
            ..Pane::default()
        };
        let words = [
            "git".to_owned(),
            "commit".to_owned(),
            "-m".to_owned(),
            "a b".to_owned(),
        ];
        rex.float(&near, Path::new("/w"), &words, Run::Typed)
            .unwrap();
        let calls_so_far = fake.calls.lock().unwrap().clone();
        assert!(
            calls_so_far.iter().all(|call| !call.starts_with("focus ")),
            "a proposal does not bring anybody"
        );
        assert!(
            calls_so_far
                .iter()
                .any(|call| call.contains(r#""focus":false"#)),
            "{calls_so_far:?}"
        );
        let calls = fake.calls.lock().unwrap();
        let (_, input) = calls
            .iter()
            .find_map(|call| call.split_once("<<"))
            .expect("the layer is created");
        let layer: Value = serde_json::from_str(input).unwrap();
        let options = &layer["layout"]["block"]["options"];
        assert_eq!(options["initial_input"], "git commit -m 'a b'");
        assert!(options.get("command").is_none(), "nothing is run");
    }

    #[test]
    fn a_long_command_gets_a_label_rex_takes() {
        assert_eq!(short_label("run: git push"), "run: git push");
        let long = short_label(&format!("run: {}é{}", "a".repeat(119), "b".repeat(80)));
        assert!(long.len() <= LABEL && long.ends_with('…'), "{long}");
    }

    #[test]
    fn a_tab_opens_in_the_session_volee_runs_in_and_only_it_can_be_closed() {
        let answer = r#"{"window_id":"W2","block_ids":["B9"],"revision":2}"#;
        let fake = base()
            .on(
                "window new -s S1 --cwd /w --focus=false --json worker -- claude x",
                answer,
            )
            .on("block call -s S1 -b B9 process", r#"{"child":{"pid":42}}"#)
            .on("block close -s S1 B9", "");
        let fake = std::sync::Arc::new(fake);
        let rex = Rex::with_runner(Box::new(Shared(std::sync::Arc::clone(&fake)))).inside("B2");
        let words = ["claude".to_owned(), "x".to_owned()];
        let pane = rex.open_tab("", "worker", Path::new("/w"), &words).unwrap();
        assert_eq!((pane.id.as_str(), pane.window.as_str()), ("B9", "W2"));
        let other = Pane {
            session: "S1".into(),
            id: "B1".into(),
            ..Pane::default()
        };
        assert!(rex.close(&other).is_err());
        rex.close(&pane).unwrap();
        let closed: Vec<String> = fake
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.starts_with("block close"))
            .cloned()
            .collect();
        assert_eq!(closed, ["block close -s S1 B9"]);
    }

    #[test]
    fn two_panes_in_one_directory_are_not_guessed() {
        let fake = base()
            .on("block call -s S1 -b B1 program_status", r#"{"records":[]}"#)
            .on(
                "block call -s S1 -b B1 process",
                r#"{"foreground":{"pid":1,"cwd":"/a"}}"#,
            )
            .on("block call -s S1 -b B2 program_status", r#"{"records":[]}"#)
            .on(
                "block call -s S1 -b B2 process",
                r#"{"foreground":{"pid":2,"cwd":"/a"}}"#,
            );
        let (rex, _) = rex(fake);
        assert_eq!(
            rex.locate(&at(Some(9), "/a")),
            Err(MuxError::Ambiguous("Rex"))
        );
    }

    #[test]
    fn an_agent_outside_rex_is_found_nowhere() {
        let fake = base()
            .on("block call -s S1 -b B1 program_status", r#"{"records":[]}"#)
            .on("block call -s S1 -b B1 process", r"{}")
            .on("block call -s S1 -b B2 program_status", r#"{"records":[]}"#)
            .on("block call -s S1 -b B2 process", r"{}");
        let (rex, _) = rex(fake);
        assert_eq!(rex.locate(&at(Some(9), "/nowhere")), Ok(None));
    }

    #[test]
    fn a_rex_that_fails_is_an_error_not_a_panic() {
        let (rex, _) = rex(Fake::default().failing("ls --json", "server down"));
        assert!(rex.locate(&at(Some(1), "/")).is_err());
    }

    #[test]
    fn the_server_address_escapes_spaces() {
        let path = Path::new("/Users/you/Library/Application Support/rex/server.sock");
        let address = escape(path);
        assert_eq!(
            address,
            "/Users/you/Library/Application%20Support/rex/server.sock"
        );
        assert_eq!(unescape(&address), path.to_string_lossy());
    }

    #[test]
    fn rex_is_not_detected_where_it_is_not_installed() {
        let home = tempfile::tempdir().unwrap();
        assert!(Rex::detect(home.path(), &|_| None).is_none());
    }

    #[test]
    fn the_highest_build_is_used_when_there_is_no_current_link() {
        let home = tempfile::tempdir().unwrap();
        for build in ["900", "2061", "1000"] {
            let dir = home.path().join(format!(
                "Library/Application Support/com.superlogical.rex/RexServer/Versions/{build}/Rex Server.app/Contents/MacOS"
            ));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("rex"), "").unwrap();
        }
        let bin = find_binary(home.path(), &|_| None).unwrap();
        assert!(bin.to_string_lossy().contains("/2061/"), "{bin:?}");
    }

    #[test]
    fn a_client_with_a_home_of_its_own_still_finds_the_rex_of_its_path() {
        let home = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        std::fs::write(bin.path().join("rex"), "").unwrap();
        let path = bin.path().to_string_lossy().into_owned();
        let found = find_binary(home.path(), &|name| (name == "PATH").then(|| path.clone()));
        assert_eq!(found, Some(bin.path().join("rex")));
        assert_eq!(find_binary(home.path(), &|_| None), None);
    }
}
