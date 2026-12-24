//! The dialog of `space a w`: its fields and what the keys do to them. The only IO
//! is listing the directories that complete a typed path.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::KeyCode;

use super::paths::{self, Suggestion};
use super::{EFFORTS, ITS_CHOICE, Kind, LEAD_EFFORTS, LEAD_MODELS, MODELS, Repo, Request, Taken};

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
    Kind,
    Repository,
    /// The typed path, when the repository is "a path".
    Path,
    /// Whether the typed repository is listed for next time.
    Remember,
    Name,
    Task,
    Under,
    Repositories,
    Model,
    Effort,
    WorkerModel,
    WorkerEffort,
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
    /// Repositories of a mission added by their path in this dialog.
    pub(crate) added: Vec<PathBuf>,
    pub(crate) home: PathBuf,
    pub(crate) name: String,
    pub(crate) task: String,
    pub(crate) parents: Parents,
    /// 0 is nobody.
    pub(crate) under: usize,
    pub(crate) model: usize,
    pub(crate) effort: usize,
    pub(crate) worker_model: usize,
    pub(crate) worker_effort: usize,
    /// Why the last Enter was refused.
    pub(crate) refused: Option<String>,
    /// A free name offered after a refusal for a name in use: Tab takes it.
    pub(crate) offered: Option<String>,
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
    ) -> Self {
        let at = repo.and_then(|name| repos.iter().position(|r| r.name == name));
        // With no repository listed, a path is the only choice.
        let chosen = at.or_else(|| repos.is_empty().then_some(0));
        Self {
            ticked: (0..repos.len()).map(|i| at == Some(i)).collect(),
            repo: chosen,
            tick: at.unwrap_or(0),
            repos,
            parents,
            // On the name; on what is missing when the repository is.
            field: match at {
                Some(_) => 2,
                None if chosen.is_some() => 2,
                None => 1,
            },
            directory: volee_config::with_tilde(here, home),
            remember: true,
            home: home.to_owned(),
            ..Self::default()
        }
    }

    /// Chooses the kind and puts the cursor on what is missing: the repository
    /// (or its path) of a worker that has none, else the name.
    pub(crate) fn open_as(&mut self, kind: Kind) {
        self.kind = kind;
        let want = match kind {
            Kind::Worker if self.choice().is_none() => Field::Repository,
            Kind::Worker if self.by_path() => Field::Path,
            _ => Field::Name,
        };
        self.field = self.fields().iter().position(|f| *f == want).unwrap_or(0);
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
                Field::Kind,
                Field::Repository,
                Field::Name,
                Field::Task,
                Field::Under,
                Field::Model,
                Field::Effort,
            ],
            Kind::Mission => vec![
                Field::Kind,
                Field::Name,
                Field::Task,
                Field::Under,
                Field::Repositories,
                Field::Model,
                Field::Effort,
                Field::WorkerModel,
                Field::WorkerEffort,
            ],
            Kind::Lead => vec![
                Field::Kind,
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
            &MODELS
        }
    }

    /// And the efforts.
    pub(crate) fn worker_efforts(&self) -> &'static [&'static str] {
        if self.kind == Kind::Lead {
            &LEAD_EFFORTS
        } else {
            &EFFORTS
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
            Field::Kind => {
                const KINDS: [Kind; 3] = [Kind::Worker, Kind::Mission, Kind::Lead];
                let at = KINDS.iter().position(|k| *k == self.kind).unwrap_or(0);
                self.kind = KINDS[turn(at, by, KINDS.len())];
                self.field = 0;
                self.under = 0;
                // Their first choice is not the same for a lead.
                self.worker_model = 0;
                self.worker_effort = 0;
            }
            Field::Repository => {
                let count = self.repos.len() + 1;
                self.repo = Some(match self.choice() {
                    Some(at) => turn(at, by, count),
                    None if by > 0 => 0,
                    None => count - 1,
                });
            }
            Field::Repositories => self.tick = turn(self.tick, by, self.repos.len() + 1),
            Field::Under => self.under = turn(self.under, by, self.unders().len() + 1),
            Field::Model => self.model = turn(self.model, by, MODELS.len()),
            Field::Effort => self.effort = turn(self.effort, by, EFFORTS.len()),
            Field::WorkerModel => {
                self.worker_model = turn(self.worker_model, by, self.worker_models().len());
            }
            Field::WorkerEffort => {
                self.worker_effort = turn(self.worker_effort, by, self.worker_efforts().len());
            }
            Field::Name | Field::Task | Field::Path | Field::Remember => {}
        }
    }

    /// A key press.
    pub fn key(&mut self, key: KeyCode) -> FormKey {
        self.refused = None;
        if let Some(offered) = self.offered.take()
            && key == KeyCode::Tab
        {
            self.name = offered;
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
            KeyCode::Enter => return FormKey::Launch,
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
            KeyCode::Char(c) => match on {
                Field::Name => self.name.push(if c == ' ' { '-' } else { c }),
                Field::Task => self.task.push(c),
                Field::Path => {
                    self.typed_mut().push(c);
                    self.list();
                }
                _ => {}
            },
            KeyCode::Backspace => match on {
                Field::Name => {
                    self.name.pop();
                }
                Field::Task => {
                    self.task.pop();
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
            let value = list[at];
            (value != "default" && value != ITS_CHOICE).then(|| value.to_owned())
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
            model: chosen(&MODELS, self.model),
            effort: chosen(&EFFORTS, self.effort),
            worker_model: coordinates
                .then(|| chosen(self.worker_models(), self.worker_model))
                .flatten(),
            worker_effort: coordinates
                .then(|| chosen(self.worker_efforts(), self.worker_effort))
                .flatten(),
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

    #[test]
    fn a_worker_is_typed_field_by_field() {
        let mut form = form();
        // Opens on the name.
        text(&mut form, "cart view");
        keys(&mut form, &[KeyCode::Tab]);
        text(&mut form, "Show the cart");
        keys(
            &mut form,
            &[KeyCode::Tab, KeyCode::Right, KeyCode::Tab, KeyCode::Right],
        );
        let request = form.request();
        assert_eq!(request.kind, Kind::Worker);
        assert_eq!(request.name, "cart-view");
        assert_eq!(request.task, "Show the cart");
        assert_eq!(request.repos[0].name, "web");
        assert_eq!(request.mission.as_deref(), Some("refunds"));
        assert_eq!(request.parent.as_deref(), Some("s-mission"));
        assert_eq!(request.model.as_deref(), Some("opus"));
        assert_eq!(request.effort.as_deref(), Some("medium"));
        assert_eq!(request.worker_model, None);
    }

    #[test]
    fn a_mission_takes_the_ticked_repositories_and_a_lead_as_parent() {
        let mut form = form();
        keys(&mut form, &[KeyCode::Up, KeyCode::Up, KeyCode::Right]);
        assert_eq!(form.kind, Kind::Mission);
        keys(
            &mut form,
            &[
                KeyCode::Tab,
                KeyCode::Tab,
                KeyCode::Tab,
                KeyCode::Right,
                KeyCode::Tab,
            ],
        );
        assert_eq!(form.current(), Field::Repositories);
        keys(&mut form, &[KeyCode::Left, KeyCode::Char(' ')]);
        let request = form.request();
        let names: Vec<_> = request.repos.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["api", "web"]);
        assert_eq!(request.parent.as_deref(), Some("s-lead"));
        assert_eq!(request.mission, None);
        assert_eq!(request.worker_model.as_deref(), Some("sonnet"));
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
        keys(&mut form, &[KeyCode::Up, KeyCode::Up, KeyCode::Left]);
        assert_eq!(form.kind, Kind::Lead);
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
