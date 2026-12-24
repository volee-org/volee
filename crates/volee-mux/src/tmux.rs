//! The tmux adapter, verified on tmux 3.8. The pitfalls:
//!
//! - an argument that ends in `;` ends the command for tmux, even in an
//!   argument list: it is written `\;`;
//! - a single command argument goes through a shell: there are always two;
//! - `list-panes` needs `-u` and tabs, or paths are not readable;
//! - pane ids are reused: a variable is believed only when the pane's shell
//!   is an ancestor of the agent.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::exec::{self, TIMEOUT};
use crate::owned::Owned;
use crate::process::{Processes, Ps, lineage};
use crate::shell;
use crate::{
    Endpoint, Found, How, Multiplexer, MuxError, Pane, Run, Shown, Vars, Whereabouts, find_program,
};

/// The columns of `list-panes`, the path last.
const PANES: &str = "#{pane_id}\t#{pane_pid}\t#{session_name}\t#{window_index}\t#{window_name}\t#{pane_floating_flag}\t#{pane_current_path}";
/// The columns of `list-clients`.
const CLIENTS: &str = "#{client_name}\t#{client_session}\t#{window_index}\t#{pane_id}\t#{client_activity}\t#{client_flags}";

/// Runs the tmux command line on one server. A trait so that tests need no
/// tmux.
pub trait TmuxRunner: Send + Sync + Debug {
    /// Runs `tmux <args>` on the server of `socket`; an empty socket is the
    /// default one.
    fn run(&self, socket: &str, args: &[String]) -> Result<String, String>;
    /// The program it runs, when it runs one.
    fn program(&self) -> Option<PathBuf> {
        None
    }
}

#[derive(Debug)]
struct TmuxCli(PathBuf);

impl TmuxRunner for TmuxCli {
    fn program(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn run(&self, socket: &str, args: &[String]) -> Result<String, String> {
        let mut command = Command::new(&self.0);
        command.arg("-u");
        if !socket.is_empty() {
            command.args(["-S", socket]);
        }
        command.args(args);
        exec::run(command, "", TIMEOUT)
            .map_err(|why| format!("tmux {}: {why}", args.first().map_or("", String::as_str)))
    }
}

/// Whether the tmux of `env` passes `shift+enter` to a program that asks for
/// it, written in a way volee reads. That takes `extended-keys` and
/// `extended-keys-format csi-u`: in tmux's default format (`xterm`) the key
/// would be lost, so it must not be asked for (measured on tmux 3.8).
pub fn tells_keys_apart(env: &Vars) -> bool {
    let Some(tmux) = find_program("tmux", env) else {
        return false;
    };
    let socket = socket_of(env).unwrap_or_default();
    options_tell_keys_apart(&TmuxCli(tmux), &socket)
}

fn options_tell_keys_apart(tmux: &dyn TmuxRunner, socket: &str) -> bool {
    let option = |name: &str| {
        tmux.run(
            socket,
            &["show-options".to_owned(), "-sv".to_owned(), name.to_owned()],
        )
        .map(|value| value.trim().to_owned())
        .unwrap_or_default()
    };
    matches!(option("extended-keys").as_str(), "on" | "always")
        && option("extended-keys-format") == "csi-u"
}

#[derive(Debug, PartialEq, Eq)]
struct Row {
    id: String,
    shell: u32,
    session: String,
    window: String,
    cwd: String,
}

fn parse_panes(out: &str) -> Vec<Row> {
    out.lines()
        .filter_map(|line| {
            let mut columns = line.splitn(7, '\t');
            let id = columns.next()?.to_owned();
            let shell = columns.next()?.parse().ok()?;
            let session = columns.next()?.to_owned();
            let window = columns.next()?.to_owned();
            let cwd = columns.nth(2)?.to_owned();
            Some(Row {
                id,
                shell,
                session,
                window,
                cwd,
            })
        })
        .collect()
}

#[derive(Debug)]
struct Client {
    name: String,
    session: String,
    activity: u64,
}

fn parse_clients(out: &str) -> Vec<Client> {
    out.lines()
        .filter_map(|line| {
            let mut columns = line.split('\t');
            Some(Client {
                name: columns.next()?.to_owned(),
                session: columns.next()?.to_owned(),
                activity: columns.nth(2)?.parse().ok()?,
            })
        })
        .collect()
}

/// The socket in a `TMUX` variable: `<socket>,<server pid>,<session>`.
fn socket_of(env: &Vars) -> Option<String> {
    let socket = env.get("TMUX")?.split(',').next()?;
    (!socket.is_empty()).then(|| socket.to_owned())
}

fn same_socket(a: &str, b: &str) -> bool {
    let real = |socket: &str| std::fs::canonicalize(socket).unwrap_or_else(|_| socket.into());
    a == b || real(a) == real(b)
}

/// An argument as tmux takes it literally: a final `;` would end the command.
fn literal(argument: &str) -> String {
    match argument.strip_suffix(';') {
        Some(head) => format!("{head}\\;"),
        None => argument.to_owned(),
    }
}

/// The command of a new pane: at least two arguments, so that tmux runs it
/// itself instead of a shell, each one literal.
fn command_of(argv: &[String]) -> Vec<String> {
    let mut command = Vec::new();
    if argv.len() == 1 {
        command.push("/usr/bin/env".to_owned());
    }
    command.extend(argv.iter().map(|a| literal(a)));
    command
}

/// The tmux adapter.
#[derive(Debug)]
pub struct Tmux {
    runner: Box<dyn TmuxRunner>,
    processes: Box<dyn Processes>,
    /// The client's environment: which tmux it sits in, if any.
    env: Vars,
    owned: Owned,
}

impl Tmux {
    /// The adapter, when a `tmux` program is found on the client's `PATH`.
    pub fn detect(env: &Vars) -> Option<Self> {
        let bin = find_program("tmux", env)?;
        Some(Self::with(
            Box::new(TmuxCli(bin)),
            Box::new(Ps),
            env.clone(),
        ))
    }

