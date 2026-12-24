//! The herdr adapter, verified on herdr 0.8.2. The pitfalls:
//!
//! - `pane run` and `pane send-text` take a shell line, not an argument list:
//!   volee quotes each argument;
//! - there is no floating pane: a split;
//! - there is no focus by pane id in the command line: the socket method
//!   `pane.focus` does it;
//! - pane ids come back after a restart: a variable is believed only when the
//!   pane's shell is an ancestor of the agent;
//! - attached clients cannot be listed;
//! - tuios answers for herdr in its own panes, with the same variables: that
//!   socket is not a herdr, and the tuios adapter has those panes.

use std::fmt::Debug;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::exec::{self, TIMEOUT};
use crate::owned::Owned;
use crate::process::{Processes, Ps, lineage};
use crate::shell;
use crate::tuios::speaks_for_herdr;
use crate::{
    Endpoint, Found, How, Multiplexer, MuxError, Pane, Run, Shown, Vars, Whereabouts, find_program,
};

/// Talks to one herdr server. A trait so that tests need no herdr.
pub trait HerdrRunner: Send + Sync + Debug {
    /// Runs `herdr <args>` on the server of `socket`.
    fn run(&self, socket: &str, args: &[String]) -> Result<String, String>;
    /// Sends one request line on the socket and returns the answer line.
    fn request(&self, socket: &str, line: &str) -> Result<String, String>;
    /// The program it runs, when it runs one.
    fn program(&self) -> Option<PathBuf> {
        None
    }
}

#[derive(Debug)]
struct HerdrCli(PathBuf);

impl HerdrRunner for HerdrCli {
    fn program(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn run(&self, socket: &str, args: &[String]) -> Result<String, String> {
        let mut command = Command::new(&self.0);
        // Only the socket says which server: nothing inherited may.
        command
            .env_remove("HERDR_SESSION")
            .env_remove("HERDR_PANE_ID")
            .env("HERDR_SOCKET_PATH", socket)
            .args(args);
        exec::run(command, "", TIMEOUT).map_err(|why| {
            let verb = args.iter().take(2).cloned().collect::<Vec<_>>().join(" ");
            format!("herdr {verb}: {why}")
        })
    }

    fn request(&self, socket: &str, line: &str) -> Result<String, String> {
        let failed = |error: std::io::Error| format!("herdr socket: {error}");
        let mut stream = UnixStream::connect(socket).map_err(failed)?;
        stream.set_read_timeout(Some(TIMEOUT)).map_err(failed)?;
        stream.set_write_timeout(Some(TIMEOUT)).map_err(failed)?;
        stream.write_all(line.as_bytes()).map_err(failed)?;
        stream.write_all(b"\n").map_err(failed)?;
        let mut answer = String::new();
        BufReader::new(stream)
            .read_line(&mut answer)
            .map_err(failed)?;
        Ok(answer)
    }
}

/// The herdr adapter.
#[derive(Debug)]
pub struct Herdr {
    runner: Box<dyn HerdrRunner>,
    processes: Box<dyn Processes>,
    env: Vars,
    /// The default server's socket, used when it exists.
    default_socket: PathBuf,
    owned: Owned,
}

#[derive(Debug)]
struct Row {
    id: String,
    tab: String,
    workspace: String,
    cwd: String,
    /// The name of its terminal, which `terminal attach` takes.
    terminal: String,
}

fn text(value: &Value, pointer: &str) -> Option<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn row(pane: &Value) -> Option<Row> {
    Some(Row {
        id: text(pane, "/pane_id")?,
        tab: text(pane, "/tab_id").unwrap_or_default(),
        workspace: text(pane, "/workspace_id").unwrap_or_default(),
        cwd: text(pane, "/foreground_cwd")
            .or_else(|| text(pane, "/cwd"))
            .unwrap_or_default(),
        terminal: text(pane, "/terminal_id").unwrap_or_default(),
    })
}

/// The herdr socket a pane with these variables is on.
fn socket_of(env: &Vars) -> Option<&str> {
    if speaks_for_herdr(env) {
        return None;
    }
    env.get("HERDR_SOCKET_PATH").map(String::as_str)
}

/// The name of the herdr session a socket belongs to, `None` for the default.
fn session_name(socket: &str) -> Option<&str> {
    let dir = Path::new(socket).parent()?;
    let sessions = dir.parent()?.file_name()?;
    (sessions == "sessions")
        .then(|| dir.file_name()?.to_str())
        .flatten()
}

fn same_socket(a: &str, b: &str) -> bool {
    let real = |socket: &str| std::fs::canonicalize(socket).unwrap_or_else(|_| socket.into());
    a == b || real(a) == real(b)
}

impl Herdr {
    /// The adapter, when a `herdr` program is found on the client's `PATH`.
    pub fn detect(home: &Path, env: &Vars) -> Option<Self> {
        let bin = find_program("herdr", env)?;
        let config = env
            .get("XDG_CONFIG_HOME")
            .map_or_else(|| home.join(".config"), PathBuf::from);
        Some(Self::with(
            Box::new(HerdrCli(bin)),
            Box::new(Ps),
            env.clone(),
            config.join("herdr/herdr.sock"),
        ))
    }

