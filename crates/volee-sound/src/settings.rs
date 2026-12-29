//! What `config.lua` and `sound.json` say, merged.

use std::io;
use std::path::Path;

use serde_json::{Map, Value};
use volee_config::chosen::{self, Kept};
use volee_config::settings::{NONE, Spec, all, at, find, put};
use volee_config::{QuietHours, Sound, SoundKind};

use crate::catalog::default_name;

/// The name of the file inside volee's config directory.
pub const FILE: &str = Kept::Sound.file();

/// What volee reads in it. The other keys are a later volee's: they stay.
const KEYS: [&str; 14] = [
    "enabled",
    "volume",
    "name",
    "player",
    "question.enabled",
    "question.name",
    "permission.enabled",
    "permission.name",
    "opinion.enabled",
    "opinion.name",
    "finished.enabled",
    "finished.name",
    "remind_after",
    QUIET_HOURS,
];
const QUIET_HOURS: &str = "quiet_hours";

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
    /// An agent would like an opinion, and goes on (ADR 0072).
    Opinion,
    /// An agent finished its work.
    Finished,
}

impl Kind {
    /// Every kind, the most urgent first: when several come at once, the
    /// first of them is the one heard.
    pub const ALL: [Kind; 4] = [
        Kind::Question,
        Kind::Permission,
        Kind::Opinion,
        Kind::Finished,
    ];

    /// The word `config.lua` and the command line use.
    pub fn word(self) -> &'static str {
        match self {
            Self::Question => "question",
            Self::Permission => "permission",
            Self::Opinion => "opinion",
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
    question: Resolved,
    permission: Resolved,
    opinion: Resolved,
    finished: Resolved,
    /// What could not be read, and what that cuts, a line each: the file, the
    /// key, the effect. Said on screen until it is fixed (ADR 0065).
    pub unreadable: Vec<String>,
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
        let kind = |kind: Kind, from_config: &SoundKind, from_chosen: &SoundKind| {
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
            question: kind(Kind::Question, &config.question, &chosen.question),
            permission: kind(Kind::Permission, &config.permission, &chosen.permission),
            opinion: kind(Kind::Opinion, &config.opinion, &chosen.opinion),
            finished: kind(Kind::Finished, &config.finished, &chosen.finished),
            unreadable: Vec::new(),
        }
    }

    /// What `config.lua` (at `config_file`) and `sound.json` (beside it) say.
    pub fn load(config_file: &Path, home: &Path) -> Self {
        let config = volee_config::Config::load(config_file, home).map(|config| config.sound);
        let chosen = config_file
            .parent()
            .map(|dir| read_chosen(&dir.join(FILE)))
            .unwrap_or_default();
        Self::read(config.ok().as_ref(), &chosen)
    }

    /// The same, with what could not be read: `config` is `None` for a broken
    /// `config.lua`. Where one of them may have asked for silence, no sound
    /// plays. The notification keeps its defaults: one mistake never cuts both.
    fn read(config: Option<&Sound>, chosen: &Chosen) -> Self {
        let nothing = Sound::default();
        // Without what was chosen over it, which then wins.
        let left = without(config.unwrap_or(&nothing), &chosen.over);
        let said = &left;
        let mut settings = Self::merge(said, &chosen.sound);
        let mut lines = Vec::new();
        if config.is_none() {
            settings.enabled = false;
            lines.push("config.lua unreadable, no sound".to_owned());
        }
        if chosen.broken {
            // A silence may have been chosen over what `config.lua` says.
            settings.enabled = false;
            lines.push(format!("{FILE} unreadable, no sound"));
        }
        for key in &chosen.wrong {
            let (kind, field) = key.split_once('.').unwrap_or((key, "enabled"));
            let kind = match Kind::parse(kind) {
                None => None,
                Some(Kind::Question) => Some((&said.question, &mut settings.question, "questions")),
                Some(Kind::Permission) => {
                    Some((&said.permission, &mut settings.permission, "permissions"))
                }
                Some(Kind::Opinion) => Some((&said.opinion, &mut settings.opinion, "opinions")),
                Some(Kind::Finished) => {
                    Some((&said.finished, &mut settings.finished, "finished work"))
                }
            };
            let (set, cuts) = match (kind, key.as_str()) {
                (Some((said, _, _)), _) if field == "name" => {
                    (said.name.is_some(), "default used".to_owned())
                }
                (Some((said, resolved, word)), _) => {
                    let set = said.enabled.is_some();
                    resolved.enabled &= set;
                    (set, format!("no sound for {word}"))
                }
                (None, "enabled" | "quiet_hours") => {
                    let set = match key.as_str() {
                        "enabled" => said.enabled.is_some(),
                        _ => said.quiet_hours.is_some(),
                    };
                    settings.enabled &= set;
                    (set, "no sound".to_owned())
                }
                (None, other) => {
                    let set = match other {
                        "volume" => said.volume.is_some(),
                        "name" => said.name.is_some(),
                        "player" => said.player.is_some(),
                        "remind_after" => said.remind_after.is_some(),
                        _ => said.notify_unfocused.is_some(),
                    };
                    (set, "default used".to_owned())
                }
            };
            // What `config.lua` says holds: the wrong value cuts nothing.
            if !set {
                lines.push(format!("{FILE}: \"{key}\" unreadable, {cuts}"));
            }
        }
        settings.unreadable = lines;
        settings
    }

