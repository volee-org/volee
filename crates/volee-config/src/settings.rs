//! The settings the person changes in volee, all in one list (ADR 0066): what
//! each is, the file that keeps it, and which of the files wins.
//!
//! What was chosen in volee over a line of `config.lua` wins; then that line;
//! then what was chosen while there was none; then the default. Everything here is pure: [`crate::chosen`]
//! reads and writes the files. To add a setting, add one line to [`ROWS`]: a
//! row is what the person sees, and it holds one key, or a few that make one
//! choice.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::QuietHours;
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
    /// A number of minutes up to a day, 0 for never; the interface offers these.
    Minutes(&'static [Literal]),
    /// Hours of the day, such as `22:00-08:00`, or `none`; the interface offers
    /// these.
    Hours(&'static [Literal]),
    /// A theme: only the interface knows those of this machine, so any name
    /// is kept, and one that is not there is shown as such.
    Theme,
    /// A sound of the system by name, or a file. Empty: the usual one.
    Sound,
    /// The name of a language, as the person writes it
    /// ([`crate::language::clean`]). Empty: none was chosen.
    Language,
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
    /// The file and the path a volee before this one read it from: they count
    /// as long as nothing is said in `kept`.
    pub before: Option<(Kept, &'static str)>,
    /// What it accepts.
    pub kind: Kind,
    /// Its value when nobody says.
    pub default: Literal,
    /// Whether it gives an agent a right of the person's: what its file says
    /// then only counts when the daemon wrote it for the person.
    pub guarded: bool,
    /// Whether it spends the person's quota when on: it is then off when
    /// nobody can tell what was chosen.
    pub costly: bool,
    /// Whether it is changed also when nobody can tell who asks: how volee looks
    /// and sounds, which a script of the person's may set without a terminal.
    /// What decides, spends or warns is not: in doubt it is not the person (ADR
    /// 0059). An agent volee knows changes none of them.
    pub harmless: bool,
}

/// One that is changed also when nobody can tell who asks.
const fn harmless(spec: Spec) -> Spec {
    Spec {
        harmless: true,
        ..spec
    }
}

const fn spec(key: &'static str, kept: Kept, at: &'static str, kind: Kind, or: Literal) -> Spec {
    Spec {
        key,
        kept,
        at,
        before: None,
        kind,
        default: or,
        guarded: false,
        costly: false,
        harmless: false,
    }
}

/// What a row is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Who decides.
    Decides,
    /// How the person is told.
    Tells,
    /// How it looks.
    Looks,
}

/// How the keys of a row make its one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// It has one key.
    One,
    /// Two switches: the first word when both are on, the second when only the
    /// first is, `none` when the first is off.
    Two(&'static str, &'static str),
    /// The name of a sound, or `none`, over `enabled` and `name`.
    Sound,
}

/// A line of the settings, as the person sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// Its name.
    pub key: &'static str,
    /// Where it is listed.
    pub group: Group,
    /// How its keys make its value.
    pub shape: Shape,
    /// Its keys.
    pub parts: &'static [Spec],
}

