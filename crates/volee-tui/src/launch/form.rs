//! The dialog of `+`: its fields and what the keys do to them. No IO.

use ratatui::crossterm::event::KeyCode;

use super::{EFFORTS, ITS_CHOICE, Kind, LEAD_EFFORTS, LEAD_MODELS, MODELS, Repo, Request};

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
}

/// The state of the dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    pub(crate) kind: Kind,
    pub(crate) field: usize,
    pub(crate) repos: Vec<Repo>,
    /// The repository of a worker or a lead.
    pub(crate) repo: usize,
    /// The ticked repositories of a mission.
    pub(crate) ticked: Vec<bool>,
    /// The tick the arrows are on.
    pub(crate) tick: usize,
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
    /// An empty dialog. `repo` is the repository to start on.
    pub fn new(repos: Vec<Repo>, parents: Parents, repo: Option<&str>) -> Self {
        let at = repo
            .and_then(|name| repos.iter().position(|r| r.name == name))
            .unwrap_or(0);
        Self {
            ticked: repos.iter().enumerate().map(|(i, _)| i == at).collect(),
            repo: at,
            tick: at,
            repos,
            parents,
            field: 2,
            ..Self::default()
        }
    }

    /// The fields of the chosen kind, in order.
    pub(crate) fn fields(&self) -> Vec<Field> {
        match self.kind {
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
        }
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
            Field::Repository => self.repo = turn(self.repo, by, self.repos.len()),
            Field::Repositories => self.tick = turn(self.tick, by, self.repos.len()),
            Field::Under => self.under = turn(self.under, by, self.unders().len() + 1),
            Field::Model => self.model = turn(self.model, by, MODELS.len()),
            Field::Effort => self.effort = turn(self.effort, by, EFFORTS.len()),
            Field::WorkerModel => {
                self.worker_model = turn(self.worker_model, by, self.worker_models().len());
            }
            Field::WorkerEffort => {
                self.worker_effort = turn(self.worker_effort, by, self.worker_efforts().len());
            }
            Field::Name | Field::Task => {}
        }
    }

    /// A key press.
    pub fn key(&mut self, key: KeyCode) -> FormKey {
        self.refused = None;
        let fields = self.fields().len();
        match key {
            KeyCode::Esc => return FormKey::Cancel,
            KeyCode::Enter => return FormKey::Launch,
            KeyCode::Tab | KeyCode::Down => self.field = turn(self.field, 1, fields),
            KeyCode::BackTab | KeyCode::Up => self.field = turn(self.field, -1, fields),
            KeyCode::Left => self.change(-1),
            KeyCode::Right => self.change(1),
            KeyCode::Char(' ') if self.current() == Field::Repositories => {
                if let Some(ticked) = self.ticked.get_mut(self.tick) {
                    *ticked = !*ticked;
                }
            }
            KeyCode::Char(c) => match self.current() {
                Field::Name => self.name.push(if c == ' ' { '-' } else { c }),
                Field::Task => self.task.push(c),
                _ => {}
            },
            KeyCode::Backspace => match self.current() {
                Field::Name => {
                    self.name.pop();
                }
                Field::Task => {
                    self.task.pop();
                }
                _ => {}
            },
            _ => {}
        }
        FormKey::Filling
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
                .map(|(mission, _, id)| (mission.clone(), id.clone()))
        });
        let repos = if self.kind == Kind::Mission {
            self.repos
                .iter()
                .zip(&self.ticked)
                .filter(|(_, ticked)| **ticked)
                .map(|(repo, _)| repo.clone())
                .collect()
        } else {
            self.repos.get(self.repo).cloned().into_iter().collect()
        };
        let coordinates = self.kind != Kind::Worker;
        Request {
            kind: self.kind,
            name: self.name.clone(),
            task: self.task.clone(),
            repos,
            mission: under.as_ref().and_then(|(mission, _)| mission.clone()),
            parent: under.map(|(_, id)| id),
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Form {
        let repos = ["/code/api", "/code/web"]
            .map(|path| Repo::at(std::path::Path::new(path)))
            .to_vec();
        let parents = Parents {
            missions: vec![("refunds".into(), "s-mission".into())],
            leads: vec![("boss".into(), "s-lead".into())],
        };
        Form::new(repos, parents, Some("web"))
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
}
