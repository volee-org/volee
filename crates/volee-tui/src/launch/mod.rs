//! Launching a worker, a mission or a lead, and proposing a command.
//!
//! The client does this, never the daemon (ADR 0015): in a new tab of the
//! multiplexer it sits in, else as a Claude Code background session. A
//! [`Plan`] is the whole launch as values (program words, directory,
//! environment, record), so that the person sees it before it runs and a
//! test can read it. [`launch()`] performs it.

mod action;
pub mod advice;
mod briefs;
mod form;
pub mod grow;
mod lead;
mod opening;
pub mod own;
pub(crate) mod paths;
pub mod prepare;
mod run;
mod seat;
mod setup;
mod subject;
mod together;
mod view;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::again;
use volee_mux::Vars;
use volee_proto::records::{LAUNCH_VARIABLE, LaunchRecord};
use volee_proto::ui::Place;

pub use action::for_action;
pub(crate) use action::take;
pub use form::{Form, FormKey, Parents};
pub use opening::{open_beside, start};
pub use run::{Done, launch, new_session_id, propose};
pub(crate) use run::{SETTLE, about_a_session, background, with_own_settings};
use seat::{action_words, seat_words};
pub use setup::{Exit, SETUP_MODEL, SETUP_NAME, SetupSession, inventory};
#[cfg(test)]
use together::SHARING;
pub(crate) use view::draw;

/// The models the dialog offers; the first is the default of a worker.
pub const MODELS: [&str; 4] = ["sonnet", "opus", "haiku", "default"];
/// The efforts the dialog offers.
pub const EFFORTS: [&str; 5] = ["medium", "low", "high", "max", "default"];
/// What the dialog offers for the workers of a lead: unless the person names
/// one, the lead chooses for each launch.
pub const LEAD_MODELS: [&str; 4] = [ITS_CHOICE, "sonnet", "opus", "haiku"];
/// And their effort.
pub const LEAD_EFFORTS: [&str; 4] = [ITS_CHOICE, "medium", "low", "high"];
/// The lead picks, launch by launch.
pub const ITS_CHOICE: &str = "its choice";

/// What a lead and a coordinator may not do: a worker does it.
pub(crate) const HANDS_OUT: &str = "--disallowedTools=Edit,Write,NotebookEdit";

/// What is launched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// One task in one repository, in its own worktree.
    #[default]
    Worker,
    /// An objective over several repositories, led by a coordinator.
    Mission,
    /// The agent that hands out the work.
    Lead,
}

impl Kind {
    /// The word for it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Worker => "worker",
            Self::Mission => "mission",
            Self::Lead => "lead",
        }
    }

    fn place(self) -> Place {
        match self {
            Self::Worker => Place::Worker,
            Self::Mission => Place::Mission,
            Self::Lead => Place::Lead,
        }
    }
}

/// A repository something can be launched in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Repo {
    /// Its short name.
    pub name: String,
    /// Its main checkout.
    pub path: PathBuf,
}

/// What the person, or a lead, asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// Worker, mission or lead.
    pub kind: Kind,
    /// The session's name, and a worker's worktree.
    pub name: String,
    /// The task, or the mission's objective.
    pub task: String,
    /// Where it works: one repository, several for a mission.
    pub repos: Vec<Repo>,
    /// Repositories typed by their path, to list for next time.
    pub remember: Vec<PathBuf>,
    /// The mission a worker is part of.
    pub mission: Option<String>,
    /// The session that asks.
    pub parent: Option<String>,
    /// Its name, for a worker's brief: whom it reports to.
    pub parent_name: Option<String>,
    /// `--model`, absent for Claude Code's default.
    pub model: Option<String>,
    /// `--effort`, absent for the default.
    pub effort: Option<String>,
    /// `--permission-mode`, absent for the default. The daemon refuses it from
    /// an agent (ADR 0067).
    pub permission_mode: Option<String>,
    /// Whether its lead answers for it, absent for what the person set for all.
    /// The daemon refuses it from an agent.
    pub lead_answers: Option<bool>,
    /// What a coordinator or a lead gives the workers it launches.
    pub worker_model: Option<String>,
    /// And their effort.
    pub worker_effort: Option<String>,
    /// The action of its mission a worker is started for (ADR 0061). Without
    /// one, its task is a new action.
    pub action: Option<u32>,
    /// The words the model and the effort are chosen from, when the task holds
    /// more than them.
    pub words: Option<String>,
    /// Whether they are of an agent that leads nothing.
    pub from_outside: bool,
    /// Questions first: it asks the person its questions before it works. Off
    /// unless asked, and never for a lead.
    pub questions_first: bool,
    /// It is the coordinator that joins the open mission of this name, whose
    /// first agent has that name too (ADR 0084): no name is asked of it here.
    pub joins: bool,
    /// Why it is another subject than an open mission (ADR 0093), when whoever
    /// launches says so: the person is asked then.
    pub because: Option<String>,
    /// The launch that waits which the person opens with this one.
    pub yes: Option<u32>,
    /// What they answer of its model or its effort (ADR 0094).
    pub pick: Option<volee_proto::above::Pick>,
    /// What the person says of its subject, in the dialog.
    pub subject: Option<volee_proto::subject::Said>,
    /// Whether volee chose the model, and the effort: [`choose`] says so.
    pub chosen: (bool, bool),
}

