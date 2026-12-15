//! Where volee keeps its files, following the XDG base directories on
//! every platform (a CLI audience expects `~/.config`, also on macOS).

use std::path::PathBuf;

/// Where the state goes under `volee` in the XDG state home; the directory
/// above it is where volee 0.18 keeps its own.
const STATE_SUBDIR: &str = "daemon";

/// Every location volee uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// Configuration: `config.lua`, `rules.lua`, `repos.json`.
    pub config_dir: PathBuf,
    /// State: database, logs, hook token.
    pub state_dir: PathBuf,
    /// The daemon socket.
    pub socket: PathBuf,
}

/// The environment variable a wrapper sets to the name it was called by.
pub const COMMAND_ENV: &str = "VOLEE_COMMAND";

/// How the person calls this program: the `volee2` wrapper says its own name,
/// so that the commands volee suggests are the right ones. Plain `volee` could
/// be another version, with a daemon of its own. The daemon inherits it from
/// the command that started it.
pub fn command_name() -> String {
    std::env::var(COMMAND_ENV)
        .ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "volee".to_owned())
}

/// The home directory could not be determined.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("cannot find the home directory: set HOME, or VOLEE_CONFIG_DIR and VOLEE_STATE_DIR")]
pub struct NoHome;

impl Paths {
    /// Resolves the paths from environment variables, read through `env` so
    /// that tests never touch the real environment.
    ///
    /// | Path | Variables, in order |
    /// | --- | --- |
    /// | config | `VOLEE_CONFIG_DIR`, `$XDG_CONFIG_HOME/volee`, `~/.config/volee` |
    /// | state | `VOLEE_STATE_DIR`, `$XDG_STATE_HOME/volee/daemon`, `~/.local/state/volee/daemon` |
    /// | socket | `VOLEE_SOCKET`, `<state>/volee.sock` |
    ///
    /// The state directory and the socket are not those of volee 0.18, which
    /// keeps its database and its socket in `~/.local/state/volee` (or its
    /// socket in `$XDG_RUNTIME_DIR`): installing this volee over it leaves
    /// that database and a daemon that still runs alone.
    pub fn resolve(env: impl Fn(&str) -> Option<String>) -> Result<Self, NoHome> {
        let var = |name: &str| {
            env(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let home = var("HOME");
        let under_home = |relative: &str| home.as_ref().map(|home| home.join(relative));
        let pick = |own: &str, xdg: &str, fallback: &str| {
            var(own)
                .or_else(|| var(xdg).map(|dir| dir.join("volee")))
                .or_else(|| under_home(fallback))
                .ok_or(NoHome)
        };
        let config_dir = pick("VOLEE_CONFIG_DIR", "XDG_CONFIG_HOME", ".config/volee")?;
        let state_dir = var("VOLEE_STATE_DIR")
            .or_else(|| var("XDG_STATE_HOME").map(|dir| dir.join("volee").join(STATE_SUBDIR)))
            .or_else(|| under_home(".local/state/volee").map(|dir| dir.join(STATE_SUBDIR)))
            .ok_or(NoHome)?;
        let socket = var("VOLEE_SOCKET").unwrap_or_else(|| state_dir.join("volee.sock"));
        Ok(Self {
            config_dir,
            state_dir,
            socket,
        })
    }

    /// Resolves the paths from the process environment.
    pub fn from_env() -> Result<Self, NoHome> {
        Self::resolve(|name| std::env::var(name).ok())
    }

    /// Paths rooted in one directory, for tests and isolated runs.
    pub fn rooted(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            config_dir: root.join("config"),
            state_dir: root.join("state"),
            socket: root.join("volee.sock"),
        }
    }

    /// The configuration file.
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.lua")
    }

    /// The database.
    pub fn database(&self) -> PathBuf {
        self.state_dir.join("volee.db")
    }

    /// The token that authenticates Claude Code's `http` hooks to the
    /// daemon: created by the first command that needs it, readable by the
    /// owner only.
    pub fn hook_token_file(&self) -> PathBuf {
        self.state_dir.join("hook-token")
    }

