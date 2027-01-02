//! The one setting `practice` (ADR 0079): its three positions, the practices
//! it governs, the three scopes it is set for, and the pure function that says,
//! for one practice in one place, whether volee does it, proposes it or does
//! nothing, and why.
//!
//! **What is never automatic is not here.** Deleting work that is not proven to
//! be elsewhere, merging while a check is red or unknown, publishing, stopping
//! an agent that works, changing a permission mode, answering in the person's
//! place, and anything that cannot be undone (ADR 0079, section 2) need the
//! person's yes for that act, whatever this setting says. No answer of
//! [`Said::stance`] is a yes for one of them: code that does such an act asks
//! the person, and must not ask this module instead.

use serde::{Deserialize, Serialize};

/// What volee does with a practice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    /// volee does it, and writes it in the Journal with how to undo it.
    LookAfter,
    /// volee does nothing by itself: the same act is an advice, done on one key.
    Propose,
    /// Nothing is done, nothing is said.
    Never,
}

impl Position {
    /// The three, in the order they are asked.
    pub const ALL: [Self; 3] = [Self::LookAfter, Self::Propose, Self::Never];

    /// As a file says it.
    pub const fn word(self) -> &'static str {
        match self {
            Self::LookAfter => "look_after",
            Self::Propose => "propose",
            Self::Never => "never",
        }
    }

    /// As a person reads it.
    pub const fn says(self) -> &'static str {
        match self {
            Self::LookAfter => "volee looks after it",
            Self::Propose => "volee proposes",
            Self::Never => "never",
        }
    }

    /// The position a file names; `None` for any other word.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.word() == word)
    }
}

/// How much of a practice the setting governs (ADR 0079, section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// It protects the work: no setting turns it off.
    Forced,
    /// It is done under `look_after`, proposed under `propose`, absent under `never`.
    OnByDefault,
    /// It changes how the person works: said at a calm moment, and done unasked
    /// only where the person set this very practice to `look_after`.
    Advised,
    /// A measured fact that is shown to everybody: the setting says nothing of it.
    Fact,
}

/// One practice the setting knows by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Practice {
    /// Its name, in the files and in the window.
    pub name: &'static str,
    /// The class of what volee does of it by itself.
    pub class: Class,
    /// Whether it also has an advice beside what volee does by itself.
    pub advises: bool,
    /// The list it came with: one that a later volee adds is proposed to who
    /// answered before it was there.
    pub since: u16,
}

const fn practice(name: &'static str, class: Class, advises: bool) -> Practice {
    Practice {
        name,
        class,
        advises,
        since: 1,
    }
}

/// The list that this volee knows. It grows by one when a version adds a practice,
/// or changes what one of them does for who starts with it: [`THREE_LEVELS`].
pub const KNOWN: u16 = 2;

/// The list where the model by kind of task has three levels (ADR 0094, point 1).
pub const THREE_LEVELS: u16 = 2;

/// A session grown heavy.
pub const HEAVY_SESSION: &str = "heavy_session";
/// Model and effort by kind of task, at launch.
pub const MODEL_BY_TASK: &str = "model_by_task";
/// Reports that wake for nothing, and grouped reports.
pub const QUIET_REPORTS: &str = "quiet_reports";
/// A check that passes or fails, in each brief.
pub const CHECK_IN_BRIEF: &str = "check_in_brief";
/// The number of agents at work at once.
pub const AGENTS_AT_ONCE: &str = "agents_at_once";
/// Two agents on the same file.
pub const SAME_FILE: &str = "same_file";
/// Instructions too long.
pub const SHORT_INSTRUCTIONS: &str = "short_instructions";
/// The right window for the percentage of a context.
pub const RIGHT_WINDOW: &str = "right_window";
/// A stop by the quota.
pub const QUOTA_STOP: &str = "quota_stop";
/// A command that only waits.
pub const LONG_WAIT: &str = "long_wait";
/// A coordinator for a single worker.
pub const COORDINATOR_WORTH: &str = "coordinator_worth";
/// Merging finished work whose checks pass, without a key.
pub const AUTO_MERGE: &str = "auto_merge";
/// Guessed waits that grew old are set aside.
pub const OLD_GUESSED_WAITS: &str = "old_guessed_waits";
/// A mission that is finished is closed.
pub const CLOSE_FINISHED: &str = "close_finished";

