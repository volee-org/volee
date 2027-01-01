//! The settings as they hold now (ADR 0066): what was chosen in volee over a line
//! of `config.lua`, that file, what was chosen besides, the defaults. They are read again when one of the
//! files changes, so a change needs no restart, whoever made it.
//!
//! The daemon is the one that writes `settings.json`, since it is the one that
//! can tell who asks. It remembers in its database what it accepted: a change
//! of the file made by something else is said in the Journal, and one that
//! gives a right of the person's does not count.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_config::chosen::{Chosen, Kept, choose, holds};
use volee_config::settings::{
    self as rules, Config as Says, Memory, NONE, ROWS, Row, Said, Settled, Shape, Spec, Written,
    shown,
};
use volee_proto::act::Acted;
use volee_proto::settings::{Group, Line, SetParams, Setting, Source};
use volee_store::{NewJournalEntry, Store};

use crate::acts::acted;
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

/// The right of the person's: whether a lead answers for them.
pub(crate) const ANSWERS: &str = "lead.answers";
/// Whether finished work is reviewed by itself.
const REVIEW: &str = "review.auto";
/// Whether the person is notified while an interface is open without the focus.
pub(crate) const UNFOCUSED: &str = "sound.notify_unfocused";

/// What the daemon keeps its memory as.
const MEMORY: &str = "settings";

/// How often the files are looked at: whoever edits one by hand tells nobody.
const LOOK_EVERY: Duration = Duration::from_secs(2);

pub(crate) type Stamp = Option<(SystemTime, u64, u64)>;

/// When a file was written, how long it is, and which one it is.
fn stamp(path: &Path) -> Stamp {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len(), meta.ino()))
}

/// What the daemon remembers from one reading to the next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Remembered {
    /// The files read at least once.
    files: BTreeSet<String>,
    /// What was chosen, by key; of a guarded one, only what the person chose
    /// through the daemon.
    chosen: BTreeMap<String, Value>,
    /// Those of them chosen over a line of `config.lua`; of a guarded one, over the
    /// very line that is there.
    over: BTreeSet<String>,
    /// What `config.lua` said when it last loaded; `None` when it never did.
    lua: Option<BTreeMap<String, Value>>,
    /// The values that held, by row.
    held: BTreeMap<String, Value>,
    /// What was already said to be wrong.
    told: BTreeSet<String>,
    /// The automatic review is known to be off until it is chosen: a new install, or
    /// one whose value was written once.
    review_off: bool,
}

impl Remembered {
    fn of(&self, spec: &Spec) -> Memory<'_> {
        match self.chosen.get(spec.key) {
            Some(value) if self.over.contains(spec.key) => Memory::Over(value),
            Some(value) => Memory::This(value),
            None if self.files.contains(spec.kept.file()) => Memory::Nothing,
            None => Memory::None,
        }
    }

    /// What `config.lua` said when it last loaded.
    fn written(&self) -> Option<Written> {
        let lua = self.lua.as_ref()?;
        Some(Written::keep(|spec| lua.get(spec.key).cloned()))
    }

    /// Remembers `value`, chosen `over` a line of `config.lua` or not.
    fn keep(&mut self, spec: &Spec, value: Option<&Value>, over: bool) {
        if over && value.is_some() {
            self.over.insert(spec.key.to_owned());
        } else {
            self.over.remove(spec.key);
        }
        match value {
            Some(value) => self.chosen.insert(spec.key.to_owned(), value.clone()),
            None => self.chosen.remove(spec.key),
        };
    }

    /// Takes in what `config.lua` says now. A right given over what it said before
    /// is not one given over what it says now.
    fn reads(&mut self, written: &Written) {
        let said: BTreeMap<String, Value> = (written.all())
            .map(|(key, value)| (key.to_owned(), value.clone()))
            .collect();
        for spec in rules::all().filter(|spec| spec.guarded) {
            let before = self.lua.as_ref().and_then(|lua| lua.get(spec.key));
            if before != said.get(spec.key) {
                self.over.remove(spec.key);
            }
        }
        self.lua = Some(said);
    }

    /// Takes in what the files say. A right is only remembered when the person
    /// chose it, but it is forgotten as soon as its file no longer gives it. Taken
    /// away over a line of `config.lua`, it stays so until the person chooses again.
    fn read(&mut self, chosen: &Chosen) {
        for spec in rules::all() {
            let off = |value: &Value| *value == spec.default.value();
            let taken = spec.guarded
                && self.over.contains(spec.key)
                && self.chosen.get(spec.key).is_some_and(off);
            match chosen.said(spec) {
                Said::Unreadable => continue,
                _ if taken => {}
                Said::Nothing => self.keep(spec, None, false),
                said @ (Said::This(value) | Said::Over(value)) if spec.accepts(value) => {
                    if !spec.guarded || off(value) {
                        self.keep(spec, Some(value), matches!(said, Said::Over(_)));
                    }
                }
                Said::This(_) | Said::Over(_) => {}
            }
            self.files.insert(spec.kept.file().to_owned());
        }
    }
}

/// What holds, as it was read at one moment.
#[derive(Debug, Default)]
pub(crate) struct Now {
    values: BTreeMap<&'static str, Settled>,
    /// The rows, as the person sees them.
    rows: Vec<Setting>,
    /// The sounds, every name filled in.
    loud: volee_sound::Settings,
}

impl Now {
    /// Whether the switch `key` is on.
    pub(crate) fn on(&self, key: &str) -> bool {
        self.values.get(key).is_some_and(Settled::on)
    }

    /// The word the setting `key` is; empty when it is none.
    pub(crate) fn word(&self, key: &str) -> String {
        let value = self
            .values
            .get(key)
            .and_then(|settled| settled.value.as_str());
        value.unwrap_or_default().to_owned()
    }

    /// The reports to the agent above.
    pub(crate) fn reports(&self) -> volee_config::Reports {
        volee_config::Reports {
            enabled: self.on("reports.enabled"),
            wake: self.on("reports.wake"),
        }
    }

    /// What cannot be read of the sounds and of the notification, and what that
    /// cuts, on one line.
    pub(crate) fn trouble(&self) -> Option<String> {
        self.loud.trouble()
    }

    /// Every setting, as the person sees them.
    pub(crate) fn rows(&self) -> &[Setting] {
        &self.rows
    }

    /// The setting `key` as it holds, a key no row shows included.
    pub(crate) fn settled(&self, key: &str) -> Option<&Settled> {
        self.values.get(key)
    }
}

/// The settings as they were last read.
struct State {
    stamps: Vec<Stamp>,
    memory: Remembered,
    /// What `config.lua` says; `None` when it does not load.
    written: Option<Written>,
    now: Arc<Now>,
}

/// The settings, read again when a file changes.
pub(crate) struct Live {
    config_file: PathBuf,
    home: PathBuf,
    /// What a configuration that came from no file says.
    given: Written,
    /// Claude Code's settings file, for its `language` (ADR 0091); none in a test.
    claude_settings: Option<PathBuf>,
    store: Mutex<Option<Store>>,
    /// Whether a volee ran here before this daemon started; `None` when nobody can tell.
    ran_before: Option<bool>,
    state: Mutex<Option<State>>,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Live").finish_non_exhaustive()
    }
}

