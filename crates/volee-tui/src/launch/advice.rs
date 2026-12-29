//! The advice of a launch (ADR 0079): what volee says before an agent starts,
//! never imposed, each line with its reason. Each is a practice with its three
//! positions, and "never" shows nothing:
//!
//! - the model and the effort by the kind of task (`model_by_task`, 5.2): the
//!   form proposes them from the words and says why; one key keeps the
//!   person's own;
//! - the number of agents at once (`agents_at_once`, 5.5): above the named
//!   value, how many already work, and why it matters;
//! - files in common (`same_file`, 5.6): two agents of one repository whose
//!   tasks name the same file. Only what the words say: a path written in the
//!   task and a path written in an action somebody does. Nothing is guessed
//!   from a subject, a module or a name.
//!
//! Pure: the facts come from the snapshot the form was opened on.

use std::path::{Path, PathBuf};

use volee_core::practice::{self as rule, Part, Place, Said, Verdict, Why};
use volee_core::state::AgentState;
use volee_proto::ui::Snapshot;
use volee_proto::work::Step;

use super::{Kind, Request, Setup};

/// How many agents may work at once before a launch says so (`agents_at_once`
/// of ADR 0079, named values): the low end of the pages' "3-5", which no
/// measure contradicts or confirms. The same number as the brief's "three".
pub const AGENTS_AT_ONCE: usize = 3;

/// What somebody already does in a repository, in its own words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doing {
    /// The main checkout it is done in.
    pub repo: PathBuf,
    /// The mission it is an action of, and its number.
    pub mission: String,
    pub action: u32,
    /// The words of that action.
    pub words: String,
}

/// What is around a launch: the person's setting and what runs now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around {
    /// What the person chose for each practice.
    pub said: Said,
    /// How many agents work now: a turn that began and has not ended.
    pub at_work: usize,
    /// The actions somebody does now.
    pub doing: Vec<Doing>,
}

impl Around {
    /// What `snapshot` says is around a launch.
    pub fn of(snapshot: &Snapshot) -> Self {
        let works = |state: &Option<AgentState>| matches!(state, Some(AgentState::Working));
        let mut doing = Vec::new();
        for mission in snapshot.missions.iter().filter(|m| m.closed_on.is_none()) {
            for action in mission.actions.iter().filter(|a| a.state == Step::Doing) {
                // Where its agent is, when it is known; else every repository
                // of the mission.
                let agent = action.agent.as_ref().and_then(|id| {
                    let mut agents = snapshot.agents.iter();
                    agents.find(|agent| &agent.session_id == id)
                });
                for tree in &mission.trees {
                    let there = agent.is_none_or(|agent| {
                        agent.cwd.starts_with(&tree.repo) || agent.cwd.starts_with(&tree.folder)
                    });
                    if there {
                        doing.push(Doing {
                            repo: tree.repo.clone(),
                            mission: mission
                                .shown
                                .clone()
                                .unwrap_or_else(|| mission.name.clone()),
                            action: action.id,
                            words: action.words.clone().unwrap_or_else(|| action.goal.clone()),
                        });
                    }
                }
            }
        }
        Self {
            said: snapshot.practice.said.clone(),
            at_work: snapshot
                .agents
                .iter()
                .filter(|agent| agent.alive && works(&agent.state))
                .count(),
            doing,
        }
    }

    /// What volee does of `practice` for a launch in `place`.
    fn verdict(&self, practice: &str, part: Part, place: &Place<'_>) -> (Verdict, bool) {
        let Some(practice) = rule::find(practice) else {
            return (Verdict::Nothing, false);
        };
        let stance = self.said.stance(practice, part, place);
        // Whether somebody said "never" for it, here.
        let refused = stance.verdict == Verdict::Nothing && matches!(stance.why, Why::Says(_));
        (stance.verdict, refused)
    }

    /// Whether the model and the effort follow the words of a task here. They
    /// did before the setting existed, so only "never" stops it: then every
    /// launch has the person's own default (ADR 0079, 5.2).
    pub fn follows_the_words(&self, place: &Place<'_>) -> bool {
        !self.verdict(rule::MODEL_BY_TASK, Part::Act, place).1
    }
}

/// One line of advice: what was seen, with its number, and why it matters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Advice {
    /// The practice it is the advice of.
    pub practice: &'static str,
    /// What was seen.
    pub seen: String,
    /// Why it matters, in one line.
    pub why: String,
}

impl Advice {
    /// The line as a terminal prints it.
    pub fn line(&self) -> String {
        format!("{}: {}", self.seen, self.why)
    }
}

/// What a launch is, as far as its advice goes.
#[derive(Clone, Copy, Debug)]
pub struct Launch<'a> {
    /// The words of the task.
    pub task: &'a str,
    /// The repositories it works in.
    pub repos: &'a [PathBuf],
    /// The project, when one repository is chosen and it has a name.
    pub project: Option<&'a str>,
    /// The mission it joins.
    pub mission: Option<&'a str>,
    /// How many agents it starts now: none while nothing is chosen.
    pub starts: usize,
}

