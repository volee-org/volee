//! The setting `practice` in the files (ADR 0079, section 1): what `config.lua`
//! says of it, what was chosen in volee and kept in `settings.json`, and which
//! of the two holds for each position (ADR 0066).
//!
//! Both files say it the same way, under `practice`:
//!
//! ```json
//! { "position": "look_after",
//!   "apart": { "auto_merge": "never" },
//!   "projects": { "app": { "position": "propose", "apart": { "quiet_reports": "never" } } },
//!   "missions": { "fix-login": "never" } }
//! ```
//!
//! A scope with a position only may be written as that word. `settings.json`
//! also keeps `known`, the list of practices that was there when the question
//! was answered, and `asked`, once the question was put to somebody who
//! updated, or answered elsewhere than in the guided start: without it, the
//! person is a new one (ADR 0094, point 1). Everything here is pure but [`choose`] and [`asked`], which write
//! `settings.json` as [`crate::chosen::change`] does. `config.lua` is never
//! written.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};
use volee_core::practice::{self, Entry, KNOWN, Position, Said, Scope, Source, THREE_LEVELS};

use crate::chosen::{Kept, change};

/// The name of the setting in both files.
pub const KEY: &str = "practice";
/// Where `settings.json` repeats what was chosen over a line of `config.lua`.
const OVER: &str = "over_config_lua";
const POSITION: &str = "position";
const APART: &str = "apart";
const PROJECTS: &str = "projects";
const MISSIONS: &str = "missions";
const KNOWN_KEY: &str = "known";
const ASKED: &str = "asked";

/// A position and what it is for: a scope, and a practice set apart in it.
pub type At = (Scope, Option<String>);

/// What one file says of the setting.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// The positions it gives.
    pub positions: BTreeMap<At, Position>,
    /// What it says that volee does not understand.
    pub problems: Vec<String>,
}

impl<'de> Deserialize<'de> for Lines {
    /// As `config.lua` returns it: what is not understood is a problem that is
    /// said, never a file that does not load.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Ok(read(Some(&value), "config.lua"))
    }
}

/// Reads what `value`, the `practice` of `file`, says.
pub fn read(value: Option<&Value>, file: &str) -> Lines {
    let mut lines = Lines::default();
    let Some(value) = value else { return lines };
    scope(&mut lines, value, &Scope::All, file, KEY);
    for (key, of) in [
        (PROJECTS, Scope::Project as fn(String) -> Scope),
        (MISSIONS, Scope::Mission),
    ] {
        match value.get(key) {
            None | Some(Value::Null) => {}
            Some(Value::Object(named)) => {
                for (name, value) in named {
                    let path = format!("{KEY}.{key}.{name}");
                    scope(&mut lines, value, &of(name.clone()), file, &path);
                }
            }
            // An empty Lua table is a list.
            Some(Value::Array(empty)) if empty.is_empty() => {}
            Some(_) => lines
                .problems
                .push(format!("{file}: {KEY}.{key} is a table of names")),
        }
    }
    lines
}

/// Reads one position: of `scope`, or of the practice `at` set apart in it.
fn position(
    lines: &mut Lines,
    scope: &Scope,
    at: Option<&str>,
    word: &Value,
    (file, path): (&str, &str),
) {
    match word.as_str().and_then(Position::parse) {
        Some(position) => {
            let at = (scope.clone(), at.map(str::to_owned));
            lines.positions.insert(at, position);
        }
        None => lines.problems.push(format!(
            "{file}: {path} is look_after, propose or never, not {}",
            crate::settings::shown(word)
        )),
    }
}