const fn row(group: Group, parts: &'static [Spec]) -> Row {
    Row {
        key: parts[0].key,
        group,
        shape: Shape::One,
        parts,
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

/// Minutes before what still waits is heard once more.
const REMIND_AFTER: &[Literal] = &[
    Literal::Number(10),
    Literal::Number(30),
    Literal::Number(60),
    Literal::Number(0),
];
const DAY: u64 = 24 * 60;

/// Hours with neither a sound nor a notification: any others are typed in a command.
const QUIET_HOURS: &[Literal] = &[
    Literal::Word(NONE),
    Literal::Word("22:00-07:00"),
    Literal::Word("23:00-07:00"),
    Literal::Word("00:00-08:00"),
];

/// How the birds are drawn, as the interface names it.
const FEATHERS: &[Literal] = &[
    Literal::Word("swallow"),
    Literal::Word("pompon"),
    Literal::Word("nightingale"),
];

/// Off for one that is not chosen, among the values of a row of a few keys.
pub const NONE: &str = "none";
/// The agent above is woken to read a report.
pub const WAKE: &str = "wake";
/// The report waits for the next turn of the agent above.
pub const WAIT: &str = "wait";
/// The person is notified when no volee is in front of them, open or not.
pub const UNSEEN: &str = "unseen";
/// The person is notified only while no volee is open.
pub const CLOSED: &str = "closed";

/// Every setting, in the order it is shown.
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    row(Group::Decides, &[Spec { guarded: true, ..spec("lead.answers", Kept::Settings, "lead.answers", Kind::Switch, OFF) }]),
    row(Group::Decides, &[Spec { costly: true, ..spec("review.auto", Kept::Settings, "review.auto", Kind::Switch, OFF) }]),
    Row { key: "reports", group: Group::Decides, shape: Shape::Two(WAKE, WAIT), parts: &[
        spec("reports.enabled", Kept::Settings, "reports.enabled", Kind::Switch, ON),
        spec("reports.wake", Kept::Settings, "reports.wake", Kind::Switch, ON),
    ] },
    row(Group::Tells, &[harmless(spec("sound.enabled", Kept::Sound, "enabled", Kind::Switch, ON))]),
    row(Group::Tells, &[harmless(spec("sound.volume", Kept::Sound, "volume", Kind::UpTo(100), Literal::Number(70)))]),
    Row { key: "sound.question", group: Group::Tells, shape: Shape::Sound, parts: &[
        harmless(spec("sound.question.enabled", Kept::Sound, "question.enabled", Kind::Switch, ON)),
        harmless(spec("sound.question.name", Kept::Sound, "question.name", Kind::Sound, Literal::Word(""))),
    ] },
    Row { key: "sound.permission", group: Group::Tells, shape: Shape::Sound, parts: &[
        harmless(spec("sound.permission.enabled", Kept::Sound, "permission.enabled", Kind::Switch, OFF)),
        harmless(spec("sound.permission.name", Kept::Sound, "permission.name", Kind::Sound, Literal::Word(""))),
    ] },
    Row { key: "sound.opinion", group: Group::Tells, shape: Shape::Sound, parts: &[
        harmless(spec("sound.opinion.enabled", Kept::Sound, "opinion.enabled", Kind::Switch, OFF)),
        harmless(spec("sound.opinion.name", Kept::Sound, "opinion.name", Kind::Sound, Literal::Word(""))),
    ] },
    Row { key: "sound.finished", group: Group::Tells, shape: Shape::Sound, parts: &[
        harmless(spec("sound.finished.enabled", Kept::Sound, "finished.enabled", Kind::Switch, OFF)),
        harmless(spec("sound.finished.name", Kept::Sound, "finished.name", Kind::Sound, Literal::Word(""))),
    ] },
    // One choice, so one file: `config.lua` has the second key among the sounds.
    Row { key: "notifications", group: Group::Tells, shape: Shape::Two(UNSEEN, CLOSED), parts: &[
        spec("notifications.enabled", Kept::Settings, "notifications.enabled", Kind::Switch, ON),
        Spec { before: Some((Kept::Sound, "notify_unfocused")), ..spec("sound.notify_unfocused", Kept::Settings, "notifications.unfocused", Kind::Switch, ON) },
    ] },
    row(Group::Tells, &[spec("sound.remind_after", Kept::Sound, "remind_after", Kind::Minutes(REMIND_AFTER), Literal::Number(30))]),
    row(Group::Tells, &[spec("sound.quiet_hours", Kept::Sound, "quiet_hours", Kind::Hours(QUIET_HOURS), Literal::Word(NONE))]),
    row(Group::Looks, &[harmless(spec("theme", Kept::Interface, "theme", Kind::Theme, Literal::Word("auto")))]),
    row(Group::Looks, &[harmless(spec("animations", Kept::Settings, "animations", Kind::Switch, ON))]),
    row(Group::Looks, &[harmless(spec("birds_after", Kept::Interface, "birds_after", Kind::OneOf(BIRDS_AFTER), Literal::Number(5)))]),
    row(Group::Looks, &[harmless(spec("birds.feathers", Kept::Interface, "birds.feathers", Kind::OneOf(FEATHERS), Literal::Word("swallow")))]),
];

/// The keys that no row shows: a command changes them, under the same rules.
/// The one that is missing on purpose is `sound.player`, a program volee runs:
/// it is written in a file, by hand.
const UNLISTED: &[Spec] = &[
    harmless(spec(
        "sound.name",
        Kept::Sound,
        "name",
        Kind::Sound,
        Literal::Word(""),
    )),
    // When a finished work is explained without being asked (ADR 0092). Only
    // on a key for everybody: nothing is spent that was not asked.
    spec(
        EXPLAIN,
        Kept::Settings,
        EXPLAIN,
        Kind::OneOf(EXPLAIN_WHEN),
        Literal::Word(EXPLAIN_WHEN_WORDS[0]),
    ),
    // The language of the AI (ADR 0091): its line in the Settings comes with
    // its screen. It is told to every agent: only the person changes it.
    spec(
        crate::language::KEY,
        Kept::Settings,
        crate::language::KEY,
        Kind::Language,
        Literal::Word(""),
    ),
];

/// The key that says when a finished work is explained without being asked.
pub const EXPLAIN: &str = "review.explain";

/// What it can be: only on a key, ahead of time when the work touches several
/// parts, always ahead of time.
pub const EXPLAIN_WHEN_WORDS: [&str; 3] = ["on_a_key", "several_parts", "always"];

const EXPLAIN_WHEN: &[Literal] = &[
    Literal::Word(EXPLAIN_WHEN_WORDS[0]),
    Literal::Word(EXPLAIN_WHEN_WORDS[1]),
    Literal::Word(EXPLAIN_WHEN_WORDS[2]),
];

/// Every key, of the rows and of the commands.
pub fn all() -> impl Iterator<Item = &'static Spec> {
    ROWS.iter().flat_map(|row| row.parts).chain(UNLISTED)
}

