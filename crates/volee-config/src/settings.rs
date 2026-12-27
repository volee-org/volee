//! The settings the person changes in volee, all in one list (ADR 0066): what
//! each is, the file that keeps it, and which of the files wins.
//!
//! `config.lua` wins when the person wrote the key there; then what was chosen
//! in volee; then the default. Everything here is pure: [`crate::chosen`]
//! reads and writes the files. To add a setting, add one line to [`ALL`].

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::chosen::Kept;

/// One value a setting takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Literal {
    /// On or off.
    Switch(bool),
    /// A number.
    Number(u16),
    /// A word.
    Word(&'static str),
}

impl Literal {
    /// As a file keeps it.
    pub fn value(self) -> Value {
        match self {
            Self::Switch(on) => Value::from(on),
            Self::Number(number) => Value::from(number),
            Self::Word(word) => Value::from(word),
        }
    }
}

/// What a setting accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// On or off.
    Switch,
    /// A whole number, from 0 to this one.
    UpTo(u16),
    /// One of these.
    OneOf(&'static [Literal]),
    /// A theme: only the interface knows those of this machine, so any name
    /// is kept, and one that is not there is shown as such.
    Theme,
}

/// A setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// Its name: the path of the key in `config.lua`, with dots.
    pub key: &'static str,
    /// The file that keeps what is chosen in volee.
    pub kept: Kept,
    /// Its path in that file, with dots.
    pub at: &'static str,
    /// What it accepts.
    pub kind: Kind,
    /// Its value when nobody says.
    pub default: Literal,
    /// Whether it gives an agent a right of the person's: what its file says
    /// then only counts when the daemon wrote it for the person.
    pub guarded: bool,
}

const fn spec(key: &'static str, kept: Kept, at: &'static str, kind: Kind, or: Literal) -> Spec {
    Spec {
        key,
        kept,
        at,
        kind,
        default: or,
        guarded: false,
    }
}

const ON: Literal = Literal::Switch(true);
const OFF: Literal = Literal::Switch(false);

/// Minutes before the birds come by themselves.
const BIRDS_AFTER: &[Literal] = &[
    Literal::Number(1),
    Literal::Number(5),
    Literal::Number(10),
    Literal::Number(30),
    Literal::Word("never"),
];

/// Every setting, in the order it is shown.
#[rustfmt::skip]
pub const ALL: &[Spec] = &[
    Spec { guarded: true, ..spec("lead.answers", Kept::Settings, "lead.answers", Kind::Switch, OFF) },
    spec("sound.enabled", Kept::Sound, "enabled", Kind::Switch, ON),
    spec("sound.volume", Kept::Sound, "volume", Kind::UpTo(100), Literal::Number(70)),
    spec("sound.question.enabled", Kept::Sound, "question.enabled", Kind::Switch, ON),
    spec("sound.permission.enabled", Kept::Sound, "permission.enabled", Kind::Switch, OFF),
    spec("sound.finished.enabled", Kept::Sound, "finished.enabled", Kind::Switch, OFF),
    spec("notifications.enabled", Kept::Settings, "notifications.enabled", Kind::Switch, ON),
    spec("theme", Kept::Interface, "theme", Kind::Theme, Literal::Word("auto")),
    spec("animations", Kept::Settings, "animations", Kind::Switch, ON),
    spec("birds_after", Kept::Interface, "birds_after", Kind::OneOf(BIRDS_AFTER), Literal::Number(5)),
    spec("review.auto", Kept::Settings, "review.auto", Kind::Switch, ON),
    spec("reports.enabled", Kept::Settings, "reports.enabled", Kind::Switch, ON),
    spec("reports.wake", Kept::Settings, "reports.wake", Kind::Switch, ON),
];

/// The setting named `key`.
pub fn find(key: &str) -> Option<&'static Spec> {
    ALL.iter().find(|spec| spec.key == key)
}

impl Spec {
    /// Whether `value` is one it accepts.
    pub fn accepts(&self, value: &Value) -> bool {
        match self.kind {
            Kind::Switch => value.is_boolean(),
            Kind::UpTo(most) => value.as_u64().is_some_and(|n| n <= u64::from(most)),
            Kind::OneOf(these) => these.iter().any(|one| one.value() == *value),
            Kind::Theme => value.as_str().is_some_and(|name| !name.trim().is_empty()),
        }
    }

