//! The port the daemon receives Claude Code's hooks on.
//!
//! A person who names one in `config.lua` gets it, taken or not. Otherwise
//! the port is chosen once and remembered in the state directory, so that the
//! hook files written with it stay right across restarts: the default
//! ([`DEFAULT_HOOK_PORT`]) when it is free, else a free one the system hands
//! out.

use std::fs;
use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{DEFAULT_HOOK_PORT, Hooks};

/// The file of the state directory that holds the chosen port.
pub const FILE: &str = "hook-port";

/// How many times, 100 ms apart, the daemon waits for its remembered port to
/// come free (the daemon it replaces may still be closing it).
const WAIT_TURNS: u32 = 20;

/// Where the port comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// `hooks.port` of `config.lua`.
    Configured,
    /// The default port, free when it was chosen.
    Default,
    /// A free port, the default being taken when it was chosen.
    Free,
}

/// The port in use, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookPort {
    /// The port on 127.0.0.1.
    pub port: u16,
    /// Where it comes from.
    pub source: Source,
    /// Whether it was remembered from an earlier start, not chosen now.
    pub remembered: bool,
    /// Whether nothing was written: the daemon chooses when it starts.
    looked: bool,
    /// The default port, for the sentence that says why.
    default: u16,
}

impl HookPort {
    /// One sentence that says why this is the port.
    #[must_use]
    pub fn why(&self) -> String {
        let when = if self.remembered {
            "remembered from an earlier start"
        } else if self.looked {
            "the daemon chooses when it starts"
        } else {
            "chosen now and remembered"
        };
        match self.source {
            Source::Configured => "set by `hooks.port` in config.lua".to_owned(),
            Source::Default => format!("the default port, free ({when})"),
            Source::Free => format!(
                "a free port: the default {} was taken ({when}; \
                 name one with `hooks.port` in config.lua to choose)",
                self.default
            ),
        }
    }
}

/// Why no port could be found.
#[derive(Debug, thiserror::Error)]
pub enum PortError {
    /// Not one port on 127.0.0.1 could be bound.
    #[error(
        "cannot find a port to receive hooks on 127.0.0.1: {0}; free a port or set `[hooks] port`"
    )]
    NoneFree(io::Error),
    /// The choice could not be remembered.
    #[error("cannot remember the hook port in {path}: {source}")]
    Remember {
        /// The file.
        path: PathBuf,
        /// What failed.
        source: io::Error,
    },
}

/// Who asks: the daemon checks that the port it will listen on is free, a
/// client trusts what was remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// The daemon, about to bind.
    Daemon,
    /// A command that writes hooks or launches: the setup, `volee launch`.
    Client,
    /// A diagnosis (`volee doctor`, `volee agents status`): it says the port
    /// that would be chosen and remembers nothing.
    Look,
}

/// The hook port of `hooks`, the state directory being `state_dir`.
///
/// # Errors
///
/// When no port can be bound or the choice cannot be written.
pub fn resolve(hooks: &Hooks, state_dir: &Path, asker: Asker) -> Result<HookPort, PortError> {
    resolve_with(hooks, state_dir, asker, DEFAULT_HOOK_PORT)
}

/// [`resolve`] with another default port, for tests.
///
/// # Errors
///
/// As [`resolve`].
pub fn resolve_with(
    hooks: &Hooks,
    state_dir: &Path,
    asker: Asker,
    default: u16,
) -> Result<HookPort, PortError> {
    if hooks.port_configured {
        return Ok(HookPort {
            port: hooks.port,
            source: Source::Configured,
            remembered: false,
            looked: false,
            default,
        });
    }
    let file = state_dir.join(FILE);
    if let Some((port, source)) = read(&file) {
        let kept = HookPort {
            port,
            source,
            remembered: true,
            looked: false,
            default,
        };
        if asker != Asker::Daemon || wait_free(port) {
            return Ok(kept);
        }
    }
    let (port, source) = if is_free(default) {
        (default, Source::Default)
    } else {
        (free().map_err(PortError::NoneFree)?, Source::Free)
    };
    if asker != Asker::Look {
        remember(&file, port, source)?;
    }
    Ok(HookPort {
        port,
        source,
        remembered: false,
        looked: asker == Asker::Look,
        default,
    })
}

fn read(file: &Path) -> Option<(u16, Source)> {
    let text = fs::read_to_string(file).ok()?;
    let mut words = text.split_whitespace();
    let port = words
        .next()?
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0)?;
    let source = match words.next() {
        Some("free") => Source::Free,
        _ => Source::Default,
    };
    Some((port, source))
}