/// What `config` says when it was given as it is, and not read from a file.
fn given(config: &volee_config::Config) -> Written {
    if config.repos_source.is_some() {
        return Written::default();
    }
    Written::keep(|spec| {
        let on = match spec.key {
            ANSWERS => config.lead.answers,
            volee_config::settings::EXPLAIN => {
                let word = config.review.explain.as_str();
                return (spec.default.value() != word).then(|| Value::from(word));
            }
            "review.auto" => config.review.auto,
            "reports.enabled" => config.reports.enabled,
            "reports.wake" => config.reports.wake,
            "notifications.enabled" => config.notifications.enabled,
            UNFOCUSED => config.sound.notify_unfocused.unwrap_or(true),
            _ => return None,
        };
        (spec.default.value() != on).then(|| Value::from(on))
    })
}

/// Whether a volee ran on this database: it remembers its settings, or an event of an
/// agent. A daemon asks before it writes anything there. `None` when it cannot be read.
fn ran_before(store: &Store) -> Option<bool> {
    let settings = store.kept(MEMORY).ok()?.is_some();
    Some(settings || store.hook_event_count().ok()? > 0)
}

fn now_ms() -> i64 {
    crate::acts::now_ms()
}

impl Live {
    /// Those beside `config_file`, `config` being what the daemon started
    /// with. Without a `store` nothing is remembered.
    pub(crate) fn new(
        config_file: PathBuf,
        config: &volee_config::Config,
        store: Option<Store>,
    ) -> Self {
        let ran_before = store.as_ref().map_or(Some(false), ran_before);
        Self {
            config_file,
            ran_before,
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default(),
            given: given(config),
            claude_settings: None,
            store: Mutex::new(store),
            state: Mutex::new(None),
        }
    }

    /// The same, which reads the `language` of Claude Code in `file`.
    pub(crate) fn beside_claude(mut self, file: Option<PathBuf>) -> Self {
        self.claude_settings = file;
        self
    }

    /// Claude Code's settings file, when one is read.
    pub(crate) fn claude_settings(&self) -> Option<&Path> {
        self.claude_settings.as_deref()
    }

    /// The `config.lua` the files of volee are beside.
    pub(crate) fn config_file(&self) -> &Path {
        &self.config_file
    }

    /// What holds now, for who may wait: it may load `config.lua` and write the
    /// Journal. In async code, [`Self::now`].
    pub(crate) fn read_now(&self) -> Arc<Now> {
        let state = self.state();
        let now = state.as_ref().map(|state| Arc::clone(&state.now));
        now.unwrap_or_default()
    }

    /// What holds now, read where it holds nobody up. An error when the reading was
    /// cut: what holds is not known then, which is not the same as off.
    pub(crate) async fn now(self: &Arc<Self>) -> Result<Arc<Now>, DaemonError> {
        let live = Arc::clone(self);
        blocking(move || live.read_now()).await
    }

    /// Whether the switch `key` is on, for who may wait: another change may be
    /// written meanwhile. Never in async code.
    pub(crate) fn on(&self, key: &str) -> bool {
        self.read_now().on(key)
    }

    /// The word the setting `key` is, for who may wait. Never in async code.
    pub(crate) fn word(&self, key: &str) -> String {
        self.read_now().word(key)
    }

    /// Returns once a file is not what it was at `read`. An edit by hand wakes
    /// nobody by itself, and it holds at once all the same.
    pub(crate) async fn edited(&self, read: &[Stamp]) {
        loop {
            tokio::time::sleep(LOOK_EVERY).await;
            if self.stamps() != read {
                return;
            }
        }
    }

    pub(crate) fn stamps(&self) -> Vec<Stamp> {
        let files = Kept::ALL.map(|kept| kept.beside(&self.config_file));
        std::iter::once(&self.config_file)
            .chain(&files)
            .map(|file| stamp(file))
            .collect()
    }

