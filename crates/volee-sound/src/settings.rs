//! What `config.lua` and `sound.json` say, merged.

use std::io;
use std::path::Path;

use volee_config::{QuietHours, Sound};

use crate::catalog::default_name;

/// The name of the file inside volee's config directory.
pub const FILE: &str = "sound.json";

/// The volume when nothing says.
pub const DEFAULT_VOLUME: u8 = 70;

/// How many minutes go by before the reminder when nothing says.
pub const DEFAULT_REMIND_AFTER: u32 = 30;

/// Why a sound is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// An agent asks the person a question.
    Question,
    /// A tool waits for a permission.
    Permission,
    /// An agent finished its work.
    Finished,
}

impl Kind {
    /// Every kind, the most urgent first: when several come at once, the
    /// first of them is the one heard.
    pub const ALL: [Kind; 3] = [Kind::Question, Kind::Permission, Kind::Finished];

    /// The word `config.lua` and the command line use.
    pub fn word(self) -> &'static str {
        match self {
            Self::Question => "question",
            Self::Permission => "permission",
            Self::Finished => "finished",
        }
    }

    /// The kind a word names.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }

    /// Whether it plays when the settings say nothing: only a question does.
    fn default_enabled(self) -> bool {
        self == Self::Question
    }
}

/// What one kind plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// Whether it plays.
    pub enabled: bool,
    /// Its sound: a system sound's name or a path.
    pub name: String,
}

/// The settings, every default filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Whether any sound plays.
    pub enabled: bool,
    /// The volume, 0 to 100.
    pub volume: u8,
    /// The player the person named, when they did.
    pub player: Option<String>,
    /// How many minutes after the first sound it plays once more for what still
    /// waits; 0 never does.
    pub remind_after: u32,
    /// The hours with neither sound nor notification.
    pub quiet_hours: Option<QuietHours>,
    /// Whether a system notification shows while an interface is open without
    /// the focus.
    pub notify_unfocused: bool,
    question: Resolved,
    permission: Resolved,
    finished: Resolved,
}

impl Default for Settings {
    fn default() -> Self {
        Self::merge(&Sound::default(), &Sound::default())
    }
}

impl Settings {
    /// `config` wins over `chosen`, key by key; what neither says is the
    /// default.
    pub fn merge(config: &Sound, chosen: &Sound) -> Self {
        let general = config.name.clone().or_else(|| chosen.name.clone());
        let kind = |kind: Kind,
                    from_config: &volee_config::SoundKind,
                    from_chosen: &volee_config::SoundKind| {
            let own = from_config
                .name
                .clone()
                .or_else(|| from_chosen.name.clone());
            // A kind that names a sound keeps it; else the general one; else
            // the kind's own default.
            let name = own
                .or_else(|| general.clone())
                .unwrap_or_else(|| default_name(kind).to_owned());
            Resolved {
                enabled: from_config
                    .enabled
                    .or(from_chosen.enabled)
                    .unwrap_or_else(|| kind.default_enabled()),
                name,
            }
        };
        Self {
            enabled: config.enabled.or(chosen.enabled).unwrap_or(true),
            volume: config
                .volume
                .or(chosen.volume)
                .unwrap_or(DEFAULT_VOLUME)
                .min(100),
            player: config.player.clone().or_else(|| chosen.player.clone()),
            remind_after: config
                .remind_after
                .or(chosen.remind_after)
                .unwrap_or(DEFAULT_REMIND_AFTER),
            quiet_hours: config.quiet_hours.or(chosen.quiet_hours),
            notify_unfocused: config
                .notify_unfocused
                .or(chosen.notify_unfocused)
                .unwrap_or(true),
            question: kind(Kind::Question, &config.question, &chosen.question),
            permission: kind(Kind::Permission, &config.permission, &chosen.permission),
            finished: kind(Kind::Finished, &config.finished, &chosen.finished),
        }
    }