/// Reads one scope: a word, or a table with `position` and `apart`.
fn scope(lines: &mut Lines, value: &Value, scope: &Scope, file: &str, path: &str) {
    match value {
        Value::String(_) => position(lines, scope, None, value, (file, path)),
        Value::Object(table) => {
            if let Some(word) = table.get(POSITION).filter(|word| !word.is_null()) {
                let path = format!("{path}.{POSITION}");
                position(lines, scope, None, word, (file, &path));
            }
            match table.get(APART) {
                None | Some(Value::Null) => {}
                Some(Value::Object(apart)) => {
                    for (name, word) in apart {
                        let path = format!("{path}.{APART}.{name}");
                        match practice::find(name) {
                            Some(known) if known.is_chosen() => {
                                position(lines, scope, Some(name), word, (file, &path));
                            }
                            Some(_) => lines.problems.push(format!(
                                "{file}: {path}: no setting changes {name}, it holds for everybody"
                            )),
                            None => lines
                                .problems
                                .push(format!("{file}: {path}: volee knows no practice {name}")),
                        }
                    }
                }
                Some(Value::Array(empty)) if empty.is_empty() => {}
                Some(_) => lines
                    .problems
                    .push(format!("{file}: {path}.{APART} is a table of practices")),
            }
        }
        Value::Array(empty) if empty.is_empty() => {}
        _ => lines.problems.push(format!(
            "{file}: {path} is look_after, propose, never, or a table"
        )),
    }
}

/// The name of a position among the marks of `settings.json`.
fn mark(at: &At) -> String {
    let scope = match &at.0 {
        Scope::All => "all".to_owned(),
        Scope::Project(name) => format!("project={name}"),
        Scope::Mission(name) => format!("mission={name}"),
    };
    match &at.1 {
        Some(practice) => format!("{KEY}[{scope}].{practice}"),
        None => format!("{KEY}[{scope}]"),
    }
}

/// Everything that is said of the setting, the two files put together: what was
/// chosen in volee over a line of `config.lua`, then that line, then what was
/// chosen while there was none (ADR 0066).
///
/// `lua`: what `config.lua` says, `None` when it does not load. `chosen`: the
/// whole of `settings.json`, `None` when it cannot be read. With either
/// missing nothing can be told, and volee does nothing new.
pub fn said(lua: Option<&Lines>, chosen: Option<&Value>) -> Said {
    let unreadable = |why: &str| Said {
        unreadable: Some(why.to_owned()),
        ..Said::default()
    };
    let Some(lua) = lua else {
        return unreadable("config.lua does not load, and may say otherwise");
    };
    let Some(table) = chosen else {
        return unreadable("settings.json cannot be read, and may say otherwise");
    };
    let own = table.get(KEY);
    let kept = read(own, Kept::Settings.file());
    let marked = |at: &At, position: Position| {
        let marks = table.get(OVER)?.get(mark(at))?;
        (marks.as_str() == Some(position.word())).then_some(())
    };
    let mut entries = Vec::new();
    let mut all: Vec<&At> = lua.positions.keys().chain(kept.positions.keys()).collect();
    all.sort();
    all.dedup();
    for at in all {
        let line = lua.positions.get(at).copied();
        let choice = kept.positions.get(at).copied();
        let entry = |position, source, config| Entry {
            scope: at.0.clone(),
            practice: at.1.clone(),
            position,
            source,
            config,
        };
        entries.push(match (line, choice) {
            (Some(line), Some(choice)) if marked(at, choice).is_some() => {
                entry(choice, Source::Chosen, Some(line))
            }
            (Some(line), _) => entry(line, Source::ConfigLua, None),
            (None, Some(choice)) => entry(choice, Source::Chosen, None),
            (None, None) => continue,
        });
    }
    let number = |key: &str| own.and_then(|own| own.get(key)).and_then(Value::as_u64);
    let mut problems = lua.problems.clone();
    problems.extend(kept.problems);
    Said {
        entries,
        known: number(KNOWN_KEY).map_or(0, |known| u16::try_from(known).unwrap_or(u16::MAX)),
        asked: own.and_then(|own| own.get(ASKED)) == Some(&Value::Bool(true)),
        unreadable: None,
        problems,
    }
}

/// The table of `scope` in the `practice` of a file, made when `make`. A scope
/// written as one word becomes a table that says the same.
fn table_of<'a>(
    own: &'a mut Map<String, Value>,
    scope: &Scope,
    make: bool,
) -> Option<&'a mut Map<String, Value>> {
    let (key, name) = match scope {
        Scope::All => return Some(own),
        Scope::Project(name) => (PROJECTS, name),
        Scope::Mission(name) => (MISSIONS, name),
    };
    if !matches!(own.get(key), Some(Value::Object(_))) {
        if !make {
            return None;
        }
        own.insert(key.to_owned(), Value::Object(Map::new()));
    }
    let named = own.get_mut(key)?.as_object_mut()?;
    match named.get(name) {
        Some(Value::Object(_)) => {}
        Some(word @ Value::String(_)) => {
            let mut table = Map::new();
            table.insert(POSITION.to_owned(), word.clone());
            named.insert(name.clone(), Value::Object(table));
        }
        _ if make => {
            named.insert(name.clone(), Value::Object(Map::new()));
        }
        _ => return None,
    }
    named.get_mut(name)?.as_object_mut()
}

