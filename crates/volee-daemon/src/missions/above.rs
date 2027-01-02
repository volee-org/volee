//! An agent that names effort `max`, or the strongest model for work the table calls
//! ordinary or light, makes the person choose before anything starts (ADR 0094, point
//! 1). Judged here, on the words of the work and the settings as they are now, and
//! never on what a client says it chose. What waits is kept with the launches that
//! wait for their subject ([`super::pending`]), and a launch that waits for both is
//! one question at a time, the subject first.

use std::path::{Path, PathBuf};

use volee_core::choice::{Choice, choose, is_the_most};
use volee_core::practice::{self as rule, Part, Place as Where, Project, Verdict, Why};
use volee_core::price;
use volee_git::{Git as _, GitCli};
use volee_proto::above::{Above, Agreed, Door, Pick, What};
use volee_proto::paths::command_name;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::{More, Opened, Waiting};
use volee_proto::ui::Place;
use volee_proto::work::Asker;

use super::acts::{Did, Here, leads};
use super::pending::{self, Kept, kept};
use super::subject::{Ask, Gate, Opens, Stopped};
use super::{effort_of, record_of};
use crate::delegation::Caller;
use crate::grow::place::Projects;
use crate::practice::Table;

/// What was named for a piece of work.
pub(super) type Named = (Option<String>, Option<String>);

/// What the rule says of what was named.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ruling {
    /// It is within the table, or agreed to.
    Goes,
    /// It is above, and the person said "never" here: why it is said all the same.
    Passes(String),
    /// The model of the table is used instead, and it is said.
    Uses(String),
    /// The person chooses.
    Asks(Box<Above>),
}

/// The projects of `dirs`. One that volee does not know is never taken for everything.
/// With `git`, a worktree is known by its main checkout.
pub(crate) fn projects(table: &Table, dirs: &[PathBuf], git: bool) -> Projects {
    let listed = |dir: &Path| {
        let mut repos = table.repos.iter();
        repos.find(|(_, root)| root == dir).map(|(name, _)| name)
    };
    let name = |dir: &PathBuf| {
        listed(dir).cloned().or_else(|| {
            let info = git.then(|| GitCli::new().repo_info(dir).ok().flatten())??;
            listed(&info.main_checkout).cloned()
        })
    };
    let found: Vec<Option<String>> = dirs.iter().map(name).collect();
    let sure = !found.is_empty() && found.iter().all(Option::is_some);
    let mut names: Vec<String> = found.into_iter().flatten().collect();
    names.sort_unstable();
    names.dedup();
    Projects { names, sure }
}

/// Judges `named` for work the table answers `choice` to.
fn rules(
    table: &Table,
    place: &Where<'_>,
    choice: Choice,
    (model, effort): (Option<&str>, Option<&str>),
    agreed: Agreed,
) -> Ruling {
    let models = &table.models;
    let of_table = models.of(choice.tier);
    let above = |what| {
        let model = model.unwrap_or(of_table);
        Box::new(Above {
            what,
            model: model.to_owned(),
            table: of_table.to_owned(),
            line: choice.line(models),
            price: price::said(model),
            used: None,
        })
    };
    if effort.is_some_and(is_the_most) && !agreed.max {
        return Ruling::Asks(above(What::Effort));
    }
    let Some(model) = model.filter(|model| choice.is_below(models, model)) else {
        return Ruling::Goes;
    };
    if agreed.model {
        return Ruling::Goes;
    }
    // Where nobody chose, or nothing can be read, it is a question.
    let practice = rule::find(rule::MODEL_BY_TASK);
    let stance = practice.map(|practice| table.said.stance(practice, Part::Act, place));
    let line = choice.line(models);
    match stance.map(|stance| (stance.verdict, stance.why)) {
        Some((Verdict::Do, _)) => Ruling::Uses(format!(
            "{of_table}, and not {model} as named: volee looks after the model here. By its words: \
             {line}"
        )),
        Some((Verdict::Nothing, Why::Says(_))) => {
            Ruling::Passes(format!("{model}, as named. By its words: {line}"))
        }
        _ => Ruling::Asks(above(What::Model)),
    }
}

/// What the table answers for the words of a worker; of who hands out work, that it
/// coordinates.
fn choice_of(kind: Place, words: &str, from_outside: bool) -> Choice {
    match kind {
        Place::Mission | Place::Lead => Choice::COORDINATES,
        _ if from_outside => choose(words).without_the_most(),
        _ => choose(words),
    }
}