/// What launching needs from the program that was started.
#[derive(Clone, Debug, Default)]
pub struct Setup {
    /// This `volee`, as a path an agent can run.
    pub program: String,
    /// The `claude` program.
    pub claude: String,
    /// The hooks file given with `--settings`: a new worktree has not got
    /// the repository's local settings.
    pub settings: Option<PathBuf>,
    /// Where the instructions of a lead or a coordinator are written.
    pub briefs: PathBuf,
    /// The repositories of the configuration.
    pub repos: Vec<Repo>,
    /// The daemon's socket, for the records.
    pub socket: PathBuf,
    /// Where volee was started.
    pub here: PathBuf,
    /// The client's own variables.
    pub env: Vars,
    /// What already runs, so that a name is never used twice.
    pub busy: Busy,
    /// The model of each level of work, as the configuration names them.
    pub models: volee_core::choice::Models,
    /// The folder of the person's own instructions per role (ADR 0078); empty
    /// when there is none to read.
    pub instructions: PathBuf,
    /// Whether the agents get the status line that reads the limit of the subscription
    /// (`limit.read`, ADR 0094).
    pub reads_limit: bool,
}

/// What the words of `request` deserve; `None` for a lead, which is launched on
/// what the person set in Claude Code.
fn of_words(request: &Request) -> Option<volee_core::choice::Choice> {
    use volee_core::choice::{Choice, choose};
    Some(match request.kind {
        Kind::Lead => return None,
        Kind::Mission => Choice::COORDINATES,
        Kind::Worker => {
            let choice = choose(request.words.as_ref().unwrap_or(&request.task));
            if request.from_outside {
                choice.without_the_most()
            } else {
                choice
            }
        }
    })
}

/// The line of a launch that names a model or an effort the table would not have
/// chosen: what was named, what it means, and the choice of the table (ADR 0094,
/// point 1). `None` when it names none, or the same.
pub fn named(request: &Request, setup: &Setup) -> Option<String> {
    let (model, effort) = (request.model.as_deref(), request.effort.as_deref());
    let means = of_words(request)?.against(&setup.models, model, effort)?;
    let mut said: Vec<String> = model.map(str::to_owned).into_iter().collect();
    said.extend(effort.map(|effort| format!("{effort} effort")));
    Some(format!("{}, as named: {means}", said.join(", ")))
}

/// Gives `request` the model and the effort its words deserve, where it names
/// none (ADR 0061). Returns the one line that says the level, the model, the
/// effort and why, or what it means to name others; `None` for a lead.
pub fn choose(request: &mut Request, setup: &Setup) -> Option<String> {
    let choice = of_words(request)?;
    let named = named(request, setup);
    let model = setup.models.of(choice.tier).to_owned();
    let line = choice.line_with(
        request.model.as_ref().unwrap_or(&model),
        request.effort.as_deref().unwrap_or(choice.effort),
    );
    let mut line = named.unwrap_or(line);
    request.chosen = (request.model.is_none(), request.effort.is_none());
    if request.model.is_none() && falls_back(&model, &setup.models) {
        // Nothing says before a launch which models an account has.
        let _ = write!(
            line,
            " ({} if this account has no {model})",
            setup.models.best
        );
    }
    request.model.get_or_insert(model);
    request.effort.get_or_insert(choice.effort.to_owned());
    Some(line)
}