/// The advice of `launch`, in the order of ADR 0079: what protects the work
/// first.
pub fn advice(launch: &Launch<'_>, around: &Around) -> Vec<Advice> {
    let place = Place {
        project: launch.project,
        mission: launch.mission,
    };
    let mut said = Vec::new();
    // A notice that protects the work: no setting turns it off.
    if around.verdict(rule::SAME_FILE, Part::Act, &place).0 != Verdict::Nothing {
        said.extend(in_common(launch, around));
    }
    let after = around.at_work + launch.starts;
    let counted = around.verdict(rule::AGENTS_AT_ONCE, Part::Act, &place).0;
    if counted != Verdict::Nothing && launch.starts > 0 && after > AGENTS_AT_ONCE {
        let work = if around.at_work == 1 {
            "agent works"
        } else {
            "agents work"
        };
        said.push(Advice {
            practice: rule::AGENTS_AT_ONCE,
            seen: format!(
                "{} {work} now, this makes {after}, above {AGENTS_AT_ONCE}",
                around.at_work
            ),
            why: "each one draws on the same quota".to_owned(),
        });
    }
    said
}

/// What volee says of `request`, typed in a terminal: whether its model and
/// effort follow its words here, and the advice of the launch.
pub fn for_request(request: &Request, setup: &Setup, around: &Around) -> (bool, Vec<Advice>) {
    let repos: Vec<PathBuf> = request.repos.iter().map(|r| r.path.clone()).collect();
    let project = match request.repos.as_slice() {
        [only] if request.kind == Kind::Worker => {
            let mut known = setup.repos.iter();
            known
                .find(|repo| repo.path == only.path)
                .map(|repo| repo.name.as_str())
        }
        _ => None,
    };
    let place = Place {
        project,
        mission: request.mission.as_deref(),
    };
    let launch = Launch {
        task: request.words.as_deref().unwrap_or(&request.task),
        repos: &repos,
        project,
        mission: place.mission,
        starts: usize::from(request.kind != Kind::Lead),
    };
    (around.follows_the_words(&place), advice(&launch, around))
}

/// The files the task names that an action somebody does in the same
/// repository names too: one line per action.
fn in_common(launch: &Launch<'_>, around: &Around) -> Vec<Advice> {
    let mine = paths_in(launch.task);
    if mine.is_empty() {
        return Vec::new();
    }
    let mut said = Vec::new();
    for doing in &around.doing {
        if !launch.repos.contains(&doing.repo) {
            continue;
        }
        let theirs = paths_in(&doing.words);
        let both: Vec<&str> = mine
            .iter()
            .filter(|path| theirs.iter().any(|other| same(path, other)))
            .map(String::as_str)
            .collect();
        let Some(first) = both.first() else {
            continue;
        };
        let more = match both.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        let advice = Advice {
            practice: rule::SAME_FILE,
            seen: format!(
                "{first}{more} is also named in action {} of {}",
                doing.action, doing.mission
            ),
            why: "two agents on one file overwrite each other, so say whose it is".to_owned(),
        };
        if !said.contains(&advice) {
            said.push(advice);
        }
    }
    said
}

/// Whether two written paths are the same file or folder, or one holds the
/// other: whole names only, never a part of one.
fn same(one: &str, other: &str) -> bool {
    let (one, other) = (Path::new(one), Path::new(other));
    // A bare file name is the same as the end of a longer path.
    one == other
        || one.starts_with(other)
        || other.starts_with(one)
        || one.ends_with(other)
        || other.ends_with(one)
}