/// Whether the row or the key `key` is changed also when nobody can tell who
/// asks.
pub fn is_harmless(key: &str) -> bool {
    let parts = row_of(key).map_or_else(
        || find(key).map(std::slice::from_ref).unwrap_or_default(),
        |row| row.parts,
    );
    !parts.is_empty() && parts.iter().all(|spec| spec.harmless)
}

/// The key named `key`.
pub fn find(key: &str) -> Option<&'static Spec> {
    all().find(|spec| spec.key == key)
}

/// The row named `key`.
pub fn row_of(key: &str) -> Option<&'static Row> {
    ROWS.iter().find(|row| row.key == key)
}

impl Row {
    /// Its one value, from those of its keys, in their order. A sound left to
    /// the usual one is an empty name.
    pub fn joined(&self, parts: &[Value]) -> Value {
        let on = |at: usize| parts.get(at) == Some(&Value::Bool(true));
        match self.shape {
            Shape::One => parts.first().cloned().unwrap_or_default(),
            _ if !on(0) => Value::from(NONE),
            Shape::Two(both, first) => Value::from(if on(1) { both } else { first }),
            Shape::Sound => parts.get(1).cloned().unwrap_or_default(),
        }
    }

    /// What each of its keys is when it is `value`, or why it cannot be.
    /// `None` leaves a key as it is.
    pub fn split(&self, value: &Value) -> Result<Vec<(&'static Spec, Option<Value>)>, String> {
        let parts: &'static [Spec] = self.parts;
        let (on, off) = (Some(Value::from(true)), Some(Value::from(false)));
        match (self.shape, value.as_str()) {
            (Shape::One, _) => {
                let value = parts[0].checked(value.clone())?;
                Ok(vec![(&parts[0], Some(value))])
            }
            (Shape::Two(both, _), Some(word)) if word == both => {
                Ok(vec![(&parts[0], on.clone()), (&parts[1], on)])
            }
            (Shape::Two(_, first), Some(word)) if word == first => {
                Ok(vec![(&parts[0], on), (&parts[1], off)])
            }
            // The sound chosen before stays, for when it is on again.
            (Shape::Two(..) | Shape::Sound, Some(NONE)) => {
                Ok(vec![(&parts[0], off), (&parts[1], None)])
            }
            (Shape::Sound, Some(name)) if !name.trim().is_empty() => {
                Ok(vec![(&parts[0], on), (&parts[1], Some(Value::from(name)))])
            }
            _ => Err(format!(
                "{} is {}, not {}",
                self.key,
                self.accepted(),
                shown(value)
            )),
        }
    }

    /// What it accepts, in words.
    pub fn accepted(&self) -> String {
        match self.shape {
            Shape::One => self.parts[0].accepted(),
            Shape::Two(both, first) => format!("{both}, {first}, {NONE}"),
            Shape::Sound => format!("the name of a sound, a file, or {NONE}"),
        }
    }