/// Whether `model`, chosen by volee, is the one of hard work alone: an account may
/// not have it, and Claude Code then goes on with the one of ordinary work.
fn falls_back(model: &str, models: &volee_core::choice::Models) -> bool {
    model == models.hard && models.hard != models.best
}

/// What runs now and cannot be started a second time: the live agents and
/// the open missions, as the daemon lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Busy {
    /// The live agents: role, name and where they work.
    pub agents: Vec<BusyAgent>,
    /// The names of the open missions, with the repositories each has a branch in.
    pub missions: Vec<(String, Vec<PathBuf>)>,
    /// Whether the person lets a lead answer for them now (ADR 0031), for the
    /// briefs.
    pub lead_answers: bool,
    /// The language the agents are told to write to the person in (ADR 0091):
    /// their choice, or a guess read somewhere. None when nothing says.
    pub language: Option<String>,
}

/// A live agent that holds a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusyAgent {
    /// Worker, mission coordinator or lead.
    pub place: Place,
    /// Its name.
    pub name: String,
    /// The repository it is in, when it is known.
    pub repo: Option<String>,
    /// Its working directory.
    pub cwd: PathBuf,
}

impl Busy {
    /// What `snapshot` says runs.
    pub fn of(snapshot: &volee_proto::ui::Snapshot) -> Self {
        Self {
            lead_answers: snapshot.lead_answers,
            language: (snapshot.language.as_ref())
                .and_then(|language| language.told())
                .map(str::to_owned),
            agents: snapshot
                .agents
                .iter()
                .filter(|agent| agent.alive)
                .filter_map(|agent| {
                    Some(BusyAgent {
                        place: agent.place,
                        name: agent.name.clone()?,
                        repo: agent.repo.clone(),
                        cwd: agent.cwd.clone(),
                    })
                })
                .collect(),
            missions: snapshot
                .missions
                .iter()
                .filter(|mission| mission.closed_on.is_none())
                .map(|mission| {
                    let repos = mission.trees.iter().map(|tree| tree.repo.clone());
                    (mission.name.clone(), repos.collect())
                })
                .collect(),
        }
    }
}

/// A name that is already used, why, and a free one to use instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    /// One sentence for the person.
    pub why: String,
    /// A free name.
    pub instead: String,
}

/// Whether `request` would use a name that is already in use: a worker whose
/// worktree, hence branch, is a live agent's or exists, a mission that is
/// already open, a lead with the name of a live one. Nothing is started
/// before this passes.
pub fn taken(request: &Request, setup: &Setup) -> Option<Taken> {
    // The coordinator that joins an open mission has its name on purpose.
    if request.joins {
        return None;
    }
    let name = request.name.as_str();
    let why = why_taken(request, setup, name)?;
    let instead = (2..100)
        .map(|n| format!("{name}-{n}"))
        .find(|candidate| {
            check_name(candidate).is_ok() && why_taken(request, setup, candidate).is_none()
        })
        .unwrap_or_else(|| format!("{name}-{}", std::process::id()));
    Some(Taken { why, instead })
}

fn why_taken(request: &Request, setup: &Setup, name: &str) -> Option<String> {
    let busy = &setup.busy;
    match request.kind {
        Kind::Worker => {
            let repo = request.repos.first()?;
            let there = |agent: &BusyAgent| {
                agent.repo.as_deref() == Some(repo.name.as_str())
                    || agent.cwd.starts_with(&repo.path)
            };
            if busy
                .agents
                .iter()
                .any(|a| a.place == Place::Worker && a.name == name && there(a))
            {
                return Some(format!(
                    "worker {name} already runs in {} (same worktree and branch)",
                    repo.name
                ));
            }
            if request.mission.is_none() {
                // It opens a mission of its own (ADR 0061).
                return no_room(request, busy, name);
            }
            let folder = repo.path.join(".claude/worktrees").join(name);
            // The first agent of a mission has its name, and works in its folder.
            let of_it = request.action.is_some() && request.mission.as_deref() == Some(name);
            (folder.exists() && !of_it)
                .then(|| format!("worktree {name} already exists in {}", repo.name))
        }
        Kind::Mission => no_room(request, busy, name),
        Kind::Lead => busy
            .agents
            .iter()
            .any(|a| a.place == Place::Lead && a.name == name)
            .then(|| format!("lead {name} is already running")),
    }
}