/// An agent that says it is stuck after two failed tries: a fresh one is
/// proposed, with what was learnt.
pub const STUCK_AGENT: &str = "stuck_agent";

/// The machine agents share: whole test runs at once, and the disk. The next
/// action of a mission waits while they are too many.
pub const SHARE_MACHINE: &str = "share_machine";
/// The work an agent still holds when its mission ends goes to another mission,
/// with the agent.
pub const HAND_OVER: &str = "hand_over";

/// Every practice, in the order of ADR 0079, section 5.
pub const PRACTICES: &[Practice] = &[
    practice(HEAVY_SESSION, Class::OnByDefault, true),
    practice(MODEL_BY_TASK, Class::OnByDefault, false),
    practice(QUIET_REPORTS, Class::OnByDefault, false),
    practice(CHECK_IN_BRIEF, Class::OnByDefault, true),
    practice(AGENTS_AT_ONCE, Class::OnByDefault, false),
    practice(SAME_FILE, Class::Forced, false),
    practice(SHORT_INSTRUCTIONS, Class::Advised, true),
    practice(RIGHT_WINDOW, Class::Fact, false),
    practice(QUOTA_STOP, Class::OnByDefault, true),
    practice(LONG_WAIT, Class::Forced, false),
    practice(COORDINATOR_WORTH, Class::Advised, true),
    practice(AUTO_MERGE, Class::Advised, true),
    practice(OLD_GUESSED_WAITS, Class::OnByDefault, false),
    practice(CLOSE_FINISHED, Class::Advised, true),
    practice(STUCK_AGENT, Class::Advised, true),
    practice(SHARE_MACHINE, Class::Advised, true),
    practice(HAND_OVER, Class::Advised, true),
];

/// **Not in this version.** The practices the setting knows by name and that
/// nothing reads yet: no code does, proposes or says anything of them. They are
/// shown nowhere (the settings window, `volee practice`, the guided start) and
/// counted nowhere; setting one by its name is refused and writes nothing; a
/// position stored or written in `config.lua` for one is kept and ignored. A
/// practice leaves this list in the change that gives it a reader.
pub const NOT_IN_THIS_VERSION: &[&str] =
    &[CHECK_IN_BRIEF, SHORT_INSTRUCTIONS, RIGHT_WINDOW, LONG_WAIT];

/// What is answered to who sets a practice of [`NOT_IN_THIS_VERSION`] by its name.
pub fn not_in_this_version(name: &str) -> String {
    format!("{name} is not in this version of volee: nothing reads it yet, and nothing is written")
}

/// The practices that are shown and counted: all but [`NOT_IN_THIS_VERSION`].
pub fn shown() -> impl Iterator<Item = &'static Practice> {
    PRACTICES.iter().filter(|practice| practice.is_shown())
}

/// The practice named `name`.
pub fn find(name: &str) -> Option<&'static Practice> {
    PRACTICES.iter().find(|practice| practice.name == name)
}

impl Practice {
    /// Whether it is shown and may be set: not one of [`NOT_IN_THIS_VERSION`].
    pub fn is_shown(&self) -> bool {
        !NOT_IN_THIS_VERSION.contains(&self.name)
    }

    /// Whether a position can be chosen for it: a forced one and a fact have none.
    pub const fn is_chosen(&self) -> bool {
        matches!(self.class, Class::OnByDefault | Class::Advised)
    }
}

/// Which side of a practice is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// What volee does by itself under `look_after`. Of a practice that is only
    /// advised, it is the same as [`Part::Advice`].
    Act,
    /// What volee only says, unless this very practice was set to `look_after`.
    Advice,
}

/// What the setting is set for. The narrowest wins.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Everything.
    All,
    /// The project with this name.
    Project(String),
    /// The mission with this name.
    Mission(String),
}

impl Scope {
    /// In the words of a person.
    pub fn says(&self) -> String {
        match self {
            Self::All => "everything".to_owned(),
            Self::Project(name) => format!("the project {name}"),
            Self::Mission(name) => format!("the mission {name}"),
        }
    }
}

