//! Performing a plan, and proposing a command. Everything here talks to the
//! outside: the multiplexer, `claude`, git, the daemon.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use volee_mux::exec::NoAnswer;
use volee_mux::{Multiplexer, Pane, Run, Whereabouts, exec};
use volee_proto::blocking::{self, BlockingError};
use volee_proto::methods::Method;
use volee_proto::records::{
    CloseParams, FailedParams, LAUNCH_VARIABLE, LaunchRecord, LaunchStarts, NewBranch,
    RecordsClose, RecordsPut, Seat,
};
use volee_proto::trees::MissionSeat;

use super::{Plan, Setup, Where, opening};
use crate::app::Report;
use crate::terminal::{self, Attach};

/// How long the daemon has to take a record.
pub(super) const RECORD: Duration = Duration::from_secs(5);
/// How long the daemon has to make the branch of a mission with its worktree.
const SEAT: Duration = Duration::from_secs(120);
/// How long `git fetch` may take before a worker.
const FETCH: Duration = Duration::from_secs(20);
/// How long `claude --bg` may take to start a session.
const BACKGROUND: Duration = Duration::from_secs(60);
/// How long a new tab is watched: a command that fails at once closes it.
pub(crate) const SETTLE: Duration = Duration::from_millis(1500);

/// What a launch or a proposal ended as.
#[derive(Clone, Debug)]
pub struct Done {
    /// Whether it happened.
    pub ok: bool,
    /// What to tell the person.
    pub report: Report,
    /// A session to open in volee's own terminal, now that it started in
    /// Claude Code's background.
    pub open: Option<Attach>,
    /// It happened another way than asked: it joined an open mission, or waits for
    /// the person (ADR 0093). What was chosen for its own agent is then nobody's.
    pub elsewhere: bool,
}

impl Done {
    /// Nothing was launched, and why.
    pub(super) fn refused(title: String, why: String) -> Self {
        done(title, false, vec![why])
    }
}

pub(super) fn done(title: String, ok: bool, lines: Vec<String>) -> Done {
    Done {
        ok,
        report: Report { title, lines },
        open: None,
        elsewhere: false,
    }
}

/// What ended another way than asked.
pub(super) fn elsewhere(title: String, ok: bool, lines: Vec<String>) -> Done {
    Done {
        elsewhere: true,
        ..done(title, ok, lines)
    }
}

/// A random version 4 UUID, for `claude --session-id`.
pub fn new_session_id() -> String {
    let mut bytes = [0_u8; 16];
    // `/dev/urandom` exists on every system volee runs on; the time and the
    // process id stand in should it not, which still names the record.
    if fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .is_err()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        bytes = (nanos ^ u128::from(std::process::id()) << 96).to_le_bytes();
    }
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex = format!("{:032x}", u128::from_be_bytes(bytes));
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

fn put(setup: &Setup, record: LaunchRecord) -> Result<(), String> {
    blocking::call::<RecordsPut>(&setup.socket, record, RECORD)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Why no agent is known to have started, and whether one may come all the same, as
/// [`FailedParams::may_come`] says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unstarted {
    pub(crate) why: String,
    pub(crate) may_come: bool,
}

/// What fails before its program is started.
impl From<String> for Unstarted {
    fn from(why: String) -> Self {
        Self {
            why,
            may_come: false,
        }
    }
}

impl From<Unstarted> for String {
    fn from(unstarted: Unstarted) -> Self {
        unstarted.why
    }
}

fn close(setup: &Setup, id: &str, may_come: bool) {
    let params = FailedParams {
        id: id.to_owned(),
        may_come,
    };
    if let Err(error) = blocking::call::<RecordsClose>(&setup.socket, params, RECORD) {
        tracing::warn!(%error, "cannot close a launch record");
    }
}

pub(super) fn write_brief(path: &Path, text: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("cannot write {}: {error}", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    fs::write(path, text).map_err(failed)
}

/// Brings the remote's state before a worktree is made. Best effort: a
/// repository without a remote, or offline, launches all the same.
fn fetch(repo: &Path) -> Option<String> {
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(repo)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0");
        exec::run(command, "", FETCH)
    };
    if git(&["remote", "get-url", "origin"]).is_err() {
        return None;
    }
    git(&["fetch", "--quiet", "origin"])
        .err()
        .map(|why| format!("(not fetched: {why})"))
}

