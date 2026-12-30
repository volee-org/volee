//! When the work an agent holds is handed over to another mission, and to
//! which one (ADR 0085). Pure: each answer comes from what git and the records
//! say, never from the words of an agent.

use volee_proto::letters::LetterState;
use volee_proto::mission::display_name;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::{Action, Origin, Step};

/// How many names of files a sentence gives.
const NAMED: usize = 5;

fn some(files: &[String]) -> String {
    let mut said = files.iter().take(NAMED).cloned().collect::<Vec<_>>();
    if files.len() > NAMED {
        said.push(format!("{} more", files.len() - NAMED));
    }
    said.join(", ")
}

fn commits(count: u32) -> String {
    format!("{count} commit{}", if count == 1 { "" } else { "s" })
}

/// The work an agent of a mission holds and that the mission did not deliver.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Left {
    /// The agent, by name.
    pub(crate) agent: String,
    /// The mission it is of, as people call it.
    pub(crate) from: String,
    /// How many commits nothing delivered.
    pub(crate) commits: u32,
    /// Whether it works in the worktree of the mission itself: what is left is
    /// then the branch of the mission, which its base lacks.
    pub(crate) in_mission_folder: bool,
    /// The files of its worktree that are not committed.
    pub(crate) dirty: Vec<String>,
    /// Whether a branch of a remote has its last commit.
    pub(crate) published: bool,
}

impl Left {
    /// What was read, in one line.
    pub(crate) fn says(&self) -> String {
        let where_ = if self.in_mission_folder {
            format!(
                "the branch of {} has {} its base lacks",
                self.from,
                commits(self.commits)
            )
        } else {
            format!(
                "{} holds {} that {} did not get",
                self.agent,
                commits(self.commits),
                self.from
            )
        };
        if self.published {
            where_
        } else {
            format!("{where_}, only on this machine")
        }
    }
}

/// Why a mission is sure to be where the work belongs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Sure {
    /// Its branch already has so many commits of that work.
    Holds(u32),
    /// An action the person asked in it, still open, names the mission the
    /// work is of as `<mission>/<number>`.
    Asked(u32),
}

/// An action of a mission that has the name of the one the work is of, and
/// proves nothing: it is said, quoted, and never followed alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hint {
    /// Its number.
    pub(crate) action: u32,
    /// The agent that asked it; `None` for the person, whose words only have
    /// the name as a word, or whose action is over.
    pub(crate) by: Option<String>,
    /// Its goal, cut.
    pub(crate) goal: String,
}

/// Another open mission with a branch in the same repository.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Target {
    /// The name it was opened with.
    pub(crate) name: String,
    /// What people call it.
    pub(crate) called: String,
    /// The fact that makes it sure, when there is one.
    pub(crate) sure: Option<Sure>,
    /// An action in it that has the name of the mission the work is of, and
    /// proves nothing.
    pub(crate) hinted: Option<Hint>,
    /// The files that conflict when its branch is brought into the work.
    pub(crate) conflicts: Vec<String>,
}

impl Target {
    /// Why this one, in a few words.
    pub(crate) fn because(&self, from: &str) -> String {
        match (&self.sure, &self.hinted) {
            (Some(Sure::Holds(count)), _) => {
                format!("its branch already has {} of what is left", commits(*count))
            }
            (Some(Sure::Asked(action)), _) => format!(
                "its action {action}, which you asked and is still open, names an action of {from}"
            ),
            (None, Some(hint)) => match &hint.by {
                Some(who) => format!(
                    "its action {} (\"{}\"), which {who} asked, names {from}: the word of an \
                     agent, not yours",
                    hint.action, hint.goal
                ),
                None => format!(
                    "its action {} (\"{}\"), which you asked, has the word {from}: a word \
                     proves nothing",
                    hint.action, hint.goal
                ),
            },
            (None, None) => "it is the only other open mission of this repository".to_owned(),
        }
    }
}

