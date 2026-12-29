//! The files volee keeps beside `config.lua` for what is chosen in it
//! (ADR 0066). `config.lua` is the person's and is never written.
//!
//! They are written whole or not at all, by one volee at a time, the keys volee
//! does not know stay, and one that cannot be read is left as it is.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::settings::{Kind, NONE, Said, Spec, Written, at, put};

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
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(io::Error::from),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(error),
    }
}

/// How long a change waits for the one another volee is writing.
const TURN: Duration = Duration::from_secs(2);

/// Changes a file of volee's: read, changed by `edit` and put back while no other
/// volee writes beside it, so that two at once lose nothing. Whole or not at all, and
/// not at all when nothing changes. One that is a link stays one: what it leads to is
/// written, with the rights it had. A file that cannot be read is left as it is.
pub fn change(path: &Path, edit: impl FnOnce(&mut Map<String, Value>)) -> io::Result<()> {
    let path = match fs::canonicalize(path) {
        Ok(real) => real,
        Err(error) if error.kind() == io::ErrorKind::NotFound && !path.is_symlink() => {
            path.to_owned()
        }
        Err(error) => return Err(error),
    };
    let dir = path.parent().filter(|dir| !dir.as_os_str().is_empty());
    let dir = dir.unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let _turn = turn(dir)?;
    let mut table = read(&path)?;
    let before = table.clone();
    edit(&mut table);
    if table == before {
        return Ok(());
    }
    let mut text = serde_json::to_string_pretty(&table)?;
    text.push('\n');
    let half = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let written = put_down(&half, &text, &path).and_then(|()| fs::rename(&half, &path));
    if written.is_err() {
        let _ = fs::remove_file(&half);
    }
    written
}

/// Writes `text` in `half`, with the rights of `path` when it is there.
fn put_down(half: &Path, text: &str, path: &Path) -> io::Result<()> {
    let rights = match fs::metadata(path) {
        Ok(meta) => Some(meta.permissions()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let file = File::create(half)?;
    // Before a word is in it: it may be the person's alone.
    if let Some(rights) = rights {
        file.set_permissions(rights)?;
    }
    io::Write::write_all(&mut &file, text.as_bytes())
}

/// The turn to write in `dir`, until what this returns is dropped. It is held on
/// the folder itself: a file of its own would stay in the person's configuration.
fn turn(dir: &Path) -> io::Result<File> {
    let held = File::open(dir)?;
    wait_for(|| held.try_lock())?;
    Ok(held)
}

/// Waits until `takes` has the turn, [`TURN`] at most: it never waits by itself.
fn wait_for(mut takes: impl FnMut() -> Result<(), TryLockError>) -> io::Result<()> {
    const STEP: Duration = Duration::from_millis(10);
    let mut waited = Duration::ZERO;
    loop {
        match takes() {
            Err(TryLockError::WouldBlock) if waited < TURN => {
                std::thread::sleep(STEP);
                waited += STEP;
            }
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "another volee is writing there: try again",
                ));
            }
            // Some file systems have no such turns (NFS, some containers): it is
            // written all the same.
            Ok(()) | Err(TryLockError::Error(_)) => return Ok(()),
        }
    }
}

/// Keeps these values in the file at `path`, together; `None` takes away what
/// was chosen. `held`: whether `config.lua` holds a setting, which its value then
/// wins over. A file that cannot be read is left as it is.
pub fn choose(
    path: &Path,
    values: &[(&Spec, Option<&Value>)],
    held: impl Fn(&Spec) -> bool,
) -> io::Result<()> {
    change(path, |table| {
        for (spec, value) in values {
            keep(table, spec, *value, held(spec));
        }
    })
}

/// Where a file of volee's repeats what was chosen over a line of `config.lua`, by
/// the names of the settings. Without it a choice does not win over the line: a
/// volee before 0.31.0 wrote some that had no effect (ADR 0066).
const OVER: &str = "over_config_lua";

/// Hours chosen as none, which their own key does not say.
static NO_HOURS: LazyLock<Value> = LazyLock::new(|| Value::from(NONE));

/// Puts in `table` what was chosen for `spec`, or takes it away. `held`: over a line
/// of `config.lua`.
pub fn keep(table: &mut Map<String, Value>, spec: &Spec, value: Option<&Value>, held: bool) {
    // No hours are written as none: whoever reads the file expects hours.
    let none = |value: &&Value| matches!(spec.kind, Kind::Hours(_)) && **value == NONE;
    put(table, spec.at, value.filter(|value| !none(value)));
    let mut marks = match table.remove(OVER) {
        Some(Value::Object(marks)) => marks,
        _ => Map::new(),
    };
    match value.filter(|_| held) {
        Some(value) => marks.insert(spec.key.to_owned(), value.clone()),
        None => marks.remove(spec.key),
    };
    if !marks.is_empty() {
        table.insert(OVER.to_owned(), Value::Object(marks));
    }
}

/// What `table` says was chosen for `spec` over a line of `config.lua`: only when its
/// own key still says the same.
fn over<'a>(table: &'a Value, spec: &Spec) -> Option<&'a Value> {
    let marked = table.get(OVER)?.get(spec.key)?;
    let own = at(table, spec.at).or_else(|| {
        let hours = matches!(spec.kind, Kind::Hours(_));
        hours.then(|| &*NO_HOURS)
    });
    own.filter(|own| *own == marked)
}

/// Whether what `table` says of `spec` was chosen over a line of `config.lua`.
pub fn is_over(table: &Value, spec: &Spec) -> bool {
    over(table, spec).is_some()
}

