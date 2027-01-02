//! The dialog of `space a w`: its fields and what the keys do to them. The only IO
//! is listing the directories that complete a typed path.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::KeyCode;

use super::advice::{self, Advice, Around};
use super::paths::{self, Suggestion};
use super::{ITS_CHOICE, Kind, LEAD_EFFORTS, LEAD_MODELS, Repo, Request, Taken};
use crate::missions::choice;
use volee_core::choice::{self as table, Choice};

/// Who a new agent can be put under.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parents {
    /// Open missions: name and coordinator session.
    pub missions: Vec<(String, String)>,
    /// Leads: name and session.
    pub leads: Vec<(String, String)>,
}

/// One field of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    /// What is asked, in the person's words: the rest is proposed from it.
    Task,
    Repository,
    /// The typed path, when the repository is "a path".
    Path,
    /// Whether the typed repository is listed for next time.
    Remember,
    Name,
    /// One agent, or a coordinator that starts several.
    Agents,
    Under,
    Repositories,
    Model,
    Effort,
    WorkerModel,
    WorkerEffort,
    /// Questions first: off unless ticked.
    Questions,
    /// The answers to a doubt on the subject (ADR 0093).
    Subject,
}

/// What a key asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormKey {
    /// Still filling.
    Filling,
    /// Close the dialog.
    Cancel,
    /// Launch what it says.
    Launch,
    /// Add the typed path to the repositories of the mission.
    AddPath,
}

/// The state of the dialog.
#[allow(clippy::struct_excessive_bools)] // Independent facts of the fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    pub(crate) kind: Kind,
    pub(crate) field: usize,
    pub(crate) repos: Vec<Repo>,
    /// The repository of a worker or a lead: a place in `repos`, its length
    /// for "a path", `None` while nothing is chosen.
    pub(crate) repo: Option<usize>,
    /// The ticked repositories of a mission.
    pub(crate) ticked: Vec<bool>,
    /// The tick the arrows are on; the length of `repos` is "+ a path".
    pub(crate) tick: usize,
    /// The typed repository of a worker or a mission.
    pub(crate) path: String,
    /// The typed directory of a lead, at first where volee runs.
    pub(crate) directory: String,
    pub(crate) suggestions: Vec<Suggestion>,
    pub(crate) suggestion: usize,
    /// Whether a typed repository is listed in `repos.json` when launched.
    pub(crate) remember: bool,
    /// Whether the agent first asks its questions; off unless ticked.
    pub(crate) questions: bool,
    /// Repositories of a mission added by their path in this dialog.
    pub(crate) added: Vec<PathBuf>,
    pub(crate) home: PathBuf,
    pub(crate) name: String,
    pub(crate) task: String,
    pub(crate) parents: Parents,
    /// 0 is nobody.
    pub(crate) under: usize,
    /// The models offered, and the best and the light one of the settings.
    pub(crate) models: Vec<String>,
    pub(crate) tiers: (String, String),
    pub(crate) model: usize,
    pub(crate) effort: usize,
    pub(crate) worker_model: usize,
    pub(crate) worker_effort: usize,
    /// The person wrote the name, chose the model, the effort: what they type
    /// after that no longer changes it.
    pub(crate) named: bool,
    pub(crate) modelled: bool,
    pub(crate) measured: bool,
    /// The whole command is read, instead of the fields.
    pub(crate) whole: bool,
    /// The person keeps their own model and effort: what Claude Code has for
    /// them, whatever the words say.
    pub(crate) own: bool,
    /// What is around the launch, for its advice (ADR 0079): the person's
    /// setting and what runs now.
    pub(crate) around: Around,
    /// Why the last Enter was refused.
    pub(crate) refused: Option<String>,
    /// A free name offered after a refusal for a name in use: Tab takes it.
    pub(crate) offered: Option<String>,
    /// Whether an open mission has its subject, as the daemon says.
    pub(super) subject: super::subject::Subject,
}