    /// What it accepts, in words.
    pub fn accepted(&self) -> String {
        match self.kind {
            Kind::Switch => "on or off".to_owned(),
            Kind::UpTo(most) => format!("a number from 0 to {most}"),
            Kind::OneOf(these) => these
                .iter()
                .map(|one| shown(&one.value()))
                .collect::<Vec<_>>()
                .join(", "),
            Kind::Theme => "the name of a theme".to_owned(),
        }
    }

    /// The value a person types: `on`, `35`, `never`.
    pub fn read(&self, typed: &str) -> Result<Value, String> {
        let value = match (self.kind, typed) {
            (Kind::Switch, "on" | "yes" | "true") => Value::from(true),
            (Kind::Switch, "off" | "no" | "false") => Value::from(false),
            (Kind::Theme, name) => Value::from(name),
            (_, typed) => typed
                .parse::<u16>()
                .map_or_else(|_| Value::from(typed), Value::from),
        };
        self.checked(value)
    }

    /// `value`, or why it is refused.
    pub fn checked(&self, value: Value) -> Result<Value, String> {
        if self.accepts(&value) {
            return Ok(value);
        }
        Err(format!(
            "{} is {}, not {}",
            self.key,
            self.accepted(),
            shown(&value)
        ))
    }
}

/// A value in the words of a person.
pub fn shown(value: &Value) -> String {
    match value {
        Value::Bool(true) => "on".to_owned(),
        Value::Bool(false) => "off".to_owned(),
        Value::String(word) => word.clone(),
        other => other.to_string(),
    }
}

/// The settings a person wrote in `config.lua`, by name; those left out are
/// not there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written(BTreeMap<&'static str, Value>);

impl Written {
    /// Finds them in the table the file returned.
    pub(crate) fn of(table: &Value) -> Self {
        Self::keep(|spec| at(table, spec.key).cloned())
    }

    /// Those `says` has a value for.
    pub fn keep(says: impl Fn(&Spec) -> Option<Value>) -> Self {
        Self(
            ALL.iter()
                .filter_map(|spec| Some((spec.key, says(spec)?)))
                .collect(),
        )
    }

    /// What it says of `spec`.
    pub fn get(&self, spec: &Spec) -> Option<&Value> {
        self.0.get(spec.key)
    }
}

/// The value at a path with dots.
pub fn at<'a>(table: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.')
        .try_fold(table, |table, key| table.get(key))
        .filter(|value| !value.is_null())
}

/// Puts `value` at a path with dots, or takes away what is there. The rest
/// of the table stays; a table left empty by a removal goes with it.
pub fn put(table: &mut Map<String, Value>, path: &str, value: Option<&Value>) {
    let Some((first, rest)) = path.split_once('.') else {
        match value {
            Some(value) => table.insert(path.to_owned(), value.clone()),
            None => table.remove(path),
        };
        return;
    };
    match (table.get_mut(first), value) {
        (Some(Value::Object(inner)), _) => {
            put(inner, rest, value);
            if inner.is_empty() {
                table.remove(first);
            }
        }
        // What is there is no table: no setting of volee's was in it.
        (_, Some(_)) => {
            let mut inner = Map::new();
            put(&mut inner, rest, value);
            table.insert(first.to_owned(), Value::Object(inner));
        }
        (_, None) => {}
    }
}

/// Where a value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The person wrote it in `config.lua`: it is changed there only.
    ConfigLua,
    /// It was chosen in volee.
    Chosen,
    /// Nobody said.
    Default,
}

/// What a file of volee's says of one setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said<'a> {
    /// Nothing.
    Nothing,
    /// This.
    This(&'a Value),
    /// The file cannot be read, so nobody knows.
    Unreadable,
}

/// What the daemon remembers having accepted for one setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory<'a> {
    /// It never read the file.
    None,
    /// Nothing was chosen.
    Nothing,
    /// This.
    This(&'a Value),
}

