//! What volee does of good practice by itself (ADR 0079): the setting as the
//! files say it, read again when one changes, the one function the rest of the
//! daemon asks before it does or says anything unasked, and the memory of the
//! advice that was refused twice.
//!
//! **Ask [`Practices::stance`], and only for a practice.** For a practice and
//! where it applies it answers do, propose or nothing, and why. What is never
//! automatic is not behind it at all: deleting work that is not proven to be
//! elsewhere, merging while a check is red or unknown, publishing, stopping an
//! agent that works, changing a permission mode, answering in the person's
//! place, anything that cannot be undone (ADR 0079, section 2). Those need the
//! person's yes for that act, and no answer of this module is one.
//!
//! The advice has one place too: [`Practices::offer`], in `advice`.

mod advice;
pub(crate) mod stands;

pub(crate) use advice::{Act, Offer};

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use volee_config::chosen::Kept;
use volee_config::practice as files;
use volee_core::practice::{
    self as rule, AUTO_MERGE, Entry, Part, Place, Position, Practice, Said, Scope, Source, Stance,
    Subject, Verdict, Why,
};
use volee_proto::act::Acted;
use volee_proto::practice::{About, NotNowParams, SetParams, Silenced, StanceParams, View};
use volee_store::{NewJournalEntry, Store};

use crate::acts::acted;
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

/// What the daemon keeps its memory as.
const MEMORY: &str = "practice";
/// How many times an advice is refused before it is no longer said.
const REFUSALS: u8 = 2;
/// How long the list of `rules.lua` is believed before it is asked again.
const RULES_FOR: Duration = Duration::from_secs(2);

type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// An advice that was answered "not now".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Refused {
    practice: String,
    subject: Subject,
    /// The subject as the person read it then.
    #[serde(default)]
    name: Option<String>,
    times: u8,
    /// The last time, in milliseconds.
    at: i64,
}

/// What the daemon remembers of the advice it gave.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    refused: Vec<Refused>,
}

/// The files as they were last read.
struct State {
    stamps: Vec<Stamp>,
    /// What `config.lua` says; `None` when it does not load.
    lua: Option<files::Lines>,
    /// Its values for the machine agents share; `None` when it does not load.
    share: Option<volee_config::Share>,
    /// Its values for the limit of the subscription; `None` when it does not load.
    limit: Option<volee_config::Limit>,
    /// The projects volee knows, by name, with their main checkout.
    repos: Vec<(String, PathBuf)>,
    /// The model of each level of work.
    models: volee_core::choice::Models,
    /// What the two files say, put together.
    said: Said,
    /// The projects `rules.lua` lets merge by themselves, and when that was read.
    merging: (Instant, Vec<String>),
}

/// The repositories the personal `rules.lua` lists in `auto_merge_repos`.
pub(crate) type Listed = Box<dyn Fn() -> Vec<String> + Send + Sync>;

/// What a launch is judged on (ADR 0094, point 1): the models of the settings, the
/// positions, and the projects by name with their main checkout.
#[derive(Clone, Debug, Default)]
pub(crate) struct Table {
    pub(crate) models: volee_core::choice::Models,
    pub(crate) said: Said,
    pub(crate) repos: Vec<(String, PathBuf)>,
}

/// The setting, and what was refused.
pub(crate) struct Practices {
    config_file: PathBuf,
    home: PathBuf,
    listed: Listed,
    store: Mutex<Option<Store>>,
    state: Mutex<Option<State>>,
    /// The advice that waits, and the one that is shown.
    board: Mutex<advice::Board>,
    /// The next actions that wait for a fresh agent.
    pub(crate) next: Arc<crate::fresh::next::Board>,
}

impl std::fmt::Debug for Practices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Practices").finish_non_exhaustive()
    }
}

/// Where a change comes from, for the Journal: a terminal with no agent above
/// is taken for the person's, and proves nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// An open interface.
    Interface,
    /// A command.
    Command,
}

impl By {
    const fn words(self) -> &'static str {
        match self {
            Self::Interface => "in volee, from a terminal, not proven to be you",
            Self::Command => "with a command, from a terminal, not proven to be you",
        }
    }
}

impl Practices {
    /// The setting beside `config_file`. Without a `store` nothing is remembered.
    pub(crate) fn new(config_file: PathBuf, listed: Listed, store: Option<Store>) -> Self {
        Self {
            config_file,
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default(),
            listed,
            store: Mutex::new(store),
            state: Mutex::new(None),
            board: Mutex::default(),
            next: Arc::default(),
        }
    }

    fn settings_file(&self) -> PathBuf {
        Kept::Settings.beside(&self.config_file)
    }