/// Performs `plan`. `adapters` are the client's; the one the plan names opens
/// the tab.
pub fn launch(plan: &Plan, setup: &Setup, adapters: &[Box<dyn Multiplexer>]) -> Done {
    let title = format!("new {} {}", kind(plan), plan.record.name);
    let failed = |why: String| done(title.clone(), false, vec![why]);
    if !plan.cwd.is_dir() {
        return failed(format!("{} is not a directory", plan.cwd.display()));
    }
    let mut note: Vec<String> = plan.fetch.as_deref().and_then(fetch).into_iter().collect();
    let mut plan = plan.clone();
    plan.record.branch = new_branch(&plan.record);
    // Before the session starts, so that its first hook finds it linked.
    let (given, said) = match opening::given(&title, &plan, setup, adapters) {
        Ok(given) => given,
        Err(done) => return *done,
    };
    if plan.record.kind == volee_proto::ui::Place::Worker {
        match given.unwrap_or_else(|| once_more::<MissionSeat>(setup, &plan.record)) {
            Ok(record) => {
                runs_on(&mut plan, record.model.as_deref());
                note = note
                    .into_iter()
                    .chain(renamed(&plan.record, &record))
                    .collect();
                plan.record = record;
                if let Some((_, text)) = &mut plan.brief {
                    super::briefs::add(
                        text,
                        &super::action_words(&plan.record, &super::launcher(setup)),
                    );
                }
            }
            Err(error) => {
                // Without an answer in time, it may have been given since.
                close(setup, &plan.record.id, false);
                return failed(format!("not launched: {error}"));
            }
        }
    } else if let Err(why) = match given {
        Some(given) => given
            .map(|record| runs_on(&mut plan, record.model.as_deref()))
            .map_err(|error| error.to_string()),
        None => put(setup, plan.record.clone()),
    } {
        // Without an answer in time, it may have been taken since.
        close(setup, &plan.record.id, false);
        return failed(format!("the daemon did not take the record: {why}"));
    }
    let ready = match plan.record.seat.clone() {
        Some(seat) => take_seat(&mut plan, &seat, setup),
        None => Ok(()),
    };
    let ready = ready.and_then(|()| match &plan.brief {
        Some((path, text)) => write_brief(path, text),
        None => Ok(()),
    });
    let plan = &plan;
    let mut told = None;
    let outcome = ready
        .and_then(|()| super::prepare::limit(plan, setup))
        .and_then(|limit| match limit {
            super::prepare::Limit::Waits(lines) => Ok(Some(lines)),
            super::prepare::Limit::Starts(said) => {
                told = said;
                super::prepare::before(plan, setup)
            }
        })
        .map_err(Unstarted::from)
        .and_then(|waits| match waits {
            Some(lines) => Ok((lines, None)),
            None => place(plan, setup, adapters).map(|(mut lines, open)| {
                lines.extend(super::prepare::unasked(plan, setup));
                (lines, open)
            }),
        });
    match outcome {
        Ok((mut lines, open)) => {
            lines.extend(note);
            lines.extend(said);
            lines.extend(told);
            // A mission of one that grows (ADR 0084).
            if let (volee_proto::ui::Place::Worker, Some(mission)) =
                (plan.record.kind, &plan.record.mission)
            {
                lines.extend(super::grow::by_setting(setup, mission));
            }
            let mut ended = done(title, true, lines);
            ended.open = open;
            ended
        }
        Err(Unstarted { why, may_come }) => {
            close(setup, &plan.record.id, may_come);
            let mut lines = vec![why];
            if may_come && plan.record.kind == volee_proto::ui::Place::Worker {
                lines.push(
                    "It may have started all the same: volee waits for it, and says so if \
                     nobody comes. Do not launch another one for this yet."
                        .to_owned(),
                );
            }
            done(title, false, lines)
        }
    }
}

/// Starts `plan` on `model` when the daemon gave it another one than the one named:
/// volee looks after the model there (ADR 0094).
fn runs_on(plan: &mut Plan, model: Option<&str>) {
    let Some(model) = model.filter(|model| plan.record.model.as_deref() != Some(*model)) else {
        return;
    };
    plan.record.model = Some(model.to_owned());
    let all = plan.argv.len();
    let last = plan.argv.iter().position(|word| word == "--");
    let options = &mut plan.argv[..last.unwrap_or(all)];
    if let Some(at) = options.iter().position(|word| word == "--model")
        && let Some(word) = options.get_mut(at + 1)
    {
        model.clone_into(word);
    }
}

/// Asks for the place of a launch, and once more when the daemon stopped before
/// it answered: the launch is the same one, so it gets one place.
pub(super) fn once_more<M: Method>(
    setup: &Setup,
    params: &M::Params,
) -> Result<M::Output, BlockingError>
where
    M::Params: Clone,
{
    let ask = || blocking::call::<M>(&setup.socket, params.clone(), SEAT);
    let said = ask();
    if !matches!(said, Err(BlockingError::Closed | BlockingError::Io(_))) {
        return said;
    }
    let mut again = Command::new(&setup.program);
    again.args(["daemon", "start"]);
    if let Err(why) = exec::run(again, "", FETCH) {
        tracing::warn!(why, "cannot start the daemon again");
    }
    ask()
}

/// What is said when the mission a worker opened does not have its name.
fn renamed(asked: &LaunchRecord, given: &LaunchRecord) -> Option<String> {
    let mission = given.mission.as_ref()?;
    (asked.mission.is_none() && *mission != asked.name).then(|| {
        format!(
            "mission    {mission}: another repository has something called {}",
            asked.name
        )
    })
}

/// Starts the session of `plan`, in its tab or in the background. The daemon is
/// asked right before: the launch may have waited, and its mission be closed or
/// its agent released since.
pub(super) fn place(
    plan: &Plan,
    setup: &Setup,
    adapters: &[Box<dyn Multiplexer>],
) -> Result<Placed, Unstarted> {
    let params = CloseParams {
        id: plan.record.id.clone(),
    };
    match blocking::call::<LaunchStarts>(&setup.socket, params, RECORD) {
        // A daemon from before this cannot say.
        Ok(_) | Err(BlockingError::OlderDaemon) => {}
        Err(error) => return Err(format!("no agent was started: {error}").into()),
    }
    match plan.place {
        Where::Tab(name) => in_tab(plan, setup, adapters, name),
        Where::Background => in_background(plan, setup),
    }
}