/// Where `value` is in `list`.
fn at(list: &[impl AsRef<str>], value: &str) -> usize {
    list.iter().position(|v| v.as_ref() == value).unwrap_or(0)
}

fn turn(at: usize, by: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (at.cast_signed() + by)
        .rem_euclid(len.cast_signed())
        .cast_unsigned()
}

impl Form {
    /// An empty dialog. `repo` is the repository the selected agent is in:
    /// nothing else is preselected. `here` is where volee runs.
    pub fn new(
        repos: Vec<Repo>,
        parents: Parents,
        repo: Option<&str>,
        home: &Path,
        here: &Path,
        tiers: (String, String),
    ) -> Self {
        let at = repo.and_then(|name| repos.iter().position(|r| r.name == name));
        // With no repository listed, a path is the only choice.
        let chosen = at.or_else(|| repos.is_empty().then_some(0));
        let mut form = Self {
            ticked: (0..repos.len()).map(|i| at == Some(i)).collect(),
            repo: chosen,
            tick: at.unwrap_or(0),
            repos,
            parents,
            directory: volee_config::with_tilde(here, home),
            remember: true,
            home: home.to_owned(),
            models: choice::models(&tiers.0, &tiers.1),
            tiers,
            ..Self::default()
        };
        form.follow_the_words();
        form
    }

    /// Chooses the kind and puts the cursor on what is asked.
    pub(crate) fn open_as(&mut self, kind: Kind) {
        self.kind = kind;
        self.field = 0;
        self.follow_the_words();
    }

    /// What the words propose; a lead is not chosen from its first task.
    pub(crate) fn choice_of_words(&self) -> Option<Choice> {
        match self.kind {
            Kind::Worker => Some(table::choose(&self.task)),
            Kind::Mission => Some(Choice::COORDINATES),
            Kind::Lead => None,
        }
    }

    /// Proposes the name, the model and the effort again, but for what the
    /// person chose.
    fn follow_the_words(&mut self) {
        if !self.named {
            self.name = if self.kind == Kind::Lead {
                String::new()
            } else {
                choice::name_from(&self.task)
            };
        }
        // "never" for this practice, or the person's key: their own default.
        let projects = self.projects();
        let place = volee_core::practice::Place {
            project: projects.project(),
            mission: self.joins(),
        };
        let follows = !self.own && self.around.follows_the_words(&place);
        let choice = self.choice_of_words().filter(|_| follows);
        let lead = self.kind == Kind::Lead;
        if !follows && !lead {
            if !self.modelled {
                self.model = at(&self.models, "default");
            }
            if !self.measured {
                self.effort = at(&choice::EFFORTS, "default");
            }
            return;
        }
        if !self.modelled {
            let (best, light) = &self.tiers;
            let model = choice.map_or("sonnet", |c| choice::model(&c, best, light));
            self.model = at(&self.models, model);
        }
        if !self.measured {
            self.effort = at(&choice::EFFORTS, choice.map_or("medium", |c| c.effort));
        }
    }

    /// The projects of this launch, for the setting: the repository of a worker,
    /// every ticked one of a mission, none for a lead.
    fn projects(&self) -> advice::Projects {
        match self.kind {
            Kind::Worker => {
                let chosen = self.repo.and_then(|at| self.repos.get(at));
                advice::Projects::of(chosen.into_iter().map(|repo| Some(repo.name.as_str())))
            }
            Kind::Mission => {
                let ticked = self.repos.iter().zip(&self.ticked);
                let ticked = ticked.filter(|(_, ticked)| **ticked);
                advice::Projects::of(ticked.map(|(repo, _)| Some(repo.name.as_str())))
            }
            Kind::Lead => advice::Projects::default_none(),
        }
    }

    /// The mission a worker joins.
    fn joins(&self) -> Option<&str> {
        self.under.checked_sub(1).and_then(|at| {
            let missions = &self.parents.missions;
            (self.kind == Kind::Worker)
                .then(|| missions.get(at).map(|(name, _)| name.as_str()))
                .flatten()
        })
    }