/// Who or what an advice is about: what a refusal is counted for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    /// The agent with this session id.
    Agent(String),
    /// The project with this name.
    Project(String),
    /// The mission with this name.
    Mission(String),
    /// The account of the person: what is about every agent at once.
    Account,
}

/// Where a position is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The person wrote it in `config.lua`.
    ConfigLua,
    /// It was chosen in volee.
    Chosen,
    /// The project is listed in `auto_merge_repos` of the personal `rules.lua`.
    RulesLua,
}

/// One position, as it holds once the files are put together (ADR 0066).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// What it is set for.
    pub scope: Scope,
    /// The practice set apart, by name; `None` for the position of the scope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice: Option<String>,
    /// The position.
    pub position: Position,
    /// Where it is written.
    pub source: Source,
    /// What `config.lua` says, when what was chosen in volee wins over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Position>,
}

/// Everything that is said of the setting.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// The positions that hold.
    #[serde(default)]
    pub entries: Vec<Entry>,
    /// The list that was known when the question was answered in volee
    /// ([`KNOWN`] then). A position written in `config.lua` covers every list.
    #[serde(default)]
    pub known: u16,
    /// Whether the question was put to somebody who updated, or answered elsewhere
    /// than in the guided start: it is not put twice.
    #[serde(default)]
    pub asked: bool,
    /// Why nothing can be told, when a file cannot be read: volee then does
    /// nothing new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    /// What a file says that is not understood, for the window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

/// The project of what volee is about to do. There is no way to say "none" by
/// leaving something out: whoever asks says which of these it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Project<'a> {
    /// It is about no project: the machine, the account, everything. Only what
    /// was said for everything, or for the mission, holds.
    Everything,
    /// This project.
    Named(&'a str),
    /// All of these, and no other: the most careful of what each one says holds
    /// (never, then propose, then look after).
    Several(&'a [String]),
    /// It belongs to a project, and volee does not know them all: these, and
    /// maybe others. The most careful of these holds, and volee never looks
    /// after it by itself: it proposes at most. Empty: none is known.
    NotSure(&'a [String]),
}

impl<'a> Project<'a> {
    /// The project of something that has one: `None` is one volee does not
    /// know, never "everything".
    pub fn of(name: Option<&'a str>) -> Self {
        name.map_or(Self::NotSure(&[]), Self::Named)
    }

    /// `None` is "everything": only for what is truly about no project (a lead
    /// in no repository, a screen that shows what is chosen, a call that names
    /// its own place). Whoever asks about an agent or a mission uses
    /// [`Self::of`] or [`Self::among`].
    pub fn or_everything(name: Option<&'a str>) -> Self {
        name.map_or(Self::Everything, Self::Named)
    }

    /// The projects of something that may be in several, all known.
    pub fn among(names: &'a [String]) -> Self {
        match names {
            [] => Self::NotSure(&[]),
            [one] => Self::Named(one),
            several => Self::Several(several),
        }
    }
}

/// Where volee asks: the project and the mission of what it is about to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place<'a> {
    /// Its project: see [`Project`].
    pub project: Project<'a>,
    /// The name of the mission, when there is one.
    pub mission: Option<&'a str>,
}

impl Place<'static> {
    /// What is about no project and no mission.
    pub const EVERYTHING: Self = Self {
        project: Project::Everything,
        mission: None,
    };
}

/// What volee does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// It does it, and writes it in the Journal with how to undo it.
    Do,
    /// It says it as an advice, and does it on the person's key.
    Propose,
    /// It does nothing and says nothing.
    Nothing,
}

/// Why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// It protects the work: no setting turns it off.
    Forced,
    /// It is a measured fact, shown to everybody.
    Fact,
    /// The question was not answered: nothing new is done, nothing new is said.
    NotChosen,
    /// A file cannot be read: nothing new until it can.
    Unreadable(String),
    /// This position holds here.
    Says(Entry),
    /// The practice came after the answer: it is proposed, whatever was answered.
    Newer(Entry),
    /// It was refused twice for this subject: it is not said again.
    Silenced,
}

/// The answer for one practice in one place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stance {
    /// What volee does.
    pub verdict: Verdict,
    /// Why.
    pub why: Why,
}