/// Makes `plan` start where the daemon said (ADR 0050). `claude -w` enters the
/// worktree of the mission by its name; launched from it, and told to start
/// from the `HEAD` there, it makes one beside it at the tip of the mission.
fn take_seat(plan: &mut Plan, seat: &Seat, setup: &Setup) -> Result<(), String> {
    if let Some((_, text)) = &mut plan.brief {
        super::briefs::add(text, &super::seat_words(seat, &super::launcher(setup)));
    }
    if seat.own {
        plan.cwd.clone_from(&seat.mission_folder);
        return from_head(plan, setup);
    }
    let folder = seat.folder.file_name().map(|name| name.to_string_lossy());
    let at = plan.argv.iter().position(|word| word == "-w");
    match (folder, at.and_then(|at| plan.argv.get_mut(at + 1))) {
        (Some(folder), Some(name)) => *name = folder.into_owned(),
        _ => return Err("the command of the worker names no worktree".to_owned()),
    }
    Ok(())
}

/// Gives the session of `plan` settings of its own, which start its worktree
/// from the commit of the folder it is launched in.
fn from_head(plan: &mut Plan, setup: &Setup) -> Result<(), String> {
    let text = match &setup.settings {
        Some(shared) => fs::read_to_string(shared)
            .map_err(|error| format!("cannot read {}: {error}", shared.display()))?,
        None => "{}".to_owned(),
    };
    let mut settings: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| error.to_string())?;
    settings["worktree"]["baseRef"] = "head".into();
    let own = own_settings(plan, setup);
    write_brief(&own, &settings.to_string())?;
    let own = own.display().to_string();
    let at = plan.argv.iter().position(|word| word == "--settings");
    if let Some(file) = at.and_then(|at| plan.argv.get_mut(at + 1)) {
        *file = own;
    } else {
        plan.argv.splice(1..1, ["--settings".to_owned(), own]);
    }
    Ok(())
}

/// Where the settings of this launch alone are.
fn own_settings(plan: &Plan, setup: &Setup) -> PathBuf {
    let name = format!("{}-{}.json", plan.record.name, plan.record.id);
    setup.briefs.join(name)
}

/// The branch `claude -w` makes for a worker, when no branch has its name
/// yet: a proof, written before the launch, that it is this launch's. When
/// git does not answer, nothing is claimed.
fn new_branch(record: &LaunchRecord) -> Option<NewBranch> {
    use volee_git::Git;
    if record.kind != volee_proto::ui::Place::Worker {
        return None;
    }
    let name = format!("worktree-{}", record.name);
    let absent = volee_git::GitCli::new()
        .branch_tip(&record.cwd, &name)
        .is_ok_and(|tip| tip.is_none());
    let absent_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())?;
    absent.then_some(NewBranch { name, absent_at })
}

fn kind(plan: &Plan) -> &'static str {
    match plan.record.kind {
        volee_proto::ui::Place::Lead => "lead",
        volee_proto::ui::Place::Mission => "mission",
        _ => "worker",
    }
}

/// What a placed session says, and what to open for it in volee.
pub(super) type Placed = (Vec<String>, Option<Attach>);

fn in_tab(
    plan: &Plan,
    setup: &Setup,
    adapters: &[Box<dyn Multiplexer>],
    name: &str,
) -> Result<Placed, Unstarted> {
    let adapter = adapters
        .iter()
        .find(|a| a.name() == name)
        .ok_or_else(|| format!("{name} is gone"))?;
    let tab = if plan.record.kind == volee_proto::ui::Place::Mission {
        format!("mission {}", plan.record.name)
    } else {
        plan.record.name.clone()
    };
    let own = Plan {
        argv: with_own_settings(plan, setup)?,
        ..plan.clone()
    };
    let asked = Instant::now();
    let pane = adapter
        .open_tab("", &tab, &plan.cwd, &own.tab_argv())
        .map_err(|error| Unstarted {
            why: error.to_string(),
            // A multiplexer that was too slow to answer may open it all the same.
            may_come: asked.elapsed() >= exec::TIMEOUT,
        })?;
    thread::sleep(SETTLE);
    if adapter.exists(&pane) == Ok(false) {
        return Err(Unstarted::from(format!(
            "the new tab closed at once. Run it in a shell to see why:\n{}",
            plan.shown()
        )));
    }
    Ok((
        vec![
            format!("✓ started in a new {} tab, \"{tab}\"", spoken(name)),
            format!("directory  {}", works_in(plan).display()),
            "If Claude Code asks to trust the directory, answer it there.".to_owned(),
        ],
        None,
    ))
}

/// The directory its agent works in: with `-w`, Claude Code puts the worktree
/// under the repository, wherever in it the session starts.
fn works_in(plan: &Plan) -> PathBuf {
    let at = plan.argv.iter().position(|word| word == "-w");
    let Some(name) = at.and_then(|at| plan.argv.get(at + 1)) else {
        return plan.cwd.clone();
    };
    let inside = Path::new(".claude/worktrees");
    let mut above = plan.cwd.ancestors();
    let repo = above
        .find(|dir| dir.ends_with(inside))
        .and_then(|dir| dir.ancestors().nth(2))
        .unwrap_or(&plan.cwd);
    repo.join(inside).join(name)
}

/// The name of a multiplexer as people write it.
pub(super) fn spoken(name: &str) -> &str {
    if name == "rex" { "Rex" } else { name }
}

/// The variables of a client that runs inside a Claude Code session are about
/// that session, not about the one that starts. So is the launch of the agent
/// the client runs under.
pub(crate) fn about_a_session(name: &str) -> bool {
    name == LAUNCH_VARIABLE
        || name == "CLAUDECODE"
        || name == "CLAUDE_PID"
        || name == "CLAUDE_EFFORT"
        || name.starts_with("CLAUDE_CODE_")
}

/// The variables a multiplexer gives a pane to say which one it is.
fn about_a_pane(name: &str) -> bool {
    volee_proto::ui::PANE_VARIABLES.contains(&name)
        || name.starts_with("HERDR_")
        || name.starts_with("TUIOS_")
}