    fn stamps(&self) -> Vec<Stamp> {
        let repos = self.config_file.with_file_name("repos.json");
        [&self.config_file, &self.settings_file(), &repos]
            .map(|file| stamp(file))
            .to_vec()
    }

    /// The files, read again when one changed. Blocking: it may load `config.lua`.
    fn state(&self) -> MutexGuard<'_, Option<State>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let stamps = self.stamps();
        if state.as_ref().is_none_or(|state| state.stamps != stamps) {
            *state = Some(self.read(stamps));
        }
        if let Some(state) = state.as_mut()
            && state.merging.0.elapsed() >= RULES_FOR
        {
            state.merging = (Instant::now(), self.merging(&state.repos));
        }
        state
    }

    fn read(&self, stamps: Vec<Stamp>) -> State {
        let (lua, repos, models) = match volee_config::Config::load(&self.config_file, &self.home) {
            Ok(config) => {
                let models = config.models(&self.config_file);
                let repos = config.current_repos();
                let repos = repos.into_iter().map(|(name, repo)| (name, repo.path));
                (
                    Some((config.practice, (config.share, config.limit))),
                    repos.collect(),
                    models,
                )
            }
            Err(error) => {
                tracing::warn!(%error, "config.lua does not load: nothing new is done");
                let file = &self.config_file;
                let config = volee_config::Config::instead_of(file, &self.home, &error);
                (None, Vec::new(), config.models(file))
            }
        };
        let (lua, values) = lua.unzip();
        let (share, limit) = values.unzip();
        let chosen = volee_config::chosen::read(&self.settings_file())
            .ok()
            .map(serde_json::Value::Object);
        let said = files::said(lua.as_ref(), chosen.as_ref());
        let merging = (Instant::now(), self.merging(&repos));
        State {
            stamps,
            lua,
            share,
            limit,
            repos,
            models,
            said,
            merging,
        }
    }

    /// The table of the models, and what the person chose for it. Blocking.
    pub(crate) fn table(&self) -> Table {
        let state = self.state();
        state.as_ref().map_or_else(Table::default, |state| Table {
            models: state.models.clone(),
            said: state.said.clone(),
            repos: state.repos.clone(),
        })
    }

    /// The projects whose main checkout `rules.lua` lists, by name.
    fn merging(&self, repos: &[(String, PathBuf)]) -> Vec<String> {
        let listed = volee_rules::Settings {
            auto_merge_repos: (self.listed)(),
            ..volee_rules::Settings::default()
        };
        (repos.iter())
            .filter(|(_, root)| listed.auto_merges(root))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// What `config.lua` says now of the limit of the subscription; `None` when it does
    /// not load.
    pub(crate) fn limit(&self) -> Option<volee_config::Limit> {
        self.state().as_ref().and_then(|state| state.limit)
    }

    /// Writes what is known of the limit and changed, where this keeps its memory.
    pub(crate) fn keep_limit(&self, limit: &crate::limit::Service) {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(store) = store.as_ref() {
            limit.keep(store);
        }
    }

    /// What `config.lua` says now of the machine agents share (ADR 0079, 5.16);
    /// `None` when it does not load: the values of before hold. Blocking.
    pub(crate) fn share(&self) -> Option<volee_config::Share> {
        self.state().as_ref().and_then(|state| state.share)
    }

    /// Everything that is said of the setting. A project that `rules.lua` lets
    /// merge by itself is one where the automatic merge is set apart, unless
    /// something is chosen for that very project. Blocking.
    pub(crate) fn said(&self) -> Said {
        let state = self.state();
        let Some(state) = state.as_ref() else {
            return Said::default();
        };
        let mut said = state.said.clone();
        for name in &state.merging.1 {
            let scope = Scope::Project(name.clone());
            let chosen = |entry: &Entry| {
                entry.scope == scope && entry.practice.as_deref() == Some(AUTO_MERGE)
            };
            if !said.entries.iter().any(chosen) {
                said.entries.push(Entry {
                    scope,
                    practice: Some(AUTO_MERGE.to_owned()),
                    position: Position::LookAfter,
                    source: Source::RulesLua,
                    config: None,
                });
            }
        }
        said
    }

    /// **The one function**: what volee does of `part` of `practice` in `place`,
    /// and why. `subject`: who or what an advice would be about; one that was
    /// refused twice for it is not said again.
    ///
    /// It is never asked for what ADR 0079, section 2, lists: see the head of
    /// this module. Blocking.
    pub(crate) fn stance(
        &self,
        practice: &Practice,
        part: Part,
        place: &Place<'_>,
        subject: Option<&Subject>,
    ) -> Stance {
        let stance = self.said().stance(practice, part, place);
        let asks =
            stance.verdict == Verdict::Propose || advice::asks_first(practice.name, stance.verdict);
        let silenced =
            asks && subject.is_some_and(|subject| self.is_silenced(practice.name, subject));
        if silenced {
            return Stance {
                verdict: Verdict::Nothing,
                why: Why::Silenced,
            };
        }
        stance
    }

    fn memory(store: Option<&Store>) -> Memory {
        let kept = store.and_then(|store| match store.kept(MEMORY) {
            Ok(kept) => kept,
            Err(error) => {
                tracing::warn!(%error, "what was refused before cannot be read");
                None
            }
        });
        kept.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn remember(store: Option<&Store>, memory: &Memory) {
        let (Some(store), Ok(text)) = (store, serde_json::to_string(memory)) else {
            return;
        };
        if let Err(error) = store.keep(MEMORY, &text) {
            tracing::warn!(%error, "what was refused cannot be remembered");
        }
    }

    fn note(store: Option<&Store>, ok: bool, message: &str) {
        let Some(store) = store else { return };
        let entry = NewJournalEntry {
            at: crate::acts::now_ms(),
            repo: "",
            branch: Kept::Settings.file(),
            tip: "",
            kind: "setting",
            ok,
            automatic: false,
            message,
        };
        if let Err(error) = store.journal_add(&entry) {
            tracing::warn!(%error, "cannot write the journal");
        }
    }

    /// Whether the advice of `practice` is no longer said for `subject`.
    pub(crate) fn is_silenced(&self, practice: &str, subject: &Subject) -> bool {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let memory = Self::memory(store.as_ref());
        (memory.refused.iter()).any(|refused| {
            refused.practice == practice && refused.subject == *subject && refused.times >= REFUSALS
        })
    }

    /// The person answered "not now" to the advice of `practice` for `subject`,
    /// which they read as `name`. Whether that was the second time: it is then
    /// no longer said, and the Journal says how to have it back.
    pub(crate) fn not_now(&self, practice: &str, subject: &Subject, name: Option<&str>) -> bool {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let mut memory = Self::memory(store.as_ref());
        let at = crate::acts::now_ms();
        let found = (memory.refused.iter_mut())
            .find(|refused| refused.practice == practice && refused.subject == *subject);
        let times = if let Some(refused) = found {
            refused.times = refused.times.saturating_add(1);
            refused.at = at;
            refused.name = name.map(str::to_owned).or(refused.name.take());
            refused.times
        } else {
            memory.refused.push(Refused {
                practice: practice.to_owned(),
                subject: subject.clone(),
                name: name.map(str::to_owned),
                times: 1,
                at,
            });
            1
        };
        Self::remember(store.as_ref(), &memory);
        if times == REFUSALS {
            let about = name.map_or_else(|| said_of(subject), str::to_owned);
            let message = format!(
                "{practice} for {about}: refused twice, not said again. The settings (`,`) list \
                 what was silenced and give it back"
            );
            Self::note(store.as_ref(), true, &message);
        }
        times >= REFUSALS
    }

    /// What is no longer said, the newest first.
    pub(crate) fn silenced(&self) -> Vec<Silenced> {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let memory = Self::memory(store.as_ref());
        let mut silenced: Vec<Silenced> = (memory.refused.into_iter())
            .filter(|refused| refused.times >= REFUSALS)
            .map(|refused| Silenced {
                practice: refused.practice,
                subject: refused.subject,
                name: refused.name,
                at: refused.at,
            })
            .collect();
        silenced.sort_by_key(|one| std::cmp::Reverse(one.at));
        silenced
    }

    /// Gives back the advice of `practice` for `subject`: its refusals are
    /// forgotten. Whoever calls this checked who asks.
    pub(crate) fn give_back(&self, practice: &str, subject: &Subject) -> Acted {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let mut memory = Self::memory(store.as_ref());
        let before = memory.refused.len();
        (memory.refused)
            .retain(|refused| !(refused.practice == practice && refused.subject == *subject));
        if memory.refused.len() == before {
            return acted(false, format!("{practice} was not silenced there"));
        }
        Self::remember(store.as_ref(), &memory);
        let message = format!(
            "{practice} for {}: given back, it is said again when it is true again",
            said_of(subject)
        );
        Self::note(store.as_ref(), true, &message);
        acted(true, message)
    }

    /// What the snapshot carries.
    pub(crate) fn view(&self, snapshot: &volee_proto::ui::Snapshot) -> View {
        View {
            said: self.said(),
            silenced: self.silenced(),
            known: true,
            advice: self.advice(snapshot).map(Box::new),
            starts: self.next.starts(),
        }
    }

    /// Changes one position, or takes the choice away. Whoever calls this
    /// checked who asks.
    pub(crate) fn set(&self, params: &SetParams, by: By) -> Acted {
        let SetParams {
            scope,
            practice,
            position,
            guided,
        } = params;
        if let Some(name) = practice {
            match rule::find(name) {
                None => return acted(false, format!("volee knows no practice named {name}")),
                // Taking away a position stored for one stays allowed.
                Some(known) if !known.is_shown() && position.is_some() => {
                    return acted(false, rule::not_in_this_version(name));
                }
                Some(known) if !known.is_chosen() => {
                    return acted(
                        false,
                        format!("no setting changes {name}: it holds for everybody"),
                    );
                }
                Some(_) => {}
            }
        }
        if matches!(scope, Scope::Project(name) | Scope::Mission(name) if name.trim().is_empty()) {
            return acted(false, "a project or a mission has a name");
        }
        let at = (scope.clone(), practice.clone());
        let mut state = self.state();
        let before = state.as_ref().map(|state| state.said.clone());
        // A choice made while config.lua does not load is one made over whatever it says.
        let lua = state.as_ref().and_then(|state| state.lua.as_ref());
        let held = position.is_some() && lua.is_none_or(|lua| lua.positions.contains_key(&at));
        let file = self.settings_file();
        if let Err(error) = files::choose(&file, &at, *position, (held, *guided)) {
            return acted(
                false,
                format!(
                    "nothing changed: {} ({error}). volee leaves such a file as it is: repair or \
                     remove it",
                    file.display()
                ),
            );
        }
        *state = Some(self.read(self.stamps()));
        let now = state.as_ref().map(|state| state.said.clone());
        drop(state);
        let of = |said: Option<&Said>| {
            let entries = said.map(|said| said.entries.as_slice()).unwrap_or_default();
            let found =
                (entries.iter()).find(|entry| entry.scope == *scope && entry.practice == *practice);
            found.map_or("not chosen", |entry| entry.position.word())
        };
        let what = match practice {
            Some(name) => format!("practice: {name} for {}", scope.says()),
            None => format!("practice for {}", scope.says()),
        };
        let (was, is) = (of(before.as_ref()), of(now.as_ref()));
        let message = format!("{what} is {is} (it was {was})");
        if was != is {
            let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
            Self::note(store.as_ref(), true, &format!("{message}, {}", by.words()));
        }
        acted(true, message)
    }

    /// The question was put to somebody who updated: it is not put twice.
    pub(crate) fn asked(&self) -> Acted {
        match files::asked(&self.settings_file()) {
            Ok(()) => acted(true, "asked once: the settings change it"),
            Err(error) => acted(false, format!("settings.json: {error}")),
        }
    }
}

/// A subject in the words of a person.
fn said_of(subject: &Subject) -> String {
    match subject {
        Subject::Agent(id) => format!("the agent {}", id.get(..8).unwrap_or(id)),
        Subject::Project(name) => format!("the project {name}"),
        Subject::Mission(name) => format!("the mission {name}"),
        Subject::Account => "your account".to_owned(),
    }
}

/// The person, in the interface or with a command: no agent changes the
/// setting, and neither does a caller nobody can tell (ADRs 0059, 0066, 0079).
fn who_changes(caller: &Caller, interface: bool) -> Result<By, String> {
    crate::delegation::person_only(caller, "says what volee does of good practice by itself")?;
    Ok(if interface {
        By::Interface
    } else {
        By::Command
    })
}

pub(crate) async fn by(shared: &Arc<Shared>, peer: Option<u32>) -> Result<By, String> {
    let caller = crate::acts::caller_of(shared, peer, None).await.0;
    let interface = shared.ui.get().is_some_and(|ui| ui.is_open_in(peer));
    who_changes(&caller, interface)
}

fn look_again(shared: &Arc<Shared>, done: &Acted) {
    if done.ok
        && let Some(ui) = shared.ui.get()
    {
        ui.look_again();
    }
}

/// `practice.set`: never an agent's.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SetParams,
) -> Result<Acted, DaemonError> {
    let by = match by(shared, peer).await {
        Ok(by) => by,
        Err(why) => return Ok(acted(false, why)),
    };
    let practices = Arc::clone(&shared.practice);
    let done = blocking(move || practices.set(&params, by)).await?;
    look_again(shared, &done);
    Ok(done)
}