/// Takes away the tables a removal left empty.
fn tidy(own: &mut Map<String, Value>) {
    for key in [PROJECTS, MISSIONS] {
        if let Some(Value::Object(named)) = own.get_mut(key) {
            for table in named.values_mut().filter_map(Value::as_object_mut) {
                table.retain(|_, value| value.as_object().is_none_or(|apart| !apart.is_empty()));
            }
            named.retain(|_, value| value.as_object().is_none_or(|table| !table.is_empty()));
        }
    }
    own.retain(|_, value| value.as_object().is_none_or(|table| !table.is_empty()));
}

/// Puts in `table`, the whole of `settings.json`, the position chosen for `at`,
/// or takes it away. `held`: `config.lua` says something of it, which this
/// choice then wins over. `guided`: it is the answer of the guided start. What volee
/// does not know in the file stays.
pub fn keep(
    table: &mut Map<String, Value>,
    at: &At,
    position: Option<Position>,
    (held, guided): (bool, bool),
) {
    let mut own = match table.remove(KEY) {
        Some(Value::Object(own)) => own,
        // One word for everything: the same, as a table.
        Some(word @ Value::String(_)) => Map::from_iter([(POSITION.to_owned(), word)]),
        _ => Map::new(),
    };
    if let Some(scope) = table_of(&mut own, &at.0, position.is_some()) {
        let word = position.map(|position| Value::from(position.word()));
        match (&at.1, word) {
            (None, Some(word)) => {
                scope.insert(POSITION.to_owned(), word);
            }
            (None, None) => {
                scope.remove(POSITION);
            }
            (Some(name), word) => {
                let mut apart = match scope.remove(APART) {
                    Some(Value::Object(apart)) => apart,
                    _ => Map::new(),
                };
                match word {
                    Some(word) => apart.insert(name.clone(), word),
                    None => apart.remove(name),
                };
                scope.insert(APART.to_owned(), Value::Object(apart));
            }
        }
    }
    // The answer to the question is given for the list that is known now.
    if *at == (Scope::All, None) {
        // Who answered an earlier list, or answers elsewhere than in the guided
        // start, is not a new person: no later answer makes them one.
        let before = own.get(KNOWN_KEY).and_then(Value::as_u64);
        let new = before.map_or(guided, |known| known >= u64::from(THREE_LEVELS));
        if !new {
            own.insert(ASKED.to_owned(), Value::Bool(true));
        }
        match position {
            Some(_) => own.insert(KNOWN_KEY.to_owned(), Value::from(KNOWN)),
            None => own.remove(KNOWN_KEY),
        };
    }
    tidy(&mut own);
    if !own.is_empty() {
        table.insert(KEY.to_owned(), Value::Object(own));
    }
    let mut marks = match table.remove(OVER) {
        Some(Value::Object(marks)) => marks,
        _ => Map::new(),
    };
    match position.filter(|_| held) {
        Some(position) => marks.insert(mark(at), Value::from(position.word())),
        None => marks.remove(&mark(at)),
    };
    if !marks.is_empty() {
        table.insert(OVER.to_owned(), Value::Object(marks));
    }
}

/// Keeps the position chosen for `at` in the `settings.json` at `path`; `None`
/// takes the choice away. `how`: as [`keep`] takes it. A file that cannot be read is
/// left as it is.
pub fn choose(
    path: &Path,
    at: &At,
    position: Option<Position>,
    how: (bool, bool),
) -> io::Result<()> {
    change(path, |table| keep(table, at, position, how))
}