/// Starts `argv` (a `claude` command) with `--bg` and returns the short id
/// Claude Code gives the session. `client` is volee's own environment: what
/// is about the session volee runs in is not passed on.
pub(crate) fn background(
    argv: &[String],
    cwd: &Path,
    env: &[(String, String)],
    client: &volee_mux::Vars,
) -> Result<String, Unstarted> {
    let doubt = |why: String| Unstarted {
        why,
        may_come: true,
    };
    let command = background_command(argv, cwd, env, client);
    let said = exec::attempt(command, "", BACKGROUND).map_err(|error| match error {
        NoAnswer::NotStarted(why) => Unstarted::from(why),
        NoAnswer::Unsaid(why) => doubt(why),
    })?;
    if !said.status.success() {
        return Err(Unstarted {
            why: String::from_utf8_lossy(&said.stderr).trim().to_owned(),
            // It refused, unless something ended it before it could say so.
            may_come: said.status.code().is_none(),
        });
    }
    let out = String::from_utf8_lossy(&said.stdout);
    background_id(&out).ok_or_else(|| {
        doubt(format!(
            "claude did not say the session it started: {}",
            out.trim()
        ))
    })
}

/// The command of [`background`]. `env` is set last: it wins over what is
/// removed from the client's variables.
fn background_command(
    argv: &[String],
    cwd: &Path,
    env: &[(String, String)],
    client: &volee_mux::Vars,
) -> Command {
    let mut command = Command::new(&argv[0]);
    command.arg("--bg").args(&argv[1..]).current_dir(cwd);
    // Nor what is about the pane volee runs in: the session is in none, and what
    // it launches would open tabs there.
    for name in client
        .keys()
        .filter(|n| about_a_session(n) || about_a_pane(n))
    {
        command.env_remove(name);
    }
    command.envs(env.iter().map(|(k, v)| (k, v)));
    command
}

/// The arguments of `plan`, its settings file replaced by a copy that also
/// names its launch. Claude Code's background service gives every session the
/// environment it was itself started with: the launch of the first agent.
/// Without the copy it would carry the launch of another agent, so it does not
/// start: closing its mission could not prove what it left running, and
/// nothing would say so. The hook of that copy proves which session came (ADR
/// 0059), in a tab too.
pub(crate) fn with_own_settings(plan: &Plan, setup: &Setup) -> Result<Vec<String>, String> {
    let mut argv = plan.argv.clone();
    let Some(shared) = &setup.settings else {
        return Ok(argv);
    };
    let failed = |why: String| {
        format!("cannot mark the session with its own launch, so it is not started: {why}")
    };
    let own = own_settings(plan, setup);
    let words = shared.display().to_string();
    let file = argv
        .iter()
        .position(|word| word == "--settings")
        .and_then(|at| argv.get_mut(at + 1))
        .filter(|file| **file == words || Path::new(file) == own)
        .ok_or_else(|| failed(format!("its command does not name {words}")))?;
    let launch = plan.env.iter().filter(|(name, _)| name == LAUNCH_VARIABLE);
    let own_launch: Vec<_> = launch.cloned().collect();
    let text = fs::read_to_string(&*file)
        .map_err(|error| failed(format!("cannot read {file}: {error}")))?;
    let text = settings_with(&text, &own_launch, &plan.record.id, &setup.socket).map_err(failed)?;
    let text = with_its_status_line(text, &plan.cwd, setup);
    write_brief(&own, &text).map_err(failed)?;
    *file = own.display().to_string();
    Ok(argv)
}

/// The settings `text` with the status line that reads the limit of the subscription and
/// runs the one of the person. As they were when volee is not sure which one that is:
/// their line is worth more than a number.
fn with_its_status_line(text: String, cwd: &Path, setup: &Setup) -> String {
    use volee_harness::status_line;
    use volee_mux::shell::quote;

    let Some(mut settings) = setup
        .reads_limit
        .then(|| serde_json::from_str::<serde_json::Value>(&text).ok())
        .flatten()
    else {
        return text;
    };
    let home = PathBuf::from(setup.env.get("HOME").cloned().unwrap_or_default());
    let machine = volee_setup::agents::Env {
        home: home.clone(),
        vars: setup.env.clone(),
    };
    let account = volee_setup::agents::claude_file(&machine, &volee_setup::agents::Scope::Account);
    let own = match status_line::theirs(&account, cwd, &home) {
        Ok(own) => own,
        Err(why) => {
            tracing::info!(%why, "the agent does not read the limit of the subscription");
            return text;
        }
    };
    let hooks = settings["hooks"]["SessionStart"].as_array();
    let Some((_, volee, _)) = hooks.and_then(|entries| how_called(entries, "SessionStart")) else {
        return text;
    };
    let mut command = format!("{}{volee} hook share", at_socket(&setup.socket));
    if let Some(theirs) = own.as_ref().and_then(status_line::command) {
        // The shell that runs this line runs theirs too.
        command = format!("{command} \"$0\" {}", quote(theirs));
    }
    settings["statusLine"] = status_line::with_command(own, &command);
    serde_json::to_string_pretty(&settings).unwrap_or(text)
}

/// How the hooks `entries` of `event` call volee: the mark by which it knows its own, what
/// comes after it, and their timeout.
fn how_called(
    entries: &[serde_json::Value],
    event: &str,
) -> Option<(&'static str, String, Option<serde_json::Value>)> {
    let end = format!(" hook {event}");
    let (volee, timeout) = entries
        .iter()
        .filter_map(|entry| entry.get("hooks")?.as_array())
        .flatten()
        .find_map(|hook| {
            let start = hook.get("command")?.as_str()?.strip_suffix(&end)?;
            Some((start.to_owned(), hook.get("timeout").cloned()))
        })?;
    let mark = volee_setup::hooks::MARKER;
    Some(match volee.strip_prefix(mark) {
        Some(after) => (mark, after.to_owned(), timeout),
        None => ("", volee, timeout),
    })
}

