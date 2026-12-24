//! The tuios adapter, verified on tuios 0.12.1 through its control protocol
//! (`tuios call <verb> <json>`). The pitfalls:
//!
//! - its panes also carry `HERDR_*` variables: tuios answers for herdr on a
//!   socket of its own, which the herdr adapter must leave alone
//!   ([`speaks_for_herdr`]);
//! - a server is named by `--server`, and the default one by an empty name;
//!   `TUIOS_SOCKET` only says which server a pane belongs to;
//! - a pane keeps its id when a server restart brings it back with another
//!   shell: a variable is believed only when the agent runs in that pane;
//! - there are no tabs: a new workspace holds what volee opens, so that no
//!   pane of the person gets smaller;
//! - a popup needs an attached client, and takes the keyboard: a command that
//!   is typed and not run opens in a window beside, without the focus.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::exec::{self, TIMEOUT};
use crate::owned::Owned;
use crate::process::{Processes, Ps, lineage};
use crate::shell;
use crate::{
    Endpoint, Found, How, Multiplexer, MuxError, Pane, Run, Shown, Vars, Whereabouts, find_program,
};

/// Talks to one tuios server. A trait so that tests need no tuios.
pub trait TuiosRunner: Send + Sync + Debug {
    /// Runs `tuios --server <server> call <verb> <params>` and returns its
    /// standard output: an answer, or an error, in JSON. `Err` when no server
    /// answered.
    fn call(&self, server: &str, verb: &str, params: &str) -> Result<String, String>;
    /// The program it runs, when it runs one.
    fn program(&self) -> Option<PathBuf> {
        None
    }
}

#[derive(Debug)]
struct TuiosCli {
    program: PathBuf,
    /// The server the client sits in, whose pane token it holds.
    own: Option<String>,
}

impl TuiosRunner for TuiosCli {
    fn program(&self) -> Option<PathBuf> {
        Some(self.program.clone())
    }

    fn call(&self, server: &str, verb: &str, params: &str) -> Result<String, String> {
        let mut command = Command::new(&self.program);
        if self.own.as_deref() != Some(server) {
            // The pane volee sits in says nothing to another server.
            for name in PANE_IDENTITY {
                command.env_remove(name);
            }
        }
        command.args(["--server", server, "call", verb, params]);
        let said = exec::answer(command, "", TIMEOUT)?;
        // A refusal is JSON on the standard output, with a failing exit code.
        if said.code == Some(0) || said.out.trim_start().starts_with('{') {
            return Ok(said.out);
        }
        let first = said.err.lines().next().unwrap_or("no answer").to_owned();
        Err(format!("tuios {verb}: {first}"))
    }
}

/// The variables that say which pane a program runs in.
const PANE_IDENTITY: &[&str] = &[
    "TUIOS_PANE_ID",
    "TUIOS_WINDOW_ID",
    "TUIOS_PANE_TOKEN",
    "TUIOS_SESSION",
    "TUIOS_SOCKET",
];

/// Whether the herdr socket in `env` is the one tuios answers on for herdr, next
/// to its own.
pub fn speaks_for_herdr(env: &Vars) -> bool {
    env.get("HERDR_SOCKET_PATH")
        .is_some_and(|socket| Path::new(socket).ends_with("tuios.sock.herdr"))
}

/// The server a pane with these variables is on: a name, empty for the
/// default server. `None` outside every pane.
fn server_of(env: &Vars) -> Option<String> {
    env.contains_key("TUIOS_PANE_ID")
        .then(|| env.get("TUIOS_SERVER").cloned().unwrap_or_default())
}

/// One window of `list-windows`.
#[derive(Debug)]
struct Row {
    id: String,
    session: String,
    workspace: String,
    cwd: String,
    /// Its own process: a shell, or the program it was opened with.
    pid: Option<u32>,
}

fn text(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn row(session: &str, window: &Value) -> Option<Row> {
    Some(Row {
        id: Some(text(window, "window_id")).filter(|id| !id.is_empty())?,
        session: session.to_owned(),
        workspace: window
            .get("workspace")
            .and_then(Value::as_u64)
            .map(|n| n.to_string())
            .unwrap_or_default(),
        cwd: text(window, "cwd"),
        pid: window
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|pid| u32::try_from(pid).ok())
            .filter(|pid| *pid > 0),
    })
}

/// Whether two directories are one: tuios names the real path, `/private/tmp`
/// for `/tmp`.
fn same_directory(a: &str, b: &Path) -> bool {
    let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    !a.is_empty() && (Path::new(a) == b || real(Path::new(a)) == real(b))
}

/// Why tuios refused, by its code when a caller acts on it.
#[derive(Debug)]
struct Refused {
    code: String,
    error: MuxError,
}