    /// The database volee 0.18 would have beside the default state directory;
    /// `None` when the state directory is one the person chose.
    pub fn earlier_database(&self) -> Option<PathBuf> {
        (self.state_dir.file_name()? == STATE_SUBDIR)
            .then(|| self.state_dir.parent())?
            .map(|dir| dir.join("volee.db"))
    }

    /// The daemon's logs.
    pub fn log_dir(&self) -> PathBuf {
        self.state_dir.join("logs")
    }

    /// The lock that keeps a single daemon running.
    pub fn lock_file(&self) -> PathBuf {
        self.state_dir.join("daemon.lock")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn resolve(vars: &[(&str, &str)]) -> Result<Paths, NoHome> {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Paths::resolve(|name| map.get(name).cloned())
    }

    #[test]
    fn defaults_follow_xdg_under_home() {
        let paths = resolve(&[("HOME", "/home/ada")]).unwrap();
        assert_eq!(paths.config_dir, PathBuf::from("/home/ada/.config/volee"));
        assert_eq!(
            paths.state_dir,
            PathBuf::from("/home/ada/.local/state/volee/daemon")
        );
        assert_eq!(
            paths.socket,
            PathBuf::from("/home/ada/.local/state/volee/daemon/volee.sock")
        );
        assert_eq!(
            paths.database(),
            PathBuf::from("/home/ada/.local/state/volee/daemon/volee.db")
        );
    }

    #[test]
    fn xdg_variables_win_over_home() {
        let paths = resolve(&[
            ("HOME", "/home/ada"),
            ("XDG_CONFIG_HOME", "/cfg"),
            ("XDG_STATE_HOME", "/st"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
        ])
        .unwrap();
        assert_eq!(paths.config_dir, PathBuf::from("/cfg/volee"));
        assert_eq!(paths.state_dir, PathBuf::from("/st/volee/daemon"));
        assert_eq!(paths.socket, PathBuf::from("/st/volee/daemon/volee.sock"));
    }

    #[test]
    fn volee_variables_win_over_everything() {
        let paths = resolve(&[
            ("HOME", "/home/ada"),
            ("XDG_STATE_HOME", "/st"),
            ("VOLEE_STATE_DIR", "/tmp/volee-state"),
            ("VOLEE_SOCKET", "/tmp/v.sock"),
        ])
        .unwrap();
        assert_eq!(paths.state_dir, PathBuf::from("/tmp/volee-state"));
        assert_eq!(paths.socket, PathBuf::from("/tmp/v.sock"));
    }

    #[test]
    fn empty_variables_are_ignored() {
        let paths = resolve(&[("HOME", "/h"), ("XDG_CONFIG_HOME", "")]).unwrap();
        assert_eq!(paths.config_dir, PathBuf::from("/h/.config/volee"));
    }

    #[test]
    fn neither_the_database_nor_the_socket_is_where_0_18_keeps_them() {
        // What volee 0.18 resolves for the same environment.
        for (vars, state, socket) in [
            (
                vec![("HOME", "/h")],
                "/h/.local/state/volee",
                "/h/.local/state/volee/volee.sock",
            ),
            (
                vec![("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/u")],
                "/h/.local/state/volee",
                "/run/u/volee.sock",
            ),
            (
                vec![("HOME", "/h"), ("XDG_STATE_HOME", "/st")],
                "/st/volee",
                "/st/volee/volee.sock",
            ),
        ] {
            let paths = resolve(&vars).unwrap();
            let state = PathBuf::from(state);
            assert_ne!(paths.database(), state.join("volee.db"), "{vars:?}");
            assert_ne!(paths.lock_file(), state.join("daemon.lock"), "{vars:?}");
            assert_ne!(paths.socket, PathBuf::from(socket), "{vars:?}");
            assert_eq!(paths.earlier_database(), Some(state.join("volee.db")));
        }
        let chosen = resolve(&[("HOME", "/h"), ("VOLEE_STATE_DIR", "/elsewhere")]).unwrap();
        assert_eq!(chosen.earlier_database(), None);
    }

    #[test]
    fn no_home_is_an_error() {
        assert_eq!(resolve(&[]), Err(NoHome));
    }
}