/// Writes in `row` what the person answers to what it asks now.
pub(super) fn picked(row: &mut Waiting, pick: Option<Pick>) -> Result<(), String> {
    let (above, pick) = match (row.above.take(), pick) {
        (None, None) => return Ok(()),
        (None, Some(_)) => {
            return Err(
                "it waits to know whether it is another subject: say that first".to_owned(),
            );
        }
        (Some(above), None) => {
            return Err(format!(
                "its subject is settled. It waits for another answer now: {}",
                above.asks()
            ));
        }
        (Some(above), Some(pick)) => (above, pick),
    };
    match (above.what, pick) {
        (What::Effort, Pick::Table) => row.more.effort = Some("high".to_owned()),
        (What::Effort, Pick::Named) => row.agreed.max = true,
        (What::Effort, Pick::Always) => {
            return Err("max is asked each time: say max, high or drop".to_owned());
        }
        (What::Model, Pick::Table) => row.more.model = None,
        (What::Model, Pick::Named) => row.agreed.model = true,
        (What::Model, Pick::Always) => (row.agreed.model, row.agreed.always) = (true, true),
    }
    Ok(())
}

/// Refuses who is neither the person nor an agent: nobody could be told the answer.
fn known(caller: &Caller, above: &Above) -> Result<(), String> {
    let Caller::Unknown(doubt) = caller else {
        return Ok(());
    };
    Err(format!(
        "refused: {} Only the person chooses that, and volee cannot tell who asks: {doubt}. By its \
         words: {}",
        above.asks(),
        above.line
    ))
}

/// What is said to who waits, and how.
fn told(id: u32, above: &Above, by: &Asker) -> String {
    let program = command_name();
    let asks = above.asks();
    if by.is_person() {
        return format!(
            "not launched yet: one more thing to choose, {asks} `{program} mission choose {id}` \
             shows it with the answers"
        );
    }
    let within = match above.what {
        What::Effort => "with high effort or less",
        What::Model => "without naming a model",
    };
    format!(
        "not started yet: the person is asked (request {id}): {asks} {}. Nothing starts before \
         they answer, and volee tells you what they say: do not wait for it. Asked again \
         {within}, it starts at once",
        above.price
    )
}

/// Keeps `row` for the person, in the place of the request it is when it has a number.
fn waits(
    here: &Here<'_>,
    memory: &mut Kept,
    mut row: Waiting,
) -> Result<(u32, String, Option<String>), String> {
    if let Some(above) = row
        .above
        .as_mut()
        .filter(|above| above.what == What::Effort)
    {
        let used = |store: &volee_store::Store| Ok(crate::usage::at_max(store));
        above.used = here.store.with(used).ok().flatten();
    }
    let above = row.above.clone().unwrap_or_default();
    let name = row.record.name.clone();
    let (id, is_new) = if row.id == 0 {
        pending::once(memory, row)
    } else {
        let id = row.id;
        if let Some(known) = memory.waiting.iter_mut().find(|one| one.id == id) {
            *known = row;
        }
        (id, true)
    };
    memory.write(here.store)?;
    let noted = is_new.then(|| format!("{name}: waits for the person: {}", above.asks()));
    Ok((id, told(id, &above, &here.by), noted))
}