    /// An adapter over `runner` and `processes`, for tests.
    pub fn with(runner: Box<dyn TmuxRunner>, processes: Box<dyn Processes>, env: Vars) -> Self {
        Self {
            runner,
            processes,
            env,
            owned: Owned::default(),
        }
    }

    fn call(&self, socket: &str, args: &[&str]) -> Result<String, MuxError> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        self.runner.run(socket, &args).map_err(MuxError::Program)
    }

    fn rows(&self, socket: &str) -> Result<Vec<Row>, MuxError> {
        Ok(parse_panes(
            &self.call(socket, &["list-panes", "-a", "-F", PANES])?,
        ))
    }

    fn pane(socket: &str, row: &Row) -> Pane {
        Pane {
            server: socket.to_owned(),
            session: row.session.clone(),
            session_label: row.session.clone(),
            window: row.window.clone(),
            id: row.id.clone(),
        }
    }

    /// The pane of the client, when it sits in the server of `socket`.
    fn own_pane(&self, socket: &str) -> Option<&str> {
        let ours = socket_of(&self.env)?;
        (socket.is_empty() || same_socket(&ours, socket))
            .then(|| self.env.get("TMUX_PANE").map(String::as_str))
            .flatten()
    }

    fn display(&self, socket: &str, target: &str, format: &str) -> Result<String, MuxError> {
        Ok(self
            .call(socket, &["display-message", "-p", "-t", target, format])?
            .trim()
            .to_owned())
    }

    fn shell_of(&self, socket: &str, id: &str) -> Option<u32> {
        self.rows(socket)
            .ok()?
            .into_iter()
            .find(|row| row.id == id)
            .map(|row| row.shell)
    }