/// Whether `words` name `mission`: the name alone, or `<mission>/<number>`,
/// as a whole word. A part of a name is no name. With `numbered`, only the
/// second form: a name alone may be a plain word of the sentence.
pub(crate) fn names(words: &str, mission: &str, numbered: bool) -> bool {
    let trim: &[char] = &[
        '`', '"', '\'', '(', ')', '[', ']', '<', '>', ',', ';', ':', '.', '!', '?', '#',
    ];
    !mission.is_empty()
        && words.split_whitespace().any(|word| {
            let word = word.trim_matches(trim);
            let with_number = word.rsplit_once('/').filter(|(_, number)| {
                !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
            });
            (!numbered && word == mission) || with_number.is_some_and(|(name, _)| name == mission)
        })
}

/// How the key of an action that a hand over added starts.
pub(crate) const HANDED: &str = volee_proto::hand::KEY;

/// What the actions of a mission say of `from`. Sure: an action the person
/// asked, still open, that names it as `<mission>/<number>`. Anything else
/// that was asked and has its name is a hint: the word of an agent, a plain
/// word of the person, an action that is over. What an agent proposed says
/// nothing, and neither does an action volee wrote for an earlier hand over.
pub(crate) fn asked_in(actions: &[Action], from: &[&str]) -> (Option<u32>, Option<Hint>) {
    let words = |action: &Action| action.words.clone().unwrap_or_else(|| action.goal.clone());
    let has = |action: &Action, numbered: bool| {
        let words = words(action);
        from.iter().any(|name| names(&words, name, numbered))
    };
    let mut sure = None;
    let mut hinted = None;
    for action in actions {
        // One volee wrote for an earlier hand over is nobody's word about this one.
        let written = (action.key.as_deref()).is_some_and(|key| key.starts_with(HANDED));
        if written || action.origin != Origin::Asked || !has(action, false) {
            continue;
        }
        let open = action.state != Step::Done;
        if action.by.session.is_none() && open && has(action, true) {
            sure = sure.or(Some(action.id));
            continue;
        }
        let by = (action.by.session.as_ref())
            .map(|_| action.by.name.clone().unwrap_or_else(|| "an agent".into()));
        let goal: String = action.goal.chars().take(60).collect();
        hinted = hinted.or(Some(Hint {
            action: action.id,
            by,
            goal,
        }));
    }
    (sure, hinted)
}

/// Which mission the work goes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Chosen {
    /// One is sure by a fact: volee may hand over by itself.
    Sure(Target),
    /// One is possible and nothing proves it: it is proposed, and only the
    /// person's yes hands over.
    Candidate(Target),
    /// Several, and the person names one with the command.
    Several(Vec<String>),
}

/// Why nothing is handed over, in one sentence. Nothing was changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// No other open mission has a branch in this repository.
    NoTarget,
    /// Two missions are sure by a fact.
    TwoSure(Vec<String>),
    /// The mission named has no branch in the repository of the work.
    OtherProject(String),
    /// The mission named is the one the work is of.
    Same(String),
    /// The mission named is closed, or being closed.
    Closing(String),
    /// No open mission has that name.
    Unknown(String),
    /// The agent is not at rest: what holds it.
    Busy(String),
    /// The agent still does an action of its mission.
    StillDoes(String, u32),
    /// It leads or coordinates.
    NotAWorker(String),
    /// It was handed over already.
    Already(String, String),
    /// Nothing is left: all it has is delivered.
    NothingLeft(String),
    /// Refused by itself only: files that are not committed.
    Uncommitted(String, Vec<String>),
    /// Refused by itself only: bringing the branch in would conflict.
    Conflict(String, Vec<String>),
    /// Refused by itself only: the work is on no remote.
    Unpublished(String),
    /// git, or the list of the agents, did not answer.
    Unreadable(String),
}

