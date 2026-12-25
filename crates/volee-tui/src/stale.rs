//! A window that is older than what is installed (ADR 0029).
//!
//! A terminal window can stay open for days while volee is updated under it.
//! Its code is the code of the day it started: a fixed bug stays in it. Three
//! versions are compared, all of them as `--version` prints them (the number,
//! then the commit when the build knew it):
//!
//! - the **window**'s own, fixed at build time;
//! - the **daemon**'s, asked of the running daemon;
//! - the **installed** one, the file on disk that the command the person types
//!   would run, asked with `--version`.
//!
//! This module only decides and words the warning; asking is in `run`. It
//! never closes or restarts anything: it says what is different and what to
//! do. An old window is quit (`q`) and `volee` run again; when the window is
//! what is installed, a new one would say the same, and the daemon is what to
//! restart.

use std::path::{Path, PathBuf};

/// What differs, when something does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    /// This window's version.
    pub window: String,
    /// The running daemon's, when it answered.
    pub daemon: Option<String>,
    /// The installed program's, when it answered.
    pub installed: Option<String>,
}

/// `Some` when the daemon or the installed program has another version than
/// this window. A version that could not be read is not a difference: nothing
/// is said on a guess.
#[must_use]
pub fn compare(window: &str, daemon: Option<&str>, installed: Option<&str>) -> Option<Stale> {
    let window = window.trim();
    let differs = |other: Option<&str>| other.map(str::trim).is_some_and(|v| v != window);
    (differs(daemon) || differs(installed)).then(|| Stale {
        window: window.to_owned(),
        daemon: daemon.map(|v| v.trim().to_owned()),
        installed: installed.map(|v| v.trim().to_owned()),
    })
}

impl Stale {
    /// The warning, worded for `width` columns: the fullest wording that
    /// fits, always with this window's version and the other one, and what to
    /// do.
    #[must_use]
    pub fn line(&self, width: u16) -> String {
        let room = usize::from(width);
        if let Some(daemon) = self.old_daemon() {
            return self.restart(daemon, room);
        }
        // The version the person has now: the installed one, else the daemon's.
        let now = self.installed.as_deref().or(self.daemon.as_deref());
        let mut candidates = vec![format!(
            "old window {}, {}. Quit (q) and run volee again.",
            self.window,
            self.others(false)
        )];
        // The same, without the commits.
        candidates.push(format!(
            "old window {}, {}. Quit (q) and run volee again.",
            short(&self.window),
            self.others(true)
        ));
        if let Some(now) = now {
            candidates.push(format!(
                "old window {} · now {}. Press q, then run volee again.",
                short(&self.window),
                short(now)
            ));
            candidates.push(format!(
                "old window {} · now {} · q, run volee again",
                short(&self.window),
                short(now)
            ));
        }
        candidates.push("old window · q, run volee again".to_owned());
        fullest(&candidates, room)
    }

    /// The daemon's version, when it is the one to restart: the window is what
    /// is installed or, when that could not be read, has the higher number.
    fn old_daemon(&self) -> Option<&str> {
        let daemon = self.daemon.as_deref().filter(|v| *v != self.window)?;
        let current = match &self.installed {
            Some(installed) => *installed == self.window,
            None => number(daemon) < number(&self.window),
        };
        current.then_some(daemon)
    }

    fn restart(&self, daemon: &str, room: usize) -> String {
        let command = volee_proto::rpc::restart();
        // Two builds of one number differ by their commit only.
        let (daemon, window) = if short(daemon) == short(&self.window) {
            (daemon, self.window.as_str())
        } else {
            (short(daemon), short(&self.window))
        };
        let candidates = [
            format!(
                "daemon {daemon}, volee {window}. Run {command} in a terminal: your agents keep \
                 running."
            ),
            format!("daemon {daemon}, volee {window}. Run {command}"),
            format!("daemon {} · {command}", short(daemon)),
            format!("old daemon · {command}"),
            // Typed by a long path, the command would be cut: never half of it.
            "old daemon · daemon stop, then daemon start".to_owned(),
        ];
        fullest(&candidates, room)
    }

    /// `installed 0.21.0, daemon 0.20.1`: what is not this window, in words.
    fn others(&self, numbers: bool) -> String {
        let said = |version: &String| {
            if numbers {
                short(version).to_owned()
            } else {
                version.clone()
            }
        };
        let mut parts = Vec::new();
        if let Some(installed) = &self.installed {
            parts.push(format!("installed {}", said(installed)));
        }
        if let Some(daemon) = &self.daemon {
            parts.push(format!("daemon {}", said(daemon)));
        }
        parts.join(", ")
    }
}