/// What makes a command reach the daemon at `socket`, before its program.
fn at_socket(socket: &Path) -> String {
    if socket.as_os_str().is_empty() {
        return String::new();
    }
    let socket = volee_mux::shell::quote(&socket.display().to_string());
    format!("VOLEE_SOCKET={socket} ")
}

/// The events whose hook says which session the launch started: at once, and again
/// while the daemon may not have heard it.
const SAYS_IT_CAME: [&str; 3] = ["SessionStart", "UserPromptSubmit", "Stop"];

/// Adds to the hooks of `settings` the one of the launch `id`, called as the others of
/// volee are. It says it on `socket`, wherever its session runs: the background service
/// of Claude Code has not got the variables of the client. Settings without hooks of
/// volee get none: the person may have to say which session came.
fn with_its_hook(settings: &mut serde_json::Value, id: &str, socket: &Path) {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if id.is_empty() || !id.chars().all(is_word) {
        return;
    }
    for event in SAYS_IT_CAME {
        let Some(entries) = settings
            .get_mut("hooks")
            .and_then(|hooks| hooks.get_mut(event))
            .and_then(serde_json::Value::as_array_mut)
        else {
            continue;
        };
        let Some((mark, volee, timeout)) = how_called(entries, event) else {
            continue;
        };
        // Right after the mark by which volee knows its own hooks.
        let at = at_socket(socket);
        let mut hook = serde_json::json!({
            "type": "command",
            "command": format!("{mark}{at}{volee} hook came {id}"),
        });
        if let Some(timeout) = timeout {
            hook["timeout"] = timeout;
        }
        entries.push(serde_json::json!({ "hooks": [hook] }));
    }
}

/// The settings `text` with `env` added to the variables they set, and the hook of the
/// launch `id`, which says it on `socket`.
fn settings_with(
    text: &str,
    env: &[(String, String)],
    id: &str,
    socket: &Path,
) -> Result<String, String> {
    let mut settings: serde_json::Value =
        serde_json::from_str(text).map_err(|error| error.to_string())?;
    let held = settings
        .as_object_mut()
        .ok_or("the settings are not an object")?
        .entry("env")
        .or_insert_with(|| serde_json::json!({}));
    let held = held.as_object_mut().ok_or("`env` is not an object")?;
    held.extend(
        env.iter()
            .map(|(name, value)| (name.clone(), value.clone().into())),
    );
    with_its_hook(&mut settings, id, socket);
    serde_json::to_string_pretty(&settings).map_err(|error| error.to_string())
}

fn in_background(plan: &Plan, setup: &Setup) -> Result<Placed, Unstarted> {
    let argv = with_own_settings(plan, setup)?;
    let id = background(&argv, &plan.cwd, &plan.env, &setup.env)?;
    let mut record = plan.record.clone();
    // Before Claude Code lists it, which may take a while: that is the proof that
    // this session is of this launch, and no other of its name.
    record.short_id = Some(id.clone());
    let mut written = put(setup, record.clone());
    record.session_id = session_of(&plan.argv[0], &id);
    let session = record.session_id.clone();
    if session.is_some() {
        written = put(setup, record);
    } else {
        tracing::warn!(id, "the background session is not listed yet");
    }
    let mut said = vec![
        format!("✓ started in Claude Code's background, {id}"),
        format!("directory  {}", works_in(plan).display()),
        format!("To attach in another terminal:  claude attach {id}"),
    ];
    if let Err(why) = written {
        tracing::warn!(why, "cannot record the background session's id");
        said.push(format!(
            "it runs on its own, volee did not record it: {why}. Say what it is with L in volee"
        ));
    }
    let attach =
        terminal::attach_background(&plan.argv[0], &id, &plan.cwd, &plan.record.name, session);
    Ok((said, Some(attach)))
}

/// The short id in `backgrounded · 28ea197e · name`.
fn background_id(out: &str) -> Option<String> {
    let line = out.lines().find(|l| l.contains("backgrounded"))?;
    line.split(|c: char| !c.is_ascii_hexdigit())
        .find(|word| word.len() == 8)
        .map(str::to_owned)
}

/// The full session id of a background session, from `claude agents --json`.
fn session_of(claude: &str, id: &str) -> Option<String> {
    let mut command = Command::new(claude);
    command.args(["agents", "--json"]).current_dir("/");
    let out = exec::run(command, "", Duration::from_secs(10)).ok()?;
    let listed: serde_json::Value = serde_json::from_str(&out).ok()?;
    listed.as_array()?.iter().find_map(|session| {
        let session = session.get("sessionId")?.as_str()?;
        session.starts_with(id).then(|| session.to_owned())
    })
}