    /// What could not be read, on one line.
    pub fn trouble(&self) -> Option<String> {
        let (first, others) = self.unreadable.split_first()?;
        Some(if others.is_empty() {
            first.clone()
        } else {
            format!("{first} (+{})", others.len())
        })
    }

    /// What one kind plays.
    pub fn kind(&self, kind: Kind) -> &Resolved {
        match kind {
            Kind::Question => &self.question,
            Kind::Permission => &self.permission,
            Kind::Opinion => &self.opinion,
            Kind::Finished => &self.finished,
        }
    }

    /// Whether `kind` makes a noise: sound on, the kind on, the volume above
    /// zero.
    pub fn plays(&self, kind: Kind) -> bool {
        self.enabled && self.volume > 0 && self.kind(kind).enabled
    }
}

/// What `sound.json` says: what cannot be read there is left out, and so is
/// everything when the file is missing or broken.
pub fn load_chosen(path: &Path) -> Sound {
    read_chosen(path).sound
}

/// What `sound.json` says, and what of it cannot be read.
#[derive(Default)]
struct Chosen {
    sound: Sound,
    /// The whole file is no JSON object.
    broken: bool,
    /// The keys with a wrong value, such as `question.enabled`.
    wrong: Vec<String>,
    /// The keys chosen over a line of `config.lua` (ADR 0066).
    over: Vec<&'static str>,
}

/// What `config.lua` says, without what was chosen in `sound.json` over it.
pub fn under(config: &Sound, path: &Path) -> Sound {
    without(config, &read_chosen(path).over)
}

fn without(config: &Sound, over: &[&str]) -> Sound {
    if over.is_empty() {
        return config.clone();
    }
    let mut table = match serde_json::to_value(config) {
        Ok(Value::Object(table)) => table,
        _ => return config.clone(),
    };
    for key in over {
        put(&mut table, key, None);
    }
    serde_json::from_value(Value::Object(table)).unwrap_or_else(|_| config.clone())
}

/// The setting of the key `key` of `sound.json`; none for the player, which is
/// chosen by hand only.
fn spec(key: &str) -> Option<&'static Spec> {
    find(&format!("sound.{key}")).filter(|spec| spec.kept == Kept::Sound)
}

fn read_chosen(path: &Path) -> Chosen {
    match chosen::read(path) {
        Ok(table) => {
            let table = Value::Object(table);
            let over = all().filter(|spec| spec.kept == Kept::Sound);
            let over = over.filter(|spec| chosen::is_over(&table, spec));
            let over = over.map(|spec| spec.at).collect();
            let Value::Object(table) = table else {
                return Chosen::default();
            };
            Chosen {
                over,
                ..each_key(table)
            }
        }
        Err(error) => {
            tracing::debug!("{}: {error}", path.display());
            Chosen {
                broken: true,
                ..Chosen::default()
            }
        }
    }
}