    /// The settings, read again when a file changed.
    fn state(&self) -> MutexGuard<'_, Option<State>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let stamps = self.stamps();
        if state.as_ref().is_none_or(|state| state.stamps != stamps) {
            *state = Some(self.read(state.take(), stamps, None));
        }
        state
    }

    fn remembered(&self) -> Remembered {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = store.as_ref().and_then(|store| match store.kept(MEMORY) {
            Ok(kept) => kept,
            Err(error) => {
                tracing::warn!(%error, "what was chosen before cannot be read");
                None
            }
        });
        kept.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Reads the files. `change`: what was just changed through the daemon.
    fn read(
        &self,
        before: Option<State>,
        stamps: Vec<Stamp>,
        change: Option<&Change<'_>>,
    ) -> State {
        let memory = before.map_or_else(|| self.remembered(), |state| state.memory);
        let mut kept = memory.clone();
        let (written, unread) = match volee_config::Config::load(&self.config_file, &self.home) {
            Ok(config) => {
                kept.reads(&config.written);
                (Some(config.written), false)
            }
            Err(error) => {
                tracing::warn!(%error, "config.lua does not load: what it said before holds");
                (kept.written(), true)
            }
        };
        let mut chosen = Chosen::read(&self.config_file);
        if self.keep_the_review(&mut kept, written.as_ref().filter(|_| !unread), &chosen) {
            chosen = Chosen::read(&self.config_file);
        }
        kept.read(&chosen);
        let mut values: BTreeMap<_, Settled> = rules::all()
            .map(|spec| {
                let said = written.as_ref().and_then(|written| written.get(spec));
                let config = match said.or_else(|| self.given.get(spec)) {
                    Some(value) if !unread => Says::Says(value),
                    None if !unread => Says::Silent,
                    None if written.is_none() => Says::Unknown,
                    value => Says::Unread(value),
                };
                let said = chosen.said(spec);
                (spec.key, rules::settle(spec, config, said, kept.of(spec)))
            })
            .collect();
        let sounds = volee_sound::available(&self.home);
        let mut loud = volee_sound::Settings::load(&self.config_file, &self.home);
        if let Some(unfocused) = values.get(UNFOCUSED) {
            notification(&mut loud.unreadable, unfocused, chosen.said(unfocused.spec));
        }
        // The sounds read their file themselves: what they make of it is shown, in
        // their words.
        for (key, settled) in &mut values {
            let Some(real) = heard(key, &loud).filter(|real| *real != settled.value) else {
                continue;
            };
            settled.value = real;
            if settled.problem.is_none() {
                settled.problem = loud.trouble();
            }
        }
        let text = std::fs::read_to_string(&self.config_file).unwrap_or_default();
        let mut rows: Vec<Setting> = ROWS
            .iter()
            .map(|row| setting(row, &values, &text, &sounds, &loud))
            .collect();
        for (row, shown) in ROWS.iter().zip(&mut rows) {
            let elsewhere = row.parts.iter().find_map(|spec| chosen.elsewhere(spec));
            shown.read_from = elsewhere
                // Said to be none here, what is elsewhere counts for nothing.
                .filter(|_| shown.source == Source::Chosen && shown.value != NONE)
                .map(|kept| kept.file().to_owned());
        }
        // Whether what a file of volee's says of `row` is not what it said.
        let moved = |row: &Row| {
            let of = |spec: &&Spec| part_of(row, spec.key);
            let differs = |s: &Spec| {
                let over = memory.over.contains(s.key) != kept.over.contains(s.key);
                over || memory.chosen.get(s.key) != kept.chosen.get(s.key)
            };
            rules::all().filter(of).any(differs)
        };
        let moved: BTreeSet<&str> = ROWS.iter().filter(|r| moved(r)).map(|r| r.key).collect();
        self.tell(&rows, &values, &mut kept, change, &moved);
        if kept != memory {
            self.remember(&kept);
        }
        State {
            stamps,
            memory: kept,
            written: written.filter(|_| !unread),
            now: Arc::new(Now { values, rows, loud }),
        }
    }

    /// Writes the automatic review as chosen, once, where a volee ran before it was off
    /// by default: nothing changes there. Returns whether it wrote. While a file cannot
    /// be read it guesses nothing, and looks again when the files change.
    fn keep_the_review(
        &self,
        kept: &mut Remembered,
        written: Option<&Written>,
        chosen: &Chosen,
    ) -> bool {
        if kept.review_off {
            return false;
        }
        let Some(spec) = rules::find(REVIEW) else {
            return false;
        };
        match self.ran_before {
            Some(true) => {}
            Some(false) => {
                kept.review_off = true;
                return false;
            }
            None => return false,
        }
        let Some(written) = written else { return false };
        match chosen.said(spec) {
            Said::Unreadable => return false,
            Said::Nothing if !holds(Some(written), spec) && self.given.get(spec).is_none() => {}
            _ => {
                kept.review_off = true;
                return false;
            }
        }
        let on = Value::from(true);
        let file = spec.kept.beside(&self.config_file);
        if let Err(error) = choose(&file, &[(spec, Some(&on))], |_| false) {
            tracing::warn!(%error, "the automatic review cannot be written as chosen");
            return false;
        }
        kept.keep(spec, Some(&on), false);
        kept.held.insert(REVIEW.to_owned(), on);
        kept.review_off = true;
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let said = store.as_ref().map(|store| {
            store.journal_add(&NewJournalEntry {
                at: now_ms(),
                repo: "",
                branch: spec.kept.file(),
                tip: "",
                kind: "setting",
                ok: true,
                automatic: true,
                message: "review.auto stays on, as it was here: it is off by default on a new \
                          install now. The settings (,) turn it off",
            })
        });
        if let Some(Err(error)) = said {
            tracing::warn!(%error, "cannot write the journal");
        }
        true
    }

    fn remember(&self, kept: &Remembered) {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(store) = store.as_ref() else { return };
        let text = serde_json::to_string(kept).unwrap_or_default();
        if let Err(error) = store.keep(MEMORY, &text) {
            tracing::warn!(%error, "what was chosen cannot be remembered");
        }
    }

    /// Says in the Journal what changed and what is wrong, once each. `change`
    /// is the only one whose author is known; `moved` are the rows whose own
    /// file says something else than before.
    fn tell(
        &self,
        rows: &[Setting],
        values: &BTreeMap<&'static str, Settled>,
        kept: &mut Remembered,
        change: Option<&Change<'_>>,
        moved: &BTreeSet<&str>,
    ) {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let note = |file: &str, ok: bool, message: &str| {
            let Some(store) = store.as_ref() else { return };
            let entry = NewJournalEntry {
                at: now_ms(),
                repo: "",
                branch: file,
                tip: "",
                kind: "setting",
                ok,
                automatic: false,
                message,
            };
            if let Err(error) = store.journal_add(&entry) {
                tracing::warn!(%error, "cannot write the journal");
            }
        };
        let mut told = false;
        for row in rows {
            let held = kept.held.insert(row.key.clone(), row.value.clone());
            // The first time, only a right that is on is news. What it was before is
            // not known: a volee without this memory may have had it on.
            let first = held.is_none();
            let held = held.or_else(|| (row.key == ANSWERS).then(|| row.default.clone()));
            let Some(was) = held.filter(|was| *was != row.value) else {
                continue;
            };
            let ours = rules::row_of(&row.key);
            let file = ours.map_or("settings", |row| row.parts[0].kept.file());
            let file = row.read_from.as_deref().unwrap_or(file);
            let by = change.filter(|c| ours.is_some_and(|row| part_of(row, c.key)));
            let (file, how) = match (&row.problem, by) {
                (_, Some(change)) => {
                    told = true;
                    ("settings", change.how.to_owned())
                }
                // A file that broke: nobody chose this.
                (Some(problem), None) => ("settings", problem.clone()),
                (None, None) if moved.contains(row.key.as_str()) => {
                    let who = "not through the daemon, which cannot tell who";
                    (file, format!("in {file}, {who}"))
                }
                (None, None) => ("config.lua", "in config.lua".to_owned()),
            };
            let (key, now) = (&row.key, shown(&row.value));
            let mut message = if first {
                format!("{key} is {now}, {how}")
            } else {
                format!("{key}: {} → {now}, {how}", shown(&was))
            };
            if row.key == ANSWERS {
                message.push_str(if row.on() {
                    ". The lead may answer the questions of its agents for you"
                } else {
                    ". Only you answer the questions of the agents"
                });
            }
            note(file, true, &message);
        }
        // A key that is no row's, and changes the value of none.
        if let Some(change) = change.filter(|_| !told)
            && let Some(now) = values.get(change.key).filter(|now| now.value != change.was)
        {
            let (was, now) = (shown(&change.was), shown(&now.value));
            let line = format!("{}: {was} → {now}, {}", change.key, change.how);
            note("settings", true, &line);
        }
        let each = ROWS.iter().flat_map(|row| {
            let of =
                |spec: &'static Spec| Some((spec.key, values.get(spec.key)?.problem.as_ref()?));
            row.parts.iter().filter_map(of)
        });
        let wrong: BTreeSet<String> = each
            .filter_map(|(key, problem)| {
                // The sounds say it in their words: the other settings said it.
                if problem.starts_with("config.lua unreadable") {
                    return None;
                }
                // Of a whole file: said once, not for each of its settings.
                let whole = problem.ends_with("cannot be read") || problem.contains("not load");
                Some(if whole {
                    problem.split([':', ',']).next()?.to_owned()
                } else {
                    format!("{key}: {problem}")
                })
            })
            .collect();
        for problem in wrong.difference(&kept.told) {
            note("settings", false, problem);
        }
        kept.told = wrong;
    }

    /// Whether `name` is a sound of this system, or the usual one.
    fn is_a_known_sound(&self, name: &str) -> bool {
        let mut known = volee_sound::available(&self.home).into_iter();
        name.is_empty() || known.any(|sound| sound.eq_ignore_ascii_case(name))
    }

    /// The line of the settings `key`, or one of the keys a line is made of, as it
    /// is in `now`.
    fn find(&self, now: &Now, key: &str) -> Option<Setting> {
        let known = now.rows.iter().find(|row| row.key == key).cloned();
        known.or_else(|| {
            let text = std::fs::read_to_string(&self.config_file).unwrap_or_default();
            Some(setting(
                &row_named(key)?,
                &now.values,
                &text,
                &[],
                &now.loud,
            ))
        })
    }

    /// Changes the setting `key`, or takes away what was chosen. Whoever calls this
    /// checked who asks.
    pub(crate) fn set(&self, key: &str, value: Option<&Value>, by: By) -> Acted {
        let mut state = self.state();
        let Some(row) = row_named(key) else {
            return acted(
                false,
                format!("there is no setting named {key}: `volee config ls` lists them"),
            );
        };
        let find = |state: &State| self.find(&state.now, key);
        let Some(before) = state.as_ref().and_then(find) else {
            return acted(false, "the settings cannot be read");
        };
        let parts = match value.map(|value| row.split(value)).transpose() {
            Ok(parts) => parts,
            Err(why) => return acted(false, why),
        };
        let reset = parts.is_none();
        let parts: Vec<(&Spec, Option<Value>)> = if let Some(parts) = parts {
            // A key that is left as it is is not written.
            parts.into_iter().filter(|(_, v)| v.is_some()).collect()
        } else {
            // Where a volee before this one kept it, it would count again.
            let chosen = Chosen::read(&self.config_file);
            let default = |spec: &Spec| {
                let (kept, at) = spec.before?;
                let moved = Spec {
                    kept,
                    at,
                    before: None,
                    ..*spec
                };
                let said = matches!(chosen.said(&moved), Said::This(_) | Said::Over(_));
                said.then(|| spec.default.value())
            };
            row.parts.iter().map(|spec| (spec, default(spec))).collect()
        };
        if by == By::Unknown
            && let Some(name) = parts.iter().find_map(|(spec, value)| {
                let name = value.as_ref()?.as_str()?;
                (spec.kind == rules::Kind::Sound && !self.is_a_known_sound(name)).then_some(name)
            })
        {
            return acted(
                false,
                format!(
                    "refused: \"{name}\" is no sound of this system (`volee sound ls` lists them), \
                     and volee cannot tell who asks. The person names a file in the interface or \
                     in a terminal of theirs"
                ),
            );
        }
        let kept = row.parts[0].kept;
        let file = kept.beside(&self.config_file);
        let written: Vec<(&Spec, Option<&Value>)> =
            parts.iter().map(|(spec, v)| (*spec, v.as_ref())).collect();
        // A right is not given over a line nobody can read.
        let config = state.as_ref().and_then(|state| state.written.as_ref());
        let given = |spec: &Spec| self.given.get(spec).is_some();
        let held: Vec<&str> = (parts.iter().map(|(spec, _)| *spec))
            .filter(|spec| !reset && (given(spec) || holds(config, spec)))
            .filter(|spec| !spec.guarded || config.is_some())
            .map(|spec| spec.key)
            .collect();
        let over = |spec: &Spec| held.contains(&spec.key);
        if let Err(error) = choose(&file, &written, over) {
            return acted(
                false,
                format!(
                    "nothing changed: {} ({error}). volee leaves such a file as it is: repair or \
                     remove it",
                    file.display()
                ),
            );
        }
        if key == volee_config::language::KEY {
            // When it was chosen, beside it; gone with it.
            crate::language::stamp(&self.config_file, (!reset).then(now_ms));
        }
        if let Some(state) = state.as_mut() {
            for (spec, value) in &written {
                state.memory.keep(spec, *value, over(spec));
            }
            self.remember(&state.memory);
        }
        let change = Change {
            key,
            was: before.value.clone(),
            how: by.words(key),
        };
        *state = Some(self.read(state.take(), self.stamps(), Some(&change)));
        let now = state.as_ref().and_then(find);
        let now = now.map_or_else(String::new, |row| shown(&row.value));
        acted(
            true,
            format!("{key} is {now} (it was {})", shown(&before.value)),
        )
    }
}