impl Stance {
    /// The position that holds, when one does.
    pub fn position(&self) -> Option<Position> {
        match &self.why {
            Why::Says(entry) => Some(entry.position),
            Why::Newer(_) => Some(Position::Propose),
            _ => None,
        }
    }

    /// Why, in a sentence, for the Journal and the window.
    pub fn because(&self) -> String {
        match &self.why {
            Why::Forced => "it protects the work: no setting turns it off".to_owned(),
            Why::Fact => "it is a measured fact, shown to everybody".to_owned(),
            Why::NotChosen => {
                "you have not chosen yet: volee does and says nothing new until you do".to_owned()
            }
            Why::Unreadable(file) => format!("{file}: nothing new until it can be read"),
            Why::Says(entry) => {
                let what = match &entry.practice {
                    Some(name) => format!("{name} is set apart for {}", entry.scope.says()),
                    None => format!("chosen for {}", entry.scope.says()),
                };
                let from = match entry.source {
                    Source::ConfigLua => "in config.lua",
                    Source::Chosen => "in volee",
                    Source::RulesLua => "by auto_merge_repos in rules.lua",
                };
                format!("{what}, {from}")
            }
            Why::Newer(_) => {
                "it came after your answer: it is proposed until you say always".to_owned()
            }
            Why::Silenced => "refused twice: not said again until you give it back".to_owned(),
        }
    }
}

impl Said {
    /// Whether the question has an answer: a position for everything.
    pub fn answered(&self) -> bool {
        (self.entries.iter()).any(|entry| entry.scope == Scope::All && entry.practice.is_none())
    }

    /// Whether the person started with the three levels of model: they answered
    /// the question in the guided start, with that list. False for who updates,
    /// for who never answered, and whenever nothing can be told: hard work then
    /// stays on the model it had (ADR 0094, point 1).
    pub fn starts_with_three_levels(&self) -> bool {
        self.unreadable.is_none() && !self.asked && self.known >= THREE_LEVELS && self.answered()
    }

    /// The entry of `practice` (`None`: of the scope itself) in the narrowest
    /// scope of `place` that has one.
    fn narrowest(&self, practice: Option<&str>, place: &Place<'_>) -> Option<&Entry> {
        let of = |scope: &Scope| {
            self.entries
                .iter()
                .find(|entry| entry.scope == *scope && entry.practice.as_deref() == practice)
        };
        let mission = place.mission.map(|name| Scope::Mission(name.to_owned()));
        let project = match place.project {
            Project::Named(name) => Some(Scope::Project(name.to_owned())),
            _ => None,
        };
        (mission.as_ref().and_then(of))
            .or_else(|| project.as_ref().and_then(of))
            .or_else(|| of(&Scope::All))
    }

    /// What volee does of `part` of `practice` in `place`, and why.
    ///
    /// A practice set apart by its name wins over the position of a scope, even
    /// of a narrower one: "never merge by itself", said for everything, is not
    /// undone by a project set to `look_after`. Between two of the same kind
    /// the narrowest wins. The position of a scope does what is on by default
    /// and only proposes what is advised; a practice set to `look_after` by its
    /// name is done.
    ///
    /// Never a yes for what ADR 0079, section 2, lists: see the head of this
    /// module.
    ///
    /// In several projects the most careful of them holds: a project that says
    /// never is not undone by what is said for everything, nor by its
    /// neighbour. When volee does not know every project of what it asks about,
    /// it never looks after it by itself: it proposes at most.
    pub fn stance(&self, practice: &Practice, part: Part, place: &Place<'_>) -> Stance {
        let one = |project| {
            let place = Place {
                project,
                mission: place.mission,
            };
            self.stance_in(practice, part, &place)
        };
        let (names, sure): (&[String], bool) = match place.project {
            Project::Everything | Project::Named(_) => return one(place.project),
            Project::Several(names) => (names, true),
            Project::NotSure(names) => (names, false),
        };
        // Nothing, then propose, then do: the lowest of them, and the first that
        // says it gives the why.
        let care = |stance: &Stance| match stance.verdict {
            Verdict::Nothing => 0,
            Verdict::Propose => 1,
            Verdict::Do => 2,
        };
        let mut all = names.iter().map(|name| one(Project::Named(name)));
        let first = all.next().unwrap_or_else(|| one(Project::Everything));
        let mut held = all.fold(first, |held, next| {
            if care(&next) < care(&held) {
                next
            } else {
                held
            }
        });
        // What protects the work, and a fact, ask for no setting.
        let settled = matches!(held.why, Why::Forced | Why::Fact);
        if !sure && !settled && held.verdict == Verdict::Do {
            held.verdict = Verdict::Propose;
        }
        held
    }