    /// Whether the model and the effort shown are what the words propose.
    pub(crate) fn follows_the_words(&self) -> bool {
        let projects = self.projects();
        let place = volee_core::practice::Place {
            project: projects.project(),
            mission: self.joins(),
        };
        !self.own && self.kind != Kind::Lead && self.around.follows_the_words(&place)
    }

    /// Takes what the words say of the facts around the launch, once it is
    /// opened: the person's setting may ask for their own default.
    pub(crate) fn set_around(&mut self, around: Around) {
        self.around = around;
        self.follow_the_words();
    }

    /// What volee says of this launch before it starts, never imposed.
    pub(crate) fn advice(&self) -> Vec<Advice> {
        let request = self.request();
        let repos: Vec<PathBuf> = request.repos.iter().map(|r| r.path.clone()).collect();
        let projects = self.projects();
        let starts = usize::from(self.kind != Kind::Lead && !repos.is_empty());
        advice::advice(
            &advice::Launch {
                task: &self.task,
                repos: &repos,
                project: projects.project(),
                mission: self.joins(),
                starts,
            },
            &self.around,
        )
    }

    /// One key on the model or the effort: the person keeps their own, and
    /// the same key gives the proposal back.
    fn keep_own(&mut self) {
        self.own = !self.own;
        self.modelled = false;
        self.measured = false;
        self.follow_the_words();
    }

    /// One agent, or a coordinator: what was chosen stays, in the fields of
    /// the other.
    fn turn_agents(&mut self) {
        let under = self.under.checked_sub(1).and_then(|at| {
            let unders = self.unders();
            unders.get(at).map(|(_, _, id)| id.clone())
        });
        self.kind = if self.kind == Kind::Worker {
            if let Some(ticked) = self.repo.and_then(|at| self.ticked.get_mut(at)) {
                *ticked = true;
            }
            Kind::Mission
        } else {
            let only = self.ticked.iter().position(|ticked| *ticked);
            self.repo = self.repo.or(only);
            Kind::Worker
        };
        let mut unders = self.unders().into_iter();
        self.under = under
            .and_then(|id| unders.position(|(_, _, other)| other == id))
            .map_or(0, |at| at + 1);
        self.follow_the_words();
        let fields = self.fields();
        self.field = fields.iter().position(|f| *f == Field::Agents).unwrap_or(0);
    }

    /// The repository a worker or a lead is on; a lead starts on a path.
    pub(crate) fn choice(&self) -> Option<usize> {
        self.repo
            .or_else(|| (self.kind == Kind::Lead).then_some(self.repos.len()))
    }

    /// Whether a path is being asked for.
    pub(crate) fn by_path(&self) -> bool {
        match self.kind {
            Kind::Mission => self.tick == self.repos.len(),
            Kind::Worker | Kind::Lead => self.choice() == Some(self.repos.len()),
        }
    }

    /// The typed path of the chosen kind.
    pub(crate) fn typed(&self) -> &str {
        if self.kind == Kind::Lead {
            &self.directory
        } else {
            &self.path
        }
    }

    fn typed_mut(&mut self) -> &mut String {
        if self.kind == Kind::Lead {
            &mut self.directory
        } else {
            &mut self.path
        }
    }