impl Refusal {
    /// The sentence.
    pub(crate) fn says(&self) -> String {
        match self {
            Self::NoTarget => "no other open mission has a branch in this repository: the work \
                               stays where it is, to merge or to set aside"
                .to_owned(),
            Self::TwoSure(names) => format!(
                "{} could each take it, by a fact: name one with the command",
                names.join(" and ")
            ),
            Self::OtherProject(name) => format!(
                "the mission {name} has no branch in the repository of that work: nothing goes \
                 from one project to another"
            ),
            Self::Same(name) => format!("that work is of the mission {name} already"),
            Self::Closing(name) => format!("the mission {name} is closed, or being closed"),
            Self::Unknown(name) => format!("no open mission is called {name}"),
            Self::Busy(why) => format!("{why}: an agent is handed over only at rest"),
            Self::StillDoes(name, action) => format!(
                "{name} still does action {action} of its mission: say that it is done, or drop \
                 it, first"
            ),
            Self::NotAWorker(name) => format!(
                "{name} leads or coordinates: only an agent that does the work is handed over"
            ),
            Self::Already(name, to) => format!("{name} was handed over to {to} already"),
            Self::NothingLeft(name) => {
                format!("{name} holds nothing that its mission did not get")
            }
            Self::Uncommitted(name, files) => format!(
                "{name} has files that are not committed ({}): volee hands over alone only what \
                 is committed",
                some(files)
            ),
            Self::Conflict(to, files) => format!(
                "bringing the branch of {to} into that work conflicts in {}: volee hands over \
                 alone only what merges cleanly",
                some(files)
            ),
            Self::Unpublished(name) => format!(
                "the work of {name} is only on this machine, on no remote: volee hands over \
                 alone only what is pushed"
            ),
            Self::Unreadable(why) => format!("volee could not read it: {why}"),
        }
    }
}

/// The mission the work goes to, among `targets`: the other open missions with
/// a branch in the repository of the work.
pub(crate) fn choose(targets: &[Target]) -> Result<Chosen, Refusal> {
    let sure: Vec<&Target> = targets.iter().filter(|t| t.sure.is_some()).collect();
    match (&sure[..], targets) {
        ([one], _) => Ok(Chosen::Sure((*one).clone())),
        ([_, _, ..], _) => Err(Refusal::TwoSure(
            sure.iter().map(|target| target.called.clone()).collect(),
        )),
        ([], []) => Err(Refusal::NoTarget),
        ([], [one]) => Ok(Chosen::Candidate(one.clone())),
        ([], many) => {
            // One that an agent's action names is proposed before the others.
            let hinted: Vec<&Target> = many.iter().filter(|t| t.hinted.is_some()).collect();
            match hinted[..] {
                [one] => Ok(Chosen::Candidate(one.clone())),
                _ => Ok(Chosen::Several(
                    many.iter().map(|target| target.called.clone()).collect(),
                )),
            }
        }
    }
}

/// What volee refuses to do alone, and the person's yes passes: nothing of it
/// loses anything, since no commit moves.
pub(crate) fn alone(left: &Left, target: &Target) -> Result<(), Refusal> {
    if !left.dirty.is_empty() {
        return Err(Refusal::Uncommitted(left.agent.clone(), left.dirty.clone()));
    }
    if !target.conflicts.is_empty() {
        return Err(Refusal::Conflict(
            target.called.clone(),
            target.conflicts.clone(),
        ));
    }
    if !left.published {
        return Err(Refusal::Unpublished(left.agent.clone()));
    }
    Ok(())
}

