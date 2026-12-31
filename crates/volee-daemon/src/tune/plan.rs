//! The options an agent is started again with. Everything it had is given
//! again, since Claude Code replaces what it saved by what it is given.

use std::path::{Path, PathBuf};

use volee_proto::records::LaunchRecord;
use volee_proto::tune::{EFFORTS, MODES, ModeMoved, Wanted};
use volee_proto::ui::{Place, UiAgent};

use super::change::Plan;
use super::kept::Given;
use crate::digest::{RunsWith, Said};

/// Where Claude Code makes the worktrees of `-w`, in the main checkout.
const WORKTREES: &str = ".claude/worktrees";

/// The option that names the instructions of an agent.
const BRIEF: &str = "--append-system-prompt-file";

/// The one that names its effort.
const EFFORT: &str = "--effort";

/// The one a lead and a coordinator are launched with: they hand out the work.
const HANDS_OUT: &str = "--disallowedTools=Edit,Write,NotebookEdit";

/// Whether the model `asked` for is the one of the full name `runs`: an alias
/// stands for the newest of its family.
fn is_model(asked: &str, runs: &str) -> bool {
    let bare = |name: &str| name.strip_suffix("[1m]").unwrap_or(name).to_owned();
    asked == runs || runs.contains(&bare(asked))
}

/// What an agent runs with now, as options say it. An alias stays an alias.
/// What a turn said wins over what was asked, unless it was asked since.
pub(crate) fn current(record: &LaunchRecord, turn: &RunsWith, given: Option<&Given>) -> Given {
    let effort = crate::missions::effort_of(record).map(str::to_owned);
    let asked = Given {
        model: record.model.clone(),
        effort,
        permission_mode: record.permission_mode.clone(),
        ..Given::default()
    };
    let left_in = given.and_then(|given| given.left_in.clone());
    // Said before the last change, it is not so any more.
    let since = |said: &Option<Said>| {
        let said = said.as_ref()?;
        let new = given.is_none_or(|given| said.at > given.at);
        new.then(|| said.value.clone())
    };
    let model = match (since(&turn.model), asked.model) {
        (Some(runs), Some(asked)) if is_model(&asked, &runs) => Some(asked),
        (runs, asked) => runs.or(asked),
    };
    Given {
        model,
        effort: since(&turn.effort).or(asked.effort),
        permission_mode: since(&turn.mode).or(left_in).or(asked.permission_mode),
        ..Given::default()
    }
}

/// What an agent is given at a start that keeps what it runs with: `runs`, but
/// for its permission mode. A hook shows a mode and gives none, since any program
/// of the agent can send one. So it is the one volee wrote down when the person
/// chose it; none, when the hooks say another: the conversation keeps the one the
/// person set in it, and volee, not knowing, does not set it back. The one it is left
/// in is only written down, to be shown until its next turn says it.
pub(crate) fn granted(record: &LaunchRecord, runs: &Given, given: Option<&Given>) -> Given {
    let (mode, left_in) = match moved(record, runs, given) {
        Some(moved) => (None, Some(moved.now)),
        None => match chosen(record, given) {
            Some(mode) => (Some(mode.clone()), None),
            None => (None, runs.permission_mode.clone()),
        },
    };
    Given {
        permission_mode: mode,
        left_in,
        ..runs.clone()
    }
}

/// The permission mode the person chose, as volee wrote it down.
fn chosen<'a>(record: &'a LaunchRecord, given: Option<&'a Given>) -> Option<&'a String> {
    given
        .and_then(|given| given.permission_mode.as_ref())
        .or(record.permission_mode.as_ref())
}

/// The permission mode of an agent, when `runs` says another one than the one
/// the person chose: they changed it in the session.
pub(crate) fn moved(
    record: &LaunchRecord,
    runs: &Given,
    given: Option<&Given>,
) -> Option<ModeMoved> {
    let chosen = chosen(record, given)?;
    let now = runs.permission_mode.as_ref().filter(|now| *now != chosen)?;
    Some(ModeMoved {
        chosen: chosen.clone(),
        now: now.clone(),
    })
}

/// The options volee launches an agent with that a start gives again, out of
/// `options`, in the only forms it writes. Anything else was not written by it,
/// and could ask nothing before a command or bring other settings.
pub(crate) fn ours(options: &[String]) -> Vec<String> {
    let mut kept = Vec::new();
    let mut words = options.iter();
    while let Some(word) = words.next() {
        let folder = word.strip_prefix("--add-dir=");
        if word == HANDS_OUT || folder.is_some_and(|folder| Path::new(folder).is_absolute()) {
            kept.push(word.clone());
        } else if word == BRIEF || word == EFFORT {
            let value = words.next();
            let good = |value: &&String| {
                if word == BRIEF {
                    Path::new(value.as_str()).is_absolute()
                } else {
                    EFFORTS.contains(&value.as_str())
                }
            };
            if let Some(value) = value.filter(good) {
                kept.extend([word.clone(), value.clone()]);
            }
        }
    }
    kept
}