/// Judges `record`, a launch that is not written yet, once its subject is settled
/// (`opens`). The model of the table is written on it where volee looks after that.
pub(super) fn gate(
    here: &Here<'_>,
    projects: &Projects,
    record: &mut LaunchRecord,
    ask: Option<&Ask>,
    mut opens: Opens,
) -> Result<Gate, String> {
    let mut memory = kept(here.store, here.now)?;
    let row = match (opens.yes.take(), ask.and_then(|ask| ask.yes)) {
        (Some(row), _) => Some(*row),
        (None, Some(id)) => Some(pending::asked_as(here, &memory, record, id)?),
        (None, None) => None,
    };
    let mut row = match row {
        Some(mut row) => {
            picked(&mut row, ask.and_then(|ask| ask.pick))?;
            Some(row)
        }
        None => None,
    };
    let models = &here.table.models;
    let by = row.as_ref().map_or(&here.by, |row| &row.by);
    if *here.caller == Caller::Person && by.is_person() {
        // What they name for the workers of a coordinator, it names after them.
        let workers = ask.and_then(|ask| ask.more.worker_model.as_deref());
        opens.always = workers.is_some_and(|model| models.is_strongest(model));
        opens.yes = row.map(Box::new);
        return Ok(Gate::Opens(opens));
    }
    let into = (record.mission.as_deref())
        .filter(|_| record.kind == Place::Worker)
        .and_then(|name| record_of(here.launches, name));
    // What an action names was settled when it was asked.
    let action = into.zip(record.action);
    let action = action.and_then(|(mission, id)| mission.actions.iter().find(|a| a.id == id));
    let named: Named = match &row {
        Some(row) => (row.more.model.clone(), row.more.effort.clone()),
        None => (record.model.clone(), effort_of(record).map(str::to_owned)),
    };
    let mut agreed = row.as_ref().map(|row| row.agreed).unwrap_or_default();
    if let Some(action) = action {
        let is = |one: &Option<String>, other: &Option<String>| one.is_some() && one == other;
        agreed.max |= is(&action.effort, &named.1);
        agreed.model |= is(&action.model, &named.0);
    }
    agreed.model |= into.is_some_and(|mission| memory.always.contains(&mission.id));
    let words = action.map(|action| action.words.as_ref().unwrap_or(&action.goal));
    let words = words.or(record.task.as_ref()).cloned().unwrap_or_default();
    let place = Where {
        project: projects.project(),
        mission: into.and_then(|mission| mission.mission.as_deref()),
    };
    let choice = choice_of(record.kind, &words, false);
    let named = (named.0.as_deref(), named.1.as_deref());
    match rules(here.table, &place, choice, named, agreed) {
        Ruling::Goes | Ruling::Passes(_) => {}
        Ruling::Uses(line) => {
            record.model = Some(models.of(choice.tier).to_owned());
            opens.model.clone_from(&record.model);
            opens.said.insert(0, format!("model      {line}"));
        }
        Ruling::Asks(above) => {
            known(here.caller, &above)?;
            let row = match row.take() {
                Some(row) => Waiting {
                    above: Some(*above),
                    ..row
                },
                None => Waiting {
                    record: record.clone(),
                    more: more_of(record, ask),
                    by: here.by.clone(),
                    at: here.now,
                    above: Some(*above),
                    ..Waiting::default()
                },
            };
            let (id, message, noted) = waits(here, &mut memory, row)?;
            return Ok(Gate::Stops(Box::new(Stopped {
                opened: Opened::Waits { id, message },
                noted: noted.and_then(|noted| {
                    let (name, rest) = noted.split_once(": ")?;
                    Some((name.to_owned(), rest.to_owned()))
                }),
            })));
        }
    }
    if let Some(row) = row {
        opens.always = row.agreed.always;
        opens.yes = Some(Box::new(row));
    } else {
        memory.within(&here.by, record, &Door::Launch, here.store)?;
    }
    Ok(Gate::Opens(opens))
}

/// What the client says beside the record; of one that says nothing, what its record
/// names.
fn more_of(record: &LaunchRecord, ask: Option<&Ask>) -> More {
    ask.map_or_else(
        || More {
            model: record.model.clone(),
            effort: effort_of(record).map(str::to_owned),
            ..More::default()
        },
        |ask| ask.more.clone(),
    )
}

/// What becomes of something asked with a model and an effort.
pub(super) enum Settled {
    /// It is done with these, and what is said of it.
    Goes(Named, Option<String>),
    /// It waits for the person: nothing is done.
    Waits(Box<Did>),
}

/// Something an agent asks that is no launch: `words`, in the open mission `into`, or
/// in the repository `cwd` for its next version.
pub(super) struct Work<'a> {
    pub(super) into: Option<&'a LaunchRecord>,
    pub(super) cwd: &'a Path,
    pub(super) words: &'a str,
    pub(super) named: Named,
    pub(super) door: Door,
}

impl<'a> Work<'a> {
    /// `words`, asked in the open mission `into`.
    pub(super) fn of(into: &'a LaunchRecord, words: &'a str, named: Named, door: Door) -> Self {
        Self {
            into: Some(into),
            cwd: &into.cwd,
            words,
            named,
            door,
        }
    }
}