/// Why there is no room for a mission of this name.
fn no_room(request: &Request, busy: &Busy, name: &str) -> Option<String> {
    // That of a worker takes the name of its repository too, when a mission of
    // another one has this name.
    let here = |repos: &[PathBuf]| {
        request.kind != Kind::Worker || request.repos.iter().any(|r| repos.contains(&r.path))
    };
    let mut missions = busy.missions.iter();
    let open = missions.any(|(mission, repos)| mission == name && here(repos));
    open.then(|| format!("mission {name} is already open"))
        .or_else(|| {
            let mut repos = request.repos.iter();
            repos.find_map(|repo| branch_there(repo, name))
        })
}

/// Why `repo` has no room for the branch of a mission of this name (ADR 0050):
/// what a closed mission left is somebody's work, never taken over.
fn branch_there(repo: &Repo, mission: &str) -> Option<String> {
    use volee_git::Git as _;
    let branch = format!("mission/{mission}");
    let tip = volee_git::GitCli::new().branch_tip(&repo.path, &branch);
    if matches!(tip, Ok(Some(_))) {
        return Some(format!(
            "the branch {branch} already exists in {}",
            repo.name
        ));
    }
    let folder = repo.path.join(".claude/worktrees").join(mission);
    let there = folder.exists();
    there.then(|| format!("worktree {mission} already exists in {}", repo.name))
}

/// Where the new session runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// A new tab of the multiplexer volee runs in.
    Tab(&'static str),
    /// Claude Code's background: the session lives there, and volee opens it
    /// in a terminal of its own (ADR 0024).
    Background,
}

impl Where {
    /// Where `volee launch` starts a session, typed in the multiplexer
    /// `inside`: in a new tab there, and in Claude Code's background in no
    /// multiplexer. The interface always uses the background, and opens it.
    pub fn typed_in(inside: Option<&'static str>) -> Self {
        inside.map_or(Self::Background, Self::Tab)
    }
}

/// A launch, before anything happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Where.
    pub place: Where,
    /// The directory it starts in.
    pub cwd: PathBuf,
    /// The variables it gets, on top of the multiplexer's own.
    pub env: Vec<(String, String)>,
    /// `claude` and its arguments.
    pub argv: Vec<String>,
    /// The instructions file to write first, and its text.
    pub brief: Option<(PathBuf, String)>,
    /// The repository to fetch first.
    pub fetch: Option<PathBuf>,
    /// What volee remembers of it.
    pub record: LaunchRecord,
    /// What the daemon is told beside that when it opens a mission (ADR 0093).
    /// Its record is the one above.
    pub opens: volee_proto::subject::OpenParams,
}

impl Plan {
    /// The words of a new tab: the variables first, through `env`, so that
    /// every multiplexer gives the same ones.
    pub fn tab_argv(&self) -> Vec<String> {
        through_env(&self.env, &self.argv)
    }