/// `now`, with what is `wanted`.
pub(crate) fn changed(now: &Given, wanted: &Wanted) -> Given {
    let or = |new: &Option<String>, old: &Option<String>| new.clone().or_else(|| old.clone());
    Given {
        model: or(&wanted.model, &now.model),
        effort: or(&wanted.effort, &now.effort),
        permission_mode: or(&wanted.permission_mode, &now.permission_mode),
        left_in: now
            .left_in
            .clone()
            .filter(|_| wanted.permission_mode.is_none()),
        at: now.at,
    }
}

/// `options` without `name` and its value.
pub(crate) fn without(options: &[String], name: &str) -> Vec<String> {
    let mut kept = Vec::new();
    let mut words = options.iter();
    while let Some(word) = words.next() {
        if word == name {
            words.next();
        } else {
            kept.push(word.clone());
        }
    }
    kept
}

/// What is known of the place of an agent.
pub(crate) struct Ground<'a> {
    /// The main checkout of the repository it works in, as git says it.
    pub(crate) main_checkout: Option<&'a Path>,
    /// The settings of its own, when volee wrote some.
    pub(crate) settings: Option<PathBuf>,
    /// The folder Claude Code gave it for its temporary files, as its last start
    /// said it.
    pub(crate) job_dir: Option<String>,
}

/// How `agent` is stopped and started again with `new` instead of `now`. For a
/// change that is undone, `now` is what it had before that change, too.
pub(crate) fn plan(
    agent: &UiAgent,
    record: &LaunchRecord,
    ground: &Ground<'_>,
    now: &Given,
    new: &Given,
) -> Result<Plan, String> {
    // An older volee wrote nothing down: every worker of it had `-w`.
    let in_worktree = record.in_worktree.unwrap_or(record.kind == Place::Worker);
    let seat = record.seat.as_ref();
    let folder = if in_worktree {
        seat.map_or_else(|| agent.folder().to_owned(), |seat| seat.folder.clone())
    } else {
        record.cwd.clone()
    };
    let (from, worktree) = if in_worktree {
        let main = ground
            .main_checkout
            .ok_or_else(|| format!("git does not say what {} is part of", folder.display()))?;
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        // `-w` enters the worktree of this name there, or makes one: given for a
        // folder anywhere else, the agent would come back in an empty place.
        if name.is_empty() || !folder.ends_with(Path::new(WORKTREES).join(&name)) {
            return Err(format!(
                "its worktree {} is not where Claude Code looks for it",
                folder.display()
            ));
        }
        (main.to_owned(), Some(name))
    } else {
        (record.cwd.clone(), None)
    };
    let name = agent.name.clone().unwrap_or_else(|| record.name.clone());
    // The person can have renamed the session: its copy keeps that name.
    let renamed = agent.session_name.clone();
    let kept = without(&ours(&record.options), EFFORT);
    let options = |values: &Given| {
        let mut options = Vec::new();
        let mut add = |name: &str, value: Option<String>| {
            options.extend(value.into_iter().flat_map(|value| [name.to_owned(), value]));
        };
        add("-w", worktree.clone());
        add("--name", Some(renamed.as_ref().unwrap_or(&name).clone()));
        let settings = ground.settings.as_ref();
        add(
            "--settings",
            settings.map(|file| file.display().to_string()),
        );
        add("--model", values.model.clone());
        add(EFFORT, values.effort.clone());
        // One volee does not set is kept by the conversation.
        let mode = values.permission_mode.clone();
        add(
            "--permission-mode",
            mode.filter(|mode| MODES.contains(&mode.as_str())),
        );
        options.extend(kept.iter().cloned());
        options
    };
    let mut files: Vec<PathBuf> = ground.settings.iter().cloned().collect();
    let briefs = kept.windows(2).filter(|pair| pair[0] == BRIEF);
    files.extend(briefs.map(|pair| PathBuf::from(&pair[1])));
    Ok(Plan {
        session: agent.session_id.clone(),
        way: {
            let temporary = super::temporary::of(&agent.session_id, ground.job_dir.as_deref());
            super::way(record, &temporary)
        },
        job_dir: ground.job_dir.clone(),
        from,
        folder,
        // One of its own is not named by the seat, which says where it delivers.
        branch: seat
            .filter(|seat| !seat.own)
            .map(|seat| seat.branch.clone()),
        with: options(new),
        before: options(now),
        files,
        launch: record.id.clone(),
        name: name.clone(),
        renamed: renamed.clone(),
        ..Plan::default()
    })
}