    /// What `config.lua` (at `config_file`) and `sound.json` (beside it) say.
    /// A `config.lua` that cannot be read is ignored: the daemon says so
    /// itself.
    pub fn load(config_file: &Path, home: &Path) -> Self {
        let config = volee_config::Config::load(config_file, home)
            .map(|config| config.sound)
            .unwrap_or_default();
        let chosen = config_file
            .parent()
            .map(|dir| load_chosen(&dir.join(FILE)))
            .unwrap_or_default();
        Self::merge(&config, &chosen)
    }

    /// What one kind plays.
    pub fn kind(&self, kind: Kind) -> &Resolved {
        match kind {
            Kind::Question => &self.question,
            Kind::Permission => &self.permission,
            Kind::Finished => &self.finished,
        }
    }

    /// Whether `kind` makes a noise: sound on, the kind on, the volume above
    /// zero.
    pub fn plays(&self, kind: Kind) -> bool {
        self.enabled && self.volume > 0 && self.kind(kind).enabled
    }
}

/// What `sound.json` says; nothing when it is missing or cannot be read.
pub fn load_chosen(path: &Path) -> Sound {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
            tracing::warn!("{}: {error}", path.display());
            Sound::default()
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Sound::default(),
        Err(error) => {
            tracing::warn!("{}: {error}", path.display());
            Sound::default()
        }
    }
}

/// Writes what is chosen.
pub fn save_chosen(path: &Path, chosen: &Sound) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(chosen)?;
    text.push('\n');
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use volee_config::SoundKind;

    use super::*;

    #[test]
    fn nothing_said_is_a_question_that_rings() {
        let settings = Settings::default();
        assert!(settings.plays(Kind::Question));
        assert!(!settings.plays(Kind::Permission));
        assert!(!settings.plays(Kind::Finished));
        assert_eq!(settings.volume, DEFAULT_VOLUME);
        assert_eq!(
            settings.kind(Kind::Question).name,
            default_name(Kind::Question)
        );
    }

    #[test]
    fn config_lua_wins_key_by_key() {
        let config = Sound {
            volume: Some(30),
            question: SoundKind {
                name: Some("Ping".to_owned()),
                enabled: None,
            },
            ..Sound::default()
        };
        let chosen = Sound {
            volume: Some(90),
            enabled: Some(true),
            name: Some("Hero".to_owned()),
            permission: SoundKind {
                enabled: Some(true),
                name: None,
            },
            ..Sound::default()
        };
        let settings = Settings::merge(&config, &chosen);
        assert_eq!(settings.volume, 30);
        assert_eq!(settings.kind(Kind::Question).name, "Ping");
        // The general name is for the kinds that name none.
        assert_eq!(settings.kind(Kind::Permission).name, "Hero");
        assert!(settings.plays(Kind::Permission));
    }

    #[test]
    fn silence_is_off_or_volume_zero() {
        let off = Sound {
            enabled: Some(false),
            ..Sound::default()
        };
        assert!(!Settings::merge(&off, &Sound::default()).plays(Kind::Question));
        let mute = Sound {
            volume: Some(0),
            ..Sound::default()
        };
        assert!(!Settings::merge(&mute, &Sound::default()).plays(Kind::Question));
    }

    #[test]
    fn what_is_chosen_is_kept_in_a_file() {
        let dir = tempfile::tempdir().expect("a directory");
        let path = dir.path().join(FILE);
        assert_eq!(load_chosen(&path), Sound::default());
        let chosen = Sound {
            volume: Some(40),
            finished: SoundKind {
                enabled: Some(true),
                name: Some("Hero".to_owned()),
            },
            ..Sound::default()
        };
        save_chosen(&path, &chosen).expect("saved");
        assert_eq!(load_chosen(&path), chosen);
        std::fs::write(&path, "{ not json").expect("written");
        assert_eq!(load_chosen(&path), Sound::default());
    }
}