    /// The fields of the chosen kind, in order.
    pub(crate) fn fields(&self) -> Vec<Field> {
        let by_path = self.by_path();
        let mut fields = match self.kind {
            Kind::Worker => vec![
                Field::Task,
                Field::Repository,
                Field::Name,
                Field::Agents,
                Field::Under,
                Field::Model,
                Field::Effort,
                Field::Questions,
            ],
            Kind::Mission => vec![
                Field::Task,
                Field::Repositories,
                Field::Name,
                Field::Agents,
                Field::Under,
                Field::Model,
                Field::Effort,
                Field::WorkerModel,
                Field::WorkerEffort,
                Field::Questions,
            ],
            Kind::Lead => vec![
                Field::Name,
                Field::Repository,
                Field::Task,
                Field::Model,
                Field::Effort,
                Field::WorkerModel,
                Field::WorkerEffort,
            ],
        };
        if by_path
            && let Some(at) = fields
                .iter()
                .position(|f| matches!(f, Field::Repository | Field::Repositories))
        {
            fields.insert(at + 1, Field::Path);
        }
        // A repository already listed has nothing to remember.
        let listed = self
            .typed_path()
            .is_some_and(|path| self.repos.iter().any(|repo| repo.path == path));
        let remembers = match self.kind {
            Kind::Worker => by_path && !listed,
            Kind::Mission => !self.added.is_empty(),
            Kind::Lead => false,
        };
        if remembers {
            fields.push(Field::Remember);
        }
        if self.doubts() {
            fields.push(Field::Subject);
        }
        fields
    }

    pub(crate) fn current(&self) -> Field {
        let fields = self.fields();
        fields[self.field.min(fields.len() - 1)]
    }