/// A setting as it holds now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    /// The setting.
    pub spec: &'static Spec,
    /// Its value.
    pub value: Value,
    /// Where the value comes from.
    pub source: Source,
    /// Why what its file says is not used, when it is not.
    pub problem: Option<String>,
}

impl Settled {
    /// Whether it is on.
    pub fn on(&self) -> bool {
        self.value == Value::Bool(true)
    }
}

/// The value of `spec`: `config.lua` when the person wrote it there, else what
/// its file says, else its default.
///
/// A file that cannot be read never turns anything on: what the daemon
/// remembers holds, and a switch it does not remember is off. What a file says
/// of a guarded setting only counts when the daemon remembers the same.
pub fn settle(
    spec: &'static Spec,
    config: Option<&Value>,
    said: Said<'_>,
    memory: Memory<'_>,
) -> Settled {
    let settled = |value: Value, source, problem: Option<String>| Settled {
        spec,
        value,
        source,
        problem,
    };
    if let Some(value) = config {
        return settled(value.clone(), Source::ConfigLua, None);
    }
    let default = || spec.default.value();
    let file = spec.kept.file();
    let problem = match said {
        Said::Nothing => return settled(default(), Source::Default, None),
        Said::This(value) if spec.accepts(value) => {
            if !spec.guarded || memory == Memory::This(value) {
                return settled(value.clone(), Source::Chosen, None);
            }
            // Written there by something else than volee.
            let why = format!(
                "{file} says {}, which was not chosen in volee: it does not count",
                shown(value)
            );
            return settled(default(), Source::Default, Some(why));
        }
        Said::This(value) => format!(
            "{file} says {}, and it is {}",
            shown(value),
            spec.accepted()
        ),
        Said::Unreadable => format!("{file} cannot be read"),
    };
    let (value, source) = match memory {
        // A right is not given on a memory alone.
        _ if spec.guarded => (default(), Source::Default),
        Memory::This(value) => (value.clone(), Source::Chosen),
        Memory::None if spec.kind == Kind::Switch => (Value::Bool(false), Source::Default),
        Memory::None | Memory::Nothing => (default(), Source::Default),
    };
    settled(value, source, Some(problem))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn the(key: &str) -> &'static Spec {
        find(key).expect("a setting")
    }

    #[test]
    fn each_setting_is_there_once_and_accepts_its_default() {
        for spec in ALL {
            assert_eq!(find(spec.key), Some(spec), "{} is there twice", spec.key);
            assert!(spec.accepts(&spec.default.value()), "{}", spec.key);
            let place = |other: &&Spec| (other.kept, other.at) == (spec.kept, spec.at);
            assert_eq!(ALL.iter().filter(place).count(), 1, "{}", spec.at);
        }
        // Only the right of the person's is guarded.
        let guarded: Vec<&str> = ALL.iter().filter(|s| s.guarded).map(|s| s.key).collect();
        assert_eq!(guarded, ["lead.answers"]);
    }

    #[test]
    fn config_lua_then_what_was_chosen_then_the_default() {
        let auto = the("review.auto");
        let off = json!(false);
        let on = json!(true);
        let by = |config, said| {
            let settled = settle(auto, config, said, Memory::None);
            assert_eq!(settled.problem, None);
            (settled.on(), settled.source)
        };
        assert_eq!(by(None, Said::Nothing), (true, Source::Default));
        assert_eq!(by(None, Said::This(&off)), (false, Source::Chosen));
        assert_eq!(
            by(Some(&on), Said::This(&off)),
            (true, Source::ConfigLua),
            "the person's own file wins, even with the value of the default"
        );
        assert_eq!(by(Some(&on), Said::Unreadable), (true, Source::ConfigLua));
    }

    #[test]
    fn a_file_that_cannot_be_read_turns_nothing_on() {
        for spec in ALL.iter().filter(|spec| spec.kind == Kind::Switch) {
            let unknown = settle(spec, None, Said::Unreadable, Memory::None);
            assert!(!unknown.on(), "{}", spec.key);
            assert!(unknown.problem.is_some());
            let off = json!(false);
            let off = settle(spec, None, Said::Unreadable, Memory::This(&off));
            assert!(!off.on(), "{}", spec.key);
        }
        // What nobody had chosen stays at its default.
        let wake = settle(the("reports.wake"), None, Said::Unreadable, Memory::Nothing);
        assert!(wake.on());
        assert_eq!(wake.source, Source::Default);
        // A value of the wrong kind is no value either.
        let word = json!("yes");
        let auto = settle(
            the("review.auto"),
            None,
            Said::This(&word),
            Memory::This(&json!(false)),
        );
        assert!(!auto.on());
        assert!(auto.problem.unwrap().contains("settings.json says yes"));
    }

    #[test]
    fn a_right_counts_only_when_the_daemon_wrote_it_for_the_person() {
        let answers = the("lead.answers");
        let (on, off) = (json!(true), json!(false));
        let by = |said, memory| settle(answers, None, said, memory);
        let chosen = by(Said::This(&on), Memory::This(&on));
        assert!(chosen.on() && chosen.problem.is_none());
        for memory in [Memory::None, Memory::Nothing, Memory::This(&off)] {
            let written = by(Said::This(&on), memory);
            assert!(!written.on(), "{memory:?}");
            assert!(written.problem.unwrap().contains("not chosen in volee"));
        }
        // Taken away by hand, or in a file that cannot be read: off.
        assert!(!by(Said::This(&off), Memory::This(&on)).on());
        assert!(!by(Said::Nothing, Memory::This(&on)).on());
        assert!(!by(Said::Unreadable, Memory::This(&on)).on());
        // The person's own file needs nobody.
        assert!(settle(answers, Some(&on), Said::Nothing, Memory::None).on());
    }

    #[test]
    fn what_a_person_types_is_read_or_refused_with_what_is_accepted() {
        assert_eq!(the("lead.answers").read("on"), Ok(json!(true)));
        assert_eq!(the("sound.volume").read("35"), Ok(json!(35)));
        assert_eq!(the("birds_after").read("never"), Ok(json!("never")));
        assert_eq!(the("birds_after").read("10"), Ok(json!(10)));
        assert_eq!(the("theme").read("404"), Ok(json!("404")));
        for (key, typed, said) in [
            ("review.auto", "1", "on or off"),
            ("sound.volume", "101", "0 to 100"),
            ("sound.volume", "-1", "0 to 100"),
            ("birds_after", "7", "1, 5, 10, 30, never"),
            ("theme", " ", "name of a theme"),
        ] {
            let why = the(key).read(typed).expect_err(typed);
            assert!(why.contains(said), "{why}");
        }
    }

    #[test]
    fn what_config_lua_says_is_told_from_what_it_leaves_out() {
        let parse = |text| {
            let path = std::path::Path::new("config.lua");
            crate::Config::parse(text, path, path)
                .expect("it loads")
                .written
        };
        assert_eq!(
            parse("return { review = {}, lead = {} }"),
            Written::default()
        );
        let written = parse(
            "return { review = { auto = true }, sound = { volume = 70, question = { enabled = false } }, birds_after = 'never' }",
        );
        assert_eq!(written.get(the("review.auto")), Some(&json!(true)));
        assert_eq!(written.get(the("sound.volume")), Some(&json!(70)));
        assert_eq!(
            written.get(the("sound.question.enabled")),
            Some(&json!(false))
        );
        assert_eq!(written.get(the("birds_after")), Some(&json!("never")));
        assert_eq!(written.get(the("lead.answers")), None);
    }

    #[test]
    fn a_path_is_put_and_taken_away_without_touching_the_rest() {
        let Value::Object(mut table) = json!({ "a": { "x": 1 }, "later": [1] }) else {
            unreachable!()
        };
        put(&mut table, "a.y", Some(&json!(2)));
        put(&mut table, "b.z", Some(&json!(3)));
        assert_eq!(
            Value::Object(table.clone()),
            json!({ "a": { "x": 1, "y": 2 }, "b": { "z": 3 }, "later": [1] })
        );
        put(&mut table, "b.z", None);
        put(&mut table, "none.z", None);
        put(&mut table, "a.y", None);
        assert_eq!(
            Value::Object(table),
            json!({ "a": { "x": 1 }, "later": [1] })
        );
    }
}
