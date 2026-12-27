//! The files volee keeps beside `config.lua` for what is chosen in it
//! (ADR 0066). `config.lua` is the person's and is never written.
//!
//! They are written whole or not at all, the keys volee does not know stay,
//! and one that cannot be read is left as it is.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::settings::{Kind, NONE, Said, Spec, at, put};

/// A file of volee's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kept {
    /// `settings.json`: what has no other file. Only the daemon writes it,
    /// since it checks who asks.
    Settings,
    /// `sound.json` (ADR 0032).
    Sound,
    /// `tui.json`: how the interface looks.
    Interface,
}

impl Kept {
    /// Every one of them.
    pub const ALL: [Self; 3] = [Self::Settings, Self::Sound, Self::Interface];

    /// Its name.
    pub const fn file(self) -> &'static str {
        match self {
            Self::Settings => "settings.json",
            Self::Sound => "sound.json",
            Self::Interface => "tui.json",
        }
    }

    /// Where it is, beside `config_file`.
    pub fn beside(self, config_file: &Path) -> PathBuf {
        config_file.with_file_name(self.file())
    }
}

/// What a file of volee's holds; nothing when it is not there. An error when
/// it cannot be read, or is no table.
pub fn read(path: &Path) -> io::Result<Map<String, Value>> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(io::Error::from),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(error),
    }
}

/// Writes a file of volee's, whole or not at all. One that is a link stays
/// one: what it leads to is written.
pub fn write(path: &Path, table: &Map<String, Value>) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(table)?;
    text.push('\n');
    let path = match std::fs::canonicalize(path) {
        Ok(real) => real,
        Err(error) if error.kind() == io::ErrorKind::NotFound && !path.is_symlink() => {
            path.to_owned()
        }
        Err(error) => return Err(error),
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Of this process: two that write at once do not share it.
    let half = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let written = std::fs::write(&half, text).and_then(|()| std::fs::rename(&half, &path));
    if written.is_err() {
        let _ = std::fs::remove_file(&half);
    }
    written
}

/// Keeps these values in the file at `path`, together; `None` takes away what
/// was chosen. A file that cannot be read is left as it is.
pub fn choose(path: &Path, values: &[(&Spec, Option<&Value>)]) -> io::Result<()> {
    let mut table = read(path)?;
    let before = table.clone();
    for (spec, value) in values {
        // No hours are written as none: whoever reads the file expects hours.
        let none = |value: &&Value| matches!(spec.kind, Kind::Hours(_)) && **value == NONE;
        put(&mut table, spec.at, value.filter(|value| !none(value)));
    }
    if table == before {
        return Ok(());
    }
    write(path, &table)
}

/// What volee's own files said when they were read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen(Vec<(Kept, Option<Value>)>);

impl Chosen {
    /// Reads those beside `config_file`.
    pub fn read(config_file: &Path) -> Self {
        Self(
            Kept::ALL
                .into_iter()
                .map(|kept| {
                    let table = read(&kept.beside(config_file));
                    (kept, table.ok().map(Value::Object))
                })
                .collect(),
        )
    }