/// Judges what is asked beside a launch: in a mission, or for the next version.
pub(super) fn settles(here: &Here<'_>, work: Work<'_>) -> Result<Settled, String> {
    let Work {
        into,
        cwd,
        words,
        named,
        door,
    } = work;
    if here.by.is_person() && !matches!(here.caller, Caller::Unknown(_)) {
        return Ok(Settled::Goes(named, None));
    }
    let mut memory = kept(here.store, here.now)?;
    let mut agreed = here.row.map(|row| row.agreed).unwrap_or_default();
    agreed.model |= into.is_some_and(|mission| memory.always.contains(&mission.id));
    let trees = into
        .iter()
        .flat_map(|mission| mission.trees.iter().flatten());
    let mut dirs: Vec<PathBuf> = trees.map(|tree| tree.repo.clone()).collect();
    if dirs.is_empty() {
        dirs.push(cwd.to_owned());
    }
    let projects = projects(here.table, &dirs, false);
    let name = into.and_then(|mission| mission.mission.as_deref());
    let place = Where {
        project: projects.project(),
        mission: name,
    };
    let choice = choice_of(Place::Worker, words, !leads(here.snapshot, &here.by));
    let names = (named.0.as_deref(), named.1.as_deref());
    let record = LaunchRecord {
        kind: Place::Worker,
        name: name.map_or_else(|| folder(cwd), str::to_owned),
        mission: name.map(str::to_owned),
        task: Some(words.to_owned()),
        parent: here.by.session.clone(),
        cwd: cwd.to_owned(),
        ..LaunchRecord::default()
    };
    let ruling = rules(here.table, &place, choice, names, agreed);
    if here.row.is_none() && !matches!(ruling, Ruling::Asks(_)) {
        memory.within(&here.by, &record, &door, here.store)?;
    }
    Ok(match ruling {
        Ruling::Uses(line) => Settled::Goes((None, named.1), Some(line)),
        Ruling::Passes(line) => Settled::Goes(named, Some(line)),
        Ruling::Goes => Settled::Goes(named, None),
        Ruling::Asks(above) => {
            known(here.caller, &above)?;
            let new = Waiting {
                record,
                more: More {
                    model: named.0,
                    effort: named.1,
                    ..More::default()
                },
                by: here.by.clone(),
                at: here.now,
                ..Waiting::default()
            };
            let row = Waiting {
                above: Some(*above),
                door,
                ..here.row.cloned().unwrap_or(new)
            };
            let (_, message, noted) = waits(here, &mut memory, row)?;
            let mut did = Did::refused(message);
            did.answer.ok = true;
            (did.noted, did.waits) = (noted, true);
            Settled::Waits(Box::new(did))
        }
    })
}

/// How a repository is called when it has no mission yet.
fn folder(cwd: &Path) -> String {
    let name = cwd.file_name().map(|name| name.to_string_lossy());
    name.map_or_else(|| cwd.display().to_string(), std::borrow::Cow::into_owned)
}

/// Why the person says whether `wanted`, which a lead asks of a running agent, is
/// given: the card of ADR 0067 asks them, and no second question does. `Err`: the
/// table is used, and nothing is to change.
pub(crate) fn of_running(
    table: &Table,
    launches: &[LaunchRecord],
    record: Option<&LaunchRecord>,
    project: Option<&str>,
    wanted: (Option<&str>, Option<&str>),
) -> Result<Option<String>, String> {
    let its = |l: &&LaunchRecord| record.is_some_and(|record| l.mission == record.mission);
    let missions = launches.iter().filter(its);
    let doing = missions.flat_map(|l| &l.actions).filter(|action| {
        action.state == volee_proto::work::Step::Doing
            && record.is_some_and(|record| action.agent.as_ref() == Some(&record.id))
    });
    let doing = doing.max_by_key(|action| action.started_at);
    let words = doing.map(|action| action.words.as_ref().unwrap_or(&action.goal));
    let words = words.or_else(|| record?.task.as_ref());
    let kind = record.map_or(Place::Worker, |record| record.kind);
    let choice = choice_of(kind, words.map_or("", String::as_str), false);
    let place = Where {
        project: Project::of(project),
        mission: record.and_then(|record| record.mission.as_deref()),
    };
    match rules(table, &place, choice, wanted, Agreed::default()) {
        Ruling::Goes | Ruling::Passes(_) => Ok(None),
        Ruling::Uses(line) => Err(format!("nothing changes: {line}")),
        Ruling::Asks(above) => Ok(Some(format!(
            "a lead names more than the table, and only the person chooses it: {} {}",
            above.asks(),
            above.price
        ))),
    }
}