/// Whether `agent` can be handed over now: it does the work, and nothing holds
/// it. For everybody, the person included: a record is never changed under an
/// agent that works or asks.
pub(crate) fn at_rest(agent: &UiAgent, snapshot: &Snapshot) -> Result<(), Refusal> {
    let name = display_name(agent);
    if agent.place != Place::Worker {
        return Err(Refusal::NotAWorker(name));
    }
    let busy = |why: &str| Err(Refusal::Busy(format!("{name} {why}")));
    if !agent.alive || agent.ended.is_some() {
        return busy("is not listed by Claude Code any more");
    }
    if agent.doubt.is_some() {
        return busy("may go on in another session, and nothing proves it");
    }
    let session = &agent.session_id;
    if (snapshot.decisions.iter()).any(|card| card.session_id == *session)
        || (snapshot.lapsed.iter()).any(|lapsed| lapsed.card.session_id == *session)
    {
        return busy("has a question or a permission that waits");
    }
    if agent.waits_for_person.is_some() || agent.asks_above.is_some() {
        return busy("waits for an answer");
    }
    if agent.interrupted.is_some() {
        return busy("was interrupted");
    }
    if agent.preparation.is_some() {
        return busy("is being prepared");
    }
    if (agent.letter.as_ref()).is_some_and(|letter| letter.state != LetterState::Arrived) {
        return busy("has a message on its way");
    }
    let rests = matches!(
        agent.state,
        Some(
            volee_core::state::AgentState::Idle
                | volee_core::state::AgentState::Done
                | volee_core::state::AgentState::Stopped
        )
    );
    let runs = agent.drones.iter().any(|drone| drone.ended_at.is_none());
    if !rests || runs || agent.crons.is_some() {
        return busy("works");
    }
    Ok(())
}

/// The action of its mission that the agent of `launch` still does, when it
/// has one: handing it over would leave that action with nobody.
pub(crate) fn still_does(actions: &[Action], launch: &str) -> Option<u32> {
    let its =
        |action: &&Action| action.agent.as_deref() == Some(launch) && action.state != Step::Done;
    actions.iter().find(its).map(|action| action.id)
}

#[cfg(test)]
mod tests {
    use volee_core::state::AgentState;
    use volee_proto::ui::{DecisionCard, WaitsForPerson};
    use volee_proto::work::Asker;

    use super::*;

    fn target(name: &str) -> Target {
        Target {
            name: name.to_owned(),
            called: name.to_owned(),
            ..Target::default()
        }
    }

    fn sure(name: &str) -> Target {
        Target {
            sure: Some(Sure::Holds(2)),
            ..target(name)
        }
    }

    fn action(id: u32, words: &str, origin: Origin, by: Asker) -> Action {
        Action {
            id,
            goal: words.to_owned(),
            origin,
            by,
            ..Action::default()
        }
    }

    fn worker() -> UiAgent {
        UiAgent {
            session_id: "s1".to_owned(),
            name: Some("wren".to_owned()),
            place: Place::Worker,
            alive: true,
            state: Some(AgentState::Idle),
            ..UiAgent::default()
        }
    }

    fn left() -> Left {
        Left {
            agent: "wren".to_owned(),
            from: "refunds".to_owned(),
            commits: 2,
            published: true,
            ..Left::default()
        }
    }

    #[test]
    fn a_mission_is_named_by_a_whole_word_or_with_an_action_number() {
        assert!(names("finish what refunds left", "refunds", false));
        assert!(names("take over `refunds/3`.", "refunds", false));
        assert!(names("(refunds)", "refunds", false));
        // A part of a name is no name, and a path is not an action.
        assert!(!names("the refunds-api module", "refunds", false));
        assert!(!names("src/refunds/mod.rs", "refunds", false));
        assert!(!names("refunds/three", "refunds", false));
        // With a number only: a name alone may be a plain word.
        assert!(names("take over `refunds/3`.", "refunds", true));
        assert!(!names("finish what refunds left", "refunds", true));
        assert!(!names("anything", "", false));
    }