/// `practice.asked`.
pub(crate) async fn asked(shared: &Arc<Shared>, peer: Option<u32>) -> Result<Acted, DaemonError> {
    if let Err(why) = by(shared, peer).await {
        return Ok(acted(false, why));
    }
    let practices = Arc::clone(&shared.practice);
    let done = blocking(move || practices.asked()).await?;
    look_again(shared, &done);
    Ok(done)
}

/// `practice.give_back`: never an agent's.
pub(crate) async fn give_back(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    about: About,
) -> Result<Acted, DaemonError> {
    if let Err(why) = by(shared, peer).await {
        return Ok(acted(false, why));
    }
    let practices = Arc::clone(&shared.practice);
    let done = blocking(move || practices.give_back(&about.practice, &about.subject)).await?;
    look_again(shared, &done);
    Ok(done)
}

/// `practice.not_now`: the person's answer to an advice, never an agent's.
pub(crate) async fn not_now(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: NotNowParams,
) -> Result<Acted, DaemonError> {
    if let Err(why) = by(shared, peer).await {
        return Ok(acted(false, why));
    }
    if rule::find(&params.practice).is_none() {
        let why = format!("volee knows no practice named {}", params.practice);
        return Ok(acted(false, why));
    }
    let practices = Arc::clone(&shared.practice);
    let silenced = blocking(move || {
        practices.not_now(&params.practice, &params.subject, params.name.as_deref())
    })
    .await?;
    let done = acted(
        true,
        if silenced {
            "refused twice: not said again. The settings give it back"
        } else {
            "not now"
        },
    );
    look_again(shared, &done);
    Ok(done)
}