    /// An adapter over `runner` and `processes`, for tests.
    pub fn with(
        runner: Box<dyn HerdrRunner>,
        processes: Box<dyn Processes>,
        env: Vars,
        default_socket: PathBuf,
    ) -> Self {
        Self {
            runner,
            processes,
            env,
            default_socket,
            owned: Owned::default(),
        }
    }

    fn call(&self, socket: &str, args: &[&str]) -> Result<String, MuxError> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        self.runner.run(socket, &args).map_err(MuxError::Program)
    }

    fn json(&self, socket: &str, args: &[&str]) -> Result<Value, MuxError> {
        let out = self.call(socket, args)?;
        serde_json::from_str(&out)
            .map_err(|error| MuxError::Program(format!("herdr answered with bad JSON: {error}")))
    }

    fn rows(&self, socket: &str) -> Result<Vec<Row>, MuxError> {
        let list = self.json(socket, &["pane", "list"])?;
        Ok(list
            .pointer("/result/panes")
            .and_then(Value::as_array)
            .map(|panes| panes.iter().filter_map(row).collect())
            .unwrap_or_default())
    }

    fn shell_of(&self, socket: &str, id: &str) -> Option<u32> {
        let info = self
            .json(socket, &["pane", "process-info", "--pane", id])
            .ok()?;
        info.pointer("/result/process_info/shell_pid")
            .and_then(Value::as_u64)
            .and_then(|pid| u32::try_from(pid).ok())
    }

    fn pane(socket: &str, row: &Row) -> Pane {
        let session = session_name(socket).unwrap_or("default");
        Pane {
            server: socket.to_owned(),
            session: row.workspace.clone(),
            session_label: session.to_owned(),
            window: row.tab.clone(),
            id: row.id.clone(),
        }
    }

    fn own_socket(&self) -> Option<&str> {
        socket_of(&self.env)
    }

    /// The pane in the answer to a command that opened one, remembered as
    /// volee's.
    fn opened(&self, socket: &str, answer: &Value, at: &str) -> Result<Pane, MuxError> {
        let pane = answer
            .pointer(at)
            .and_then(row)
            .map(|row| Self::pane(socket, &row))
            .ok_or_else(|| MuxError::Program("herdr did not say the new pane".to_owned()))?;
        self.owned.add(&pane, self.shell_of(socket, &pane.id));
        Ok(pane)
    }