    #[test]
    fn only_an_action_the_person_asked_makes_a_mission_sure() {
        let lead = Asker::agent("0123456789", "boss");
        let all = [
            action(1, "something else", Origin::Asked, Asker::person()),
            action(2, "go on from refunds", Origin::Proposed, Asker::person()),
            action(3, "go on from refunds/2", Origin::Asked, lead),
            action(4, "what refunds/1 left", Origin::Asked, Asker::person()),
        ];
        // The lead's is a hint, the person's is sure, what was proposed is nothing.
        let (sure, hinted) = asked_in(&all, &["refunds"]);
        assert_eq!(sure, Some(4));
        let hint = hinted.unwrap();
        assert_eq!((hint.action, hint.by.as_deref()), (3, Some("boss")));
        assert_eq!(asked_in(&all[..2], &["refunds"]), (None, None));
        // Any of its names counts.
        assert_eq!(asked_in(&all, &["shop-refunds", "refunds"]).0, Some(4));
        assert_eq!(asked_in(&all, &["carts"]), (None, None));
        // What volee wrote for an earlier hand over proves nothing.
        let written = Action {
            id: 9,
            goal: "Deliver what wren left of refunds: 1 commit".to_owned(),
            origin: Origin::Asked,
            key: Some(format!("{HANDED}l1:5")),
            ..Action::default()
        };
        assert_eq!(asked_in(&[written], &["refunds"]), (None, None));
    }

    /// A word is no proof: a mission called "tests", and the person once asked
    /// "run the tests" elsewhere. Only an open action of the person that names
    /// it as `<mission>/<number>` makes a mission sure.
    #[test]
    fn a_word_of_the_person_or_an_action_that_is_over_makes_no_mission_sure() {
        let asked = |id, words: &str| action(id, words, Origin::Asked, Asker::person());
        let word = asked(1, "run the tests before the merge");
        let (sure, hinted) = asked_in(&[word], &["tests"]);
        assert_eq!(
            (sure, hinted.map(|hint| (hint.action, hint.by))),
            (None, Some((1, None)))
        );
        let over = Action {
            state: Step::Done,
            ..asked(2, "take over tests/3")
        };
        assert_eq!(asked_in(&[over], &["tests"]).0, None);
        let open = asked(3, "take over tests/3");
        assert_eq!(asked_in(&[open], &["tests"]).0, Some(3));
    }

    #[test]
    fn one_sure_mission_is_chosen_and_two_are_refused() {
        assert_eq!(choose(&[]), Err(Refusal::NoTarget));
        let chosen = choose(&[target("carts"), sure("returns")]);
        assert_eq!(chosen, Ok(Chosen::Sure(sure("returns"))));
        let two = choose(&[sure("carts"), sure("returns"), target("other")]);
        assert_eq!(
            two,
            Err(Refusal::TwoSure(vec!["carts".into(), "returns".into()]))
        );
        assert!(two.unwrap_err().says().contains("carts and returns"));
    }

    #[test]
    fn with_none_sure_a_single_one_is_only_a_candidate_and_several_are_named() {
        assert_eq!(
            choose(&[target("carts")]),
            Ok(Chosen::Candidate(target("carts")))
        );
        assert_eq!(
            choose(&[target("carts"), target("returns")]),
            Ok(Chosen::Several(vec!["carts".into(), "returns".into()]))
        );
        // The word of an agent picks which one is proposed, and proves nothing.
        let hinted = Target {
            hinted: Some(Hint {
                action: 3,
                by: Some("boss".to_owned()),
                goal: String::new(),
            }),
            ..target("returns")
        };
        let chosen = choose(&[target("carts"), hinted.clone()]);
        assert_eq!(chosen, Ok(Chosen::Candidate(hinted.clone())));
        assert!(hinted.because("refunds").contains("the word of an agent"));
        let both = Target {
            hinted: Some(Hint {
                action: 1,
                by: Some("boss".to_owned()),
                goal: String::new(),
            }),
            ..target("carts")
        };
        assert!(matches!(
            choose(&[both, hinted]),
            Ok(Chosen::Several(names)) if names.len() == 2
        ));
    }