/// A line of the settings, or one of the keys it is made of.
fn row_named(key: &str) -> Option<Row> {
    let part = || {
        let spec = rules::find(key)?;
        Some(Row {
            key: spec.key,
            group: rules::Group::Decides,
            shape: Shape::One,
            parts: std::slice::from_ref(spec),
        })
    };
    rules::row_of(key).copied().or_else(part)
}

/// Puts in `lines` what cannot be read of the choice of the notification: it is
/// in `settings.json` now, and what `sound.json` says of it counts for nothing once
/// something is chosen there.
fn notification(lines: &mut Vec<String>, unfocused: &Settled, said: Said<'_>) {
    let (Said::This(value) | Said::Over(value)) = said else {
        return;
    };
    let old = format!("{}: \"notify_unfocused\"", Kept::Sound.file());
    lines.retain(|line| !line.starts_with(&old));
    if unfocused.source == rules::Source::ConfigLua || unfocused.spec.accepts(value) {
        return;
    }
    let holds = if unfocused.source == rules::Source::Chosen {
        "what you chose before holds"
    } else {
        "default used"
    };
    let (file, at) = (unfocused.spec.kept.file(), unfocused.spec.at);
    lines.push(format!("{file}: \"{at}\" unreadable, {holds}"));
}

/// What the sounds go by for `key`; `None` for what is no switch nor number of
/// theirs.
fn heard(key: &str, loud: &volee_sound::Settings) -> Option<Value> {
    let key = key.strip_prefix("sound.")?;
    Some(match key {
        "enabled" => loud.enabled.into(),
        "volume" => loud.volume.into(),
        "remind_after" => loud.remind_after.into(),
        _ => {
            let kind = volee_sound::Kind::parse(key.strip_suffix(".enabled")?)?;
            loud.kind(kind).enabled.into()
        }
    })
}

/// `row` as the person sees it.
fn setting(
    row: &Row,
    values: &BTreeMap<&'static str, Settled>,
    config: &str,
    sounds: &[String],
    loud: &volee_sound::Settings,
) -> Setting {
    let parts: Vec<&Settled> = row.parts.iter().filter_map(|s| values.get(s.key)).collect();
    let joined = |of: &dyn Fn(&Settled) -> Value| {
        let values: Vec<Value> = parts.iter().map(|part| of(part)).collect();
        row.joined(&values)
    };
    // The name a sound has when its own key says none.
    let kind = row
        .key
        .strip_prefix("sound.")
        .and_then(volee_sound::Kind::parse);
    let called = |value: Value, name: &str| {
        if row.shape == Shape::Sound && value == "" {
            Value::from(name)
        } else {
            value
        }
    };
    let usual = kind.map_or("", volee_sound::default_name);
    let value = called(
        joined(&|part| part.value.clone()),
        kind.map_or("", |kind| &loud.kind(kind).name),
    );
    let default = called(joined(&|part| part.spec.default.value()), usual);
    let has = |source| parts.iter().any(|part| part.source == source);
    let source = if has(rules::Source::Chosen) {
        Source::Chosen
    } else if has(rules::Source::ConfigLua) {
        Source::ConfigLua
    } else {
        Source::Default
    };
    let held = |part: &&&Settled| part.source == rules::Source::ConfigLua || part.config.is_some();
    // What it goes back to once nothing is chosen any more.
    let beneath = (source == Source::Chosen && parts.iter().any(|part| held(&part))).then(|| {
        let below = |part: &Settled| match (&part.config, part.source) {
            (Some(line), _) => line.clone(),
            (None, rules::Source::ConfigLua) => part.value.clone(),
            (None, _) => part.spec.default.value(),
        };
        called(joined(&below), usual)
    });
    let lines: Vec<Line> = parts
        .iter()
        .filter(held)
        .filter_map(|part| volee_config::locate::line_of(config, part.spec.key))
        .map(|(number, text)| Line { number, text })
        .collect();
    let (mut choices, up_to) = row.offered();
    if row.shape == Shape::Sound {
        choices.extend(sounds.iter().map(|name| Value::from(name.as_str())));
        choices.push(NONE.into());
    }
    // One of the person's own, or a sound this machine does not have.
    if row.takes_others() {
        for own in [&default, &value] {
            if !choices.contains(own) {
                choices.insert(0, own.clone());
            }
        }
    }
    Setting {
        key: row.key.to_owned(),
        group: match row.group {
            rules::Group::Decides => Group::Decides,
            rules::Group::Tells => Group::Tells,
            rules::Group::Looks => Group::Looks,
        },
        value,
        default,
        source,
        choices,
        up_to,
        refused: None,
        config: beneath,
        problem: problems(&parts),
        lines,
        read_from: None,
    }
}