/// The paths `words` write: names joined by `/`, a folder that ends with one,
/// or a file name with an extension. What is not written is not there.
pub(crate) fn paths_in(words: &str) -> Vec<String> {
    let trim: &[char] = &[
        '`', '"', '\'', '(', ')', '[', ']', '<', '>', ',', ';', ':', '.', '!', '?',
    ];
    let mut paths: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        let word = word.trim_matches(trim).trim_start_matches("./");
        if word.contains("://") || word.starts_with('-') || word.starts_with('~') {
            continue;
        }
        let name = |part: &str| {
            let mut letters = part.chars();
            part.len() > 1
                && letters.all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
                && part.chars().any(char::is_alphabetic)
        };
        let parts: Vec<&str> = word.trim_matches('/').split('/').collect();
        let named = parts.iter().all(|part| name(part));
        let extension = |part: &str| {
            part.rsplit_once('.').is_some_and(|(stem, extension)| {
                // `e.g`, `i.e`: a stem of one letter is no file.
                stem.len() > 1
                    && (1..=5).contains(&extension.len())
                    && extension.chars().all(|c| c.is_ascii_lowercase())
            })
        };
        let last = parts.last().copied().unwrap_or_default();
        // `and/or` is two words: a path has three names, a file at its end,
        // or the `/` that ends a folder.
        let path =
            named && parts.len() > 1 && (parts.len() > 2 || extension(last) || word.ends_with('/'));
        let folder = named && parts.len() == 1 && word.ends_with('/');
        let file = named && parts.len() == 1 && extension(last);
        if (path || folder || file) && !paths.iter().any(|known| known == word) {
            paths.push(word.trim_matches('/').to_owned());
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use volee_core::practice::{Entry, Position, Scope, Source};

    fn said(position: Position) -> Said {
        Said {
            entries: vec![Entry {
                scope: Scope::All,
                practice: None,
                position,
                source: Source::Chosen,
                config: None,
            }],
            known: rule::KNOWN,
            ..Said::default()
        }
    }

    fn apart(mut said: Said, practice: &str, position: Position) -> Said {
        said.entries.push(Entry {
            scope: Scope::All,
            practice: Some(practice.to_owned()),
            position,
            source: Source::Chosen,
            config: None,
        });
        said
    }

    fn launch<'a>(task: &'a str, repos: &'a [PathBuf]) -> Launch<'a> {
        Launch {
            task,
            repos,
            project: Some("api"),
            mission: None,
            starts: 1,
        }
    }

    fn doing(words: &str) -> Doing {
        Doing {
            repo: "/code/api".into(),
            mission: "refunds".into(),
            action: 4,
            words: words.to_owned(),
        }
    }

    #[test]
    fn only_written_paths_are_paths() {
        let words = "Fix `crates/api/src/cart.rs`, then README.md and (src/lib.rs). See \
                     https://example.org/a/b.rs, e.g. the cart, version 0.32.0, and/or the docs.";
        assert_eq!(
            paths_in(words),
            ["crates/api/src/cart.rs", "README.md", "src/lib.rs"]
        );
        assert_eq!(
            paths_in("Make the cart faster and tidy the refunds"),
            [""; 0]
        );
    }

    #[test]
    fn a_file_named_in_two_tasks_of_one_repository_is_said_before_the_launch() {
        let repos = [PathBuf::from("/code/api")];
        let around = Around {
            said: said(Position::Never),
            doing: vec![
                doing("Rewrite src/cart.rs and its tests"),
                doing("Tidy the docs"),
                Doing {
                    repo: "/code/web".into(),
                    ..doing("Change cart.rs")
                },
            ],
            ..Around::default()
        };
        // Forced, as a notice: even "never" says it.
        let said = advice(&launch("Add a total to cart.rs", &repos), &around);
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].practice, rule::SAME_FILE);
        assert_eq!(
            said[0].line(),
            "cart.rs is also named in action 4 of refunds: two agents on one file overwrite \
             each other, so say whose it is"
        );
        // The same subject without a common path says nothing: no guess.
        assert_eq!(
            advice(&launch("Add a total to the cart", &repos), &around),
            []
        );
        // A folder holds its files; a part of a name is not a name.
        let folder = advice(&launch("Move everything in src/", &repos), &around);
        assert_eq!(folder.len(), 1, "{folder:?}");
        assert_eq!(advice(&launch("Change art.rs", &repos), &around), []);
    }

    #[test]
    fn above_the_named_value_the_number_of_agents_is_said_with_its_reason() {
        let repos = [PathBuf::from("/code/api")];
        let around = |at_work, position| Around {
            said: said(position),
            at_work,
            ..Around::default()
        };
        for position in [Position::LookAfter, Position::Propose] {
            assert_eq!(advice(&launch("x", &repos), &around(2, position)), []);
            let said = advice(&launch("x", &repos), &around(3, position));
            assert_eq!(
                said[0].line(),
                "3 agents work now, this makes 4, above 3: each one draws on the same quota"
            );
        }
        // "never" shows nothing, for all or for this practice alone.
        assert_eq!(
            advice(&launch("x", &repos), &around(9, Position::Never)),
            []
        );
        let one = Around {
            said: apart(
                said(Position::LookAfter),
                rule::AGENTS_AT_ONCE,
                Position::Never,
            ),
            at_work: 9,
            ..Around::default()
        };
        assert_eq!(advice(&launch("x", &repos), &one), []);
        // Nobody answered the question yet: nothing new is said.
        let unanswered = Around {
            at_work: 9,
            ..Around::default()
        };
        assert_eq!(advice(&launch("x", &repos), &unanswered), []);
        // Nothing chosen to start: nothing to count.
        let none = Launch {
            starts: 0,
            ..launch("x", &repos)
        };
        assert_eq!(advice(&none, &around(9, Position::Propose)), []);
    }

    #[test]
    fn the_model_follows_the_words_unless_somebody_said_never() {
        let place = Place::default();
        // As before the setting existed, while nobody answered.
        assert!(Around::default().follows_the_words(&place));
        for position in [Position::LookAfter, Position::Propose] {
            let around = Around {
                said: said(position),
                ..Around::default()
            };
            assert!(around.follows_the_words(&place));
        }
        let never = Around {
            said: said(Position::Never),
            ..Around::default()
        };
        assert!(!never.follows_the_words(&place));
        let one = Around {
            said: apart(
                said(Position::LookAfter),
                rule::MODEL_BY_TASK,
                Position::Never,
            ),
            ..Around::default()
        };
        assert!(!one.follows_the_words(&place));
    }
}