/// The first wording that fits `room` columns, else the last one.
fn fullest(candidates: &[String], room: usize) -> String {
    let fits = |text: &&String| unicode_width::UnicodeWidthStr::width(text.as_str()) <= room;
    candidates
        .iter()
        .find(fits)
        .or(candidates.last())
        .cloned()
        .unwrap_or_default()
}

/// The parts of a version number, to order two of them.
fn number(version: &str) -> Vec<u64> {
    short(version)
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// The version number alone, without the commit.
fn short(version: &str) -> &str {
    version.split_whitespace().next().unwrap_or(version)
}

/// The version in what `--version` prints: `volee 0.20.1 (3527ec2)` gives
/// `0.20.1 (3527ec2)`. The first word is the command as it was typed.
#[must_use]
pub fn parse_version(output: &str) -> Option<String> {
    let line = output.lines().next()?.trim();
    let (_, rest) = line.split_once(' ')?;
    let rest = rest.trim();
    rest.chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit())
        .then(|| rest.to_owned())
}

/// The file the command would run: itself when it is a path, else the first
/// executable of that name in `path`, else `fallback` (this very program).
/// Nothing is run or read here but file metadata.
#[must_use]
pub fn installed_program(command: &str, path: &str, fallback: Option<PathBuf>) -> Option<PathBuf> {
    let typed = Path::new(command);
    if command.contains('/') {
        return Some(typed.to_path_buf());
    }
    path.split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join(command))
        .find(|candidate| is_executable(candidate))
        .or(fallback)
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// Where the versions come from; faked in tests.
pub trait Versions {
    /// The running daemon's version.
    fn daemon(&self) -> Option<String>;
    /// The installed program's version.
    fn installed(&self) -> Option<String>;
}