/// `practice.answer`: the person's answer to the advice that is shown, never
/// an agent's.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: volee_proto::practice::AnswerParams,
) -> Result<Acted, DaemonError> {
    let by = match by(shared, peer).await {
        Ok(by) => by,
        Err(why) => return Ok(acted(false, why)),
    };
    let practices = Arc::clone(&shared.practice);
    let done = blocking(move || practices.answer(&params.id, params.answer, by)).await?;
    // Answered or not, what is shown may be another one now.
    if let Some(ui) = shared.ui.get() {
        ui.look_again();
    }
    Ok(done)
}

/// `practice.read`: what the files say and what was silenced. It reads, and
/// anybody may ask; the advice that is shown is for an interface only.
pub(crate) async fn read(shared: &Arc<Shared>) -> Result<View, DaemonError> {
    let practices = Arc::clone(&shared.practice);
    blocking(move || View {
        said: practices.said(),
        silenced: practices.silenced(),
        known: true,
        advice: None,
        starts: Vec::new(),
    })
    .await
}

/// `practice.stance`: it reads, and anybody may ask.
pub(crate) async fn stance(
    shared: &Arc<Shared>,
    params: StanceParams,
) -> Result<Stance, DaemonError> {
    let Some(practice) = rule::find(&params.practice) else {
        return Err(DaemonError::Unavailable(format!(
            "volee knows no practice named {}",
            params.practice
        )));
    };
    let practices = Arc::clone(&shared.practice);
    blocking(move || {
        // The call says where it asks: with no project given it asks what holds
        // for everything, which is what a screen that only shows wants.
        let place = Place {
            project: volee_core::practice::Project::or_everything(params.project.as_deref()),
            mission: params.mission.as_deref(),
        };
        practices.stance(practice, params.part, &place, params.subject.as_ref())
    })
    .await
}