/// Opens `argv` beside the caller, typed at a shell's prompt and **not run**.
/// `cwd` is where it would run.
pub fn propose(
    setup: &Setup,
    adapters: &[Box<dyn Multiplexer>],
    cwd: &Path,
    argv: &[String],
) -> Done {
    let title = "proposed command".to_owned();
    let line = match volee_mux::shell::line(argv) {
        Ok(line) => line,
        Err(error) => return done(title, false, vec![error.to_string()]),
    };
    let here = Whereabouts {
        pid: Some(std::process::id()),
        parent_pid: None,
        cwd: cwd.to_owned(),
        env: setup.env.clone(),
    };
    let not_run = |why: String| {
        done(
            title.clone(),
            false,
            vec![
                why,
                "Not run. To run it yourself:".to_owned(),
                format!("  {line}"),
            ],
        )
    };
    let (found, _) = volee_mux::locate(adapters, &here);
    let Some((adapter, found)) = found else {
        return not_run("There is no multiplexer pane to open beside.".to_owned());
    };
    // A guess by directory could be a pane of somebody else.
    if found.how == volee_mux::How::Directory {
        return not_run("volee cannot tell which pane this runs in.".to_owned());
    }
    match adapter.float(&found.pane, cwd, argv, Run::Typed) {
        Ok(Pane { .. }) => done(
            title,
            true,
            vec![
                format!("Typed in a {} pane, not run:", spoken(adapter.name())),
                format!("  {line}"),
                "Enter runs it there.".to_owned(),
            ],
        ),
        Err(error) => not_run(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn a_session_id_is_a_version_4_uuid() {
        let id = new_session_id();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert!("89ab".contains(&id[19..20]), "{id}");
        assert_ne!(id, new_session_id());
    }

    #[test]
    fn only_a_branch_that_does_not_exist_yet_is_claimed() {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
        };
        let mut record = LaunchRecord {
            kind: volee_proto::ui::Place::Worker,
            name: "cart".to_owned(),
            cwd: dir.path().to_owned(),
            ..LaunchRecord::default()
        };
        // Not a repository: git cannot say.
        assert_eq!(new_branch(&record), None);
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "root"]);
        let made = new_branch(&record).unwrap();
        assert_eq!(made.name, "worktree-cart");
        assert!(made.absent_at > 0);
        git(&["branch", "worktree-cart"]);
        assert_eq!(new_branch(&record), None, "it is somebody else's");
        record.name = "other".to_owned();
        record.kind = volee_proto::ui::Place::Mission;
        assert_eq!(new_branch(&record), None);
    }

    #[test]
    fn the_background_id_is_read_from_what_claude_prints() {
        // As Claude Code 2.1.346 prints it.
        let out = "Starting background service…\nbackgrounded · 28ea197e · vt4-probe\n  claude attach 28ea197e    open in this terminal\n";
        assert_eq!(background_id(out).as_deref(), Some("28ea197e"));
        assert_eq!(background_id("error: no"), None);
    }

    #[test]
    fn the_settings_of_a_background_session_name_its_launch_and_keep_the_hooks() {
        let env = [(LAUNCH_VARIABLE.to_owned(), "own".to_owned())];
        let written = r#"{"hooks": {
            "SessionStart": [{"hooks": [{"type": "command", "timeout": 5,
                "command": "VOLEE_HOOK=1 VOLEE_STATE_DIR='/a b' /bin/volee hook SessionStart"}]}],
            "PreToolUse": [{"hooks": [{"type": "command", "command": "volee hook PreToolUse"}]}],
            "UserPromptSubmit": [{"hooks": [{"type": "command", "command": "somebody else"}]}],
            "Stop": []}, "env": {"A": "1"}}"#;
        let socket = Path::new("/run/my volee.sock");
        let text = settings_with(written, &env, "0c1d-2", socket).unwrap();
        let settings: serde_json::Value = serde_json::from_str(&text).unwrap();
        // The hook that says which session came is called as the others are.
        let hooks = |event: &str| settings["hooks"][event].as_array().unwrap().clone();
        assert_eq!(hooks("SessionStart").len(), 2);
        assert_eq!(
            hooks("SessionStart")[1]["hooks"][0],
            serde_json::json!({"type": "command", "timeout": 5,
                "command": "VOLEE_HOOK=1 VOLEE_SOCKET='/run/my volee.sock' \
                            VOLEE_STATE_DIR='/a b' /bin/volee hook came 0c1d-2"})
        );
        for (event, many) in [("PreToolUse", 1), ("UserPromptSubmit", 1), ("Stop", 0)] {
            assert_eq!(hooks(event).len(), many, "{event}");
        }
        // Never a word a shell would read as something else.
        assert!(
            !settings_with(written, &env, "a; b", socket)
                .unwrap()
                .contains("hook came")
        );
        assert_eq!(settings["env"]["VOLEE_LAUNCH"], "own");
        assert_eq!(settings["env"]["A"], "1");
        assert!(settings["hooks"]["Stop"].is_array());
        assert!(settings_with("[]", &env, "own", socket).is_err());
    }

    #[test]
    fn an_agent_gets_a_status_line_that_runs_the_one_of_the_person_when_it_is_sure() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let setup = Setup {
            reads_limit: true,
            socket: "/run/v.sock".into(),
            env: [("HOME".to_owned(), home.display().to_string())].into(),
            ..Setup::default()
        };
        let text = r#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command",
            "command": "VOLEE_HOOK=1 VOLEE_STATE_DIR='/a b' /bin/volee hook SessionStart"}]}]}}"#;
        let line = |cwd: &Path, setup: &Setup| {
            let text = with_its_status_line(text.to_owned(), cwd, setup);
            let settings: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert!(settings["hooks"]["SessionStart"].is_array());
            settings["statusLine"].clone()
        };
        let volee = "VOLEE_SOCKET=/run/v.sock VOLEE_STATE_DIR='/a b' /bin/volee hook share";
        let bare = serde_json::json!({"type": "command", "command": volee});
        let repo = home.join("repo");
        assert_eq!(line(&repo, &setup), bare);
        for dir in [home.join(".claude"), repo.join(".claude")] {
            fs::create_dir_all(dir).unwrap();
        }
        let theirs = r#"{"statusLine": {"type": "command", "command": "echo 'it'", "padding": 1}}"#;
        fs::write(home.join(".claude/settings.json"), theirs).unwrap();
        let wrapped = line(&repo, &setup);
        assert_eq!(wrapped["padding"], 1);
        let quoted = volee_mux::shell::quote("echo 'it'");
        assert_eq!(wrapped["command"], format!("{volee} \"$0\" {quoted}"));
        let off = Setup {
            reads_limit: false,
            ..setup.clone()
        };
        assert!(line(&repo, &off).is_null());
        let of_the_project = r#"{"statusLine": {"type": "command", "command": "other"}}"#;
        fs::write(repo.join(".claude/settings.json"), of_the_project).unwrap();
        assert!(line(&repo, &setup).is_null());
    }

    #[test]
    fn a_background_session_without_its_own_launch_does_not_start() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("launch-settings.json");
        fs::write(&shared, "{}").unwrap();
        let mut setup = Setup {
            claude: "claude".into(),
            settings: Some(shared.clone()),
            ..Setup::default()
        };
        let mut plan = Plan {
            argv: ["claude", "--settings", &shared.display().to_string()]
                .map(str::to_owned)
                .into(),
            env: vec![(LAUNCH_VARIABLE.to_owned(), "id".to_owned())],
            cwd: dir.path().to_owned(),
            place: Where::Background,
            opens: volee_proto::subject::OpenParams::default(),
            brief: None,
            record: LaunchRecord {
                id: "id".to_owned(),
                name: "cart".to_owned(),
                ..LaunchRecord::default()
            },
            fetch: None,
        };
        setup.briefs = dir.path().join("briefs");
        let argv = with_own_settings(&plan, &setup).unwrap();
        let own = setup.briefs.join("cart-id.json").display().to_string();
        assert!(argv.contains(&own), "{argv:?}");

        // A file is where the directory should be.
        setup.briefs = dir.path().join("file");
        fs::write(&setup.briefs, "").unwrap();
        let why = with_own_settings(&plan, &setup).unwrap_err();
        assert!(why.contains("cannot mark"), "{why}");
        // Nor when the words do not name the settings to replace.
        setup.briefs = dir.path().join("briefs");
        plan.argv.retain(|word| word != "--settings");
        assert!(with_own_settings(&plan, &setup).is_err());
    }

    #[test]
    fn the_directory_said_is_the_one_its_agent_works_in() {
        let mut plan = Plan {
            argv: ["claude", "-w", "cart-2"].map(str::to_owned).to_vec(),
            env: Vec::new(),
            cwd: "/work/api".into(),
            place: Where::Background,
            brief: None,
            record: LaunchRecord::default(),
            opens: volee_proto::subject::OpenParams::default(),
            fetch: None,
        };
        let there = Path::new("/work/api/.claude/worktrees/cart-2");
        assert_eq!(works_in(&plan), there);
        // Started in the worktree of its mission, it works beside it.
        plan.cwd = "/work/api/.claude/worktrees/cart".into();
        assert_eq!(works_in(&plan), there);
        plan.argv.truncate(1);
        assert_eq!(works_in(&plan), plan.cwd);
    }

    #[test]
    fn a_worker_of_a_mission_starts_where_the_daemon_says() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("launch-settings.json");
        fs::write(&shared, r#"{"hooks":{"Stop":[]}}"#).unwrap();
        let mut setup = Setup {
            settings: Some(shared.clone()),
            briefs: dir.path().join("briefs"),
            ..Setup::default()
        };
        let fresh = |settings: bool| {
            let mut argv = ["claude", "-w", "tests", "--name", "tests"]
                .map(str::to_owned)
                .to_vec();
            if settings {
                argv.extend(["--settings".to_owned(), shared.display().to_string()]);
            }
            Plan {
                argv,
                env: vec![(LAUNCH_VARIABLE.to_owned(), "id".to_owned())],
                cwd: "/work/api".into(),
                place: Where::Background,
                opens: volee_proto::subject::OpenParams::default(),
                brief: Some(("/b".into(), "Brief.\n".to_owned())),
                record: LaunchRecord {
                    id: "id".to_owned(),
                    name: "tests".to_owned(),
                    ..LaunchRecord::default()
                },
                fetch: None,
            }
        };
        let folder = "/work/api/.claude/worktrees";
        let mut seat = Seat {
            branch: "mission/refunds".to_owned(),
            mission_folder: format!("{folder}/refunds").into(),
            folder: format!("{folder}/refunds").into(),
            own: false,
            given_at: 0,
        };
        let mut plan = fresh(true);
        take_seat(&mut plan, &seat, &setup).unwrap();
        assert_eq!(plan.argv[1..5], ["-w", "refunds", "--name", "tests"]);
        assert_eq!(plan.cwd, Path::new("/work/api"));
        let brief = plan.brief.unwrap().1;
        assert!(brief.contains("mission/refunds. You are on it"), "{brief}");
        assert!(!brief.contains("deliver\n"), "{brief}");

        seat.folder = format!("{folder}/tests").into();
        seat.own = true;
        for settings in [true, false] {
            if !settings {
                setup.settings = None;
            }
            let mut plan = fresh(settings);
            take_seat(&mut plan, &seat, &setup).unwrap();
            assert_eq!(plan.cwd, seat.mission_folder);
            // The launch that marks a background session keeps the rest.
            let argv = with_own_settings(&plan, &setup).unwrap();
            let at = argv.iter().position(|word| word == "--settings").unwrap();
            let text = fs::read_to_string(&argv[at + 1]).unwrap();
            let written: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(written["worktree"]["baseRef"], "head");
            assert_eq!(written["hooks"]["Stop"].is_array(), settings);
            assert!(argv.join(" ").contains("-w tests --name tests"), "{argv:?}");
            let brief = plan.brief.unwrap().1;
            assert!(brief.contains("git rebase mission/refunds"), "{brief}");
            assert!(brief.contains(" deliver\n"), "{brief}");
        }
    }

    #[test]
    fn a_background_session_carries_its_own_launch_not_the_clients() {
        let client = [
            ("VOLEE_LAUNCH", "the-lead"),
            ("CLAUDECODE", "1"),
            ("TMUX", "/tmp/t,1,0"),
            ("TUIOS_PANE_TOKEN", "secret"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .into();
        let argv = ["claude".to_owned(), "--name".to_owned()];
        let variables = |env: &[(String, String)]| {
            background_command(&argv, Path::new("/"), env, &client)
                .get_envs()
                .map(|(k, v)| (k.to_owned(), v.map(ToOwned::to_owned)))
                .collect::<std::collections::HashMap<_, _>>()
        };
        let own = variables(&[(LAUNCH_VARIABLE.to_owned(), "own".to_owned())]);
        assert_eq!(own[OsStr::new("VOLEE_LAUNCH")], Some("own".into()));
        assert_eq!(own[OsStr::new("CLAUDECODE")], None);
        // It is in no pane: what it launches must not open tabs beside volee.
        assert_eq!(own[OsStr::new("TMUX")], None);
        assert_eq!(own[OsStr::new("TUIOS_PANE_TOKEN")], None);
        // A session that is no recorded launch carries none.
        assert_eq!(variables(&[])[OsStr::new("VOLEE_LAUNCH")], None);
    }

    /// Only a session that Claude Code was asked for, and did not name, may still come.
    #[test]
    fn what_a_failed_start_says_of_an_agent_that_may_come() {
        let dir = tempfile::tempdir().unwrap();
        let of = |script: &str| {
            let program = dir.path().join("claude");
            write_brief(&program, &format!("#!/bin/sh\n{script}\n")).unwrap();
            let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
            fs::set_permissions(&program, mode).unwrap();
            let argv = [program.display().to_string()];
            background(&argv, dir.path(), &[], &volee_mux::Vars::default())
        };
        assert_eq!(of("echo 'backgrounded 28ea197e'").unwrap(), "28ea197e");
        let unnamed = of("echo started").unwrap_err();
        assert!(unnamed.may_come, "{unnamed:?}");
        let refused = of("echo 'no such option' >&2; exit 2").unwrap_err();
        let said = (refused.why.as_str(), refused.may_come);
        assert_eq!(said, ("no such option", false));
        assert!(of("kill -9 $$").unwrap_err().may_come);
        let gone = [dir.path().join("gone").display().to_string()];
        let never = background(&gone, dir.path(), &[], &volee_mux::Vars::default());
        assert!(!never.unwrap_err().may_come);
    }

    /// Its mission was closed while its project was prepared.
    #[test]
    fn an_agent_nobody_waits_for_is_not_started() {
        use std::io::{BufRead as _, BufReader, Write as _};

        let dir = tempfile::tempdir().unwrap();
        let (socket, ran) = (dir.path().join("s"), dir.path().join("ran"));
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let daemon = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let answer = serde_json::json!({"jsonrpc": "2.0", "id": request["id"],
                "error": {"code": -32602, "message": "the mission cart was closed"}});
            writeln!(&stream, "{answer}").unwrap();
            request
        });
        let setup = Setup {
            socket,
            ..Setup::default()
        };
        let plan = Plan {
            argv: vec!["touch".to_owned(), ran.display().to_string()],
            env: Vec::new(),
            cwd: dir.path().to_owned(),
            place: Where::Background,
            opens: volee_proto::subject::OpenParams::default(),
            brief: None,
            record: LaunchRecord {
                id: "l1".to_owned(),
                ..LaunchRecord::default()
            },
            fetch: None,
        };
        let Unstarted { why, may_come } = place(&plan, &setup, &[]).unwrap_err();
        assert!(why.contains("no agent was started: the mission cart was closed"));
        assert!(!may_come, "nothing was started");
        let request = daemon.join().unwrap();
        assert_eq!(request["method"], "launch.starts");
        assert_eq!(request["params"]["id"], "l1");
        assert!(!ran.exists());
    }

    /// A daemon that stops before it answers is asked again, for the same launch.
    #[test]
    fn a_place_is_asked_again_when_the_daemon_stopped() {
        use std::io::{BufRead as _, BufReader, Write as _};

        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("s");
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let daemon = thread::spawn(move || {
            let mut asked = Vec::new();
            for answers in [false, true] {
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let request: serde_json::Value = serde_json::from_str(&line).unwrap();
                if answers {
                    let answer = serde_json::json!({
                        "jsonrpc": "2.0", "id": request["id"], "result": request["params"],
                    });
                    writeln!(&stream, "{answer}").unwrap();
                }
                asked.push(request["params"].clone());
            }
            asked
        });
        let setup = Setup {
            program: "/usr/bin/true".into(),
            socket,
            ..Setup::default()
        };
        let record = LaunchRecord {
            id: "cart".to_owned(),
            ..LaunchRecord::default()
        };
        assert_eq!(once_more::<MissionSeat>(&setup, &record).unwrap(), record);
        let asked = daemon.join().unwrap();
        assert_eq!(asked[0], asked[1]);
        // A daemon that is not there, or that refuses, is not asked twice.
        assert!(matches!(
            once_more::<MissionSeat>(&setup, &record),
            Err(BlockingError::Unreachable(_))
        ));
    }
}