fn remember(file: &Path, port: u16, source: Source) -> Result<(), PortError> {
    let word = if source == Source::Free {
        "free"
    } else {
        "default"
    };
    let failed = |source| PortError::Remember {
        path: file.to_owned(),
        source,
    };
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    let temporary = file.with_extension("tmp");
    fs::write(&temporary, format!("{port} {word}\n")).map_err(failed)?;
    fs::rename(&temporary, file).map_err(failed)
}

fn is_free(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

fn wait_free(port: u16) -> bool {
    for turn in 0..WAIT_TURNS {
        if is_free(port) {
            return true;
        }
        if turn + 1 < WAIT_TURNS {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    false
}

fn free() -> io::Result<u16> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unset() -> Hooks {
        Hooks::default()
    }

    /// A port that is taken for as long as the listener lives.
    fn taken() -> (TcpListener, u16) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        (listener, port)
    }

    #[test]
    fn a_named_port_is_used_even_when_taken() {
        let dir = tempfile::tempdir().unwrap();
        let (_held, port) = taken();
        let hooks = Hooks {
            port,
            port_configured: true,
            ..Hooks::default()
        };
        let chosen = resolve(&hooks, dir.path(), Asker::Daemon).unwrap();
        assert_eq!((chosen.port, chosen.source), (port, Source::Configured));
        assert!(!dir.path().join(FILE).exists());
    }

    #[test]
    fn the_default_is_taken_when_it_is_free_and_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let (held, port) = taken();
        drop(held);
        let chosen = resolve_with(&unset(), dir.path(), Asker::Daemon, port).unwrap();
        assert_eq!((chosen.port, chosen.source), (port, Source::Default));
        assert!(!chosen.remembered);
        let again = resolve_with(&unset(), dir.path(), Asker::Client, port).unwrap();
        assert_eq!(again.port, port);
        assert!(again.remembered);
    }

    #[test]
    fn a_taken_default_gives_a_free_port_that_stays_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let (_held, default) = taken();
        let first = resolve_with(&unset(), dir.path(), Asker::Daemon, default).unwrap();
        assert_eq!(first.source, Source::Free);
        assert_ne!(first.port, default);
        assert!(first.why().contains("was taken"), "{}", first.why());
        // Across restarts, and for the commands that write hook files.
        for asker in [Asker::Daemon, Asker::Client] {
            let next = resolve_with(&unset(), dir.path(), asker, default).unwrap();
            assert_eq!(next.port, first.port);
            assert!(next.remembered);
        }
    }

    #[test]
    fn a_client_without_a_daemon_chooses_like_the_daemon_would() {
        let dir = tempfile::tempdir().unwrap();
        let (_held, default) = taken();
        let by_client = resolve_with(&unset(), dir.path(), Asker::Client, default).unwrap();
        let by_daemon = resolve_with(&unset(), dir.path(), Asker::Daemon, default).unwrap();
        assert_eq!(by_client.port, by_daemon.port);
    }

    #[test]
    fn a_look_says_the_port_and_remembers_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let (held, port) = taken();
        drop(held);
        let seen = resolve_with(&unset(), &state, Asker::Look, port).unwrap();
        assert_eq!((seen.port, seen.source), (port, Source::Default));
        assert!(seen.why().contains("when it starts"), "{}", seen.why());
        assert!(!state.exists());
    }

    #[test]
    fn a_remembered_port_that_is_taken_now_is_replaced_by_the_daemon_only() {
        let dir = tempfile::tempdir().unwrap();
        let (_held, port) = taken();
        fs::write(dir.path().join(FILE), format!("{port} free\n")).unwrap();
        let client = resolve_with(&unset(), dir.path(), Asker::Client, port).unwrap();
        assert_eq!(client.port, port);
        // The default is the same taken port: a free one is found.
        let daemon = resolve_with(&unset(), dir.path(), Asker::Daemon, port).unwrap();
        assert_ne!(daemon.port, port);
        let stored = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(stored.starts_with(&daemon.port.to_string()), "{stored}");
    }

    #[test]
    fn an_unreadable_file_is_chosen_again() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE), "not a port").unwrap();
        let (held, port) = taken();
        drop(held);
        let chosen = resolve_with(&unset(), dir.path(), Asker::Client, port).unwrap();
        assert_eq!(chosen.port, port);
    }

    #[test]
    fn the_state_directory_is_created_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("a/b");
        let (held, port) = taken();
        drop(held);
        resolve_with(&unset(), &state, Asker::Client, port).unwrap();
        assert!(state.join(FILE).is_file());
    }
}