#[cfg(test)]
mod tests {
    use volee_core::practice::{HEAVY_SESSION, QUIET_REPORTS, SAME_FILE, find};

    use super::*;
    use crate::delegation::Doubt;

    struct Bench {
        dir: tempfile::TempDir,
    }

    impl Bench {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn write(&self, file: &str, text: &str) {
            std::fs::write(self.dir.path().join(file), text).unwrap();
        }

        fn store(&self) -> Store {
            Store::open(&self.dir.path().join("volee.db")).unwrap()
        }

        /// A daemon that starts, with these roots in `auto_merge_repos`.
        fn practices(&self, listed: &[&str]) -> Practices {
            let listed: Vec<String> = listed.iter().map(|root| (*root).to_owned()).collect();
            Practices::new(
                self.dir.path().join("config.lua"),
                Box::new(move || listed.clone()),
                Some(self.store()),
            )
        }

        fn journal(&self) -> Vec<String> {
            let mut said: Vec<String> = (self.store().journal(50).unwrap().into_iter())
                .map(|entry| entry.message)
                .collect();
            said.reverse();
            said
        }
    }

    const NOWHERE: Place<'static> = Place {
        project: volee_core::practice::Project::Everything,
        mission: None,
    };

    fn set(scope: Scope, practice: Option<&str>, position: Option<Position>) -> SetParams {
        SetParams {
            guided: false,
            scope,
            practice: practice.map(str::to_owned),
            position,
        }
    }

    fn verdict(practices: &Practices, name: &str, part: Part, place: &Place<'_>) -> Verdict {
        (practices.stance(find(name).unwrap(), part, place, None)).verdict
    }

    /// The values of the machine agents share are those of the file as it is
    /// now, with no restart; a file that does not load says nothing new.
    #[test]
    fn the_values_of_the_shared_machine_are_read_again_when_the_file_changes() {
        let bench = Bench::new();
        bench.write("config.lua", "return { share = { at_once = 3 } }");
        let practices = bench.practices(&[]);
        assert_eq!(practices.share().map(|share| share.at_once), Some(3));
        bench.write(
            "config.lua",
            "return { share = { at_once = 4, first = \"nearest\" } }",
        );
        let share = practices.share().unwrap();
        assert_eq!(
            (share.at_once, share.first),
            (4, volee_config::First::Nearest)
        );
        bench.write("config.lua", "return { share = ");
        assert_eq!(practices.share(), None);
    }

    #[test]
    fn nothing_new_until_the_person_answers_then_their_choice_holds_after_a_restart() {
        let bench = Bench::new();
        let practices = bench.practices(&[]);
        assert!(!practices.said().answered());
        let before = practices.stance(find(QUIET_REPORTS).unwrap(), Part::Act, &NOWHERE, None);
        assert_eq!(
            (before.verdict, before.why),
            (Verdict::Nothing, Why::NotChosen)
        );
        let done = practices.set(
            &set(Scope::All, None, Some(Position::LookAfter)),
            By::Interface,
        );
        assert!(done.ok, "{}", done.message);
        assert_eq!(
            verdict(&practices, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Do
        );
        // What is advised is never done under the position of a scope.
        assert_eq!(
            verdict(&practices, HEAVY_SESSION, Part::Advice, &NOWHERE),
            Verdict::Propose
        );
        let again = bench.practices(&[]);
        assert!(again.said().answered());
        assert_eq!(
            verdict(&again, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Do
        );
        assert_eq!(
            bench.journal(),
            [
                "practice for everything is look_after (it was not chosen), in volee, from a \
              terminal, not proven to be you"
            ]
        );
        assert!(!bench.dir.path().join("config.lua").exists());
    }

    #[test]
    fn a_project_a_mission_and_a_practice_set_apart_each_have_their_position() {
        let bench = Bench::new();
        let practices = bench.practices(&[]);
        for params in [
            set(Scope::All, None, Some(Position::LookAfter)),
            set(Scope::Project("app".into()), None, Some(Position::Propose)),
            set(Scope::Mission("fix".into()), None, Some(Position::Never)),
            set(Scope::All, Some(QUIET_REPORTS), Some(Position::Never)),
        ] {
            assert!(practices.set(&params, By::Command).ok);
        }
        let app = Place {
            project: volee_core::practice::Project::Named("app"),
            mission: None,
        };
        let fix = Place {
            project: volee_core::practice::Project::Named("app"),
            mission: Some("fix"),
        };
        assert_eq!(
            verdict(&practices, "model_by_task", Part::Act, &NOWHERE),
            Verdict::Do
        );
        assert_eq!(
            verdict(&practices, "model_by_task", Part::Act, &app),
            Verdict::Propose
        );
        assert_eq!(
            verdict(&practices, "model_by_task", Part::Act, &fix),
            Verdict::Nothing
        );
        assert_eq!(
            verdict(&practices, QUIET_REPORTS, Part::Act, &app),
            Verdict::Nothing
        );
        // Taken away, the wider one holds again.
        let back = set(Scope::All, Some(QUIET_REPORTS), None);
        assert!(practices.set(&back, By::Command).ok);
        assert_eq!(
            verdict(&practices, QUIET_REPORTS, Part::Act, &app),
            Verdict::Propose
        );
    }

    #[test]
    fn config_lua_holds_until_one_is_chosen_over_its_line_and_r_goes_back_to_it() {
        let bench = Bench::new();
        bench.write("config.lua", r#"return { practice = "never" }"#);
        let practices = bench.practices(&[]);
        let said = practices.said();
        assert!(said.answered());
        assert_eq!(said.entries[0].source, Source::ConfigLua);
        let over = set(Scope::All, None, Some(Position::Propose));
        assert!(practices.set(&over, By::Interface).ok);
        let said = practices.said();
        assert_eq!(
            (
                said.entries[0].position,
                said.entries[0].source,
                said.entries[0].config
            ),
            (Position::Propose, Source::Chosen, Some(Position::Never))
        );
        assert!(
            practices
                .set(&set(Scope::All, None, None), By::Interface)
                .ok
        );
        assert_eq!(practices.said().entries[0].source, Source::ConfigLua);
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_nothing_new_and_is_not_written() {
        let bench = Bench::new();
        bench.write(
            "settings.json",
            r#"{"practice": {"position": "look_after"}}"#,
        );
        bench.write("config.lua", "return {");
        let practices = bench.practices(&[]);
        let stance = practices.stance(find(QUIET_REPORTS).unwrap(), Part::Act, &NOWHERE, None);
        assert_eq!(stance.verdict, Verdict::Nothing);
        assert!(matches!(stance.why, Why::Unreadable(_)));
        // What protects the work depends on no file.
        assert_eq!(
            verdict(&practices, SAME_FILE, Part::Act, &NOWHERE),
            Verdict::Do
        );
        bench.write("config.lua", "return {}");
        bench.write("settings.json", "{ not json");
        let practices = bench.practices(&[]);
        assert!(practices.said().unreadable.is_some());
        let done = practices.set(&set(Scope::All, None, Some(Position::Never)), By::Command);
        assert!(!done.ok);
        assert_eq!(
            std::fs::read_to_string(bench.dir.path().join("settings.json")).unwrap(),
            "{ not json"
        );
    }

    #[test]
    fn the_names_are_checked_and_what_protects_the_work_has_no_position() {
        let bench = Bench::new();
        let practices = bench.practices(&[]);
        let never = Some(Position::Never);
        assert!(
            !practices
                .set(&set(Scope::All, Some(SAME_FILE), never), By::Command)
                .ok
        );
        assert!(
            !practices
                .set(&set(Scope::All, Some("tidy_desk"), never), By::Command)
                .ok
        );
        assert!(
            !practices
                .set(&set(Scope::Project(" ".into()), None, never), By::Command)
                .ok
        );
        assert_eq!(practices.said().entries, Vec::<Entry>::new());
        assert_eq!(bench.journal(), Vec::<String>::new());
    }

    /// What is not in this version: setting one by its name is refused and
    /// writes nothing; a position stored for one, or written in `config.lua`,
    /// still loads without a problem, is kept as it is, and nothing reads it.
    #[test]
    fn what_is_not_in_this_version_is_refused_by_name_and_a_stored_one_is_kept() {
        use volee_core::practice::NOT_IN_THIS_VERSION;
        let bench = Bench::new();
        let practices = bench.practices(&[]);
        for name in NOT_IN_THIS_VERSION {
            for position in [Position::LookAfter, Position::Propose, Position::Never] {
                let asked = set(Scope::All, Some(name), Some(position));
                let done = practices.set(&asked, By::Command);
                assert!(!done.ok, "{name}");
                assert!(done.message.contains("not in this version"), "{done:?}");
            }
        }
        assert_eq!(practices.said().entries, Vec::<Entry>::new());
        assert_eq!(bench.journal(), Vec::<String>::new());
        assert!(!bench.dir.path().join("settings.json").exists());
        // What an earlier volee stored, and what a config.lua says.
        let stored =
            r#"{"practice": {"position": "propose", "apart": {"short_instructions": "never"}}}"#;
        bench.write("settings.json", stored);
        bench.write(
            "config.lua",
            r#"return { practice = { apart = { check_in_brief = "look_after" } } }"#,
        );
        let practices = bench.practices(&[]);
        let said = practices.said();
        assert_eq!(
            (said.unreadable.clone(), said.problems.clone()),
            (None, Vec::new())
        );
        let kept = |name: &str| {
            let named = |entry: &&Entry| entry.practice.as_deref() == Some(name);
            said.entries.iter().find(named).map(|entry| entry.position)
        };
        assert_eq!(kept("short_instructions"), Some(Position::Never));
        assert_eq!(kept("check_in_brief"), Some(Position::LookAfter));
        // The rest is read as before, and another choice keeps the stored one.
        assert_eq!(
            verdict(&practices, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Propose
        );
        let other = set(Scope::All, Some(QUIET_REPORTS), Some(Position::Never));
        assert!(practices.set(&other, By::Command).ok);
        let after = std::fs::read_to_string(bench.dir.path().join("settings.json")).unwrap();
        assert!(after.contains("short_instructions"), "{after}");
        // And the person may take away what was stored for one.
        let away = set(Scope::All, Some("short_instructions"), None);
        assert!(practices.set(&away, By::Command).ok);
        let after = std::fs::read_to_string(bench.dir.path().join("settings.json")).unwrap();
        assert!(!after.contains("short_instructions"), "{after}");
    }

    #[test]
    fn a_project_listed_in_rules_lua_merges_by_itself_unless_chosen_otherwise_for_it() {
        let bench = Bench::new();
        let root = bench.dir.path().join("app");
        std::fs::create_dir(&root).unwrap();
        bench.write(
            "config.lua",
            &format!(
                r#"return {{ repos = {{ app = {{ path = "{}" }} }} }}"#,
                root.display()
            ),
        );
        let practices = bench.practices(&[&root.display().to_string()]);
        let app = Place {
            project: volee_core::practice::Project::Named("app"),
            mission: None,
        };
        let stance = practices.stance(find(AUTO_MERGE).unwrap(), Part::Act, &app, None);
        assert_eq!(stance.verdict, Verdict::Do);
        assert_eq!(
            stance.because(),
            "auto_merge is set apart for the project app, by auto_merge_repos in rules.lua"
        );
        // Elsewhere nothing merges by itself, even under look_after.
        let all = set(Scope::All, None, Some(Position::LookAfter));
        assert!(practices.set(&all, By::Interface).ok);
        assert_eq!(
            verdict(&practices, AUTO_MERGE, Part::Act, &NOWHERE),
            Verdict::Propose
        );
        let no = set(
            Scope::Project("app".into()),
            Some(AUTO_MERGE),
            Some(Position::Never),
        );
        assert!(practices.set(&no, By::Interface).ok);
        assert_eq!(
            verdict(&practices, AUTO_MERGE, Part::Act, &app),
            Verdict::Nothing
        );
    }

    #[test]
    fn refused_twice_it_is_not_said_again_until_it_is_given_back() {
        let bench = Bench::new();
        let practices = bench.practices(&[]);
        let propose = set(Scope::All, None, Some(Position::Propose));
        assert!(practices.set(&propose, By::Interface).ok);
        let heavy = find(HEAVY_SESSION).unwrap();
        let agent = Subject::Agent("0123456789abcdef".into());
        let other = Subject::Agent("fedcba9876543210".into());
        let said = |practices: &Practices, subject: &Subject| {
            (practices.stance(heavy, Part::Advice, &NOWHERE, Some(subject))).verdict
        };
        assert_eq!(said(&practices, &agent), Verdict::Propose);
        assert!(!practices.not_now(HEAVY_SESSION, &agent, Some("builder")));
        assert_eq!(said(&practices, &agent), Verdict::Propose);
        assert!(practices.not_now(HEAVY_SESSION, &agent, Some("builder")));
        let stance = practices.stance(heavy, Part::Advice, &NOWHERE, Some(&agent));
        assert_eq!(
            (stance.verdict, stance.why),
            (Verdict::Nothing, Why::Silenced)
        );
        // Another subject, and another practice, are still said.
        assert_eq!(said(&practices, &other), Verdict::Propose);
        assert!(!practices.is_silenced(QUIET_REPORTS, &agent));
        // It outlives the daemon, and the window lists it.
        let again = bench.practices(&[]);
        let silenced = again.silenced();
        assert_eq!(silenced.len(), 1);
        assert_eq!(
            (silenced[0].practice.as_str(), silenced[0].name.as_deref()),
            (HEAVY_SESSION, Some("builder"))
        );
        assert!(again.give_back(HEAVY_SESSION, &agent).ok);
        assert!(!again.give_back(HEAVY_SESSION, &agent).ok);
        assert_eq!(said(&again, &agent), Verdict::Propose);
        assert_eq!(again.silenced(), Vec::<Silenced>::new());
        let journal = bench.journal();
        assert!(journal[1].starts_with("heavy_session for builder: refused twice"));
        assert!(journal[2].contains("given back"));
    }

    #[test]
    fn what_volee_does_by_itself_is_not_silenced_by_a_refused_advice() {
        let bench = Bench::new();
        let practices = bench.practices(&[]);
        let all = set(Scope::All, None, Some(Position::LookAfter));
        assert!(practices.set(&all, By::Interface).ok);
        let project = Subject::Project("app".into());
        practices.not_now(QUIET_REPORTS, &project, None);
        practices.not_now(QUIET_REPORTS, &project, None);
        let stance = practices.stance(
            find(QUIET_REPORTS).unwrap(),
            Part::Act,
            &NOWHERE,
            Some(&project),
        );
        assert_eq!(stance.verdict, Verdict::Do);
    }

    #[test]
    fn the_question_put_to_somebody_who_updated_is_remembered_and_changes_nothing() {
        let bench = Bench::new();
        let practices = bench.practices(&[]);
        assert!(!practices.said().asked);
        assert!(practices.asked().ok);
        let said = practices.said();
        assert!(said.asked && !said.answered());
        assert_eq!(
            verdict(&practices, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Nothing
        );
    }

    #[test]
    fn only_the_person_changes_it() {
        assert_eq!(who_changes(&Caller::Person, true), Ok(By::Interface));
        assert_eq!(who_changes(&Caller::Person, false), Ok(By::Command));
        assert!(who_changes(&Caller::Agent("a".into()), true).is_err());
        assert!(who_changes(&Caller::Unknown(Doubt::NoTerminal), false).is_err());
    }
}
