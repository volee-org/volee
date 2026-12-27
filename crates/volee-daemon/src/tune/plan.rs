//! The options an agent is started again with. Everything it had is given
//! again, since Claude Code replaces what it saved by what it is given.

use std::path::{Path, PathBuf};

use volee_proto::records::LaunchRecord;
use volee_proto::tune::{MODES, Wanted, Way};
use volee_proto::ui::{Place, UiAgent};

use super::change::Plan;
use super::kept::Given;
use crate::digest::{RunsWith, Said};

/// Where Claude Code makes the worktrees of `-w`, in the main checkout.
const WORKTREES: &str = ".claude/worktrees";

/// The option that names the instructions of an agent.
const BRIEF: &str = "--append-system-prompt-file";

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
        at: 0,
    };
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
        permission_mode: since(&turn.mode).or(asked.permission_mode),
        at: 0,
    }
}

/// `now`, with what is `wanted`.
pub(crate) fn changed(now: &Given, wanted: &Wanted) -> Given {
    let or = |new: &Option<String>, old: &Option<String>| new.clone().or_else(|| old.clone());
    Given {
        model: or(&wanted.model, &now.model),
        effort: or(&wanted.effort, &now.effort),
        permission_mode: or(&wanted.permission_mode, &now.permission_mode),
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
}

/// How `agent` is stopped and started again with `new` instead of `now`.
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
    let kept = without(&record.options, "--effort");
    let options = |values: &Given| {
        let mut options = Vec::new();
        let mut add = |name: &str, value: Option<String>| {
            options.extend(value.into_iter().flat_map(|value| [name.to_owned(), value]));
        };
        add("-w", worktree.clone());
        add("--name", Some(name.clone()));
        let settings = ground.settings.as_ref();
        add(
            "--settings",
            settings.map(|file| file.display().to_string()),
        );
        add("--model", values.model.clone());
        add("--effort", values.effort.clone());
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
        way: match record.in_worktree {
            Some(false) => Way::Same,
            _ => Way::Copy,
        },
        from,
        folder,
        // One of its own is not named by the seat, which says where it delivers.
        branch: seat
            .filter(|seat| !seat.own)
            .map(|seat| seat.branch.clone()),
        with: options(new),
        before: options(now),
        files,
        known: Vec::new(),
        name: name.clone(),
    })
}

/// Writes on `record` what the agent runs with now: a later `volee resume` gives
/// it again.
pub(crate) fn write_down(record: &mut LaunchRecord, given: &Given) {
    record.model.clone_from(&given.model);
    record.permission_mode.clone_from(&given.permission_mode);
    record.options = without(&record.options, "--effort");
    if let Some(effort) = &given.effort {
        record
            .options
            .extend(["--effort".to_owned(), effort.clone()]);
    }
}

#[cfg(test)]
mod tests {
    use volee_proto::records::Seat;

    use super::*;

    fn words(all: &str) -> Vec<String> {
        all.split_whitespace().map(str::to_owned).collect()
    }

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
        let plan = plan(&agent, &record, &ground(), &now, &now).unwrap();
        assert_eq!(plan.way, Way::Same);
        assert_eq!(plan.from, Path::new("/home/dev"));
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