/// Whether `config.lua` holds `spec`, `None` when it does not load: a choice made
/// then is one made over whatever it says.
pub fn holds(written: Option<&Written>, spec: &Spec) -> bool {
    written.is_none_or(|written| written.get(spec).is_some())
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
        if let Some(value) = self.table(spec.kept).and_then(|table| over(table, spec)) {
            return Said::Over(value);
        }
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

    fn table(&self, kept: Kept) -> Option<&Value> {
        let (_, table) = self.0.iter().find(|(file, _)| *file == kept)?;
        table.as_ref()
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
        fs::write(&file, r#"{"later": {"x": 1}, "review": {"new": 2}}"#).unwrap();
        choose(&file, &[(auto, Some(&json!(false)))], |_| false).unwrap();
        assert_eq!(Chosen::read(&config).said(auto), Said::This(&json!(false)));
        assert_eq!(
            Value::Object(read(&file).unwrap()),
            json!({ "later": { "x": 1 }, "review": { "new": 2, "auto": false } })
        );
        choose(&file, &[(auto, None)], |_| false).unwrap();
        assert_eq!(Chosen::read(&config).said(auto), Said::Nothing);
        assert!(!config.exists(), "config.lua is never written");
        let left: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(left.len(), 1, "nothing is left behind: {left:?}");
    }

    #[test]
    fn what_a_volee_before_kept_elsewhere_counts_until_one_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.lua");
        let old = Kept::Sound.beside(&config);
        let file = Kept::Settings.beside(&config);
        let spec = find("sound.notify_unfocused").unwrap();
        fs::write(&old, r#"{"notify_unfocused": false}"#).unwrap();
        let chosen = Chosen::read(&config);
        assert_eq!(chosen.said(spec), Said::This(&json!(false)));
        assert_eq!(chosen.elsewhere(spec), Some(Kept::Sound));
        choose(&file, &[(spec, Some(&json!(true)))], |_| false).unwrap();
        let chosen = Chosen::read(&config);
        assert_eq!(chosen.said(spec), Said::This(&json!(true)));
        assert_eq!(chosen.elsewhere(spec), None);
        // What is no value there, or cannot be read, says nothing.
        fs::remove_file(&file).unwrap();
        for wrong in [r#"{"notify_unfocused": 3}"#, "{"] {
            fs::write(&old, wrong).unwrap();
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
        fs::write(&file, r#"{"volume": 30, "quiet_hours": "22:00-07:00"}"#).unwrap();
        choose(&file, &[(hours, Some(&json!(NONE)))], |_| false).unwrap();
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
            fs::write(&file, broken).unwrap();
            assert_eq!(Chosen::read(&config).said(auto), Said::Unreadable);
            choose(&file, &[(auto, Some(&json!(true)))], |_| false).expect_err("not written over");
            assert_eq!(fs::read_to_string(&file).unwrap(), broken);
        }
    }

    #[test]
    fn two_that_write_at_once_lose_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        std::thread::scope(|scope| {
            for writer in 0..4 {
                let file = &file;
                scope.spawn(move || {
                    for n in 0..25 {
                        let key = format!("{writer}.{n}");
                        // On a slow disk its turn may not come in time: it tries again.
                        while let Err(error) = change(file, |table| {
                            table.insert(key.clone(), json!(n));
                        }) {
                            assert_eq!(error.kind(), io::ErrorKind::TimedOut, "{error}");
                        }
                    }
                });
            }
        });
        assert_eq!(read(&file).unwrap().len(), 100);
        let left: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(left.len(), 1, "nothing is left behind: {left:?}");
    }

    #[test]
    fn a_file_system_without_turns_is_written_at_once() {
        let kinds = [io::ErrorKind::Unsupported, io::ErrorKind::PermissionDenied];
        for kind in kinds {
            let mut tries = 0;
            let done = wait_for(|| {
                tries += 1;
                Err(TryLockError::Error(kind.into()))
            });
            assert!(done.is_ok() && tries == 1, "{kind}: {tries}");
        }
    }

    #[test]
    fn one_that_never_ends_its_turn_is_not_waited_for_without_end() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let held = turn(dir.path()).unwrap();
        let auto = find("review.auto").unwrap();
        let why = choose(&file, &[(auto, Some(&json!(false)))], |_| false).unwrap_err();
        assert_eq!(why.kind(), io::ErrorKind::TimedOut);
        drop(held);
        choose(&file, &[(auto, Some(&json!(false)))], |_| false).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_file_keeps_the_rights_it_had() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let auto = find("review.auto").unwrap();
        fs::write(&file, "{}").unwrap();
        for (mode, on) in [(0o600, false), (0o640, true)] {
            fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
            choose(&file, &[(auto, Some(&json!(on)))], |_| false).unwrap();
            let now = fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(now & 0o777, mode);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_a_link_stays_one() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("dotfiles.json");
        fs::write(&real, "{}").unwrap();
        let file = dir.path().join("settings.json");
        std::os::unix::fs::symlink(&real, &file).unwrap();
        let auto = find("review.auto").unwrap();
        choose(&file, &[(auto, Some(&json!(false)))], |_| false).unwrap();
        assert!(file.is_symlink());
        assert!(fs::read_to_string(&real).unwrap().contains("false"));
        // One that leads nowhere is not replaced by a file.
        fs::remove_file(&real).unwrap();
        choose(&file, &[(auto, Some(&json!(false)))], |_| false)
            .expect_err("a link that leads nowhere");
        assert!(file.is_symlink());
    }
}