impl From<Refused> for MuxError {
    fn from(refused: Refused) -> Self {
        refused.error
    }
}

/// The tuios adapter.
#[derive(Debug)]
pub struct Tuios {
    runner: Box<dyn TuiosRunner>,
    processes: Box<dyn Processes>,
    /// The client's environment: which tuios it sits in, if any.
    env: Vars,
    owned: Owned,
}

impl Tuios {
    /// The adapter, when a `tuios` program is found on the client's `PATH`.
    pub fn detect(env: &Vars) -> Option<Self> {
        let program = find_program("tuios", env)?;
        let own = server_of(env);
        Some(Self::with(
            Box::new(TuiosCli { program, own }),
            Box::new(Ps),
            env.clone(),
        ))
    }

    /// An adapter over `runner` and `processes`, for tests.
    pub fn with(runner: Box<dyn TuiosRunner>, processes: Box<dyn Processes>, env: Vars) -> Self {
        Self {
            runner,
            processes,
            env,
            owned: Owned::default(),
        }
    }

    fn ask(&self, server: &str, verb: &str, params: &Value) -> Result<Value, Refused> {
        let failed = |why: String| Refused {
            code: String::new(),
            error: MuxError::Program(why),
        };
        let out = self
            .runner
            .call(server, verb, &params.to_string())
            .map_err(failed)?;
        let answer: Value = serde_json::from_str(&out)
            .map_err(|error| failed(format!("tuios answered with bad JSON: {error}")))?;
        match answer.get("error") {
            Some(error) => Err(Refused {
                code: text(error, "code"),
                error: MuxError::Program(format!("tuios {verb}: {}", text(error, "message"))),
            }),
            None => Ok(answer),
        }
    }

    /// The windows of one session.
    fn rows(&self, server: &str, session: &str) -> Result<Vec<Row>, Refused> {
        let list = self.ask(server, "list-windows", &json!({ "session": session }))?;
        Ok(list
            .get("windows")
            .and_then(Value::as_array)
            .map(|windows| windows.iter().filter_map(|w| row(session, w)).collect())
            .unwrap_or_default())
    }

    /// The windows of every session.
    fn all_rows(&self, server: &str) -> Result<Vec<Row>, Refused> {
        let list = self.ask(server, "list-sessions", &json!({}))?;
        let sessions: Vec<String> = list
            .get("sessions")
            .and_then(Value::as_array)
            .map(|sessions| sessions.iter().map(|s| text(s, "name")).collect())
            .unwrap_or_default();
        // A session that closed meanwhile has no window.
        Ok(sessions
            .iter()
            .flat_map(|session| self.rows(server, session).unwrap_or_default())
            .collect())
    }

    fn pane(server: &str, row: &Row) -> Pane {
        Pane {
            server: server.to_owned(),
            session: row.session.clone(),
            session_label: row.session.clone(),
            window: row.workspace.clone(),
            id: row.id.clone(),
        }
    }

    fn row_of(&self, pane: &Pane) -> Option<Row> {
        self.rows(&pane.server, &pane.session)
            .ok()?
            .into_iter()
            .find(|row| row.id == pane.id)
    }

    /// The server and the session of the pane the client sits in.
    fn here(&self) -> Option<(String, String)> {
        let server = server_of(&self.env)?;
        // Asked, when it can be: the window may have moved to another session.
        let id = self.env.get("TUIOS_PANE_ID")?;
        let named = self.env.get("TUIOS_SESSION").cloned().unwrap_or_default();
        let holds = |session: &str| {
            self.rows(&server, session)
                .is_ok_and(|rows| rows.iter().any(|row| &row.id == id))
        };
        if !named.is_empty() && holds(&named) {
            return Some((server, named));
        }
        let session = self
            .all_rows(&server)
            .ok()?
            .into_iter()
            .find(|row| &row.id == id)?
            .session;
        Some((server, session))
    }

    /// Opens a window and remembers it as volee's.
    fn open(&self, server: &str, session: &str, params: Value) -> Result<Pane, MuxError> {
        let mut params = params;
        params["session"] = json!(session);
        let answer = self.ask(server, "new-window", &params)?;
        self.opened(server, session, &answer)
    }

    fn opened(&self, server: &str, session: &str, answer: &Value) -> Result<Pane, MuxError> {
        let id = text(answer, "window_id");
        if id.is_empty() {
            return Err(MuxError::Program(
                "tuios did not say the new window".to_owned(),
            ));
        }
        let mut pane = Pane {
            server: server.to_owned(),
            session: session.to_owned(),
            session_label: session.to_owned(),
            window: String::new(),
            id,
        };
        let row = self.row_of(&pane);
        if let Some(row) = &row {
            pane.window.clone_from(&row.workspace);
        }
        self.owned.add(&pane, row.and_then(|row| row.pid));
        Ok(pane)
    }