/// Writes on `record` what the agent runs with now: a later `volee resume` gives
/// it again, but for the mode, which its conversation keeps. The mode the person
/// chose stays written when none is given: it is what the one of today is
/// compared with, at each change.
pub(crate) fn write_down(record: &mut LaunchRecord, given: &Given) {
    record.model.clone_from(&given.model);
    if given.permission_mode.is_some() {
        record.permission_mode.clone_from(&given.permission_mode);
    }
    record.options = without(&record.options, EFFORT);
    if let Some(effort) = &given.effort {
        record.options.extend([EFFORT.to_owned(), effort.clone()]);
    }
}

#[cfg(test)]
mod tests {
    use volee_proto::records::Seat;

    use super::*;
    use volee_proto::tune::Way;

    fn words(all: &str) -> Vec<String> {
        all.split_whitespace().map(str::to_owned).collect()
    }

    #[allow(clippy::unnecessary_wraps)] // As the fields hold it.
    fn some(word: &str) -> Option<String> {
        Some(word.to_owned())
    }

    fn worker() -> (UiAgent, LaunchRecord) {
        let agent = UiAgent {
            session_id: "s1".to_owned(),
            name: some("cart"),
            ..UiAgent::default()
        };
        let record = LaunchRecord {
            kind: Place::Worker,
            name: "cart".to_owned(),
            in_worktree: Some(true),
            model: some("haiku"),
            options: words("--effort low --append-system-prompt-file /state/briefs/cart.md"),
            seat: Some(Seat {
                branch: "mission/shop".to_owned(),
                folder: "/shop/.claude/worktrees/shop".into(),
                ..Seat::default()
            }),
            ..LaunchRecord::default()
        };
        (agent, record)
    }