    /// Runs `argv` in a pane volee just opened; a failure closes it again.
    fn run_in(&self, pane: Pane, argv: &[String]) -> Result<Pane, MuxError> {
        let line = shell::line(argv).and_then(|line| {
            self.call(&pane.server, &["pane", "run", &pane.id, &line])
                .map(|_| ())
        });
        match line {
            Ok(()) => Ok(pane),
            Err(error) => {
                let _ = self.close(&pane);
                Err(error)
            }
        }
    }
}

impl Multiplexer for Herdr {
    fn name(&self) -> &'static str {
        "herdr"
    }

    // A server that is not running is found out by `locate`.
    fn available(&self) -> bool {
        true
    }

    fn current(&self, env: &Vars) -> bool {
        env.contains_key("HERDR_PANE_ID") && !speaks_for_herdr(env)
    }

    fn serves(&self, pane: &Pane, env: &Vars) -> bool {
        self.current(env) && socket_of(env).is_some_and(|ours| same_socket(ours, &pane.server))
    }

    fn endpoint(&self, pane: &Pane) -> Option<Endpoint> {
        let program = self.runner.program()?.to_string_lossy().into_owned();
        let row = self
            .rows(&pane.server)
            .ok()?
            .into_iter()
            .find(|row| row.id == pane.id && !row.terminal.is_empty())?;
        Some(Endpoint::Viewer {
            argv: vec![
                program,
                "terminal".to_owned(),
                "attach".to_owned(),
                row.terminal,
            ],
            env: vec![("HERDR_SOCKET_PATH".to_owned(), pane.server.clone())],
            unset: ["HERDR_SESSION", "HERDR_PANE_ID", "HERDR_ENV"]
                .map(str::to_owned)
                .to_vec(),
            process: self.shell_of(&pane.server, &pane.id)?,
        })
    }

    fn locate(&self, whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError> {
        let named = socket_of(&whereabouts.env);
        let default = self
            .default_socket
            .exists()
            .then(|| self.default_socket.to_string_lossy().into_owned());
        let mut sockets: Vec<String> = Vec::new();
        for socket in [named, self.own_socket()].into_iter().flatten() {
            if !sockets.iter().any(|s| same_socket(s, socket)) {
                sockets.push(socket.to_owned());
            }
        }
        if sockets.is_empty() {
            sockets.extend(default);
        }
        let panes: Vec<(String, Row)> = sockets
            .iter()
            .flat_map(|socket| {
                self.rows(socket)
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |row| (socket.clone(), row))
            })
            .collect();
        if panes.is_empty() {
            return Ok(None);
        }
        let starts: Vec<u32> = [whereabouts.pid, whereabouts.parent_pid]
            .into_iter()
            .flatten()
            .collect();
        let line = lineage(&self.processes.parents(), &starts);
        let cwd = whereabouts.cwd.to_string_lossy();
        let found = |socket: &str, row: &Row, how| {
            Ok(Some(Found {
                pane: Self::pane(socket, row),
                how,
            }))
        };
        if let (Some(socket), Some(id)) = (named, whereabouts.env.get("HERDR_PANE_ID"))
            && let Some((socket, row)) = panes
                .iter()
                .find(|(s, row)| same_socket(s, socket) && &row.id == id)
            && if starts.is_empty() {
                row.cwd == cwd
            } else {
                self.shell_of(socket, id)
                    .is_some_and(|shell| line.contains(&shell))
            }
        {
            return found(socket, row, How::Variable);
        }
        // `pane list` has no pid: one call per pane.
        if !line.is_empty() {
            let shells: Vec<Option<u32>> = panes
                .iter()
                .map(|(socket, row)| self.shell_of(socket, &row.id))
                .collect();
            for pid in &line {
                if let Some(at) = shells.iter().position(|shell| *shell == Some(*pid)) {
                    let (socket, row) = &panes[at];
                    return found(socket, row, How::Process);
                }
            }
        }
        let mut here = panes.iter().filter(|(_, row)| row.cwd == cwd);
        match (here.next(), here.next()) {
            (Some((socket, row)), None) => found(socket, row, How::Directory),
            (Some(_), Some(_)) => Err(MuxError::Ambiguous("herdr")),
            _ => Ok(None),
        }
    }

    fn show(&self, pane: &Pane) -> Result<Shown, MuxError> {
        let request = serde_json::json!({
            "id": "volee",
            "method": "pane.focus",
            "params": { "pane_id": pane.id },
        });
        let answer = self
            .runner
            .request(&pane.server, &request.to_string())
            .map_err(MuxError::Program)?;
        let answer: Value = serde_json::from_str(&answer)
            .map_err(|error| MuxError::Program(format!("herdr answered with bad JSON: {error}")))?;
        if let Some(why) = text(&answer, "/error/message") {
            return Err(MuxError::Program(format!("herdr pane.focus: {why}")));
        }
        if self
            .own_socket()
            .is_some_and(|ours| same_socket(ours, &pane.server))
        {
            return Ok(Shown::OnScreen);
        }
        // herdr cannot say whether anybody looks at it.
        let attach = session_name(&pane.server).map_or_else(
            || "herdr".to_owned(),
            |name| format!("herdr session attach {name}"),
        );
        Ok(Shown::PaneOnly(format!(
            "herdr cannot say whether a terminal shows it: `{attach}` does"
        )))
    }

    fn float(&self, near: &Pane, cwd: &Path, argv: &[String], run: Run) -> Result<Pane, MuxError> {
        // Refused before anything opens.
        let line = shell::line(argv)?;
        let cwd = cwd.to_string_lossy();
        let answer = self.json(
            &near.server,
            &[
                "pane",
                "split",
                &near.id,
                "--direction",
                "down",
                "--cwd",
                &cwd,
                match run {
                    Run::Typed => "--no-focus",
                    Run::Now => "--focus",
                },
            ],
        )?;
        let pane = self.opened(&near.server, &answer, "/result/pane")?;
        match run {
            Run::Typed => {
                if let Err(error) = self.call(&pane.server, &["pane", "send-text", &pane.id, &line])
                {
                    let _ = self.close(&pane);
                    return Err(error);
                }
                Ok(pane)
            }
            Run::Now => self.run_in(pane, argv),
        }
    }

    fn open_tab(
        &self,
        group: &str,
        name: &str,
        cwd: &Path,
        argv: &[String],
    ) -> Result<Pane, MuxError> {
        shell::line(argv)?;
        let socket = self
            .own_socket()
            .ok_or_else(|| MuxError::Program("volee is not in herdr".to_owned()))?
            .to_owned();
        let workspace = if group.is_empty() {
            self.env
                .get("HERDR_WORKSPACE_ID")
                .cloned()
                .unwrap_or_default()
        } else {
            group.to_owned()
        };
        let cwd = cwd.to_string_lossy();
        let mut words = vec![
            "tab",
            "create",
            "--cwd",
            &cwd,
            "--label",
            name,
            "--no-focus",
        ];
        if !workspace.is_empty() {
            words.extend(["--workspace", &workspace]);
        }
        let answer = self.json(&socket, &words)?;
        let pane = self.opened(&socket, &answer, "/result/root_pane")?;
        self.run_in(pane, argv)
    }

    fn exists(&self, pane: &Pane) -> Result<bool, MuxError> {
        Ok(self.rows(&pane.server)?.iter().any(|row| row.id == pane.id))
    }

    fn process(&self, pane: &Pane) -> Option<u32> {
        self.shell_of(&pane.server, &pane.id)
    }

    fn close(&self, pane: &Pane) -> Result<(), MuxError> {
        self.owned
            .check(pane, self.shell_of(&pane.server, &pane.id))?;
        self.call(&pane.server, &["pane", "close", &pane.id])
            .map(|_| ())
    }
}

#[cfg(test)]
#[path = "herdr_tests.rs"]
mod tests;