    fn opened(&self, socket: &str, out: &str) -> Result<Pane, MuxError> {
        let id = out.trim();
        if !id.starts_with('%') {
            return Err(MuxError::Program(
                "tmux did not say the new pane".to_owned(),
            ));
        }
        let row = self.rows(socket)?.into_iter().find(|row| row.id == id);
        let pane = row.as_ref().map_or_else(
            || Pane {
                server: socket.to_owned(),
                id: id.to_owned(),
                ..Pane::default()
            },
            |row| Self::pane(socket, row),
        );
        self.owned.add(&pane, row.map(|row| row.shell));
        Ok(pane)
    }

    /// A floating pane where tmux has them (3.7), else a split below.
    fn new_pane(
        &self,
        near: &Pane,
        cwd: &str,
        command: &[String],
        focused: bool,
    ) -> Result<Pane, MuxError> {
        let args = |verb: &str| {
            let mut args = vec![
                verb.to_owned(),
                "-P".to_owned(),
                "-F".to_owned(),
                "#{pane_id}".to_owned(),
                "-t".to_owned(),
                near.id.clone(),
                "-c".to_owned(),
                literal(cwd),
            ];
            if !focused {
                args.push("-d".to_owned());
            }
            if !command.is_empty() {
                args.push("--".to_owned());
                args.extend(command.iter().cloned());
            }
            args
        };
        let out = match self.runner.run(&near.server, &args("new-pane")) {
            Err(why) if why.contains("unknown command") => {
                self.runner.run(&near.server, &args("split-window"))
            }
            other => other,
        }
        .map_err(MuxError::Program)?;
        self.opened(&near.server, &out)
    }
}