/// What is wrong with a row: with each of its keys, named, when it is not the same
/// for all.
fn problems(parts: &[&Settled]) -> Option<String> {
    let mut all: Vec<(&str, &str)> = Vec::new();
    for part in parts {
        if let Some(problem) = part.problem.as_deref()
            && !all.iter().any(|(_, known)| *known == problem)
        {
            all.push((part.spec.key, problem));
        }
    }
    match all.as_slice() {
        [] => None,
        [(_, one)] => Some((*one).to_owned()),
        many => {
            let each = many
                .iter()
                .map(|(key, problem)| format!("{key}: {problem}"));
            Some(each.collect::<Vec<_>>().join("; "))
        }
    }
}

/// Whether `key` makes the value of `row`: the usual sound is the one of those
/// that name none.
fn part_of(row: &Row, key: &str) -> bool {
    let own = row.key == key || row.parts.iter().any(|spec| spec.key == key);
    own || row.shape == Shape::Sound && key == "sound.name"
}

/// A setting changed through the daemon.
struct Change<'a> {
    /// The row, or the key.
    key: &'a str,
    /// Its value before.
    was: Value,
    /// From where, for the Journal.
    how: &'static str,
}

/// Where a change made through the daemon comes from, for the Journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// An open interface, in a terminal with no agent above it.
    Interface,
    /// Another program, in such a terminal: a command.
    Command,
    /// Nobody can tell: a script without a terminal, or an agent volee does not
    /// know.
    Unknown,
}

impl By {
    /// A terminal with no agent above is taken for the person's, and proves nothing:
    /// what matters is not said to come from them.
    fn words(self, key: &str) -> &'static str {
        match (self, rules::is_harmless(key)) {
            (Self::Interface, true) => "in volee",
            (Self::Command, true) => "with a command",
            (Self::Interface, false) => "in volee, from a terminal, not proven to be you",
            (Self::Command, false) => "with a command, from a terminal, not proven to be you",
            (Self::Unknown, _) => "from a command, caller unknown",
        }
    }
}

/// Who changes `key`, or why who calls does not. An agent changes none of them.
/// When nobody can tell who calls, only how volee looks and sounds changes.
/// `interface`: the process that calls has an open interface, as the daemon sees it.
fn who_changes(caller: &Caller, key: &str, interface: bool) -> Result<By, String> {
    match caller {
        Caller::Person if !interface && key == ANSWERS => Err(
            "refused: lead.answers is changed in the settings of volee's interface, or in \
             config.lua, never by a command"
                .to_owned(),
        ),
        Caller::Person if interface => Ok(By::Interface),
        Caller::Person => Ok(By::Command),
        Caller::Unknown(_) if rules::is_harmless(key) => Ok(By::Unknown),
        _ => Err(refusal(caller, key)),
    }
}

/// Why who calls does not change `key`.
fn refusal(caller: &Caller, key: &str) -> String {
    let what = if key == ANSWERS {
        "says whether a lead answers for them, in volee's settings"
    } else {
        "changes the settings of volee"
    };
    crate::delegation::person_only(caller, what)
        .err()
        .unwrap_or_default()
}

/// `settings.list`.
pub(crate) async fn list(
    shared: &Arc<Shared>,
    peer: Option<u32>,
) -> Result<Vec<Setting>, DaemonError> {
    let caller = crate::acts::caller_of(shared, peer, None).await.0;
    let mut rows = shared.live.now().await?.rows().to_vec();
    for row in &mut rows {
        row.refused = who_changes(&caller, &row.key, true).err();
    }
    Ok(rows)
}

/// `settings.set`: never an agent's, whatever the setting (ADR 0066).
pub(crate) async fn set(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SetParams,
) -> Result<Acted, DaemonError> {
    let caller = crate::acts::caller_of(shared, peer, None).await.0;
    let interface = shared.ui.get().is_some_and(|ui| ui.is_open_in(peer));
    let live = Arc::clone(&shared.live);
    let by = match who_changes(&caller, &params.key, interface) {
        Ok(by) => by,
        Err(why) => return Ok(acted(false, why)),
    };
    let done = blocking(move || live.set(&params.key, params.value.as_ref(), by)).await?;
    if done.ok
        && let Some(ui) = shared.ui.get()
    {
        ui.look_again();
    }
    Ok(done)
}