    /// [`Self::stance`] in one project, or in none.
    fn stance_in(&self, practice: &Practice, part: Part, place: &Place<'_>) -> Stance {
        let stance = |verdict, why| Stance { verdict, why };
        match practice.class {
            Class::Forced => return stance(Verdict::Do, Why::Forced),
            Class::Fact => return stance(Verdict::Do, Why::Fact),
            Class::OnByDefault | Class::Advised => {}
        }
        if let Some(why) = &self.unreadable {
            return stance(Verdict::Nothing, Why::Unreadable(why.clone()));
        }
        let advised = practice.class == Class::Advised || part == Part::Advice;
        if let Some(entry) = self.narrowest(Some(practice.name), place) {
            let verdict = match entry.position {
                Position::LookAfter => Verdict::Do,
                Position::Propose => Verdict::Propose,
                Position::Never => Verdict::Nothing,
            };
            return stance(verdict, Why::Says(entry.clone()));
        }
        let Some(entry) = self.narrowest(None, place) else {
            return stance(Verdict::Nothing, Why::NotChosen);
        };
        if entry.source == Source::Chosen && practice.since > self.known.max(1) {
            return stance(Verdict::Propose, Why::Newer(entry.clone()));
        }
        let verdict = match entry.position {
            Position::LookAfter if advised => Verdict::Propose,
            Position::LookAfter => Verdict::Do,
            Position::Propose => Verdict::Propose,
            Position::Never => Verdict::Nothing,
        };
        stance(verdict, Why::Says(entry.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(scope: Scope, practice: Option<&str>, position: Position) -> Entry {
        Entry {
            scope,
            practice: practice.map(str::to_owned),
            position,
            source: Source::Chosen,
            config: None,
        }
    }

    fn said(entries: Vec<Entry>) -> Said {
        Said {
            entries,
            known: KNOWN,
            ..Said::default()
        }
    }

    fn of(said: &Said, name: &str, part: Part, place: &Place<'_>) -> Verdict {
        said.stance(find(name).unwrap(), part, place).verdict
    }

    const NOWHERE: Place<'static> = Place {
        project: Project::Everything,
        mission: None,
    };

    fn in_projects<'a>(project: Project<'a>, mission: Option<&'a str>) -> Place<'a> {
        Place { project, mission }
    }

    /// Everything looks after the close of finished missions; `app` says never
    /// and `site` says propose.
    fn mixed() -> Said {
        said(vec![
            entry(Scope::All, None, Position::LookAfter),
            entry(Scope::All, Some(CLOSE_FINISHED), Position::LookAfter),
            entry(
                Scope::Project("app".to_owned()),
                Some(CLOSE_FINISHED),
                Position::Never,
            ),
            entry(
                Scope::Project("site".to_owned()),
                Some(CLOSE_FINISHED),
                Position::Propose,
            ),
        ])
    }

    #[test]
    fn never_on_a_project_wins_over_any_wider_setting_among_several_projects() {
        let said = mixed();
        let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let close = |project| {
            of(
                &said,
                CLOSE_FINISHED,
                Part::Act,
                &in_projects(project, Some("m")),
            )
        };
        // One project that says never, and the mission is in two: never.
        let both = names(&["site", "app"]);
        assert_eq!(close(Project::Several(&both)), Verdict::Nothing);
        // Propose and look after: propose.
        let careful = names(&["site", "tools"]);
        assert_eq!(close(Project::Several(&careful)), Verdict::Propose);
        // Every one of them looks after it: done.
        let free = names(&["tools", "docs"]);
        assert_eq!(close(Project::Several(&free)), Verdict::Do);
        // One project, as before.
        assert_eq!(close(Project::Named("app")), Verdict::Nothing);
        assert_eq!(close(Project::Named("tools")), Verdict::Do);
        assert_eq!(close(Project::among(&both)), Verdict::Nothing);
        assert_eq!(close(Project::among(&names(&["app"]))), Verdict::Nothing);
        // The why is that of the entry that decided.
        let stance = said.stance(
            find(CLOSE_FINISHED).unwrap(),
            Part::Act,
            &in_projects(Project::Several(&both), None),
        );
        assert!(
            matches!(&stance.why, Why::Says(entry)
            if entry.scope == Scope::Project("app".to_owned())),
            "{stance:?}"
        );
    }

    #[test]
    fn a_project_volee_does_not_know_is_never_looked_after_by_itself() {
        let all = mixed();
        let close = |project| {
            of(
                &all,
                CLOSE_FINISHED,
                Part::Act,
                &in_projects(project, Some("m")),
            )
        };
        // None is known: what everything says, and propose at most.
        assert_eq!(close(Project::NotSure(&[])), Verdict::Propose);
        assert_eq!(close(Project::of(None)), Verdict::Propose);
        assert_eq!(close(Project::among(&[])), Verdict::Propose);
        // One is known and looks after it, others may exist: propose at most.
        let known = vec!["tools".to_owned()];
        assert_eq!(close(Project::NotSure(&known)), Verdict::Propose);
        // One that is known says never: never.
        let never = vec!["tools".to_owned(), "app".to_owned()];
        assert_eq!(close(Project::NotSure(&never)), Verdict::Nothing);
        // Even a mission set apart by its name does not lift it.
        let mut by_name = mixed();
        (by_name.entries).push(entry(
            Scope::Mission("m".to_owned()),
            Some(CLOSE_FINISHED),
            Position::LookAfter,
        ));
        let stance = by_name.stance(
            find(CLOSE_FINISHED).unwrap(),
            Part::Act,
            &in_projects(Project::NotSure(&[]), Some("m")),
        );
        assert_eq!(stance.verdict, Verdict::Propose);
        // What is about no project keeps what everything says.
        assert_eq!(close(Project::Everything), Verdict::Do);
        assert_eq!(close(Project::or_everything(None)), Verdict::Do);
        // What protects the work and what is a fact need no project.
        for name in [SAME_FILE, RIGHT_WINDOW] {
            let place = in_projects(Project::NotSure(&[]), None);
            assert_eq!(of(&all, name, Part::Act, &place), Verdict::Do, "{name}");
        }
        // Never stays never.
        let off = said(vec![entry(Scope::All, None, Position::Never)]);
        let place = in_projects(Project::NotSure(&[]), None);
        assert_eq!(of(&off, QUIET_REPORTS, Part::Act, &place), Verdict::Nothing);
    }

    #[test]
    fn until_the_question_is_answered_nothing_new_is_done_or_said() {
        let nothing = Said::default();
        assert!(!nothing.answered());
        for practice in PRACTICES.iter().filter(|practice| practice.is_chosen()) {
            for part in [Part::Act, Part::Advice] {
                let stance = nothing.stance(practice, part, &NOWHERE);
                assert_eq!(
                    (stance.verdict, &stance.why),
                    (Verdict::Nothing, &Why::NotChosen),
                    "{}",
                    practice.name
                );
            }
        }
    }

    #[test]
    fn what_protects_the_work_and_what_is_a_fact_depend_on_no_position() {
        for said in [
            Said::default(),
            said(vec![entry(Scope::All, None, Position::Never)]),
            said(vec![entry(Scope::All, Some(SAME_FILE), Position::Never)]),
        ] {
            assert_eq!(of(&said, SAME_FILE, Part::Act, &NOWHERE), Verdict::Do);
            assert_eq!(of(&said, LONG_WAIT, Part::Act, &NOWHERE), Verdict::Do);
            assert_eq!(of(&said, RIGHT_WINDOW, Part::Act, &NOWHERE), Verdict::Do);
        }
    }

    #[test]
    fn each_position_does_proposes_or_does_nothing() {
        let at = |position| said(vec![entry(Scope::All, None, position)]);
        let look_after = at(Position::LookAfter);
        assert_eq!(
            of(&look_after, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Do
        );
        // What is advised is never done under the position of a scope.
        assert_eq!(
            of(&look_after, HEAVY_SESSION, Part::Advice, &NOWHERE),
            Verdict::Propose
        );
        assert_eq!(
            of(&look_after, AUTO_MERGE, Part::Act, &NOWHERE),
            Verdict::Propose
        );
        let propose = at(Position::Propose);
        assert_eq!(
            of(&propose, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Propose
        );
        let never = at(Position::Never);
        assert_eq!(
            of(&never, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Nothing
        );
        assert_eq!(
            of(&never, HEAVY_SESSION, Part::Advice, &NOWHERE),
            Verdict::Nothing
        );
    }

    #[test]
    fn the_narrowest_scope_wins() {
        let said = said(vec![
            entry(Scope::All, None, Position::LookAfter),
            entry(Scope::Project("app".into()), None, Position::Propose),
            entry(Scope::Mission("fix".into()), None, Position::Never),
        ]);
        let project = Place {
            project: Project::Named("app"),
            mission: None,
        };
        let mission = Place {
            project: Project::Named("app"),
            mission: Some("fix"),
        };
        let elsewhere = Place {
            project: Project::Named("other"),
            mission: Some("other"),
        };
        assert_eq!(of(&said, QUIET_REPORTS, Part::Act, &NOWHERE), Verdict::Do);
        assert_eq!(
            of(&said, QUIET_REPORTS, Part::Act, &project),
            Verdict::Propose
        );
        assert_eq!(
            of(&said, QUIET_REPORTS, Part::Act, &mission),
            Verdict::Nothing
        );
        assert_eq!(of(&said, QUIET_REPORTS, Part::Act, &elsewhere), Verdict::Do);
        let stance = said.stance(find(QUIET_REPORTS).unwrap(), Part::Act, &mission);
        assert_eq!(
            stance.because(),
            "chosen for the mission fix, in volee".to_owned()
        );
    }

    #[test]
    fn a_practice_set_apart_wins_over_the_position_of_a_narrower_scope() {
        let said = said(vec![
            entry(Scope::All, None, Position::LookAfter),
            entry(Scope::All, Some(QUIET_REPORTS), Position::Never),
            entry(Scope::Project("app".into()), None, Position::LookAfter),
        ]);
        let project = Place {
            project: Project::Named("app"),
            mission: None,
        };
        assert_eq!(
            of(&said, QUIET_REPORTS, Part::Act, &project),
            Verdict::Nothing
        );
        // The others are not given up.
        assert_eq!(of(&said, MODEL_BY_TASK, Part::Act, &project), Verdict::Do);
    }

    #[test]
    fn always_for_an_advice_sets_that_practice_apart_and_it_is_done() {
        let said = said(vec![
            entry(Scope::All, None, Position::Propose),
            entry(
                Scope::Project("app".into()),
                Some(AUTO_MERGE),
                Position::LookAfter,
            ),
        ]);
        let project = Place {
            project: Project::Named("app"),
            mission: None,
        };
        assert_eq!(of(&said, AUTO_MERGE, Part::Advice, &project), Verdict::Do);
        assert_eq!(
            of(&said, AUTO_MERGE, Part::Advice, &NOWHERE),
            Verdict::Propose
        );
        // A practice named with no answer to the question counts by itself.
        let alone = Said {
            entries: vec![entry(Scope::All, Some(AUTO_MERGE), Position::LookAfter)],
            ..Said::default()
        };
        assert!(!alone.answered());
        assert_eq!(of(&alone, AUTO_MERGE, Part::Advice, &NOWHERE), Verdict::Do);
        assert_eq!(
            of(&alone, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Nothing
        );
    }

    #[test]
    fn a_practice_that_came_after_the_answer_is_proposed_whatever_was_answered() {
        let later = Practice {
            since: KNOWN + 1,
            ..practice("later", Class::OnByDefault, false)
        };
        for position in Position::ALL {
            let said = said(vec![entry(Scope::All, None, position)]);
            let stance = said.stance(&later, Part::Act, &NOWHERE);
            assert_eq!(stance.verdict, Verdict::Propose, "{position:?}");
            assert_eq!(stance.position(), Some(Position::Propose));
        }
        // Written in config.lua, a position covers every list.
        let mut lua = entry(Scope::All, None, Position::Never);
        lua.source = Source::ConfigLua;
        let stance = said(vec![lua]).stance(&later, Part::Act, &NOWHERE);
        assert_eq!(stance.verdict, Verdict::Nothing);
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_nothing_new() {
        let said = Said {
            unreadable: Some("settings.json cannot be read".into()),
            ..said(vec![entry(Scope::All, None, Position::LookAfter)])
        };
        assert_eq!(
            of(&said, QUIET_REPORTS, Part::Act, &NOWHERE),
            Verdict::Nothing
        );
        assert_eq!(of(&said, SAME_FILE, Part::Act, &NOWHERE), Verdict::Do);
    }

    #[test]
    fn the_names_are_those_of_the_decision_and_none_is_twice() {
        let mut names: Vec<&str> = PRACTICES.iter().map(|practice| practice.name).collect();
        let all = names.len();
        assert!(all >= 14, "a practice is never taken away: {all}");
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all);
        assert!(names.iter().all(|name| find(name).is_some()));
        for position in Position::ALL {
            assert_eq!(Position::parse(position.word()), Some(position));
        }
        assert_eq!(Position::parse("always"), None);
    }

    /// What reads each practice that is shown: the file, and the name it asks the
    /// setting by. A practice with no reader is not shown ([`NOT_IN_THIS_VERSION`]):
    /// this test fails when the list grows without a reader or the mark, and when
    /// a reader no longer names its practice.
    const READERS: &[(&str, &str, &str)] = &[
        (
            HEAVY_SESSION,
            "volee-daemon/src/fresh/service.rs",
            "HEAVY_SESSION",
        ),
        (
            MODEL_BY_TASK,
            "volee-tui/src/launch/advice.rs",
            "MODEL_BY_TASK",
        ),
        (
            QUIET_REPORTS,
            "volee-daemon/src/reports.rs",
            "QUIET_REPORTS",
        ),
        (
            AGENTS_AT_ONCE,
            "volee-tui/src/launch/advice.rs",
            "AGENTS_AT_ONCE",
        ),
        (SAME_FILE, "volee-tui/src/launch/advice.rs", "SAME_FILE"),
        (
            COORDINATOR_WORTH,
            "volee-daemon/src/grow.rs",
            "COORDINATOR_WORTH",
        ),
        (
            AUTO_MERGE,
            "volee-daemon/src/actions/by_setting.rs",
            "AUTO_MERGE",
        ),
        (
            OLD_GUESSED_WAITS,
            "volee-daemon/src/by_itself.rs",
            "OLD_GUESSED_WAITS",
        ),
        (
            CLOSE_FINISHED,
            "volee-daemon/src/by_itself/close.rs",
            "CLOSE_FINISHED",
        ),
        (
            STUCK_AGENT,
            "volee-daemon/src/missions/stuck.rs",
            "STUCK_AGENT",
        ),
        (
            SHARE_MACHINE,
            "volee-daemon/src/by_itself/share.rs",
            "SHARE_MACHINE",
        ),
        (HAND_OVER, "volee-daemon/src/by_itself/hand.rs", "HAND_OVER"),
        (QUOTA_STOP, "volee-daemon/src/limit.rs", "QUOTA_STOP"),
    ];

    #[test]
    fn every_practice_that_is_shown_is_read_somewhere_or_bears_the_mark() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for practice in PRACTICES {
            let reader = READERS.iter().find(|(name, ..)| *name == practice.name);
            assert_eq!(
                reader.is_some(),
                practice.is_shown(),
                "{}: a practice is shown when it has a reader, and only then",
                practice.name
            );
            let Some((name, file, asks)) = reader else {
                continue;
            };
            let text = std::fs::read_to_string(crates.join(file)).unwrap();
            let asked = text.contains(&format!("find({asks})"))
                || text.contains(&format!("rule::{asks}"))
                || text.contains(&format!("practice::find({asks})"));
            assert!(asked, "{file} no longer asks the setting about {name}");
        }
        assert_eq!(shown().count(), READERS.len());
        assert_eq!(shown().count() + NOT_IN_THIS_VERSION.len(), PRACTICES.len());
        for name in NOT_IN_THIS_VERSION {
            assert!(
                find(name).is_some_and(|practice| !practice.is_shown()),
                "{name}"
            );
        }
    }
}