/// Whether an agent may start a coordinator above an open mission with what it names.
/// Above the table, it is refused with the way on: the person starts it so.
pub(crate) fn of_coordinator(
    table: &Table,
    projects: &Projects,
    mission: &str,
    named: (Option<&str>, Option<&str>),
) -> Result<(), String> {
    let place = Where {
        project: projects.project(),
        mission: Some(mission),
    };
    match rules(table, &place, Choice::COORDINATES, named, Agreed::default()) {
        Ruling::Goes | Ruling::Passes(_) => Ok(()),
        Ruling::Uses(line) => Err(format!(
            "nothing was started: {line}. Ask it again without naming a model"
        )),
        Ruling::Asks(above) => Err(format!(
            "nothing was started: {} Only the person chooses that, with `{} mission coordinate \
             {mission}` in a terminal of theirs. By its words: {}",
            above.asks(),
            command_name(),
            above.line
        )),
    }
}

#[cfg(test)]
mod tests {
    use volee_core::choice::Models;
    use volee_core::practice::Position;
    use volee_proto::work::{Action, Step};

    use super::*;

    /// The settings of somebody who works with the three levels, and says `position`
    /// for everything.
    fn table(position: Option<Position>) -> Table {
        let said = position.map(|position| rule::Entry {
            scope: rule::Scope::All,
            practice: None,
            position,
            source: rule::Source::Chosen,
            config: None,
        });
        Table {
            models: Models {
                hard: "fable".to_owned(),
                best: "opus".to_owned(),
                reads: "sonnet".to_owned(),
                light: "haiku".to_owned(),
            },
            said: rule::Said {
                entries: said.into_iter().collect(),
                known: rule::KNOWN,
                ..rule::Said::default()
            },
            repos: Vec::new(),
        }
    }

    /// An agent launched for ordinary work, whose action says something else.
    fn launched(action: Option<&str>) -> Vec<LaunchRecord> {
        let mission = Some("cart".to_owned());
        let doing = action.map(|words| Action {
            goal: words.to_owned(),
            state: Step::Doing,
            agent: Some("l-1".to_owned()),
            ..Action::default()
        });
        vec![LaunchRecord {
            id: "l-1".to_owned(),
            kind: Place::Worker,
            mission,
            task: Some("Fix the total".to_owned()),
            actions: doing.into_iter().collect(),
            ..LaunchRecord::default()
        }]
    }

    fn running(
        position: Option<Position>,
        action: Option<&str>,
        wanted: (Option<&str>, Option<&str>),
    ) -> Result<Option<String>, String> {
        let all = launched(action);
        of_running(&table(position), &all, all.first(), Some("shop"), wanted)
    }

    #[test]
    fn a_lead_that_changes_an_agent_above_the_table_brings_the_card_it_has_already() {
        let fable = (Some("fable"), None);
        for position in [None, Some(Position::Propose)] {
            let why = running(position, None, fable).unwrap().unwrap();
            assert!(why.contains("fable for this, and not opus?"), "{why}");
        }
        assert_eq!(running(Some(Position::Never), None, fable), Ok(None));
        let why = running(Some(Position::LookAfter), None, fable).unwrap_err();
        assert!(why.starts_with("nothing changes: opus"), "{why}");
        for position in Position::ALL {
            let most = running(Some(position), None, (None, Some("max")));
            assert!(most.unwrap().unwrap().contains("effort max on opus?"));
            assert_eq!(
                running(Some(position), None, (None, Some("high"))),
                Ok(None)
            );
        }
        // It is judged on what the agent does now.
        let hard = Some("Find the risky race of the stock");
        assert_eq!(running(Some(Position::Propose), hard, fable), Ok(None));
    }

    #[test]
    fn an_agent_starts_no_coordinator_above_the_table() {
        let projects = Projects {
            names: vec!["shop".to_owned()],
            sure: true,
        };
        let may = |position, named| of_coordinator(&table(position), &projects, "cart", named);
        let why = may(None, (Some("fable"), None)).unwrap_err();
        assert!(why.contains("mission coordinate cart"), "{why}");
        assert!(may(Some(Position::LookAfter), (Some("fable"), None)).is_err());
        assert_eq!(may(Some(Position::Never), (Some("fable"), None)), Ok(()));
        assert!(may(Some(Position::Never), (None, Some("max"))).is_err());
        assert_eq!(may(None, (Some("opus"), Some("high"))), Ok(()));
    }
}