    /// What the arrows go through, and the most of one that is a number. The
    /// sounds and the themes are those of the machine: they are not known here.
    pub fn offered(&self) -> (Vec<Value>, Option<u16>) {
        let these = |these: &[Literal]| these.iter().map(|one| one.value()).collect();
        match (self.shape, self.parts[0].kind) {
            (Shape::Two(both, first), _) => (vec![both.into(), first.into(), NONE.into()], None),
            (Shape::Sound, _) | (_, Kind::Theme | Kind::Sound | Kind::Language) => {
                (Vec::new(), None)
            }
            (_, Kind::Switch) => (vec![true.into(), false.into()], None),
            (_, Kind::UpTo(most)) => (Vec::new(), Some(most)),
            (_, Kind::OneOf(all) | Kind::Minutes(all) | Kind::Hours(all)) => (these(all), None),
        }
    }

    /// Whether it takes other values than those the arrows go through.
    pub fn takes_others(&self) -> bool {
        self.shape == Shape::Sound
            || matches!(self.parts[0].kind, Kind::Minutes(_) | Kind::Hours(_))
    }

    /// The value a person types.
    pub fn read(&self, typed: &str) -> Result<Value, String> {
        if self.shape == Shape::One {
            return self.parts[0].read(typed);
        }
        let value = Value::from(typed);
        self.split(&value).map(|_| value)
    }
}

impl Spec {
    /// Whether `value` is one it accepts.
    pub fn accepts(&self, value: &Value) -> bool {
        match self.kind {
            Kind::Switch => value.is_boolean(),
            Kind::UpTo(most) => value.as_u64().is_some_and(|n| n <= u64::from(most)),
            Kind::OneOf(these) => these.iter().any(|one| one.value() == *value),
            Kind::Minutes(_) => value.as_u64().is_some_and(|n| n <= DAY),
            Kind::Hours(_) => value
                .as_str()
                .is_some_and(|hours| hours == NONE || hours.parse::<QuietHours>().is_ok()),
            Kind::Theme => value.as_str().is_some_and(|name| !name.trim().is_empty()),
            Kind::Sound => value.is_string(),
            // Empty is what it is when nobody chose: no file writes it.
            Kind::Language => value
                .as_str()
                .is_some_and(|name| name.is_empty() || crate::language::accepts(name)),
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
            Kind::Minutes(_) => format!("minutes, up to {DAY}, or never"),
            Kind::Hours(_) => format!("hours such as 22:00-08:00, or {NONE}"),
            Kind::Theme => "the name of a theme".to_owned(),
            Kind::Sound => "the name of a sound or a file".to_owned(),
            Kind::Language => format!(
                "the name of a language on one line, such as français or pt-BR ({} characters \
                 at most)",
                crate::language::MOST
            ),
        }
    }

    /// The value a person types: `on`, `35`, `never`.
    pub fn read(&self, typed: &str) -> Result<Value, String> {
        let value = match (self.kind, typed) {
            (Kind::Switch, "on" | "yes" | "true") => Value::from(true),
            (Kind::Switch, "off" | "no" | "false") => Value::from(false),
            (Kind::Minutes(_), "never") => Value::from(0),
            (Kind::Hours(_), typed) => Value::from(
                typed
                    .parse::<QuietHours>()
                    .map_or_else(|_| typed.to_owned(), |hours| hours.to_string()),
            ),
            (Kind::Theme | Kind::Sound, name) => Value::from(name),
            // Kept trimmed; what is not a name is refused with its own reason.
            (Kind::Language, name) => {
                return crate::language::clean(name)
                    .map(Value::from)
                    .map_err(|why| format!("{}: {why}", self.key));
            }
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
        // A sound that nobody named.
        Value::String(word) if word.is_empty() => "the usual one".to_owned(),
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
            all()
                .filter_map(|spec| Some((spec.key, says(spec)?)))
                .collect(),
        )
    }

    /// What it says of `spec`.
    pub fn get(&self, spec: &Spec) -> Option<&Value> {
        self.get_key(spec.key)
    }

    /// All it says, by name.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, &Value)> {
        self.0.iter().map(|(key, value)| (*key, value))
    }

    /// What it says of `key`.
    pub fn get_key(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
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
    /// The person wrote it in `config.lua`.
    ConfigLua,
    /// It was chosen in volee.
    Chosen,
    /// Nobody said.
    Default,
}