    /// The command as the dialog shows it: without the variables, the long
    /// values cut.
    pub fn shown(&self) -> String {
        self.argv
            .iter()
            .map(|word| {
                let word = if word.chars().count() > 48 {
                    let cut: String = word.chars().take(45).collect();
                    format!("{cut}…")
                } else {
                    word.clone()
                };
                volee_mux::shell::quote(&word)
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// A name usable for a session and for a worktree.
pub fn check_name(name: &str) -> Result<(), String> {
    volee_proto::work::check_name(name)
}

/// The variables a launched agent gets from the client: its `HOME` (so that
/// `~` means the same to the agent as to whoever launched it, and an isolated
/// run stays isolated), its `PATH`, and where volee keeps its things, so that
/// the agent reaches the same daemon. Not the launch of the agent the client
/// itself runs under (a lead that launches a worker).
pub(crate) fn forwarded(env: &Vars) -> Vec<(String, String)> {
    env.iter()
        .filter(|(name, _)| {
            *name == "HOME"
                || *name == "PATH"
                || *name == "CLAUDE_CONFIG_DIR"
                || (name.starts_with("VOLEE_") && *name != LAUNCH_VARIABLE)
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// `words` in a new tab, with the variables Claude Code and volee need: a tab
/// gets the variables of the multiplexer's server, not the client's.
pub(crate) fn in_a_tab(env: &Vars, words: &[String]) -> Vec<String> {
    through_env(&forwarded(env), words)
}

fn through_env(env: &[(String, String)], words: &[String]) -> Vec<String> {
    let mut all = vec!["/usr/bin/env".to_owned()];
    all.extend(env.iter().map(|(k, v)| format!("{k}={v}")));
    all.extend(words.iter().cloned());
    all
}

/// The command an agent types to launch a worker.
fn launcher(setup: &Setup) -> String {
    volee_mux::shell::quote(&setup.program)
}

/// `repo` as a coordinator is told of it: with a name only when
/// [`repo_named`] takes that name to this very repository. Another one of the
/// person's list may have the name of its folder, and a repository out of the
/// list has no name to launch in.
fn as_told(repo: &Repo, setup: &Setup) -> String {
    let path = repo.path.display();
    setup
        .repos
        .iter()
        .find(|known| known.path == repo.path)
        .map_or_else(
            || format!("- {path}"),
            |known| format!("- {}: {path}", known.name),
        )
}

/// The whole text an agent of `request` gets: the person's own instructions for
/// its role first, as they said each file, then volee's (ADR 0078). Refused,
/// in one sentence, when one of their files cannot be read.
pub fn whole_brief(request: &Request, setup: &Setup) -> Result<(Vec<String>, String), String> {
    let known = |repo: &Repo| {
        let mut repos = setup.repos.iter();
        repos
            .find(|known| known.path == repo.path)
            .map(|known| known.name.as_str())
    };
    let projects: Vec<&str> = request.repos.iter().filter_map(known).collect();
    let files = own::read(&setup.instructions, request.kind, &projects)?;
    let said = files.iter().map(own::Own::said).collect();
    let mut text = own::part(&files);
    text.push_str(&briefs::brief(request, setup));
    Ok((said, text))
}

/// The text of its role for a session the person names lead or coordinator
/// (ADR 0078): it was not launched by volee, so it has no brief. Within the
/// limit of a notice: when the whole text is over it, the person's own words
/// and what always holds, and where to read the rest. None for another role,
/// and when a file of the person cannot be read: nothing is said by halves.
pub fn role_text(role: &volee_proto::roles::Role, setup: &Setup) -> Option<String> {
    use volee_proto::roles::Role;
    let (kind, name) = match role {
        Role::Lead => (Kind::Lead, "lead".to_owned()),
        Role::Coordinator { mission, .. } => (Kind::Mission, mission.clone()),
        Role::Worker { .. } | Role::Alone => return None,
    };
    let files = own::read(&setup.instructions, kind, &[]).ok()?;
    let request = Request {
        kind,
        name,
        ..Request::default()
    };
    let own = own::part(&files);
    let volee = briefs::brief(&request, setup);
    Some(briefs::within(
        &own,
        &volee,
        own::role(kind),
        &setup.program,
        volee_proto::notice::ROLE_TOLD_MAX,
    ))
}

/// The plan of `request`, its session called `id` when it opens in a tab.
/// `place` is where volee runs. Refusals are one sentence for the person.
#[allow(clippy::too_many_lines)] // One command, word by word.
pub fn plan(request: &Request, setup: &Setup, id: &str, place: Where) -> Result<Plan, String> {
    check_name(&request.name)?;
    if let Some(taken) = taken(request, setup) {
        return Err(format!("{}; use {}", taken.why, taken.instead));
    }
    let first = request
        .repos
        .first()
        .ok_or_else(|| "choose a repository".to_owned())?;
    // A lead that was given nothing to do starts by taking stock: it never
    // opens on an empty prompt.
    let task = match (request.kind, request.task.trim()) {
        (Kind::Lead, "") => lead::FIRST_MESSAGE,
        (_, task) => task,
    };
    if request.kind != Kind::Lead && task.is_empty() {
        return Err(if request.kind == Kind::Mission {
            "say the objective".to_owned()
        } else {
            "say the task".to_owned()
        });
    }
    let (_, brief) = whole_brief(request, setup)?;
    let text = Some((
        setup.briefs.join(format!("{}-{id}.md", request.name)),
        brief,
    ));
    let mut argv = vec![setup.claude.clone()];
    let flag = |argv: &mut Vec<String>, name: &str, value: &Option<String>| {
        if let Some(value) = value {
            argv.extend([name.to_owned(), value.clone()]);
        }
    };
    if request.kind == Kind::Worker {
        argv.extend(["-w".to_owned(), request.name.clone()]);
    }
    argv.extend(["--name".to_owned(), request.name.clone()]);
    // A background session picks its own id (`--session-id` is ignored).
    if place != Where::Background {
        argv.extend(["--session-id".to_owned(), id.to_owned()]);
    }
    flag(&mut argv, "--model", &request.model);
    let strongest = request.model.as_ref().filter(|model| {
        request.chosen.0 && request.kind != Kind::Lead && falls_back(model, &setup.models)
    });
    let instead = strongest.map(|_| setup.models.best.clone());
    flag(&mut argv, again::FALL_BACK, &instead);
    flag(&mut argv, "--effort", &request.effort);
    flag(&mut argv, "--permission-mode", &request.permission_mode);
    if let Some(settings) = &setup.settings {
        argv.extend(["--settings".to_owned(), settings.display().to_string()]);
    }
    if let Some((path, _)) = &text {
        argv.extend([
            "--append-system-prompt-file".to_owned(),
            path.display().to_string(),
        ]);
        // `=`: these take several values and would swallow the prompt.
        argv.extend(
            request
                .repos
                .iter()
                .skip(1)
                .map(|r| format!("--add-dir={}", r.path.display())),
        );
        // A lead and a coordinator hand out the work; a worker does it.
        if request.kind != Kind::Worker {
            argv.push(HANDS_OUT.to_owned());
        }
    }
    let options = again::options(&argv);
    let in_worktree = argv.iter().any(|word| word == "-w");
    if !task.is_empty() {
        argv.extend(["--".to_owned(), task.to_owned()]);
    }
    let mission = match request.kind {
        Kind::Mission => Some(request.name.clone()),
        Kind::Worker => request.mission.clone(),
        Kind::Lead => None,
    };
    Ok(Plan {
        place,
        cwd: first.path.clone(),
        env: {
            let mut env = forwarded(&setup.env);
            env.push((LAUNCH_VARIABLE.to_owned(), id.to_owned()));
            env
        },
        argv,
        brief: text,
        fetch: (request.kind == Kind::Worker).then(|| first.path.clone()),
        record: LaunchRecord {
            id: id.to_owned(),
            kind: request.kind.place(),
            name: request.name.clone(),
            session_id: (place != Where::Background).then(|| id.to_owned()),
            mission,
            objective: (request.kind == Kind::Mission).then(|| task.to_owned()),
            parent: request.parent.clone(),
            task: (!task.is_empty()).then(|| task.to_owned()),
            cwd: first.path.clone(),
            options,
            in_worktree: Some(in_worktree),
            model: request.model.clone(),
            permission_mode: request.permission_mode.clone(),
            lead_answers: request.lead_answers,
            action: request.action,
            // Its branches are made with the first worker of each repository.
            trees: (request.kind == Kind::Mission).then(Vec::new),
            ..LaunchRecord::default()
        },
        opens: opening::of(request),
    })
}

/// The repository of `name` or of the directory `name`.
pub fn repo_named(setup: &Setup, name: &str, here: &Path) -> Result<Repo, String> {
    if let Some(repo) = setup.repos.iter().find(|r| r.name == name) {
        return Ok(repo.clone());
    }
    let path = here.join(name);
    let path = std::fs::canonicalize(&path).map_err(|_| {
        format!(
            "no repository {name}: it is neither a directory nor one of: {}",
            setup
                .repos
                .iter()
                .map(|r| r.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    })?;
    Ok(Repo::at(&path))
}

impl Repo {
    /// A repository named after its directory.
    pub fn at(path: &Path) -> Self {
        Self {
            name: path
                .file_name()
                .map_or_else(|| "here".to_owned(), |n| n.to_string_lossy().into_owned()),
            path: path.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests;