/// Reads the keys of `table` apart: one wrong value costs no other key. One
/// volee does not know is left alone.
fn each_key(mut table: Map<String, Value>) -> Chosen {
    /// The value of `key` in `table`, called `name`; it is noted in `wrong` when it
    /// cannot be read.
    fn take<T: serde::de::DeserializeOwned>(
        table: &mut Map<String, Value>,
        key: &str,
        name: &str,
        wrong: &mut Vec<String>,
    ) -> Option<T> {
        let value = table.remove(key)?;
        serde_json::from_value(value).unwrap_or_else(|error| {
            tracing::debug!("{FILE}: {name}: {error}");
            wrong.push(name.to_owned());
            None
        })
    }
    fn kind(table: &mut Map<String, Value>, key: &str, wrong: &mut Vec<String>) -> SoundKind {
        match table.remove(key) {
            None | Some(Value::Null) => SoundKind::default(),
            Some(Value::Object(mut of)) => SoundKind {
                enabled: take(&mut of, "enabled", &format!("{key}.enabled"), wrong),
                name: take(&mut of, "name", &format!("{key}.name"), wrong),
            },
            Some(_) => {
                wrong.push(key.to_owned());
                SoundKind::default()
            }
        }
    }
    // Written by hand, as the guide says the default.
    if table.get(QUIET_HOURS).is_some_and(|said| *said == NONE) {
        table.remove(QUIET_HOURS);
    }
    let (table, mut wrong) = (&mut table, Vec::new());
    let list = &mut wrong;
    let sound = Sound {
        enabled: take(table, "enabled", "enabled", list),
        quiet_hours: take(table, "quiet_hours", "quiet_hours", list),
        question: kind(table, "question", list),
        permission: kind(table, "permission", list),
        opinion: kind(table, "opinion", list),
        finished: kind(table, "finished", list),
        volume: take(table, "volume", "volume", list),
        name: take(table, "name", "name", list),
        player: take(table, "player", "player", list),
        remind_after: take(table, "remind_after", "remind_after", list),
        notify_unfocused: take(table, "notify_unfocused", "notify_unfocused", list),
    };
    Chosen {
        sound,
        wrong,
        ..Chosen::default()
    }
}