    /// What its file says of `spec`, or the file a volee before this one read
    /// when its own says nothing.
    pub fn said(&self, spec: &Spec) -> Said<'_> {
        match self.of(spec.kept, spec.at) {
            Said::Nothing => self.before(spec).map_or(Said::Nothing, Said::This),
            said => said,
        }
    }

    /// The file `spec` is still read from, when it is not the one it is written
    /// to.
    pub fn elsewhere(&self, spec: &Spec) -> Option<Kept> {
        let silent = self.of(spec.kept, spec.at) == Said::Nothing;
        let (kept, _) = spec.before.filter(|_| silent)?;
        self.before(spec).map(|_| kept)
    }

    fn of(&self, kept: Kept, path: &str) -> Said<'_> {
        match self.0.iter().find(|(file, _)| *file == kept) {
            Some((_, None)) => Said::Unreadable,
            Some((_, Some(table))) => at(table, path).map_or(Said::Nothing, Said::This),
            None => Said::Nothing,
        }
    }

    /// What the file of before says, when it is something `spec` accepts.
    fn before(&self, spec: &Spec) -> Option<&Value> {
        let (kept, path) = spec.before?;
        match self.of(kept, path) {
            Said::This(value) if spec.accepts(value) => Some(value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::settings::find;

    #[test]
    fn a_choice_is_kept_beside_config_lua_with_the_keys_volee_does_not_know() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.lua");
        let file = Kept::Settings.beside(&config);
        let auto = find("review.auto").unwrap();
        assert_eq!(Chosen::read(&config).said(auto), Said::Nothing);
        std::fs::write(&file, r#"{"later": {"x": 1}, "review": {"new": 2}}"#).unwrap();
        choose(&file, &[(auto, Some(&json!(false)))]).unwrap();
        assert_eq!(Chosen::read(&config).said(auto), Said::This(&json!(false)));
        assert_eq!(
            Value::Object(read(&file).unwrap()),
            json!({ "later": { "x": 1 }, "review": { "new": 2, "auto": false } })
        );
        choose(&file, &[(auto, None)]).unwrap();
        assert_eq!(Chosen::read(&config).said(auto), Said::Nothing);
        assert!(!config.exists(), "config.lua is never written");
        let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(left.len(), 1, "nothing is left behind: {left:?}");
    }

    #[test]
    fn what_a_volee_before_kept_elsewhere_counts_until_one_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.lua");
        let old = Kept::Sound.beside(&config);
        let file = Kept::Settings.beside(&config);
        let spec = find("sound.notify_unfocused").unwrap();
        std::fs::write(&old, r#"{"notify_unfocused": false}"#).unwrap();
        let chosen = Chosen::read(&config);
        assert_eq!(chosen.said(spec), Said::This(&json!(false)));
        assert_eq!(chosen.elsewhere(spec), Some(Kept::Sound));
        choose(&file, &[(spec, Some(&json!(true)))]).unwrap();
        let chosen = Chosen::read(&config);
        assert_eq!(chosen.said(spec), Said::This(&json!(true)));
        assert_eq!(chosen.elsewhere(spec), None);
        // What is no value there, or cannot be read, says nothing.
        std::fs::remove_file(&file).unwrap();
        for wrong in [r#"{"notify_unfocused": 3}"#, "{"] {
            std::fs::write(&old, wrong).unwrap();
            let chosen = Chosen::read(&config);
            assert_eq!(chosen.said(spec), Said::Nothing);
            assert_eq!(chosen.elsewhere(spec), None);
        }
    }

    #[test]
    fn no_quiet_hours_are_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.lua");
        let file = Kept::Sound.beside(&config);
        let hours = find("sound.quiet_hours").unwrap();
        std::fs::write(&file, r#"{"volume": 30, "quiet_hours": "22:00-07:00"}"#).unwrap();
        choose(&file, &[(hours, Some(&json!(NONE)))]).unwrap();
        assert_eq!(Value::Object(read(&file).unwrap()), json!({ "volume": 30 }));
        assert_eq!(Chosen::read(&config).said(hours), Said::Nothing);
    }

    #[test]
    fn a_broken_file_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.lua");
        let file = Kept::Settings.beside(&config);
        let auto = find("review.auto").unwrap();
        for broken in ["{ \"review\": ", "[]", ""] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(Chosen::read(&config).said(auto), Said::Unreadable);
            choose(&file, &[(auto, Some(&json!(true)))]).expect_err("not written over");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_a_link_stays_one() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("dotfiles.json");
        std::fs::write(&real, "{}").unwrap();
        let file = dir.path().join("settings.json");
        std::os::unix::fs::symlink(&real, &file).unwrap();
        let auto = find("review.auto").unwrap();
        choose(&file, &[(auto, Some(&json!(false)))]).unwrap();
        assert!(file.is_symlink());
        assert!(std::fs::read_to_string(&real).unwrap().contains("false"));
        // One that leads nowhere is not replaced by a file.
        std::fs::remove_file(&real).unwrap();
        choose(&file, &[(auto, Some(&json!(false)))]).expect_err("a link that leads nowhere");
        assert!(file.is_symlink());
    }
}