    /// The models offered for the workers of what is launched.
    pub(crate) fn worker_models(&self) -> &'static [&'static str] {
        if self.kind == Kind::Lead {
            &LEAD_MODELS
        } else {
            &super::MODELS
        }
    }

    /// And the efforts.
    pub(crate) fn worker_efforts(&self) -> &'static [&'static str] {
        if self.kind == Kind::Lead {
            &LEAD_EFFORTS
        } else {
            &super::EFFORTS
        }
    }

    /// Lists the directories that complete the path as it now is.
    fn list(&mut self) {
        self.suggestions = if self.current() == Field::Path {
            paths::suggest(self.typed(), &self.home)
        } else {
            Vec::new()
        };
        self.suggestion = 0;
    }

    /// The repository at `path` joins the list of a mission, ticked.
    pub(crate) fn add_repository(&mut self, repo: Repo) {
        let at = if let Some(at) = self.repos.iter().position(|r| r.path == repo.path) {
            at
        } else {
            self.added.push(repo.path.clone());
            self.repos.push(repo);
            self.ticked.push(false);
            self.repos.len() - 1
        };
        self.ticked[at] = true;
        self.path.clear();
        self.ask_path();
    }

    /// Puts the cursor on the path of the next repository of a mission: one
    /// typed there is added, and Enter on an empty one launches.
    pub(crate) fn ask_path(&mut self) {
        self.tick = self.repos.len();
        let at = self.fields().iter().position(|f| *f == Field::Path);
        self.field = at.unwrap_or(0);
        self.list();
    }

    /// Whether Enter adds the typed path rather than launches: a path typed
    /// for a mission is never left out of it.
    pub(crate) fn adds_path(&self) -> bool {
        self.kind == Kind::Mission
            && (!self.path.trim().is_empty()
                || (self.current() == Field::Path && !self.ticked.contains(&true)))
    }

    /// Who a new agent can be under: missions for a worker, then leads.
    pub(crate) fn unders(&self) -> Vec<(Option<String>, String, String)> {
        let mut unders = Vec::new();
        if self.kind == Kind::Worker {
            unders.extend(
                self.parents
                    .missions
                    .iter()
                    .map(|(name, id)| (Some(name.clone()), name.clone(), id.clone())),
            );
        }
        unders.extend(
            self.parents
                .leads
                .iter()
                .map(|(name, id)| (None, name.clone(), id.clone())),
        );
        unders
    }

    fn change(&mut self, by: isize) {
        match self.current() {
            Field::Agents => self.turn_agents(),
            Field::Repository => {
                let count = self.repos.len() + 1;
                self.repo = Some(match self.choice() {
                    Some(at) => turn(at, by, count),
                    None if by > 0 => 0,
                    None => count - 1,
                });
            }
            Field::Repositories => self.tick = turn(self.tick, by, self.repos.len() + 1),
            Field::Under => {
                self.under = turn(self.under, by, self.unders().len() + 1);
                self.follow_the_words();
            }
            Field::Model => {
                self.model = turn(self.model, by, self.models.len());
                self.modelled = true;
            }
            Field::Effort => {
                self.effort = turn(self.effort, by, choice::EFFORTS.len());
                self.measured = true;
            }
            Field::WorkerModel => {
                self.worker_model = turn(self.worker_model, by, self.worker_models().len());
            }
            Field::WorkerEffort => {
                self.worker_effort = turn(self.worker_effort, by, self.worker_efforts().len());
            }
            Field::Questions => self.questions = !self.questions,
            Field::Name | Field::Task | Field::Path | Field::Remember | Field::Subject => {}
        }
    }

    /// A key press.
    pub fn key(&mut self, key: KeyCode) -> FormKey {
        self.refused = None;
        self.subject.held = false;
        // Back to the fields; `esc` does no more than that.
        if std::mem::take(&mut self.whole) && key == KeyCode::Esc {
            return FormKey::Filling;
        }
        if let Some(offered) = self.offered.take()
            && key == KeyCode::Tab
        {
            self.name = offered;
            self.named = true;
            return FormKey::Filling;
        }
        let fields = self.fields().len();
        let on = self.current();
        let go = |form: &mut Self, by: isize| {
            form.field = turn(form.field, by, fields);
            form.list();
        };
        match key {
            KeyCode::Esc => return FormKey::Cancel,
            KeyCode::Enter if self.adds_path() => return FormKey::AddPath,
            // Nothing is chosen for the person.
            KeyCode::Enter if self.doubts() && self.subject.chosen.is_none() => {
                self.ask_the_subject();
            }
            KeyCode::Enter if self.awaits() => self.subject.held = true,
            KeyCode::Enter => return FormKey::Launch,
            key if on == Field::Subject && self.answer_key(key) => {}
            KeyCode::Tab if on == Field::Path => {
                match paths::complete(self.typed(), &self.suggestions, self.suggestion, &self.home)
                {
                    Some(completed) => {
                        *self.typed_mut() = completed;
                        self.list();
                    }
                    None if self.kind == Kind::Mission && !self.path.is_empty() => {
                        return FormKey::AddPath;
                    }
                    None => go(self, 1),
                }
            }
            KeyCode::Up if on == Field::Path && self.suggestion > 0 => self.suggestion -= 1,
            KeyCode::Down if on == Field::Path && self.suggestion + 1 < self.suggestions.len() => {
                self.suggestion += 1;
            }
            KeyCode::Tab | KeyCode::Down => go(self, 1),
            KeyCode::BackTab | KeyCode::Up => go(self, -1),
            KeyCode::Left => self.change(-1),
            KeyCode::Right => self.change(1),
            KeyCode::Char(' ') if on == Field::Repositories => {
                if self.tick == self.repos.len() {
                    // "+ a path" is not a box: it opens the path below.
                    go(self, 1);
                } else if let Some(ticked) = self.ticked.get_mut(self.tick) {
                    *ticked = !*ticked;
                }
            }
            KeyCode::Char(' ') if on == Field::Remember => self.remember = !self.remember,
            KeyCode::Char(' ') if on == Field::Questions => self.questions = !self.questions,
            KeyCode::Char('d') if matches!(on, Field::Model | Field::Effort) => self.keep_own(),
            KeyCode::Char(c) => match on {
                Field::Name => {
                    // The first letter takes the place of what was proposed.
                    if !std::mem::replace(&mut self.named, true) {
                        self.name.clear();
                    }
                    self.name.push(if c == ' ' { '-' } else { c });
                }
                Field::Task => {
                    self.task.push(c);
                    self.follow_the_words();
                }
                Field::Path => {
                    self.typed_mut().push(c);
                    self.list();
                }
                _ => {}
            },
            KeyCode::Backspace => match on {
                Field::Name => {
                    self.name.pop();
                    // Emptied, it follows the words again.
                    self.named = !self.name.is_empty();
                    self.follow_the_words();
                }
                Field::Task => {
                    self.task.pop();
                    self.follow_the_words();
                }
                Field::Path => {
                    self.typed_mut().pop();
                    self.list();
                }
                _ => {}
            },
            _ => {}
        }
        FormKey::Filling
    }

    /// The repository of the typed path, as written: the program that
    /// launches finds its main checkout.
    pub(crate) fn typed_path(&self) -> Option<PathBuf> {
        let typed = self.typed().trim();
        (!typed.is_empty()).then(|| {
            // The `/` a completion ends with is not part of the name.
            let typed = typed
                .strip_suffix('/')
                .filter(|t| !t.is_empty())
                .unwrap_or(typed);
            paths::expand(typed, &self.home)
        })
    }

    /// What the dialog asks for.
    pub fn request(&self) -> Request {
        let chosen = |list: &[&str], at: usize| {
            let value = list.get(at)?;
            (*value != "default" && *value != ITS_CHOICE).then(|| (*value).to_owned())
        };
        let under = self.under.checked_sub(1).and_then(|at| {
            self.unders()
                .get(at)
                .map(|(mission, name, id)| (mission.clone(), name.clone(), id.clone()))
        });
        let mut remember = Vec::new();
        let repos = if self.kind == Kind::Mission {
            let ticked: Vec<Repo> = self
                .repos
                .iter()
                .zip(&self.ticked)
                .filter(|(_, ticked)| **ticked)
                .map(|(repo, _)| repo.clone())
                .collect();
            if self.remember {
                remember = self
                    .added
                    .iter()
                    .filter(|path| ticked.iter().any(|r| r.path == **path))
                    .cloned()
                    .collect();
            }
            ticked
        } else if self.by_path() {
            let path = self.typed_path();
            if self.remember && self.fields().contains(&Field::Remember) {
                remember.extend(path.clone());
            }
            path.map(|path| Repo::at(&path)).into_iter().collect()
        } else {
            self.choice()
                .and_then(|at| self.repos.get(at))
                .cloned()
                .into_iter()
                .collect()
        };
        let coordinates = self.kind != Kind::Worker;
        Request {
            kind: self.kind,
            name: self.name.clone(),
            task: self.task.clone(),
            repos,
            remember,
            mission: under.as_ref().and_then(|(mission, _, _)| mission.clone()),
            parent_name: under.as_ref().map(|(_, name, _)| name.clone()),
            parent: under.map(|(_, _, id)| id),
            model: self
                .models
                .get(self.model)
                .filter(|m| *m != "default")
                .cloned(),
            effort: chosen(&choice::EFFORTS, self.effort),
            worker_model: coordinates
                .then(|| chosen(self.worker_models(), self.worker_model))
                .flatten(),
            worker_effort: coordinates
                .then(|| chosen(self.worker_efforts(), self.worker_effort))
                .flatten(),
            // The form offers neither yet.
            permission_mode: None,
            lead_answers: None,
            action: None,
            words: None,
            from_outside: false,
            questions_first: self.questions && self.kind != Kind::Lead,
            joins: false,
            // What the words propose is not named, for a mission it would join.
            chosen: (!self.modelled, !self.measured),
            ..Request::default()
        }
    }

    /// Says why Enter did not launch.
    pub fn refuse(&mut self, why: String) {
        self.refused = Some(why);
        self.offered = None;
    }

    /// Says that the name is in use and offers a free one, which Tab takes.
    pub fn refuse_name(&mut self, taken: Taken) {
        self.refused = Some(format!("{}\nTab uses {}", taken.why, taken.instead));
        self.offered = Some(taken.instead);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Form {
        let repos = ["/code/api", "/code/web"]
            .map(|path| Repo::at(Path::new(path)))
            .to_vec();
        let parents = Parents {
            missions: vec![("refunds".into(), "s-mission".into())],
            leads: vec![("boss".into(), "s-lead".into())],
        };
        Form::new(
            repos,
            parents,
            Some("web"),
            Path::new("/home/me"),
            Path::new("/home/me/code"),
            Default::default(),
        )
    }

    fn keys(form: &mut Form, keys: &[KeyCode]) {
        for key in keys {
            assert_eq!(form.key(*key), FormKey::Filling);
        }
    }

    fn text(form: &mut Form, text: &str) {
        for c in text.chars() {
            form.key(KeyCode::Char(c));
        }
    }

    fn go_to(form: &mut Form, field: Field) {
        form.field = form.fields().iter().position(|f| *f == field).unwrap();
    }

    #[test]
    fn a_mission_with_one_agent_is_typed_field_by_field() {
        let mut form = form();
        // Opens on what is asked.
        text(&mut form, "Show the cart");
        assert_eq!(form.name, "show-cart", "proposed from the words");
        go_to(&mut form, Field::Name);
        text(&mut form, "cart view");
        go_to(&mut form, Field::Under);
        keys(&mut form, &[KeyCode::Right, KeyCode::Tab, KeyCode::Left]);
        let request = form.request();
        assert_eq!(request.kind, Kind::Worker);
        assert_eq!(request.name, "cart-view");
        assert_eq!(request.task, "Show the cart");
        assert_eq!(request.repos[0].name, "web");
        assert_eq!(request.mission.as_deref(), Some("refunds"));
        assert_eq!(request.parent.as_deref(), Some("s-mission"));
        assert_eq!(request.model.as_deref(), Some("sonnet"));
        assert_eq!(request.effort.as_deref(), Some("medium"));
        assert_eq!(request.worker_model, None);
    }

    #[test]
    fn what_is_proposed_follows_the_words_until_the_person_changes_it() {
        let mut form = form();
        text(&mut form, "Is the checkout slow? Explain.");
        let request = form.request();
        assert_eq!(request.name, "checkout-slow");
        assert_eq!(request.model.as_deref(), Some("opus"));
        assert_eq!(request.effort.as_deref(), Some("medium"));
        text(&mut form, " Look in depth");
        assert_eq!(form.request().effort.as_deref(), Some("max"));
        // One step left is the next cheaper one, and it is theirs.
        go_to(&mut form, Field::Effort);
        keys(&mut form, &[KeyCode::Left]);
        go_to(&mut form, Field::Task);
        text(&mut form, " and a deep review");
        assert_eq!(form.request().effort.as_deref(), Some("high"));
        // A name of theirs stays; emptied, it follows the words again.
        go_to(&mut form, Field::Name);
        text(&mut form, "ab");
        assert_eq!(form.name, "ab");
        keys(&mut form, &[KeyCode::Backspace, KeyCode::Backspace]);
        assert_eq!(form.name, "checkout-slow");
    }

    #[test]
    fn a_coordinator_takes_the_repositories_and_the_parent_already_chosen() {
        let mut form = form();
        text(&mut form, "Why is it slow, in depth");
        go_to(&mut form, Field::Under);
        keys(&mut form, &[KeyCode::Right, KeyCode::Right]);
        assert_eq!(form.request().parent.as_deref(), Some("s-lead"));
        go_to(&mut form, Field::Agents);
        keys(&mut form, &[KeyCode::Right]);
        assert_eq!(form.kind, Kind::Mission);
        assert_eq!(form.current(), Field::Agents);
        go_to(&mut form, Field::Repositories);
        keys(&mut form, &[KeyCode::Left, KeyCode::Char(' ')]);
        let request = form.request();
        let names: Vec<_> = request.repos.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["api", "web"]);
        assert_eq!(request.parent.as_deref(), Some("s-lead"));
        assert_eq!(request.mission, None);
        // The words are about what its agents do, not about coordinating.
        assert_eq!(request.model.as_deref(), Some("opus"));
        assert_eq!(request.effort.as_deref(), Some("medium"));
        assert_eq!(request.worker_model.as_deref(), Some("sonnet"));
        go_to(&mut form, Field::Agents);
        keys(&mut form, &[KeyCode::Left]);
        assert_eq!(form.request().repos[0].name, "web");
        assert_eq!(form.request().effort.as_deref(), Some("max"));
    }

    #[test]
    fn paths_are_added_one_after_the_other_and_none_is_left_out() {
        let mut form = form();
        form.open_as(Kind::Mission);
        form.ticked = vec![false, false];
        form.ask_path();
        assert_eq!(form.key(KeyCode::Enter), FormKey::AddPath, "nothing yet");
        text(&mut form, "/code/one");
        assert_eq!(form.key(KeyCode::Enter), FormKey::AddPath);
        form.add_repository(Repo::at(Path::new("/code/one")));
        // The cursor waits for the next one: no key in between.
        assert_eq!(form.current(), Field::Path);
        text(&mut form, "/code/two");
        // From another field too, what was typed is added, not dropped.
        form.key(KeyCode::BackTab);
        assert_eq!(form.key(KeyCode::Enter), FormKey::AddPath);
        form.add_repository(Repo::at(Path::new("/code/two")));
        assert_eq!(form.key(KeyCode::Enter), FormKey::Launch);
        let names: Vec<_> = form.request().repos.into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["one", "two"]);
    }

    #[test]
    fn the_workers_of_a_lead_are_its_choice_unless_named() {
        let mut form = form();
        form.open_as(Kind::Lead);
        assert_eq!(form.request().worker_model, None);
        assert_eq!(form.request().worker_effort, None);
        // The last two fields: their model, their effort.
        keys(
            &mut form,
            &[KeyCode::Up, KeyCode::Right, KeyCode::Up, KeyCode::Right],
        );
        let request = form.request();
        assert_eq!(request.worker_model.as_deref(), Some("sonnet"));
        assert_eq!(request.worker_effort.as_deref(), Some("medium"));
    }

    #[test]
    fn questions_first_is_off_until_the_person_ticks_it() {
        let mut form = form();
        assert!(!form.request().questions_first);
        go_to(&mut form, Field::Questions);
        keys(&mut form, &[KeyCode::Char(' ')]);
        assert!(form.request().questions_first);
        keys(&mut form, &[KeyCode::Right]);
        assert!(!form.request().questions_first);
        // A lead has no such field, and asks nothing first.
        form.questions = true;
        form.open_as(Kind::Lead);
        assert!(!form.fields().contains(&Field::Questions));
        assert!(!form.request().questions_first);
    }

    #[test]
    fn escape_cancels_and_enter_launches() {
        let mut form = form();
        assert_eq!(form.key(KeyCode::Enter), FormKey::Launch);
        assert_eq!(form.key(KeyCode::Esc), FormKey::Cancel);
    }

    #[test]
    fn tab_takes_the_name_offered_after_a_refusal_and_any_other_key_drops_it() {
        let mut form = form();
        form.name = "cart".into();
        let taken = || Taken {
            why: "worker cart already runs in api".into(),
            instead: "cart-2".into(),
        };
        form.refuse_name(taken());
        assert!(form.refused.as_deref().unwrap().contains("Tab uses cart-2"));
        assert_eq!(form.key(KeyCode::Tab), FormKey::Filling);
        assert_eq!(form.name, "cart-2");
        assert_eq!(form.refused, None);
        // Not Tab: the offer is gone and Tab moves on as usual.
        form.refuse_name(taken());
        form.key(KeyCode::Left);
        let field = form.field;
        form.key(KeyCode::Tab);
        assert_eq!(form.name, "cart-2");
        assert_ne!(form.field, field);
    }
}