    /// The first workspace of `session` that holds nothing.
    fn free_workspace(&self, server: &str, session: &str) -> Option<u64> {
        let list = self
            .ask(server, "list-workspaces", &json!({ "session": session }))
            .ok()?;
        list.get("workspaces")?
            .as_array()?
            .iter()
            .filter(|w| w.get("window_count").and_then(Value::as_u64) == Some(0))
            .filter(|w| w.get("current").and_then(Value::as_bool) != Some(true))
            .find_map(|w| w.get("workspace")?.as_u64())
    }

    /// `argv` with the person's `PATH`: a window gets the server's.
    fn with_path(&self, argv: &[String]) -> Vec<String> {
        let mut full = vec!["/usr/bin/env".to_owned()];
        if let Some(path) = self.env.get("PATH") {
            full.push(format!("PATH={path}"));
        }
        full.extend(argv.iter().cloned());
        full
    }
}

/// What a server says of a process that none of its panes runs.
const NOT_IN_A_PANE: &str = "window_not_found";
/// What it says when nobody shows the session a popup is for.
const NOBODY_LOOKS: &str = "needs_client";

impl Multiplexer for Tuios {
    fn name(&self) -> &'static str {
        "tuios"
    }

    // A server that is not running is found out by `locate`.
    fn available(&self) -> bool {
        true
    }

    fn current(&self, env: &Vars) -> bool {
        env.contains_key("TUIOS_PANE_ID")
    }

    fn serves(&self, pane: &Pane, env: &Vars) -> bool {
        server_of(env).is_some_and(|ours| ours == pane.server)
    }

    fn endpoint(&self, pane: &Pane) -> Option<Endpoint> {
        let words = [
            "--server",
            &pane.server,
            "pane-view",
            "-s",
            &pane.session,
            "-w",
            &pane.id,
        ];
        let program = self.runner.program()?.to_string_lossy().into_owned();
        Some(Endpoint::Viewer {
            argv: std::iter::once(program)
                .chain(words.iter().map(|word| (*word).to_owned()))
                .collect(),
            env: Vec::new(),
            unset: PANE_IDENTITY
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            process: self.row_of(pane)?.pid?,
        })
    }

    fn locate(&self, whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError> {
        let named = server_of(&whereabouts.env);
        let mut servers: Vec<String> = Vec::new();
        for server in [named.clone(), server_of(&self.env)].into_iter().flatten() {
            if !servers.contains(&server) {
                servers.push(server);
            }
        }
        // The default server is only asked when nothing names another.
        if servers.is_empty() {
            servers.push(self.env.get("TUIOS_SERVER").cloned().unwrap_or_default());
        }
        let starts: Vec<u32> = [whereabouts.pid, whereabouts.parent_pid]
            .into_iter()
            .flatten()
            .collect();
        let told = whereabouts.env.get("TUIOS_PANE_ID");
        if !starts.is_empty() {
            let line = lineage(&self.processes.parents(), &starts);
            for server in &servers {
                let resolved = match self.ask(server, "resolve-pane", &json!({ "pids": line })) {
                    Ok(resolved) => resolved,
                    // A server that does not answer has no pane of anybody.
                    Err(refused) if refused.code == NOT_IN_A_PANE || refused.code.is_empty() => {
                        continue;
                    }
                    Err(refused) => return Err(refused.into()),
                };
                let id = text(&resolved, "window_id");
                let how = if told == Some(&id) && named.as_ref() == Some(server) {
                    How::Variable
                } else {
                    How::Process
                };
                let session = text(&resolved, "session");
                let mut pane = Pane {
                    server: server.clone(),
                    session_label: session.clone(),
                    session,
                    window: String::new(),
                    id,
                };
                if let Some(row) = self.row_of(&pane) {
                    pane.window = row.workspace;
                }
                return Ok(Some(Found { pane, how }));
            }
        }
        let rows: Vec<(&String, Row)> = servers
            .iter()
            .flat_map(|server| {
                self.all_rows(server)
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |row| (server, row))
            })
            .collect();
        let mut here = rows
            .iter()
            .filter(|(_, row)| same_directory(&row.cwd, &whereabouts.cwd));
        // Without a process to check, the directory must agree.
        if starts.is_empty()
            && let Some((server, row)) = here
                .clone()
                .find(|(server, row)| told == Some(&row.id) && named.as_ref() == Some(*server))
        {
            return Ok(Some(Found {
                pane: Self::pane(server, row),
                how: How::Variable,
            }));
        }
        match (here.next(), here.next()) {
            (Some((server, row)), None) => Ok(Some(Found {
                pane: Self::pane(server, row),
                how: How::Directory,
            })),
            (Some(_), Some(_)) => Err(MuxError::Ambiguous("tuios")),
            _ => Ok(None),
        }
    }

    fn show(&self, pane: &Pane) -> Result<Shown, MuxError> {
        let server = pane.server.as_str();
        // Its workspace comes with it.
        self.ask(
            server,
            "focus-window",
            &json!({ "session": pane.session, "window": pane.id }),
        )?;
        if self.serves(pane, &self.env) {
            // Asked from a pane, tuios moves the client that shows this pane.
            self.ask(server, "switch-session", &json!({ "name": pane.session }))?;
            return Ok(Shown::OnScreen);
        }
        // From outside, no client is moved: only what it shows is said.
        let shown = self
            .ask(server, "list-sessions", &json!({}))?
            .get("sessions")
            .and_then(Value::as_array)
            .is_some_and(|sessions| {
                sessions.iter().any(|s| {
                    text(s, "name") == pane.session
                        && s.get("attached").and_then(Value::as_bool) == Some(true)
                })
            });
        if shown {
            return Ok(Shown::PaneOnly(format!(
                "the tuios client on session {} shows it now",
                pane.session
            )));
        }
        let command = self.attach_argv(pane).unwrap_or_default();
        Ok(Shown::AttachWith(shell::line(&command)?))
    }

    fn attach_argv(&self, pane: &Pane) -> Option<Vec<String>> {
        let mut argv = vec!["tuios".to_owned()];
        if !pane.server.is_empty() {
            argv.extend(["--server".to_owned(), pane.server.clone()]);
        }
        argv.extend(["attach".to_owned(), pane.session.clone()]);
        Some(argv)
    }

    fn float(&self, near: &Pane, cwd: &Path, argv: &[String], run: Run) -> Result<Pane, MuxError> {
        // Refused before anything opens.
        let line = shell::line(argv)?;
        let cwd = cwd.to_string_lossy();
        match run {
            Run::Typed => {
                let pane = self.open(
                    &near.server,
                    &near.session,
                    json!({ "cwd": cwd, "focus": false, "close_on_exit": true }),
                )?;
                let typed = self.ask(
                    &pane.server,
                    "send-text",
                    &json!({ "session": pane.session, "window": pane.id, "text": line }),
                );
                if let Err(refused) = typed {
                    let _ = self.close(&pane);
                    return Err(refused.into());
                }
                Ok(pane)
            }
            Run::Now => {
                let command = self.with_path(argv);
                let popup = self.ask(
                    &near.server,
                    "popup",
                    &json!({
                        "session": near.session, "command": command, "cwd": cwd,
                        "width": "90%", "height": "90%",
                    }),
                );
                match popup {
                    Ok(answer) => self.opened(&near.server, &near.session, &answer),
                    Err(refused) if refused.code == NOBODY_LOOKS => self.open(
                        &near.server,
                        &near.session,
                        json!({ "command": command, "cwd": cwd, "close_on_exit": true }),
                    ),
                    Err(refused) => Err(refused.into()),
                }
            }
        }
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
        let (server, own) = self
            .here()
            .ok_or_else(|| MuxError::Program("volee is not in a tuios session".to_owned()))?;
        let session = if group.is_empty() { &own } else { group };
        let mut params = json!({
            "name": name, "cwd": cwd.to_string_lossy(), "command": argv,
            "focus": false, "close_on_exit": true,
        });
        // With every workspace taken, it opens in the one that shows.
        let workspace = self.free_workspace(&server, session);
        if let Some(workspace) = workspace {
            params["workspace"] = json!(workspace);
        }
        let pane = self.open(&server, session, params)?;
        if let Some(workspace) = workspace {
            // A name is a help, not a condition.
            let _ = self.ask(
                &server,
                "set-workspace-name",
                &json!({ "session": session, "workspace": workspace, "name": name }),
            );
        }
        Ok(pane)
    }

    fn exists(&self, pane: &Pane) -> Result<bool, MuxError> {
        Ok(self
            .rows(&pane.server, &pane.session)?
            .iter()
            .any(|row| row.id == pane.id))
    }

    fn process(&self, pane: &Pane) -> Option<u32> {
        self.row_of(pane).and_then(|row| row.pid)
    }

    fn close(&self, pane: &Pane) -> Result<(), MuxError> {
        self.owned
            .check(pane, self.row_of(pane).and_then(|row| row.pid))?;
        self.ask(
            &pane.server,
            "close-window",
            &json!({ "session": pane.session, "window": pane.id }),
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tuios_tests.rs"]
mod tests;