/// What `config.lua` says of one setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Config<'a> {
    /// Nothing: the person left it out.
    Silent,
    /// This.
    Says(&'a Value),
    /// It does not load; it said this when it last did, if it said anything.
    Unread(Option<&'a Value>),
    /// It does not load, and nobody knows what it said before.
    Unknown,
}

/// What a file of volee's says of one setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said<'a> {
    /// Nothing.
    Nothing,
    /// This.
    This(&'a Value),
    /// This, chosen over the line of `config.lua` that was there.
    Over(&'a Value),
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
    /// This, chosen over the line of `config.lua` that was there.
    Over(&'a Value),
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
    /// What `config.lua` says, when what was chosen in volee wins over it.
    pub config: Option<Value>,
    /// Why what its file says is not used, when it is not.
    pub problem: Option<String>,
}

impl Settled {
    /// Whether it is on.
    pub fn on(&self) -> bool {
        self.value == Value::Bool(true)
    }
}

/// What was chosen in volee over what `config.lua` says, and why it is held when
/// the file does not say it.
///
/// Turning a right on only counts when the daemon remembers it. Turning it off
/// counts from either: taking it out of the file does not give the right back.
fn over<'a>(
    spec: &Spec,
    said: Said<'a>,
    memory: Memory<'a>,
) -> Option<(&'a Value, Option<String>)> {
    let file = spec.kept.file();
    let off = |value: &Value| *value == spec.default.value();
    match (said, memory) {
        (Said::Over(value), memory)
            if spec.accepts(value)
                && (!spec.guarded || off(value) || memory == Memory::Over(value)) =>
        {
            Some((value, None))
        }
        (Said::Unreadable, Memory::Over(value)) if !spec.guarded => {
            Some((value, Some(format!("{file} cannot be read"))))
        }
        (Said::Nothing | Said::This(_) | Said::Over(_), Memory::Over(value))
            if spec.guarded && off(value) =>
        {
            let why = format!(
                "you chose {} in volee, and {file} no longer says it: it holds until you \
                 choose again",
                shown(value)
            );
            Some((value, Some(why)))
        }
        _ => None,
    }
}

/// The value of `spec`: what was chosen in volee over the line of `config.lua`,
/// else that line, else what its file says, else its default.
///
/// A file that cannot be read never gives a right nor spends anything: what
/// the daemon remembers holds, and what it does not remember is off when it
/// costs, else its default. What a file says of a guarded setting only counts
/// when the daemon remembers the same. When `config.lua` does not load, what it
/// said last holds.
pub fn settle(
    spec: &'static Spec,
    config: Config<'_>,
    said: Said<'_>,
    memory: Memory<'_>,
) -> Settled {
    let settled = |value: Value, source, problem: Option<String>| Settled {
        spec,
        value,
        source,
        config: None,
        problem,
    };
    let default = || spec.default.value();
    let file = spec.kept.file();
    let below = match config {
        Config::Says(value) => Some(value),
        Config::Unread(value) => value,
        Config::Silent | Config::Unknown => None,
    };
    let loads = matches!(config, Config::Says(_) | Config::Silent);
    let above = over(spec, said, memory);
    if let Some((value, why)) = above.filter(|_| below.is_some() || !loads)
        && (loads || !spec.guarded)
    {
        return Settled {
            config: below.cloned(),
            ..settled(value.clone(), Source::Chosen, why)
        };
    }
    match config {
        // It may hold a "no" chosen over this line, and nobody can tell.
        Config::Says(line)
            if *line == Value::Bool(true)
                && said == Said::Unreadable
                && (spec.guarded || spec.costly && memory == Memory::None) =>
        {
            let why = format!("{file} cannot be read, and may say no: off until it is");
            return settled(Value::Bool(false), Source::Default, Some(why));
        }
        Config::Says(line) => {
            let why = match said {
                Said::Over(value) if spec.guarded && value != line => Some(format!(
                    "{file} says {}, which was not chosen in volee over what config.lua says \
                     now: it does not count",
                    shown(value)
                )),
                _ => None,
            };
            return settled(line.clone(), Source::ConfigLua, why);
        }
        // It may say no, and nobody can tell.
        Config::Unread(_) | Config::Unknown if spec.guarded => {
            let why = "config.lua does not load, and may say otherwise".to_owned();
            return settled(default(), Source::Default, Some(why));
        }
        Config::Unknown if spec.costly => {
            let why = "config.lua does not load, and may say no: off until it does".to_owned();
            return settled(Value::Bool(false), Source::Default, Some(why));
        }
        Config::Unread(Some(value)) => {
            let why = "config.lua does not load: this is what it said before".to_owned();
            return settled(value.clone(), Source::ConfigLua, Some(why));
        }
        // It says nothing of it, or said nothing.
        Config::Silent | Config::Unread(None) | Config::Unknown => {}
    }
    // There is no line it would be over.
    let memory = match memory {
        Memory::Over(value) => Memory::This(value),
        other => other,
    };
    let problem = match said {
        Said::Nothing => return settled(default(), Source::Default, None),
        Said::This(value) | Said::Over(value) if spec.accepts(value) => {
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
        Said::This(value) | Said::Over(value) => format!(
            "{file} says {}, and it is {}",
            shown(value),
            spec.accepted()
        ),
        Said::Unreadable => format!("{file} cannot be read"),
    };
    let (value, source) = match memory {
        // A right is not given on a memory alone.
        _ if spec.guarded => (default(), Source::Default),
        Memory::This(value) | Memory::Over(value) => (value.clone(), Source::Chosen),
        Memory::None if spec.costly => (Value::Bool(false), Source::Default),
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
        for spec in all() {
            assert_eq!(find(spec.key), Some(spec), "{} is there twice", spec.key);
            assert!(spec.accepts(&spec.default.value()), "{}", spec.key);
            let place = |other: &&Spec| (other.kept, other.at) == (spec.kept, spec.at);
            assert_eq!(all().filter(place).count(), 1, "{}", spec.at);
        }
        // Only the right of the person's is guarded.
        let guarded: Vec<&str> = all().filter(|s| s.guarded).map(|s| s.key).collect();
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
        assert_eq!(by(Config::Silent, Said::Nothing), (false, Source::Default));
        assert_eq!(
            by(Config::Silent, Said::This(&off)),
            (false, Source::Chosen)
        );
        assert_eq!(
            by(Config::Says(&on), Said::This(&off)),
            (true, Source::ConfigLua),
            "a line wins over what was not chosen over it"
        );
    }

    #[test]
    fn a_config_lua_that_does_not_load_spends_nothing_it_may_forbid() {
        let auto = the("review.auto");
        let (on, off) = (json!(true), json!(false));
        let of = |config, said| settle(auto, config, said, Memory::Nothing);
        let said_no = of(Config::Unread(Some(&off)), Said::This(&on));
        assert!(!said_no.on() && said_no.source == Source::ConfigLua);
        assert!(said_no.problem.unwrap().contains("said before"));
        // It said nothing of it: what was chosen in volee holds.
        assert!(of(Config::Unread(None), Said::This(&on)).on());
        assert!(!of(Config::Unread(None), Said::This(&off)).on());
        // Nobody knows: off, and it says why.
        let unknown = of(Config::Unknown, Said::This(&on));
        assert!(!unknown.on() && unknown.problem.unwrap().contains("may say no"));
        let reports = settle(
            the("reports.enabled"),
            Config::Unknown,
            Said::Nothing,
            Memory::None,
        );
        assert!(reports.on(), "nobody is silenced");
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_no_right_spends_nothing_and_silences_nobody() {
        for spec in all().filter(|spec| spec.kind == Kind::Switch) {
            let unknown = settle(spec, Config::Silent, Said::Unreadable, Memory::None);
            let kept = spec.default == ON && !spec.costly;
            assert_eq!(unknown.on(), kept, "{}", spec.key);
            assert!(unknown.problem.is_some());
            let off = json!(false);
            let off = settle(spec, Config::Silent, Said::Unreadable, Memory::This(&off));
            assert!(!off.on(), "{}", spec.key);
        }
        assert!(the("review.auto").costly);
        // What nobody had chosen stays at its default.
        let auto = the("review.auto");
        let auto_of = |said, memory| settle(auto, Config::Silent, said, memory);
        let untouched = auto_of(Said::Unreadable, Memory::Nothing);
        assert!(!untouched.on() && untouched.source == Source::Default);
        assert!(auto_of(Said::Unreadable, Memory::This(&json!(true))).on());
        // A value of the wrong kind is no value either.
        let word = json!("yes");
        let wrong = auto_of(Said::This(&word), Memory::This(&json!(false)));
        assert!(!wrong.on());
        assert!(wrong.problem.unwrap().contains("settings.json says yes"));
    }

    #[test]
    fn a_config_lua_that_no_longer_loads_keeps_what_it_said_but_gives_no_right() {
        let (on, off) = (json!(true), json!(false));
        let by = |key, config| settle(the(key), config, Said::This(&on), Memory::This(&on));
        let auto = by("review.auto", Config::Unread(Some(&off)));
        assert!(!auto.on() && auto.problem.is_some());
        assert_eq!(auto.source, Source::ConfigLua);
        assert!(by("review.auto", Config::Unread(None)).on());
        for said in [None, Some(&on)] {
            let answers = by("lead.answers", Config::Unread(said));
            assert!(!answers.on() && answers.problem.is_some());
        }
    }

    #[test]
    fn a_row_of_a_few_keys_is_one_choice() {
        let reports = row_of("reports").unwrap();
        for (value, enabled, wake) in [(WAKE, true, true), (WAIT, true, false)] {
            let parts = reports.split(&json!(value)).unwrap();
            let values: Vec<Value> = parts.iter().filter_map(|(_, v)| v.clone()).collect();
            assert_eq!(values, [json!(enabled), json!(wake)]);
            assert_eq!(reports.joined(&values), json!(value));
        }
        assert_eq!(reports.joined(&[json!(false), json!(true)]), json!(NONE));
        assert!(
            reports
                .split(&json!(true))
                .unwrap_err()
                .contains("wake, wait, none")
        );
        let notices = row_of("notifications").unwrap();
        for (value, open) in [(UNSEEN, true), (CLOSED, false)] {
            let parts = notices.split(&json!(value)).unwrap();
            let unfocused = (the("sound.notify_unfocused"), Some(json!(open)));
            assert_eq!(parts[1], unfocused);
        }
        let sound = row_of("sound.permission").unwrap();
        let parts = sound.split(&json!("Ping")).unwrap();
        assert_eq!(
            parts[0],
            (the("sound.permission.enabled"), Some(json!(true)))
        );
        assert_eq!(
            parts[1],
            (the("sound.permission.name"), Some(json!("Ping")))
        );
        let none = sound.split(&json!(NONE)).unwrap();
        assert_eq!((&none[0].1, &none[1].1), (&Some(json!(false)), &None));
        assert_eq!(sound.joined(&[json!(true), json!("Ping")]), json!("Ping"));
        assert!(sound.split(&json!(" ")).is_err());
        assert_eq!(row_of("theme").unwrap().read("nord"), Ok(json!("nord")));
    }

    #[test]
    fn a_right_counts_only_when_the_daemon_wrote_it_for_the_person() {
        let answers = the("lead.answers");
        let (on, off) = (json!(true), json!(false));
        let by = |said, memory| settle(answers, Config::Silent, said, memory);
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
        assert!(settle(answers, Config::Says(&on), Said::Nothing, Memory::None).on());
    }

    #[test]
    fn what_a_person_types_is_read_or_refused_with_what_is_accepted() {
        assert_eq!(the("lead.answers").read("on"), Ok(json!(true)));
        assert_eq!(the("sound.volume").read("35"), Ok(json!(35)));
        assert_eq!(the("birds_after").read("never"), Ok(json!("never")));
        assert_eq!(the("birds_after").read("10"), Ok(json!(10)));
        assert_eq!(the("theme").read("404"), Ok(json!("404")));
        assert_eq!(the("sound.remind_after").read("never"), Ok(json!(0)));
        assert_eq!(the("sound.remind_after").read("45"), Ok(json!(45)));
        let hours = the("sound.quiet_hours");
        assert_eq!(hours.read("21:30-7:45"), Ok(json!("21:30-07:45")));
        assert_eq!(hours.read("none"), Ok(json!(NONE)));
        for (key, typed, said) in [
            ("sound.remind_after", "1441", "up to 1440, or never"),
            ("sound.quiet_hours", "22-8", "22:00-08:00, or none"),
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
