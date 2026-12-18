//! The program that makes the noise.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::catalog::resolve_file;

/// Why nothing was played.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    /// No player program on this machine, and none named.
    #[error("no sound player found (macOS: afplay; Linux: paplay, pw-play or canberra-gtk-play)")]
    NoPlayer,
    /// The sound is not a system sound and not a file.
    #[error("no sound \"{0}\": not a system sound, not a file")]
    NoSuchSound(String),
    /// The player could not be started.
    #[error("cannot start {program}: {source}")]
    Spawn {
        /// The program.
        program: String,
        /// Why.
        source: std::io::Error,
    },
}

/// A way to play a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Player {
    /// macOS.
    Afplay,
    /// The `PulseAudio` player, which `PipeWire` answers too.
    Paplay,
    /// The `PipeWire` player.
    PwPlay,
    /// The freedesktop sound theme. It has no volume: the system's is used.
    Canberra,
    /// The person's own command line. It gets the file and the volume (0 to
    /// 100) as its last two arguments.
    Custom(Vec<String>),
}

impl Player {
    /// The player to use. `named` is `sound.player`: `"none"` plays nothing,
    /// another command line is used as it is, and no setting means the first
    /// of the system's players found on the `PATH`.
    pub fn choose(named: Option<&str>) -> Option<Self> {
        Self::choose_among(named, on_path)
    }

    fn choose_among(named: Option<&str>, found: impl Fn(&str) -> bool) -> Option<Self> {
        match named {
            Some(line) if line.trim() == "none" => None,
            Some(line) => volee_config::split_command(line)
                .ok()
                .filter(|words| !words.is_empty())
                .map(Self::Custom),
            None => [Self::Afplay, Self::Paplay, Self::PwPlay, Self::Canberra]
                .into_iter()
                .find(|player| found(player.program())),
        }
    }

    /// The program it starts.
    pub fn program(&self) -> &str {
        match self {
            Self::Afplay => "afplay",
            Self::Paplay => "paplay",
            Self::PwPlay => "pw-play",
            Self::Canberra => "canberra-gtk-play",
            Self::Custom(words) => words.first().map_or("", String::as_str),
        }
    }

    /// The words that play `file` at `volume` (0 to 100).
    pub fn argv(&self, file: &Path, volume: u8) -> Vec<String> {
        let volume = volume.min(100);
        let file = file.display().to_string();
        match self {
            Self::Afplay => vec![
                "afplay".to_owned(),
                "-v".to_owned(),
                format!("{:.2}", f32::from(volume) / 100.0),
                file,
            ],
            Self::Paplay => vec![
                "paplay".to_owned(),
                format!("--volume={}", u32::from(volume) * 65536 / 100),
                file,
            ],
            Self::PwPlay => vec![
                "pw-play".to_owned(),
                "--volume".to_owned(),
                format!("{:.2}", f32::from(volume) / 100.0),
                file,
            ],
            Self::Canberra => vec!["canberra-gtk-play".to_owned(), "-f".to_owned(), file],
            Self::Custom(words) => {
                let mut argv = words.clone();
                argv.push(file);
                argv.push(volume.to_string());
                argv
            }
        }
    }
}

/// Whether a program of this name is on the `PATH`.
fn on_path(program: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| is_executable(&dir.join(program)))
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// Plays the sound `name` (a system sound or a file) with `player`, without
/// waiting for it to end.
pub fn play_with(player: &Player, name: &str, volume: u8, home: &Path) -> Result<(), PlayError> {
    let file: PathBuf =
        resolve_file(name, home).ok_or_else(|| PlayError::NoSuchSound(name.to_owned()))?;
    let argv = player.argv(&file, volume);
    let child = Command::new(&argv[0])
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| PlayError::Spawn {
            program: argv[0].clone(),
            source,
        })?;
    let mut child = child;
    // Reaped on a thread of its own: no zombie, no wait here.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Plays `name` at `volume` with the player the settings name, or the
/// system's.
pub fn play(
    named_player: Option<&str>,
    name: &str,
    volume: u8,
    home: &Path,
) -> Result<(), PlayError> {
    let player = Player::choose(named_player).ok_or(PlayError::NoPlayer)?;
    play_with(&player, name, volume, home)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_player_gets_the_volume_in_its_own_unit() {
        let file = Path::new("/s/a.wav");
        assert_eq!(
            Player::Afplay.argv(file, 50),
            ["afplay", "-v", "0.50", "/s/a.wav"]
        );
        assert_eq!(
            Player::Paplay.argv(file, 50),
            ["paplay", "--volume=32768", "/s/a.wav"]
        );
        assert_eq!(
            Player::PwPlay.argv(file, 100),
            ["pw-play", "--volume", "1.00", "/s/a.wav"]
        );
        assert_eq!(
            Player::Canberra.argv(file, 10),
            ["canberra-gtk-play", "-f", "/s/a.wav"]
        );
        assert_eq!(
            Player::Custom(vec!["fake".to_owned(), "x".to_owned()]).argv(file, 7),
            ["fake", "x", "/s/a.wav", "7"]
        );
    }

    #[test]
    fn the_first_player_found_is_used_and_none_is_silence() {
        let only = |name: &'static str| move |program: &str| program == name;
        assert_eq!(
            Player::choose_among(None, only("pw-play")),
            Some(Player::PwPlay)
        );
        assert_eq!(Player::choose_among(None, only("nothing")), None);
        assert_eq!(Player::choose_among(Some("none"), only("afplay")), None);
        assert_eq!(
            Player::choose_among(Some("my-player --quiet"), only("afplay")),
            Some(Player::Custom(vec![
                "my-player".to_owned(),
                "--quiet".to_owned()
            ]))
        );
    }

    #[test]
    fn a_player_of_the_persons_own_gets_the_file_and_the_volume() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("a directory");
        let log = dir.path().join("played");
        let script = dir.path().join("fake-player");
        std::fs::write(
            &script,
            format!("#!/bin/sh\necho \"$@\" >> '{}'\n", log.display()),
        )
        .expect("written");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let sound = dir.path().join("ding.wav");
        std::fs::write(&sound, b"x").expect("written");
        let player = Player::Custom(vec![script.display().to_string()]);
        play_with(&player, sound.to_str().expect("utf8"), 42, dir.path()).expect("played");
        for _ in 0..100 {
            if log.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let said = std::fs::read_to_string(&log).expect("the player ran");
        assert_eq!(said.trim(), format!("{} 42", sound.display()));
    }

    #[test]
    fn a_missing_sound_or_player_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().expect("a directory");
        let nothing = Player::Custom(vec!["/no/such/player".to_owned()]);
        assert!(matches!(
            play_with(&nothing, "/no/such.wav", 50, dir.path()),
            Err(PlayError::NoSuchSound(_))
        ));
        let sound = dir.path().join("a.wav");
        std::fs::write(&sound, b"x").expect("written");
        assert!(matches!(
            play_with(&nothing, sound.to_str().expect("utf8"), 50, dir.path()),
            Err(PlayError::Spawn { .. })
        ));
    }
}