/// One look: asks both and compares with `window`.
#[must_use]
pub fn look(window: &str, versions: &dyn Versions) -> Option<Stale> {
    compare(
        window,
        versions.daemon().as_deref(),
        versions.installed().as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Option<&'static str>, Option<&'static str>);

    impl Versions for Fake {
        fn daemon(&self) -> Option<String> {
            self.0.map(str::to_owned)
        }
        fn installed(&self) -> Option<String> {
            self.1.map(str::to_owned)
        }
    }

    #[test]
    fn the_same_everywhere_says_nothing() {
        let same = Fake(Some("0.20.1 (3527ec2)"), Some("0.20.1 (3527ec2)"));
        assert_eq!(look("0.20.1 (3527ec2)", &same), None);
    }

    #[test]
    fn an_installed_program_that_moved_on_is_stale() {
        let stale = look(
            "0.20.1 (3527ec2)",
            &Fake(Some("0.20.1 (3527ec2)"), Some("0.21.0 (abcdef0)")),
        )
        .expect("stale");
        assert_eq!(stale.installed.as_deref(), Some("0.21.0 (abcdef0)"));
        assert_eq!(stale.window, "0.20.1 (3527ec2)");
    }

    #[test]
    fn a_daemon_that_moved_on_is_stale() {
        let stale = look("0.20.1", &Fake(Some("0.21.0"), Some("0.20.1"))).expect("stale");
        assert_eq!(stale.daemon.as_deref(), Some("0.21.0"));
    }

    #[test]
    fn two_builds_of_one_number_are_told_apart_by_their_commit() {
        assert!(compare("0.20.1 (aaaaaaa)", Some("0.20.1 (bbbbbbb)"), None).is_some());
    }

    #[test]
    fn what_could_not_be_read_is_never_a_difference() {
        assert_eq!(look("0.20.1", &Fake(None, None)), None);
        assert_eq!(look("0.20.1", &Fake(None, Some("0.20.1"))), None);
        assert!(look("0.20.1", &Fake(None, Some("0.21.0"))).is_some());
    }

    #[test]
    fn whitespace_is_not_a_difference() {
        assert_eq!(
            compare("0.20.1 (a)", Some("0.20.1 (a)\n"), Some(" 0.20.1 (a)")),
            None
        );
    }

    #[test]
    fn the_fullest_wording_names_both_versions_and_what_to_do() {
        let stale = compare("0.20.1", Some("0.21.0"), Some("0.21.0")).expect("stale");
        let line = stale.line(120);
        assert!(line.contains("0.20.1") && line.contains("0.21.0"), "{line}");
        assert!(
            line.contains("installed") && line.contains("daemon"),
            "{line}"
        );
        assert!(
            line.contains('q') && line.contains("run volee again"),
            "{line}"
        );
    }

    #[test]
    fn every_wording_fits_its_width_and_keeps_both_versions_while_it_can() {
        let stale = compare("0.20.1", Some("0.21.0"), Some("0.21.0")).expect("stale");
        for width in [79u16, 99, 189] {
            let line = stale.line(width);
            assert!(
                unicode_width::UnicodeWidthStr::width(line.as_str()) <= usize::from(width),
                "{width}: {line}"
            );
            assert!(
                line.contains("0.20.1") && line.contains("0.21.0"),
                "{width}: {line}"
            );
            assert!(line.contains('q'), "{width}: {line}");
        }
    }

    #[test]
    fn a_window_that_is_what_is_installed_says_to_restart_the_daemon() {
        let command = "volee daemon stop && volee daemon start";
        let new = "0.24.0 (abcdef0)";
        let old = "0.23.1 (1db0cd8)";
        for stale in [
            compare(new, Some(old), Some(new)),
            compare(new, Some(old), None),
        ] {
            let stale = stale.expect("stale");
            for width in [70u16, 90, 180] {
                let line = stale.line(width);
                assert!(line.contains(command), "{width}: {line}");
                assert!(line.contains("daemon 0.23.1"), "{width}: {line}");
                assert!(!line.contains("old window"), "{width}: {line}");
                assert!(line.chars().count() <= usize::from(width), "{line}");
            }
            assert!(stale.line(180).contains("your agents keep running"));
        }
        // The same number built from another commit is told by its commit.
        let built = compare("0.23.1 (abcdef0)", Some(old), Some("0.23.1 (abcdef0)"));
        let line = built.expect("stale").line(120);
        assert!(
            line.contains("abcdef0") && line.contains("1db0cd8"),
            "{line}"
        );
    }

    #[test]
    fn an_old_window_is_still_told_to_quit_whatever_the_daemon_is() {
        for daemon in ["0.22.0", "0.23.1", "0.24.0"] {
            let stale = compare("0.23.1", Some(daemon), Some("0.24.0")).expect("stale");
            assert!(stale.line(120).contains("run volee again"), "{daemon}");
        }
        let stale = compare("0.23.1", Some("0.24.0"), None).expect("stale");
        assert!(stale.line(120).contains("run volee again"));
    }

    #[test]
    fn the_commit_is_dropped_before_the_versions_are() {
        let stale = compare(
            "0.20.1 (3527ec2)",
            Some("0.21.0 (abcdef0)"),
            Some("0.21.0 (abcdef0)"),
        )
        .expect("stale");
        let line = stale.line(95);
        assert!(
            line.contains("installed 0.21.0") && line.contains("daemon 0.21.0"),
            "{line}"
        );
        assert!(!line.contains("abcdef0"), "{line}");
    }

    #[test]
    fn version_output_is_read_after_the_typed_command() {
        assert_eq!(
            parse_version("volee 0.20.1 (3527ec2)\n").as_deref(),
            Some("0.20.1 (3527ec2)")
        );
        assert_eq!(
            parse_version("volee-dev 0.21.0\n").as_deref(),
            Some("0.21.0")
        );
        assert_eq!(parse_version("volee: command not found"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn the_installed_program_is_found_as_the_shell_would() {
        use std::os::unix::fs::PermissionsExt;
        let one = tempfile::tempdir().expect("dir");
        let two = tempfile::tempdir().expect("dir");
        let first = one.path().join("volee");
        let second = two.path().join("volee");
        std::fs::write(&first, "not executable").expect("write");
        std::fs::write(&second, "#!/bin/sh").expect("write");
        std::fs::set_permissions(&second, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let path = format!("{}:{}", one.path().display(), two.path().display());
        // The first match that can run, not the first file of that name.
        assert_eq!(
            installed_program("volee", &path, None),
            Some(second.clone())
        );
        // A path is taken as it is.
        assert_eq!(
            installed_program("/x/volee", "", None),
            Some(PathBuf::from("/x/volee"))
        );
        // Nothing on the PATH: this very program.
        assert_eq!(
            installed_program("volee", "", Some(PathBuf::from("/me"))),
            Some(PathBuf::from("/me"))
        );
    }
}