/// Remembers in the `settings.json` at `path` that the question was put to
/// somebody who updated: it is not put twice.
pub fn asked(path: &Path) -> io::Result<()> {
    change(path, |table| {
        let own = table
            .entry(KEY)
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::String(word) = own {
            *own = Value::Object(Map::from_iter([(
                POSITION.to_owned(),
                Value::from(word.as_str()),
            )]));
        }
        if let Some(own) = own.as_object_mut() {
            own.insert(ASKED.to_owned(), Value::Bool(true));
        }
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_core::practice::{AUTO_MERGE, QUIET_REPORTS, SAME_FILE};

    use super::*;

    fn all() -> At {
        (Scope::All, None)
    }

    fn project(name: &str, practice: Option<&str>) -> At {
        (Scope::Project(name.to_owned()), practice.map(str::to_owned))
    }

    #[test]
    fn a_file_says_it_as_one_word_or_as_a_table_with_its_scopes() {
        let word = read(Some(&json!("propose")), "config.lua");
        assert_eq!(word.positions.get(&all()), Some(&Position::Propose));
        let lines = read(
            Some(&json!({
                "position": "look_after",
                "apart": { "auto_merge": "never" },
                "projects": { "app": { "position": "propose", "apart": { "quiet_reports": "never" } } },
                "missions": { "fix": "never" },
            })),
            "config.lua",
        );
        assert_eq!(lines.problems, Vec::<String>::new());
        assert_eq!(lines.positions.len(), 5);
        assert_eq!(lines.positions[&all()], Position::LookAfter);
        assert_eq!(
            lines.positions[&(Scope::All, Some(AUTO_MERGE.to_owned()))],
            Position::Never
        );
        assert_eq!(lines.positions[&project("app", None)], Position::Propose);
        assert_eq!(
            lines.positions[&project("app", Some(QUIET_REPORTS))],
            Position::Never
        );
        assert_eq!(
            lines.positions[&(Scope::Mission("fix".to_owned()), None)],
            Position::Never
        );
    }

    #[test]
    fn what_is_not_understood_is_said_and_costs_no_other_line() {
        let lines = read(
            Some(&json!({
                "position": "always",
                "apart": { "auto_merge": "never", "same_file": "never", "tidy_desk": "never" },
                "projects": 3,
            })),
            "config.lua",
        );
        assert_eq!(lines.positions.len(), 1);
        assert_eq!(
            lines.problems,
            [
                "config.lua: practice.position is look_after, propose or never, not always",
                "config.lua: practice.apart.same_file: no setting changes same_file, it holds \
                 for everybody",
                "config.lua: practice.apart.tidy_desk: volee knows no practice tidy_desk",
                "config.lua: practice.projects is a table of names",
            ]
        );
        assert!(practice::find(SAME_FILE).is_some());
    }

    #[test]
    fn config_lua_holds_unless_the_choice_was_made_over_its_line() {
        let lua = read(Some(&json!({ "position": "never" })), "config.lua");
        // A choice with no mark, from before the line or by hand: the line holds.
        let table = json!({ "practice": { "position": "look_after", "known": 1 } });
        let both = said(Some(&lua), Some(&table));
        assert_eq!(both.entries.len(), 1);
        assert_eq!(
            (both.entries[0].position, both.entries[0].source),
            (Position::Never, Source::ConfigLua)
        );
        // Chosen over the line: the choice holds, and the line is said.
        let mut table = Map::new();
        keep(&mut table, &all(), Some(Position::LookAfter), (true, false));
        let both = said(Some(&lua), Some(&Value::Object(table.clone())));
        assert_eq!(
            (
                both.entries[0].position,
                both.entries[0].source,
                both.entries[0].config
            ),
            (Position::LookAfter, Source::Chosen, Some(Position::Never))
        );
        assert_eq!(both.known, KNOWN);
        assert!(both.answered());
        // Taken away: the line holds again, and the question is not put again.
        keep(&mut table, &all(), None, (false, false));
        let left = json!({ "practice": { "asked": true } });
        assert_eq!(Value::Object(table), left);
    }

    #[test]
    fn nothing_is_told_when_a_file_cannot_be_read() {
        let lua = Lines::default();
        assert!(said(None, Some(&json!({}))).unreadable.is_some());
        assert!(said(Some(&lua), None).unreadable.is_some());
        let empty = said(Some(&lua), Some(&json!({})));
        assert_eq!(empty, Said::default());
        assert!(!empty.answered());
    }

    #[test]
    fn a_choice_is_written_where_it_belongs_and_the_rest_of_the_file_stays() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        std::fs::write(
            &file,
            r#"{"review": {"auto": true}, "practice": {"later": 4, "missions": {"fix": "never"}}}"#,
        )
        .unwrap();
        choose(&file, &all(), Some(Position::Propose), (false, false)).unwrap();
        choose(
            &file,
            &project("app", Some(AUTO_MERGE)),
            Some(Position::LookAfter),
            (false, false),
        )
        .unwrap();
        let mission = (Scope::Mission("fix".to_owned()), Some(QUIET_REPORTS.into()));
        choose(&file, &mission, Some(Position::Propose), (false, false)).unwrap();
        asked(&file).unwrap();
        let table = Value::Object(crate::chosen::read(&file).unwrap());
        assert_eq!(
            table,
            json!({
                "review": { "auto": true },
                "practice": {
                    "later": 4,
                    "position": "propose",
                    "known": 2,
                    "asked": true,
                    "projects": { "app": { "apart": { "auto_merge": "look_after" } } },
                    "missions": { "fix": { "position": "never", "apart": { "quiet_reports": "propose" } } },
                },
            })
        );
        let now = said(Some(&Lines::default()), Some(&table));
        assert_eq!(now.entries.len(), 4);
        assert!(now.asked);
        choose(
            &file,
            &project("app", Some(AUTO_MERGE)),
            None,
            (false, false),
        )
        .unwrap();
        let table = Value::Object(crate::chosen::read(&file).unwrap());
        assert_eq!(table["practice"].get("projects"), None);
    }

    #[test]
    fn config_lua_loads_with_the_setting_and_says_what_it_does_not_understand() {
        let home = Path::new("/home/someone");
        let path = Path::new("/home/someone/config.lua");
        let config = crate::Config::parse(
            r#"return { practice = { position = "propose", apart = { auto_merge = "sometimes" },
                 projects = { app = "never" } } }"#,
            path,
            home,
        )
        .unwrap();
        assert_eq!(config.practice.positions[&all()], Position::Propose);
        assert_eq!(
            config.practice.positions[&project("app", None)],
            Position::Never
        );
        assert_eq!(config.practice.problems.len(), 1);
        let word = crate::Config::parse(r#"return { practice = "look_after" }"#, path, home);
        assert_eq!(
            word.unwrap().practice.positions[&all()],
            Position::LookAfter
        );
        let none = crate::Config::parse("return {}", path, home).unwrap();
        assert_eq!(none.practice, Lines::default());
    }

    /// Hard work gets the strongest model by itself only for who started with it.
    #[test]
    fn a_new_person_is_told_from_one_who_updates() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let starts = |before: &str, guided: Option<bool>| {
            std::fs::write(&file, before).unwrap();
            if let Some(guided) = guided {
                choose(&file, &all(), Some(Position::LookAfter), (false, guided)).unwrap();
            }
            let table = Value::Object(crate::chosen::read(&file).unwrap());
            said(Some(&Lines::default()), Some(&table)).starts_with_three_levels()
        };
        let new = r#"{"practice": {"position": "propose", "known": 2}}"#;
        let earlier = r#"{"practice": {"position": "propose", "known": 1}}"#;
        assert!(starts("{}", Some(true)), "the guided start");
        assert!(starts(new, None) && starts(new, Some(false)), "it stays");
        assert!(!starts("{}", None), "nobody answered");
        assert!(
            !starts("{}", Some(false)),
            "after an update, or by a command"
        );
        assert!(!starts(earlier, None), "an earlier list");
        assert!(!starts(earlier, Some(false)), "changed since");
        assert!(!starts(r#"{"practice": {"asked": true}}"#, Some(true)));
        // Written in config.lua alone: volee cannot tell.
        let lua = read(Some(&Value::from("propose")), "config.lua");
        assert!(!said(Some(&lua), Some(&json!({}))).starts_with_three_levels());
        assert!(!said(None, Some(&json!({}))).starts_with_three_levels());
    }
}