    #[test]
    fn alone_volee_hands_over_only_the_clean_case() {
        let to = target("returns");
        assert_eq!(alone(&left(), &to), Ok(()));
        let dirty = Left {
            dirty: vec!["src/a.rs".to_owned()],
            ..left()
        };
        let refused = alone(&dirty, &to).unwrap_err();
        assert!(refused.says().contains("not committed (src/a.rs)"));
        let conflicting = Target {
            conflicts: (0..7).map(|n| format!("f{n}.rs")).collect(),
            ..target("returns")
        };
        let refused = alone(&left(), &conflicting).unwrap_err();
        assert!(matches!(refused, Refusal::Conflict(..)));
        assert!(
            refused.says().contains("f4.rs, 2 more"),
            "{}",
            refused.says()
        );
        let local = Left {
            published: false,
            ..left()
        };
        assert_eq!(
            alone(&local, &to),
            Err(Refusal::Unpublished("wren".to_owned()))
        );
        assert!(local.says().ends_with("only on this machine"));
    }

    #[test]
    fn an_agent_is_handed_over_only_at_rest_and_only_when_it_does_the_work() {
        let snapshot = Snapshot::default();
        assert_eq!(at_rest(&worker(), &snapshot), Ok(()));
        let busy = |agent: &UiAgent, snapshot: &Snapshot, word: &str| {
            let refused = at_rest(agent, snapshot).unwrap_err();
            assert!(matches!(refused, Refusal::Busy(_)), "{refused:?}");
            assert!(refused.says().contains(word), "{}", refused.says());
            assert!(refused.says().ends_with("only at rest"));
        };
        let works = UiAgent {
            state: Some(AgentState::Working),
            ..worker()
        };
        busy(&works, &snapshot, "wren works");
        let waits = UiAgent {
            waits_for_person: Some(WaitsForPerson::default()),
            ..worker()
        };
        busy(&waits, &snapshot, "waits for an answer");
        let gone = UiAgent {
            alive: false,
            ..worker()
        };
        busy(&gone, &snapshot, "not listed");
        let card = serde_json::json!({
            "id": "d1", "kind": "permission", "session_id": "s1", "tool_name": "Bash",
            "summary": "ls", "tool_input": {}, "suggestions": [], "questions": null,
            "created_at": 1, "expires_at": 2,
        });
        let asks = Snapshot {
            decisions: vec![serde_json::from_value::<DecisionCard>(card).unwrap()],
            ..Snapshot::default()
        };
        busy(&worker(), &asks, "a question or a permission");
        let coordinator = UiAgent {
            place: Place::Mission,
            ..worker()
        };
        assert_eq!(
            at_rest(&coordinator, &snapshot),
            Err(Refusal::NotAWorker("wren".to_owned()))
        );
    }

    #[test]
    fn an_action_it_still_does_holds_the_agent_in_its_mission() {
        let mut doing = action(2, "build", Origin::Asked, Asker::person());
        (doing.state, doing.agent) = (Step::Doing, Some("l1".to_owned()));
        let mut done = doing.clone();
        (done.id, done.state) = (1, Step::Done);
        assert_eq!(still_does(&[done.clone(), doing], "l1"), Some(2));
        assert_eq!(still_does(&[done], "l1"), None);
        assert_eq!(
            Refusal::StillDoes("wren".into(), 2).says(),
            "wren still does action 2 of its mission: say that it is done, or drop it, first"
        );
    }

    #[test]
    fn what_is_left_is_said_with_its_number() {
        assert_eq!(
            left().says(),
            "wren holds 2 commits that refunds did not get"
        );
        let whole = Left {
            in_mission_folder: true,
            commits: 1,
            ..left()
        };
        assert_eq!(
            whole.says(),
            "the branch of refunds has 1 commit its base lacks"
        );
    }
}