    fn ground() -> Ground<'static> {
        Ground {
            main_checkout: Some(Path::new("/shop")),
            settings: Some("/state/briefs/cart.json".into()),
            job_dir: None,
        }
    }

    #[test]
    fn a_worker_comes_back_in_its_worktree_with_all_it_had() {
        let (agent, record) = worker();
        let now = current(&record, &RunsWith::default(), None);
        let wanted = Wanted {
            model: some("opus"),
            ..Wanted::default()
        };
        let plan = plan(&agent, &record, &ground(), &now, &changed(&now, &wanted)).unwrap();
        assert_eq!(plan.way, Way::Copy);
        assert_eq!(plan.from, Path::new("/shop"));
        assert_eq!(plan.branch, some("mission/shop"));
        assert_eq!(
            plan.with,
            words(
                "-w shop --name cart --settings /state/briefs/cart.json --model opus --effort low \
                 --append-system-prompt-file /state/briefs/cart.md"
            )
        );
        assert!(plan.before.join(" ").contains("--model haiku"));
        assert_eq!(
            plan.files,
            [
                PathBuf::from("/state/briefs/cart.json"),
                PathBuf::from("/state/briefs/cart.md")
            ]
        );
    }

    #[test]
    fn a_session_the_person_renamed_keeps_that_name() {
        let (agent, record) = worker();
        let agent = UiAgent {
            session_name: some("river question"),
            ..agent
        };
        let now = Given::default();
        let plan = plan(&agent, &record, &ground(), &now, &now).unwrap();
        for options in [&plan.with, &plan.before] {
            let at = options.iter().position(|o| o == "--name").unwrap();
            assert_eq!(options[at + 1], "river question");
        }
        assert_eq!((&*plan.name, plan.called()), ("cart", "river question"));
    }

    #[test]
    fn a_worktree_elsewhere_is_refused() {
        let (agent, mut record) = worker();
        record.seat = None;
        let agent = UiAgent {
            cwd: "/elsewhere/cart".into(),
            ..agent
        };
        let now = Given::default();
        assert!(plan(&agent, &record, &ground(), &now, &now).is_err());
        let nowhere = Ground {
            main_checkout: None,
            settings: None,
            job_dir: None,
        };
        let (agent, record) = worker();
        assert!(plan(&agent, &record, &nowhere, &now, &now).is_err());
    }

    #[test]
    fn a_lead_comes_back_where_it_was_launched() {
        let (agent, _) = worker();
        let record = LaunchRecord {
            kind: Place::Lead,
            cwd: "/home/dev".into(),
            in_worktree: Some(false),
            ..LaunchRecord::default()
        };
        let now = Given::default();
        // The folder of its temporary files is known and empty: nothing would go
        // with its session.
        let jobs = tempfile::tempdir().unwrap();
        let job = jobs.path().join("0a1b2c3d");
        std::fs::create_dir_all(job.join("tmp")).unwrap();
        let agent = UiAgent {
            session_id: "0a1b2c3d-0000".to_owned(),
            ..agent
        };
        let known = Ground {
            job_dir: Some(job.display().to_string()),
            ..ground()
        };
        let plan = plan(&agent, &record, &known, &now, &now).unwrap();
        assert_eq!(plan.way, Way::Same);
        assert_eq!(plan.job_dir, known.job_dir);
        assert_eq!(plan.from, Path::new("/home/dev"));
        // It holds something, or nothing says where it is: a copy.
        std::fs::write(job.join("tmp/draft"), "").unwrap();
        let holds = super::plan(&agent, &record, &known, &now, &now).unwrap();
        assert_eq!(holds.way, Way::Copy);
        let unknown = super::plan(&agent, &record, &ground(), &now, &now).unwrap();
        assert_eq!(unknown.way, Way::Copy);
        assert!(!plan.with.contains(&"-w".to_owned()));
    }

    #[test]
    fn what_it_runs_with_wins_over_what_was_asked_before() {
        let (_, record) = worker();
        let said = |value: &str| {
            let value = value.to_owned();
            Some(Said { value, at: 10 })
        };
        let turn = |model: &str| RunsWith {
            model: said(model),
            effort: said("high"),
            mode: said("bypassPermissions"),
        };
        let now = current(&record, &turn("claude-haiku-5-5"), None);
        assert_eq!(now.model, some("haiku"), "the alias stays");
        assert_eq!(now.effort, some("high"));
        let other = current(&record, &turn("claude-opus-5-6"), None);
        assert_eq!(other.model, some("claude-opus-5-6"));

        let since = Given {
            at: 20,
            ..Given::default()
        };
        let asked = current(&record, &turn("claude-opus-5-6"), Some(&since));
        assert_eq!(asked.model, some("haiku"), "no turn said it since");
    }

    #[test]
    fn a_hook_gives_no_mode() {
        let (_, mut record) = worker();
        let said = |mode: &str| Given {
            permission_mode: some(mode),
            effort: some("high"),
            ..Given::default()
        };
        let of = |record: &LaunchRecord, runs: &Given, given: Option<&Given>| {
            let granted = granted(record, runs, given);
            assert_eq!(granted.effort, some("high"));
            granted.permission_mode
        };
        assert_eq!(of(&record, &said("auto"), None), None, "nobody chose it");
        record.permission_mode = some("auto");
        assert_eq!(of(&record, &said("auto"), None), some("auto"));
        let silent = Given {
            permission_mode: None,
            ..said("")
        };
        assert_eq!(of(&record, &silent, None), some("auto"));
        // The person chose a narrower one in the session.
        assert_eq!(of(&record, &said("manual"), None), None);
        let narrowed = moved(&record, &said("manual"), None).unwrap();
        assert_eq!((&*narrowed.chosen, &*narrowed.now), ("auto", "manual"));
        assert_eq!(moved(&record, &said("auto"), None), None);
        assert_eq!(moved(&record, &silent, None), None);
        let changed = said("plan");
        let given = Some(&changed);
        assert_eq!(of(&record, &said("plan"), given), some("plan"));
        assert_eq!(of(&record, &said("auto"), given), None);
    }

    /// Chosen auto, moved to plan in the session: neither a change nor a second one
    /// loses that, before the first turn of the copy as after it.
    #[test]
    fn a_mode_changed_in_the_session_is_said_at_each_change() {
        let (_, mut record) = worker();
        record.permission_mode = some("auto");
        let turn = |mode: &str, at: i64| RunsWith {
            mode: Some(Said {
                value: mode.to_owned(),
                at,
            }),
            ..RunsWith::default()
        };
        let effort = Wanted {
            effort: some("high"),
            ..Wanted::default()
        };
        let mut given: Option<Given> = None;
        // Its hooks said plan; then a copy, which said nothing yet; then its turn.
        for said in [turn("plan", 10), RunsWith::default(), turn("plan", 90)] {
            let runs = current(&record, &said, given.as_ref());
            assert_eq!(runs.permission_mode, some("plan"));
            let moved = moved(&record, &runs, given.as_ref()).unwrap();
            assert_eq!((&*moved.chosen, &*moved.now), ("auto", "plan"));
            let gets = changed(&granted(&record, &runs, given.as_ref()), &effort);
            assert_eq!(gets.permission_mode, None, "its conversation keeps its own");
            write_down(&mut record, &gets);
            assert_eq!(record.permission_mode, some("auto"), "what was chosen");
            given = Some(Given { at: 20, ..gets });
        }
        // Chosen here, it is given, and there is nothing more to say.
        let runs = current(&record, &RunsWith::default(), given.as_ref());
        let plan = Wanted {
            permission_mode: some("manual"),
            ..Wanted::default()
        };
        let gets = changed(&granted(&record, &runs, given.as_ref()), &plan);
        assert_eq!(
            (&gets.permission_mode, &gets.left_in),
            (&some("manual"), &None)
        );
        write_down(&mut record, &gets);
        let runs = current(&record, &RunsWith::default(), Some(&gets));
        assert_eq!(moved(&record, &runs, Some(&gets)), None);
    }

    /// Nobody chose one at its launch: what its hooks said is not lost with the
    /// session it left, and is never given.
    #[test]
    fn a_mode_nobody_chose_is_known_after_a_change_and_not_given() {
        let (_, record) = worker();
        assert_eq!(record.permission_mode, None);
        for mode in ["auto", "bypassPermissions"] {
            let said = RunsWith {
                mode: Some(Said {
                    value: mode.to_owned(),
                    at: 10,
                }),
                ..RunsWith::default()
            };
            let gets = granted(&record, &current(&record, &said, None), None);
            assert_eq!((&gets.permission_mode, &gets.left_in), (&None, &some(mode)));
            // The copy said nothing yet, and a second change is asked.
            let given = Given { at: 20, ..gets };
            let runs = current(&record, &RunsWith::default(), Some(&given));
            assert_eq!(runs.permission_mode, some(mode));
            assert_eq!(moved(&record, &runs, Some(&given)), None);
            assert_eq!(granted(&record, &runs, Some(&given)).permission_mode, None);
        }
        let silent = current(&record, &RunsWith::default(), None);
        assert_eq!(
            granted(&record, &silent, None).left_in,
            None,
            "nothing said it"
        );
    }

    #[test]
    fn only_the_options_volee_writes_are_given_again() {
        let written = words(
            "--effort low --append-system-prompt-file /b/cart.md --add-dir=/web \
             --disallowedTools=Edit,Write,NotebookEdit",
        );
        assert_eq!(ours(&written), written);
        for other in [
            "--dangerously-skip-permissions",
            "--allow-dangerously-skip-permissions",
            "--permission-mode auto",
            "--permission-mode=auto",
            "--settings /mine.json",
            "--settings=/mine.json",
            "--mcp-config /mine.json",
            "--allowedTools=Bash",
            "--disallowedTools=Edit",
            "--add-dir /web",
            "--add-dir=web",
            "--effort=high",
            "--effort --dangerously-skip-permissions",
            "--append-system-prompt-file",
            "-- go on",
        ] {
            assert!(ours(&words(other)).is_empty(), "{other}");
            let (agent, mut record) = worker();
            record.options.extend(words(other));
            let now = Given::default();
            let plan = plan(&agent, &record, &ground(), &now, &now).unwrap();
            let (_, clean) = worker();
            let same = super::plan(&agent, &clean, &ground(), &now, &now).unwrap();
            assert_eq!(plan.with, same.with, "{other}");
        }
    }

    #[test]
    fn a_mode_volee_does_not_set_is_left_to_the_conversation() {
        let (agent, record) = worker();
        let now = Given {
            permission_mode: some("bypassPermissions"),
            ..Given::default()
        };
        let plan = plan(&agent, &record, &ground(), &now, &now).unwrap();
        assert!(!plan.with.contains(&"--permission-mode".to_owned()));
    }

    #[test]
    fn what_it_was_given_is_written_on_its_launch() {
        let (_, mut record) = worker();
        let given = Given {
            model: some("opus"),
            effort: some("high"),
            permission_mode: some("auto"),
            at: 1,
            ..Given::default()
        };
        write_down(&mut record, &given);
        assert_eq!(crate::missions::effort_of(&record), Some("high"));
        assert_eq!(
            record.options.iter().filter(|o| *o == "--effort").count(),
            1
        );
        assert_eq!(record.model, some("opus"));
        assert_eq!(record.permission_mode, some("auto"));
    }
}