impl Multiplexer for Tmux {
    fn name(&self) -> &'static str {
        "tmux"
    }

    // A server that is not running is found out by `locate`.
    fn available(&self) -> bool {
        true
    }

    fn current(&self, env: &Vars) -> bool {
        env.contains_key("TMUX") && env.contains_key("TMUX_PANE")
    }

    fn endpoint(&self, pane: &Pane) -> Option<Endpoint> {
        self.runner.program().map(|program| Endpoint::Tmux {
            program,
            socket: pane.server.clone(),
        })
    }

    fn serves(&self, pane: &Pane, env: &Vars) -> bool {
        self.current(env) && socket_of(env).is_some_and(|ours| same_socket(&ours, &pane.server))
    }

    fn locate(&self, whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError> {
        let named = socket_of(&whereabouts.env);
        let mut sockets: Vec<String> = Vec::new();
        for socket in [named.clone(), socket_of(&self.env), Some(String::new())]
            .into_iter()
            .flatten()
        {
            // The default server is only asked when nothing names another.
            if socket.is_empty() && !sockets.is_empty() {
                continue;
            }
            if !sockets.iter().any(|s| same_socket(s, &socket)) {
                sockets.push(socket);
            }
        }
        // A server that does not answer has no pane of anybody.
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
        if let (Some(socket), Some(id)) = (&named, whereabouts.env.get("TMUX_PANE"))
            && let Some((socket, row)) = panes.iter().find(|(s, row)| {
                same_socket(s, socket)
                    && &row.id == id
                    // Without a process to check, the directory must agree.
                    && if starts.is_empty() {
                        row.cwd == cwd
                    } else {
                        line.contains(&row.shell)
                    }
            })
        {
            return found(socket, row, How::Variable);
        }
        // The nearest ancestor wins.
        for pid in &line {
            if let Some((socket, row)) = panes.iter().find(|(_, row)| row.shell == *pid) {
                return found(socket, row, How::Process);
            }
        }
        let mut here = panes.iter().filter(|(_, row)| row.cwd == cwd);
        match (here.next(), here.next()) {
            (Some((socket, row)), None) => found(socket, row, How::Directory),
            (Some(_), Some(_)) => Err(MuxError::Ambiguous("tmux")),
            _ => Ok(None),
        }
    }

    fn show(&self, pane: &Pane) -> Result<Shown, MuxError> {
        let socket = pane.server.as_str();
        let clients = parse_clients(&self.call(socket, &["list-clients", "-F", CLIENTS])?);
        let inside = self.own_pane(socket);
        let session = match inside {
            // The client volee runs in, whatever it shows now.
            Some(own) => self.display(socket, own, "#{session_name}")?,
            // From outside, only a client that already shows that session is
            // moved: taking another one would change what it is looking at.
            None => pane.session.clone(),
        };
        let client = clients
            .iter()
            .filter(|c| c.session == session)
            .max_by_key(|c| c.activity);
        let Some(client) = client else {
            let command = self.attach_argv(pane).unwrap_or_default();
            return Ok(Shown::AttachWith(shell::line(&command)?));
        };
        self.call(
            socket,
            &["switch-client", "-c", &client.name, "-t", &pane.id],
        )?;
        Ok(if inside.is_some() {
            Shown::OnScreen
        } else {
            Shown::PaneOnly(format!("the tmux client on {} shows it now", client.name))
        })
    }

    fn attach_argv(&self, pane: &Pane) -> Option<Vec<String>> {
        let mut argv = vec!["tmux".to_owned()];
        if !pane.server.is_empty() {
            argv.extend(["-S".to_owned(), pane.server.clone()]);
        }
        argv.extend(["attach".to_owned(), "-t".to_owned(), pane.id.clone()]);
        Some(argv)
    }

    fn float(&self, near: &Pane, cwd: &Path, argv: &[String], run: Run) -> Result<Pane, MuxError> {
        let cwd = cwd.to_string_lossy();
        match run {
            Run::Typed => {
                let line = shell::line(argv)?;
                let pane = self.new_pane(near, &cwd, &[], false)?;
                self.call(
                    &pane.server,
                    &["send-keys", "-t", &pane.id, "-l", "--", &literal(&line)],
                )?;
                Ok(pane)
            }
            Run::Now => {
                if argv.is_empty() {
                    return Err(MuxError::Program("nothing to run".to_owned()));
                }
                // The pane gets the server's environment: the person's PATH
                // is given to it.
                let mut full = vec!["/usr/bin/env".to_owned()];
                if let Some(path) = self.env.get("PATH") {
                    full.push(format!("PATH={path}"));
                }
                full.extend(argv.iter().cloned());
                self.new_pane(near, &cwd, &command_of(&full), true)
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
        let socket = socket_of(&self.env).unwrap_or_default();
        // Sessions are targeted by id: a name may hold `:`, and `pro` also
        // matches `proj`.
        let session = if group.is_empty() {
            let own = self
                .own_pane(&socket)
                .ok_or_else(|| MuxError::Program("volee is not in a tmux session".to_owned()))?;
            self.display(&socket, own, "#{session_id}")?
        } else {
            let sessions = self.call(
                &socket,
                &["list-sessions", "-F", "#{session_id}\t#{session_name}"],
            )?;
            sessions
                .lines()
                .filter_map(|line| line.split_once('\t'))
                .find(|(_, name)| *name == group)
                .map(|(id, _)| id.to_owned())
                .ok_or_else(|| MuxError::Program(format!("no tmux session {group}")))?
        };
        let mut words = vec![
            "new-window".to_owned(),
            "-d".to_owned(),
            "-P".to_owned(),
            "-F".to_owned(),
            "#{pane_id}".to_owned(),
            "-t".to_owned(),
            format!("{session}:"),
            "-n".to_owned(),
            literal(name),
            "-c".to_owned(),
            literal(&cwd.to_string_lossy()),
            "--".to_owned(),
        ];
        words.extend(command_of(argv));
        let out = self
            .runner
            .run(&socket, &words)
            .map_err(MuxError::Program)?;
        self.opened(&socket, &out)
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
        self.call(&pane.server, &["kill-pane", "-t", &pane.id])
            .map(|_| ())
    }
}

#[cfg(test)]
#[path = "tmux_tests.rs"]
mod tests;