/// Writes what changed between `before` and `after`, and nothing else: the file
/// may say more than `before` did, or something newer. `held`: whether `config.lua`
/// holds a setting, which what is chosen then wins over. One that cannot be read is
/// left as it is.
pub fn save_changes(
    path: &Path,
    before: &Sound,
    after: &Sound,
    held: impl Fn(&Spec) -> bool,
) -> io::Result<()> {
    let (before, after) = (serde_json::to_value(before)?, serde_json::to_value(after)?);
    let changed = |key: &&str| at(&before, key) != at(&after, key);
    chosen::change(path, |table| {
        for key in KEYS.into_iter().filter(changed) {
            let value = at(&after, key);
            match spec(key) {
                Some(spec) => chosen::keep(table, spec, value, held(spec)),
                None => put(table, key, value),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_said_is_a_question_that_rings() {
        let settings = Settings::default();
        assert!(settings.plays(Kind::Question));
        assert!(!settings.plays(Kind::Permission));
        assert!(!settings.plays(Kind::Opinion));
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
        save_changes(&path, &Sound::default(), &chosen, |_| false).expect("saved");
        assert_eq!(load_chosen(&path), chosen);
        std::fs::write(&path, "{ not json").expect("written");
        assert_eq!(load_chosen(&path), Sound::default());
        save_changes(&path, &Sound::default(), &chosen, |_| false)
            .expect_err("a broken file is left as it is");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "{ not json");
    }

    #[test]
    fn a_key_volee_does_not_know_stays_and_spoils_nothing() {
        let dir = tempfile::tempdir().expect("a directory");
        let path = dir.path().join(FILE);
        let text = r#"{"volume": 30, "quiet": "22-8", "question": {"twice": 1}}"#;
        std::fs::write(&path, text).expect("written");
        let before = load_chosen(&path);
        let mut chosen = before.clone();
        assert_eq!(chosen.volume, Some(30));
        chosen.volume = None;
        chosen.question.enabled = Some(false);
        save_changes(&path, &before, &chosen, |_| false).expect("saved");
        let table = Value::Object(chosen::read(&path).expect("a table"));
        assert_eq!(
            table,
            serde_json::json!({ "quiet": "22-8", "question": { "twice": 1, "enabled": false } })
        );
    }

    #[test]
    fn what_was_written_there_meanwhile_stays() {
        let dir = tempfile::tempdir().expect("a directory");
        let path = dir.path().join(FILE);
        // Written after the interface read the file.
        let text = r#"{"name": "Hero", "player": "/bin/play", "permission": {"name": "Ping"}}"#;
        std::fs::write(&path, text).expect("written");
        let before = Sound::default();
        save_changes(&path, &before, &before, |_| false).expect("nothing to save");
        let louder = Sound {
            volume: Some(80),
            ..Sound::default()
        };
        save_changes(&path, &before, &louder, |_| false).expect("saved");
        let table = Value::Object(chosen::read(&path).expect("a table"));
        assert_eq!(
            table,
            serde_json::json!({
                "name": "Hero",
                "player": "/bin/play",
                "permission": { "name": "Ping" },
                "volume": 80,
            })
        );
    }

    #[test]
    fn the_list_of_settings_has_the_same_defaults() {
        let settings = Settings::default();
        let mut listed = 0;
        for spec in all() {
            if spec.kept != Kept::Sound {
                continue;
            }
            let key = spec.key.strip_prefix("sound.").expect("a sound");
            listed += 1;
            assert!(KEYS.contains(&key) && spec.at == key, "{key}");
            if spec.kind == volee_config::settings::Kind::Sound {
                continue;
            }
            let own = match key.split_once('.') {
                Some((word, _)) => settings
                    .kind(Kind::parse(word).expect("a kind"))
                    .enabled
                    .into(),
                None if key == "volume" => settings.volume.into(),
                None if key == "remind_after" => settings.remind_after.into(),
                None if key == QUIET_HOURS => settings
                    .quiet_hours
                    .map_or_else(|| Value::from(NONE), |hours| Value::from(hours.to_string())),
                None => Value::from(settings.enabled),
            };
            assert_eq!(spec.default.value(), own, "{key}");
        }
        assert_eq!(listed, 13);
    }

    /// The settings with `sound.json` and `config.lua` as given.
    fn loaded(chosen: &str, config: &str) -> Settings {
        let dir = tempfile::tempdir().expect("a directory");
        let config_file = dir.path().join("config.lua");
        std::fs::write(dir.path().join(FILE), chosen).expect("written");
        std::fs::write(&config_file, config).expect("written");
        Settings::load(&config_file, dir.path())
    }

    #[test]
    fn one_wrong_value_costs_no_other_key() {
        let read = loaded(
            r#"{"enabled": false, "remind_after": "soon", "volume": 40, "new": 1}"#,
            "return {}",
        );
        assert!(!read.enabled && read.volume == 40);
        assert_eq!(read.remind_after, DEFAULT_REMIND_AFTER);
        assert_eq!(
            read.unreadable,
            [r#"sound.json: "remind_after" unreadable, default used"#]
        );
    }

    /// Where silence may have been asked for, no sound; the notification still
    /// comes, and volee says why.
    #[test]
    fn what_cannot_be_read_never_cuts_both_the_sound_and_the_notification() {
        for (chosen, says) in [
            ("{ not json", "sound.json unreadable, no sound"),
            ("[]", "sound.json unreadable, no sound"),
            (
                r#"{"enabled": "no"}"#,
                r#"sound.json: "enabled" unreadable, no sound"#,
            ),
            (
                r#"{"quiet_hours": "at night"}"#,
                r#"sound.json: "quiet_hours" unreadable, no sound"#,
            ),
            (
                r#"{"question": false}"#,
                r#"sound.json: "question" unreadable, no sound for questions"#,
            ),
            (
                r#"{"question": {"enabled": "off"}}"#,
                r#"sound.json: "question.enabled" unreadable, no sound for questions"#,
            ),
        ] {
            let read = loaded(chosen, "return {}");
            assert!(!read.plays(Kind::Question), "{chosen}");
            assert!(read.quiet_hours.is_none());
            assert_eq!(read.trouble().as_deref(), Some(says), "{chosen}");
        }
        for (chosen, key) in [
            (r#"{"notify_unfocused": "no"}"#, "notify_unfocused"),
            (r#"{"volume": 300}"#, "volume"),
            (r#"{"question": {"name": 3}}"#, "question.name"),
        ] {
            let read = loaded(chosen, "return {}");
            assert!(read.plays(Kind::Question));
            assert_eq!(read.volume, DEFAULT_VOLUME);
            let says = format!("sound.json: \"{key}\" unreadable, default used");
            assert_eq!(read.trouble(), Some(says));
        }
        let read = loaded(r#"{"enabled": 1, "volume": "x"}"#, "return {}");
        assert!(read.trouble().expect("a line").ends_with("no sound (+1)"));
    }

    #[test]
    fn a_broken_config_lua_makes_no_sound_and_says_so() {
        let read = loaded(r#"{"enabled": true}"#, "return {");
        assert!(!read.plays(Kind::Question));
        assert_eq!(
            read.trouble().as_deref(),
            Some("config.lua unreadable, no sound")
        );
    }

    /// Most people write neither file.
    #[test]
    fn a_file_that_does_not_exist_is_not_unreadable() {
        let dir = tempfile::tempdir().expect("a directory");
        let load = || Settings::load(&dir.path().join("config.lua"), dir.path());
        assert_eq!(load(), Settings::default());
        std::fs::write(dir.path().join(FILE), r#"{"volume": 40}"#).expect("written");
        let read = load();
        assert!(read.plays(Kind::Question) && read.volume == 40);
        assert_eq!(read.trouble(), None);
    }

    #[test]
    fn what_config_lua_says_makes_a_wrong_value_harmless() {
        let read = loaded(
            r#"{"enabled": "no"}"#,
            "return { sound = { enabled = true } }",
        );
        assert!(read.plays(Kind::Question));
        assert_eq!(read.trouble(), None);
    }

    #[test]
    fn no_quiet_hours_may_be_written_none() {
        let read = loaded(r#"{"quiet_hours": "none"}"#, "return {}");
        assert!(read.plays(Kind::Question) && read.quiet_hours.is_none());
        assert_eq!(read.trouble(), None);
    }

    #[test]
    fn a_choice_takes_the_place_of_a_mistake_and_leaves_the_others_in_sight() {
        let dir = tempfile::tempdir().expect("a directory");
        let path = dir.path().join(FILE);
        std::fs::write(&path, r#"{"enabled": "no", "volume": "x"}"#).expect("written");
        let choose = |change: fn(&mut Sound)| {
            let before = load_chosen(&path);
            let mut after = before.clone();
            change(&mut after);
            save_changes(&path, &before, &after, |_| false).expect("saved");
            Settings::load(&dir.path().join("config.lua"), dir.path())
        };
        let read = choose(|chosen| chosen.volume = Some(50));
        let left = "sound.json: \"enabled\" unreadable, no sound";
        assert_eq!((read.volume, read.trouble().as_deref()), (50, Some(left)));
        let read = choose(|chosen| chosen.enabled = Some(true));
        assert_eq!((read.enabled, read.trouble()), (true, None));
    }

    #[test]
    fn what_was_chosen_over_config_lua_wins_key_by_key_and_the_player_never() {
        let dir = tempfile::tempdir().expect("a directory");
        let config_file = dir.path().join("config.lua");
        let path = dir.path().join(FILE);
        let lua = "return { sound = { volume = 30, player = 'none', \
                   question = { enabled = true, name = 'Ping' } } }";
        std::fs::write(&config_file, lua).expect("written");
        // As a volee before 0.30.2 left it: it had no effect, and has none.
        std::fs::write(&path, r#"{"volume": 90, "player": "/bin/x"}"#).expect("written");
        let load = || Settings::load(&config_file, dir.path());
        assert_eq!(load().volume, 30);
        let before = load_chosen(&path);
        let mut after = before.clone();
        after.question.enabled = Some(false);
        after.volume = Some(50);
        save_changes(&path, &before, &after, |_| true).expect("saved");
        let read = load();
        assert_eq!(read.volume, 50);
        assert!(!read.plays(Kind::Question));
        assert_eq!(read.kind(Kind::Question).name, "Ping", "not changed");
        assert_eq!(read.player.as_deref(), Some("none"));
        // It cannot be read: the silence chosen there may be lost.
        std::fs::write(&path, "{").expect("written");
        assert!(!load().plays(Kind::Question));
    }
}