#[cfg(test)]
mod over_tests;
#[cfg(test)]
mod review_tests;

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_config::settings::{CLOSED, UNSEEN, WAIT};

    use super::*;
    use crate::delegation::Doubt;

    /// A folder with volee's files, and the database that outlives a daemon.
    pub(super) struct Bench {
        pub(super) dir: tempfile::TempDir,
    }

    impl Bench {
        pub(super) fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        pub(super) fn write(&self, file: &str, text: &str) {
            std::fs::write(self.dir.path().join(file), text).unwrap();
        }

        pub(super) fn text(&self, file: &str) -> String {
            std::fs::read_to_string(self.dir.path().join(file)).unwrap()
        }

        pub(super) fn store(&self) -> Store {
            Store::open(&self.dir.path().join("volee.db")).unwrap()
        }

        /// A daemon that starts.
        pub(super) fn live(&self) -> Live {
            let file = self.dir.path().join("config.lua");
            let config = volee_config::Config::load(&file, self.dir.path())
                .unwrap_or_else(|e| volee_config::Config::instead_of(&file, self.dir.path(), &e));
            Live::new(file, &config, Some(self.store()))
        }

        /// What the Journal says of the settings, the oldest first.
        pub(super) fn journal(&self) -> Vec<String> {
            let mut said: Vec<String> = (self.store().journal(50).unwrap().into_iter())
                .map(|entry| entry.message)
                .collect();
            said.reverse();
            said
        }
    }

    pub(super) fn row(live: &Live, key: &str) -> Setting {
        let now = live.read_now();
        volee_proto::settings::find(now.rows(), key)
            .unwrap()
            .clone()
    }

    #[test]
    fn a_choice_holds_at_once_and_after_a_restart_and_is_in_the_journal() {
        let bench = Bench::new();
        let live = bench.live();
        assert!(!live.on("review.auto") && !live.on(ANSWERS));
        assert!(
            live.set("review.auto", Some(&json!(true)), By::Interface)
                .ok
        );
        assert!(live.on("review.auto"));
        assert_eq!(row(&live, "review.auto").source, Source::Chosen);
        assert!(live.set(ANSWERS, Some(&json!(true)), By::Interface).ok);
        let again = bench.live();
        assert!(again.on(ANSWERS) && again.on("review.auto"));
        assert!(again.set("review.auto", None, By::Interface).ok);
        assert_eq!(row(&again, "review.auto").source, Source::Default);
        assert_eq!(bench.text("settings.json").matches("review").count(), 0);
        assert!(again.set(ANSWERS, None, By::Interface).ok);
        assert_eq!(
            bench.journal(),
            [
                "review.auto: off → on, in volee, from a terminal, not proven to be you",
                "lead.answers: off → on, in volee, from a terminal, not proven to be you. The lead may answer the questions of \
                 its agents for you",
                "review.auto: on → off, in volee, from a terminal, not proven to be you",
                "lead.answers: on → off, in volee, from a terminal, not proven to be you. Only you answer the questions of the \
                 agents",
            ]
        );
        assert!(!bench.dir.path().join("config.lua").exists());
    }

    #[test]
    fn a_right_written_in_the_file_by_something_else_does_not_count_and_is_said_once() {
        let bench = Bench::new();
        let live = bench.live();
        assert!(!live.on(ANSWERS));
        bench.write("settings.json", r#"{"lead": {"answers": true}}"#);
        assert!(!live.on(ANSWERS), "not chosen in volee");
        assert!(
            row(&live, ANSWERS)
                .problem
                .unwrap()
                .contains("does not count")
        );
        assert!(!bench.live().on(ANSWERS), "nor after a restart");
        let said = bench.journal();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("not chosen in volee"), "{said:?}");
        // The person says it too: it counts.
        assert!(live.set(ANSWERS, Some(&json!(true)), By::Interface).ok);
        assert!(live.on(ANSWERS) && row(&live, ANSWERS).problem.is_none());
        // Taken away by hand, it does not come back by hand.
        bench.write("settings.json", "{}");
        assert!(!live.on(ANSWERS));
        bench.write("settings.json", r#"{"lead": {"answers": true}}"#);
        assert!(!live.on(ANSWERS));
    }

    #[test]
    fn another_setting_changed_in_the_file_counts_and_is_said() {
        let bench = Bench::new();
        let live = bench.live();
        assert!(live.read_now().reports().wake);
        bench.write("settings.json", r#"{"reports": {"wake": false}}"#);
        assert!(!live.read_now().reports().wake && live.read_now().reports().enabled);
        assert_eq!(
            bench.journal(),
            [
                "reports: wake → wait, in settings.json, not through the daemon, which cannot \
                 tell who"
            ]
        );
    }

    #[test]
    fn the_first_change_is_said_and_each_one_has_its_own_author() {
        let bench = Bench::new();
        let live = bench.live();
        assert!(live.set("theme", Some(&json!("nord")), By::Command).ok);
        // The picker and the sound window write their file themselves, and so
        // could an agent.
        bench.write("tui.json", r#"{"theme": "dracula"}"#);
        bench.write("sound.json", r#"{"enabled": false}"#);
        assert!(live.set("sound.volume", Some(&json!(40)), By::Interface).ok);
        assert!(live.set("sound.name", Some(&json!("Hero")), By::Command).ok);
        let who = "not through the daemon, which cannot tell who";
        let said = bench.journal();
        assert_eq!(
            said[..4],
            [
                "theme: auto → nord, with a command".to_owned(),
                format!("sound.enabled: on → off, in sound.json, {who}"),
                format!("theme: nord → dracula, in tui.json, {who}"),
                "sound.volume: 70 → 40, in volee".to_owned(),
            ]
        );
        let theirs = said[4..]
            .iter()
            .all(|line| line.ends_with("→ Hero, with a command"));
        assert!(said.len() > 4 && theirs, "{said:?}");
        // After a restart, nothing is said twice.
        assert_eq!(bench.live().read_now().rows().len(), ROWS.len());
        assert_eq!(bench.journal(), said);
    }

    #[test]
    fn a_config_lua_that_breaks_keeps_what_it_said_even_after_a_restart() {
        let bench = Bench::new();
        bench.write(
            "config.lua",
            "return { review = { auto = false }, reports = { enabled = false } }",
        );
        assert!(!bench.live().on("review.auto"));
        bench.write("config.lua", "return {");
        let live = bench.live();
        assert!(!live.on("review.auto") && !live.read_now().reports().enabled);
        let review = row(&live, "review.auto");
        assert!(review.problem.unwrap().contains("said before"));
        // It may ask for silence: the sounds stop, and that is said once.
        assert_eq!(
            bench.journal(),
            [
                "sound.enabled: on → off, config.lua unreadable, no sound",
                "config.lua does not load",
            ]
        );
        // It loads again, without the line.
        bench.write("config.lua", "return {}");
        let review = row(&live, "review.auto");
        assert_eq!((review.source, review.problem), (Source::Default, None));
        // A daemon that never read it spends nothing, and says why.
        let other = Bench::new();
        other.write("config.lua", "return {");
        let live = other.live();
        assert!(!live.on("review.auto") && live.read_now().reports().enabled);
        let why = row(&live, "review.auto").problem.unwrap();
        assert!(why.contains("may say no"), "{why}");
    }

    #[test]
    fn a_line_of_config_lua_holds_and_says_where() {
        let bench = Bench::new();
        let lua = "return {\n  reports = { wake = false },\n}\n";
        bench.write("config.lua", lua);
        let live = bench.live();
        let reports = row(&live, "reports");
        assert_eq!(reports.value, json!(WAIT));
        assert_eq!(reports.source, Source::ConfigLua);
        assert_eq!(reports.lines[0].number, 2);
        assert_eq!(reports.lines[0].text, "reports = { wake = false },");
        // Changed there, it holds at once.
        bench.write("config.lua", "return { reports = { enabled = false } }");
        assert!(!live.read_now().reports().enabled);
        assert_eq!(bench.journal(), ["reports: wait → none, in config.lua"]);
        // The line is gone: it is chosen here again.
        bench.write("config.lua", "return {}");
        assert!(live.set("reports", Some(&json!(WAIT)), By::Interface).ok);
        assert!(!live.read_now().reports().wake);
    }

    #[test]
    fn a_broken_file_gives_no_right_loses_nothing_and_is_said() {
        let bench = Bench::new();
        let live = bench.live();
        assert!(live.set(ANSWERS, Some(&json!(true)), By::Interface).ok);
        assert!(live.set("reports", Some(&json!(WAIT)), By::Interface).ok);
        let before = bench.journal().len();
        bench.write("settings.json", "{ \"lead\": ");
        assert!(!live.on(ANSWERS));
        assert!(
            !live.read_now().reports().wake,
            "what was chosen is remembered"
        );
        assert!(row(&live, "notifications").problem.is_some());
        let refused = live.set("review.auto", Some(&json!(false)), By::Interface);
        assert!(
            !refused.ok && refused.message.contains("repair or"),
            "{refused:?}"
        );
        assert_eq!(bench.text("settings.json"), "{ \"lead\": ");
        let said = bench.journal()[before..].to_vec();
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said.contains(&"settings.json cannot be read".to_owned()));
        // Read by a daemon that remembers nothing: no quota, but not silent.
        let other = Bench::new();
        other.write("settings.json", "{");
        let live = other.live();
        assert!(!live.on("review.auto") && !live.on(ANSWERS));
        assert!(live.on("notifications.enabled") && live.read_now().reports().wake);
        // A config.lua that does not load may say that the lead answers nothing.
        let bench = Bench::new();
        let live = bench.live();
        assert!(live.set(ANSWERS, Some(&json!(true)), By::Interface).ok);
        bench.write("config.lua", "return {");
        assert!(!live.on(ANSWERS));
    }

    #[test]
    fn a_sound_is_one_choice_and_sound_json_keeps_the_rest() {
        let bench = Bench::new();
        bench.write("sound.json", r#"{"player": "none", "later": 1}"#);
        let live = bench.live();
        let usual = volee_sound::default_name(volee_sound::Kind::Permission);
        assert_eq!(row(&live, "sound.permission").value, json!(NONE));
        assert_eq!(
            row(&live, "sound.question").default,
            row(&live, "sound.question").value
        );
        assert!(
            live.set("sound.permission", Some(&json!(usual)), By::Interface)
                .ok
        );
        assert!(live.set("sound.volume", Some(&json!(40)), By::Interface).ok);
        assert!(
            !live
                .set("sound.volume", Some(&json!(140)), By::Interface)
                .ok
        );
        assert_eq!(row(&live, "sound.permission").value, json!(usual));
        let kept: Value = serde_json::from_str(&bench.text("sound.json")).unwrap();
        assert_eq!(kept["later"], json!(1));
        assert_eq!(kept["volume"], json!(40));
        assert!(!bench.dir.path().join("settings.json").exists());
        // What no row shows goes the same way, and a program never does.
        assert!(
            live.set("sound.name", Some(&json!("Hero")), By::Interface)
                .ok
        );
        assert!(bench.text("sound.json").contains("\"name\": \"Hero\""));
        assert!(
            !live
                .set("sound.player", Some(&json!("/tmp/x")), By::Interface)
                .ok
        );
        bench.write("sound.json", r#"{"volume": 10}"#);
        assert_eq!(row(&live, "sound.volume").value, json!(10));
    }

    #[test]
    fn an_agent_changes_none_of_them() {
        for row in Bench::new().live().read_now().rows() {
            assert_eq!(
                who_changes(&Caller::Person, &row.key, true),
                Ok(By::Interface)
            );
            for interface in [false, true] {
                let agent = Caller::Agent("s-lead".to_owned());
                let why = who_changes(&agent, &row.key, interface).unwrap_err();
                assert!(why.contains("only the person"), "{why}");
            }
        }
    }

    #[test]
    fn a_right_that_was_on_before_this_memory_is_not_said_to_be_turned_on() {
        let bench = Bench::new();
        bench.write(
            "config.lua",
            "return { lead = { answers = true }, review = { auto = true } }",
        );
        let said = "lead.answers is on, in config.lua. The lead may answer the questions of \
                    its agents for you";
        bench.live().read_now();
        assert_eq!(bench.journal(), [said]);
        // Once, not at each start; and a change made later is one.
        let live = bench.live();
        live.read_now();
        bench.write("config.lua", "return {}  -- mine again");
        live.read_now();
        let journal = bench.journal();
        assert_eq!(journal[0], said);
        assert_eq!(
            journal[1..],
            [
                "lead.answers: on → off, in config.lua. Only you answer the questions of the agents",
                "review.auto: on → off, in config.lua",
            ]
        );
    }

    #[test]
    fn the_notification_is_one_choice_and_the_hours_are_the_persons_own() {
        let bench = Bench::new();
        let live = bench.live();
        assert_eq!(row(&live, "notifications").value, json!(UNSEEN));
        assert!(live.on(UNFOCUSED));
        let choose = |key: &str, value: &Value| live.set(key, Some(value), By::Interface);
        assert!(choose("notifications", &json!(CLOSED)).ok);
        assert!(live.on("notifications.enabled") && !live.on(UNFOCUSED));
        let kept: Value = serde_json::from_str(&bench.text("settings.json")).unwrap();
        assert_eq!(
            kept["notifications"],
            json!({ "enabled": true, "unfocused": false })
        );
        // Off, then on again as it was.
        assert!(choose("notifications", &json!(NONE)).ok);
        assert!(!live.on("notifications.enabled") && !live.on(UNFOCUSED));
        // Hours the arrows do not have are listed once they are chosen.
        assert!(choose("sound.quiet_hours", &json!("21:30-07:45")).ok);
        let hours = row(&live, "sound.quiet_hours");
        assert_eq!(hours.value, json!("21:30-07:45"));
        assert!(hours.choices.contains(&hours.value) && hours.choices.contains(&json!(NONE)));
        assert!(!choose("sound.quiet_hours", &json!("night")).ok);
        // `none` in the file does not spoil the rest of it.
        assert!(choose("sound.volume", &json!(40)).ok);
        assert!(choose("sound.quiet_hours", &json!(NONE)).ok);
        let loud = volee_sound::Settings::load(&live.config_file, &live.home);
        assert_eq!(loud.volume, 40);
    }

    #[test]
    fn the_window_says_what_the_sounds_make_of_a_wrong_value() {
        let bench = Bench::new();
        bench.write("sound.json", r#"{"enabled": false, "volume": "loud"}"#);
        let live = bench.live();
        let loud = volee_sound::Settings::load(&live.config_file, &live.home);
        assert_eq!(row(&live, "sound.volume").value, json!(loud.volume));
        assert_eq!(row(&live, "sound.enabled").value, json!(loud.enabled));
        let volume = r#"sound.json: "volume" unreadable, default used"#;
        assert_eq!(live.read_now().trouble().as_deref(), Some(volume));
        // What cuts the sounds is said where they are switched on.
        bench.write("sound.json", r#"{"quiet_hours": "night"}"#);
        let hours = r#"sound.json: "quiet_hours" unreadable, no sound"#;
        let sounds = row(&live, "sound.enabled");
        assert_eq!(sounds.value, json!(false));
        assert_eq!(sounds.problem.as_deref(), Some(hours));
    }

    #[test]
    fn a_wrong_choice_of_the_notification_is_said_where_it_counts() {
        let bench = Bench::new();
        bench.write("sound.json", r#"{"notify_unfocused": "no"}"#);
        let live = bench.live();
        let old = r#"sound.json: "notify_unfocused" unreadable, default used"#;
        assert_eq!(live.read_now().trouble().as_deref(), Some(old));
        // Chosen since, what sound.json says cuts nothing.
        bench.write(
            "settings.json",
            r#"{"notifications": {"unfocused": false}}"#,
        );
        assert_eq!(live.read_now().trouble(), None);
        bench.write(
            "settings.json",
            r#"{"notifications": {"unfocused": "never"}}"#,
        );
        let kept =
            r#"settings.json: "notifications.unfocused" unreadable, what you chose before holds"#;
        assert_eq!(live.read_now().trouble().as_deref(), Some(kept));
        assert!(!live.on(UNFOCUSED));
        // Nothing chosen before.
        let other = Bench::new();
        other.write("settings.json", r#"{"notifications": {"unfocused": 3}}"#);
        let said = other.live().read_now().trouble().unwrap();
        assert!(said.ends_with("unreadable, default used"), "{said}");
        // What config.lua says is not cut.
        other.write(
            "config.lua",
            "return { sound = { notify_unfocused = false } }",
        );
        assert_eq!(other.live().read_now().trouble(), None);
    }

    #[test]
    fn a_notification_chosen_in_sound_json_is_not_lost() {
        let bench = Bench::new();
        bench.write("sound.json", r#"{"notify_unfocused": false}"#);
        let live = bench.live();
        let shown = row(&live, "notifications");
        assert_eq!(shown.value, json!(CLOSED));
        assert_eq!(shown.source, Source::Chosen);
        assert_eq!(shown.read_from.as_deref(), Some("sound.json"));
        assert!(!live.on(UNFOCUSED));
        // Back to the default: what sound.json says does not come back.
        assert!(live.set("notifications", None, By::Interface).ok);
        assert_eq!(row(&live, "notifications").value, json!(UNSEEN));
        // None is said in settings.json alone, and by it.
        bench.write("settings.json", r#"{"notifications": {"enabled": false}}"#);
        let live = bench.live();
        let shown = row(&live, "notifications");
        assert_eq!((shown.value, shown.read_from), (json!(NONE), None));
        // The first choice is written in settings.json, and it holds.
        assert!(
            live.set("notifications", Some(&json!(CLOSED)), By::Interface)
                .ok
        );
        let shown = row(&live, "notifications");
        assert_eq!((shown.value, shown.read_from), (json!(CLOSED), None));
        assert!(bench.text("settings.json").contains("unfocused"));
        assert_eq!(bench.text("sound.json"), r#"{"notify_unfocused": false}"#);
    }

    #[test]
    fn a_caller_nobody_knows_changes_how_volee_looks_and_sounds_and_nothing_else() {
        let bench = Bench::new();
        let live = bench.live();
        let script = Caller::Unknown(Doubt::NoTerminal);
        let theirs: Vec<String> = (live.read_now().rows().iter())
            .filter(|row| who_changes(&script, &row.key, false) == Ok(By::Unknown))
            .map(|row| row.key.clone())
            .collect();
        assert_eq!(
            theirs,
            [
                "sound.enabled",
                "sound.volume",
                "sound.question",
                "sound.permission",
                "sound.opinion",
                "sound.finished",
                "theme",
                "animations",
                "birds_after",
                "birds.feathers",
            ]
        );
        assert_eq!(who_changes(&script, "sound.name", false), Ok(By::Unknown));
        for key in [
            "lead.answers",
            "reports.wake",
            "sound.remind_after",
            "sound.quiet_hours",
            "x",
        ] {
            let why = who_changes(&script, key, false).unwrap_err();
            assert!(why.contains("cannot tell who asks"), "{why}");
        }
        // The person's own command: not for who answers for them.
        assert_eq!(
            who_changes(&Caller::Person, "theme", false),
            Ok(By::Command)
        );
        assert!(who_changes(&Caller::Person, ANSWERS, false).is_err());
        assert!(live.set("animations", Some(&json!(false)), By::Unknown).ok);
        assert_eq!(
            bench.journal(),
            ["animations: on → off, from a command, caller unknown"]
        );
    }

    #[test]
    fn a_line_of_two_keys_says_what_is_wrong_with_each() {
        let bench = Bench::new();
        let live = bench.live();
        bench.write(
            "settings.json",
            r#"{"reports": {"enabled": "x", "wake": 3}}"#,
        );
        let why = row(&live, "reports").problem.unwrap();
        assert!(
            why.contains("reports.enabled") && why.contains("reports.wake"),
            "{why}"
        );
        let said = bench.journal();
        assert_eq!(said.len(), 2, "{said:?}");
        // Of the whole file, it is one thing.
        bench.write("settings.json", "{");
        let why = row(&live, "reports").problem.unwrap();
        assert_eq!(why.matches("settings.json").count(), 1, "{why}");
    }

    #[test]
    fn a_caller_nobody_knows_names_no_file_as_a_sound() {
        let bench = Bench::new();
        bench.write("mine.wav", "");
        let mine = json!(bench.dir.path().join("mine.wav"));
        let live = bench.live();
        for key in ["sound.name", "sound.question", "sound.finished.name"] {
            for name in [&mine, &json!("No such sound")] {
                let done = live.set(key, Some(name), By::Unknown);
                assert!(
                    !done.ok && done.message.contains("cannot tell who asks"),
                    "{key}: {done:?}"
                );
            }
        }
        assert!(!bench.dir.path().join("sound.json").exists());
        // It still silences one, and takes a sound this system has.
        assert!(
            live.set("sound.question", Some(&json!(NONE)), By::Unknown)
                .ok
        );
        if let Some(known) = volee_sound::available(&live.home).first() {
            let done = live.set("sound.name", Some(&json!(known)), By::Unknown);
            assert!(done.ok, "{done:?}");
        }
        assert!(live.set("sound.name", Some(&mine), By::Command).ok);
    }

    #[tokio::test]
    async fn a_reading_that_lasts_holds_nobody_up() {
        let bench = Bench::new();
        let live = Arc::new(bench.live());
        let (reads, reading) = std::sync::mpsc::channel();
        let (end, ends) = std::sync::mpsc::channel();
        let slow = Arc::clone(&live);
        let thread = std::thread::spawn(move || {
            let _state = slow.state();
            reads.send(()).unwrap();
            let _ = ends.recv_timeout(Duration::from_secs(20));
        });
        reading.recv().unwrap();
        // One thread runs all of this: it goes on while the settings are read.
        let mut now = Box::pin(live.now());
        tokio::select! {
            _ = &mut now => panic!("read while another reading lasts"),
            () = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
        end.send(()).unwrap();
        assert!(now.await.unwrap().on("notifications.enabled"));
        thread.join().unwrap();
    }

    #[test]
    fn a_reading_that_was_cut_is_an_error_and_not_a_no() {
        let bench = Bench::new();
        let live = Arc::new(bench.live());
        assert!(live.on("notifications.enabled"));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let handle = runtime.handle().clone();
        runtime.shutdown_background();
        // A daemon that stops takes no more work: the reading never starts.
        let _there = handle.enter();
        let mut now = Box::pin(live.now());
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        let read = Future::poll(now.as_mut(), &mut context);
        assert!(
            matches!(read, std::task::Poll::Ready(Err(_))),
            "off is said only when it was read"
        );
    }
}
