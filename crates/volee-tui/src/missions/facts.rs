//! What a mission without a coordinator is on screen: with one agent, that
//! agent's own card and line; with several, a line of its own above them.

use unicode_width::UnicodeWidthStr;
use volee_proto::roles::RoleSource;
use volee_proto::ui::{Changes, MissionCard, Place, Snapshot, UiAgent};
use volee_proto::waits::ABOVE_FIRST_MS;
use volee_proto::work::{Action, Origin, Step, TreeCard, VersionCard};

use crate::app::{App, Status, TO_CLOSE};
use crate::draw::Work;

/// The start of the id of a mission shown above its agents: no session id
/// looks like this.
const NODE: &str = "\u{1}mission:";

/// Whether this line is a mission, and no agent.
pub(crate) fn is_node(agent: &UiAgent) -> bool {
    agent.session_id.starts_with(NODE)
}

/// Whether nobody was started to coordinate it: its agents, or the one it has,
/// are all there is to show.
fn stands_alone(card: &MissionCard) -> bool {
    card.no_session && card.closed_on.is_none()
}

/// Whether it works on a branch beside that of its mission, and hands its work
/// over there: that branch is then what its own is compared with.
fn on_its_own(agent: &UiAgent) -> bool {
    agent.branch.is_some() && agent.branch == agent.base
}

pub(super) fn works_for(agent: &UiAgent, card: &MissionCard) -> bool {
    agent.place == Place::Worker && agent.mission.as_ref() == Some(&card.name) && !is_node(agent)
}

const MERGED_IN_PART: &str = "Merged, but some of its work is not.";

/// Whether it is part of the mission: one of its agents, or the one that
/// coordinates them.
fn is_of(agent: &UiAgent, card: &MissionCard) -> bool {
    let place = matches!(agent.place, Place::Worker | Place::Mission);
    place && agent.mission.as_ref() == Some(&card.name) && !is_node(agent)
}

/// Whether the work on a branch is in the branch it goes into.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Landed {
    /// It is, in this one when it has a name.
    In(Option<String>),
    /// It is not.
    Not,
}

impl Landed {
    /// What git said of the branch of `agent`; `None` when that proves nothing,
    /// as for a branch that has nothing its base does not have.
    fn of(agent: &UiAgent) -> Option<Self> {
        let changes = agent.changes?;
        if changes.merged && agent.merged_commit.is_some() {
            let base = crate::draw::merged_into(agent);
            return Some(Self::In(base.map(str::to_owned)));
        }
        (changes.dirty || changes.ahead > 0 && !changes.merged).then_some(Self::Not)
    }
}

/// `shop-api, shop-web`, each once.
fn listed(mut repos: Vec<String>) -> String {
    repos.sort_unstable();
    repos.dedup();
    repos.join(", ")
}

/// Whether this agent is listed whatever the person reads or hides: it runs,
/// it is prepared, or the daemon keeps it.
fn stays(agent: &UiAgent) -> bool {
    let stopped = matches!(
        agent.state,
        Some(volee_core::AgentState::Stopped | volee_core::AgentState::Lost)
    );
    agent.kept || agent.preparation.is_some() || agent.alive && !stopped
}

/// The snapshot where every open mission has exactly one line: its coordinator,
/// or its only agent when that one is there to stay. A line of its own is added
/// for any other, with its agents under it, if it has some.
pub(crate) fn with_nodes(mut snapshot: Snapshot) -> Snapshot {
    let mut nodes = Vec::new();
    for card in snapshot.missions.iter().filter(|c| c.closed_on.is_none()) {
        let is_it = if card.no_session {
            let mut team = snapshot.agents.iter().filter(|a| works_for(a, card));
            team.next().is_some_and(stays) && team.next().is_none()
        } else {
            let mut agents = snapshot.agents.iter();
            agents.any(|a| coordinates(a, card) && (stays(a) || a.finished))
        };
        if is_it {
            under_linked(&mut snapshot.agents, card);
            continue;
        }
        let id = format!("{NODE}{}", card.name);
        for agent in &mut snapshot.agents {
            if works_for(agent, card) {
                agent.parent = Some(id.clone());
            }
        }
        let folder = card.trees.first().map(|tree| tree.folder.clone());
        nodes.push(UiAgent {
            session_id: id,
            name: Some(card.called().to_owned()),
            place: Place::Mission,
            parent: card.parent.clone(),
            mission: Some(card.name.clone()),
            objective: card.objective.clone(),
            repo: card.trees.first().and_then(|tree| folder_name(&tree.repo)),
            cwd: folder.unwrap_or_default(),
            // It has no session: nothing reads it as one that runs.
            kept: true,
            ..UiAgent::default()
        });
    }
    snapshot.agents.extend(nodes);
    snapshot
}

/// Puts the agents of a mission under the coordinator that was linked to it. Once its
/// session ended, or while another one is there too, their reports go to the lead: they
/// are its agents all the same. Of two coordinators, one is the line of the mission and
/// the other is under it: the same one as in the birds, by what never changes, so that no
/// card moves when one of them works or ends.
fn under_linked(agents: &mut [UiAgent], card: &MissionCard) {
    let there = agents.iter().filter(|a| coordinates(a, card));
    let there: Vec<String> = there.map(|a| a.session_id.clone()).collect();
    let chief = agents.iter().filter(|a| coordinates(a, card) && stays(a));
    let Some(chief) = chief.min_by_key(|a| &a.session_id) else {
        return;
    };
    let linked = matches!(
        chief.role_source,
        Some(RoleSource::Linked | RoleSource::Proposed)
    );
    let chief = chief.session_id.clone();
    for agent in agents.iter_mut().filter(|a| a.session_id != chief) {
        let above = agent.parent.as_ref().is_some_and(|p| there.contains(p));
        if coordinates(agent, card)
            || works_for(agent, card) && !above && (linked || there.len() > 1)
        {
            agent.parent = Some(chief.clone());
        }
    }
}

fn coordinates(agent: &UiAgent, card: &MissionCard) -> bool {
    agent.place == Place::Mission && agent.mission.as_ref() == Some(&card.name)
}

/// The agents and missions as the daemon says them: closing one acts on
/// sessions, and a line made here has none.
pub(crate) fn without_nodes(snapshot: &Snapshot) -> Snapshot {
    let mut snapshot = snapshot.clone();
    snapshot.agents.retain(|agent| !is_node(agent));
    snapshot
}

pub(crate) fn folder_name(path: &std::path::Path) -> Option<String> {
    path.file_name().map(|n| n.to_string_lossy().into_owned())
}

/// The name of a mission on screen: the one somebody gave it, with the version it
/// prepares beside, else that of the version, else the one it was opened with.
pub(crate) fn title_of(card: &MissionCard) -> String {
    let version = card.version.as_ref().map(|card| &card.version);
    let version = version.and_then(|v| Some(format!("{} {}", folder_name(&v.repo)?, v.number)));
    match (&card.shown, version) {
        (Some(name), Some(version)) => format!("{name} · {version}"),
        (None, Some(version)) => version,
        (_, None) => card.called().to_owned(),
    }
}

/// How many of its actions are done, in progress and not started, asked or
/// proposed. The release of a version is none of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    done: usize,
    doing: usize,
    next: usize,
}

impl Counts {
    pub(crate) fn of(card: &MissionCard) -> Self {
        let mut counts = Self::default();
        for action in card.actions.iter().filter(|a| !a.release) {
            match action.state {
                Step::Done => counts.done += 1,
                Step::Doing => counts.doing += 1,
                Step::Next => counts.next += 1,
            }
        }
        counts
    }

    /// `2 done · 1 doing · 1 next`, or `1 next` alone within less than that;
    /// nothing for a mission of one action, which its state already says.
    pub(crate) fn words(self, next: &str, room: usize) -> String {
        let all = [
            (self.done, "done"),
            (self.doing, "doing"),
            (self.next, next),
        ];
        if self.done + self.doing + self.next < 2 {
            return String::new();
        }
        let some = all.iter().filter(|(n, _)| *n > 0);
        let words: Vec<String> = some.map(|(n, word)| format!("{n} {word}")).collect();
        let words = words.join(" · ");
        if words.chars().count() <= room {
            return words;
        }
        self.next_words(next)
            .filter(|words| words.len() <= room)
            .unwrap_or_default()
    }

    /// `2 next`, when something is.
    fn next_words(self, next: &str) -> Option<String> {
        (self.next > 0).then(|| format!("{} {next}", self.next))
    }
}

/// How many actions were proposed and never chosen.
pub(crate) fn proposals(card: &MissionCard) -> usize {
    let left = |a: &&Action| {
        a.origin == Origin::Proposed && a.state == Step::Next && a.started_by.is_none()
    };
    card.actions.iter().filter(left).count()
}

impl App {
    /// The open mission `agent` works for, when nobody coordinates it, or the
    /// one this line was made for.
    pub(crate) fn mission_of(&self, agent: &UiAgent) -> Option<&MissionCard> {
        let name = agent.mission.as_ref()?;
        self.snapshot
            .missions
            .iter()
            .find(|card| &card.name == name && card.closed_on.is_none())
            .filter(|card| is_node(agent) || stands_alone(card) && works_for(agent, card))
    }

    /// The open mission this line is, one with a coordinator too.
    pub(crate) fn card_of(&self, agent: &UiAgent) -> Option<&MissionCard> {
        self.mission_shown(agent).or_else(|| {
            let name = agent.mission.as_ref();
            let name = name.filter(|_| agent.place == Place::Mission)?;
            self.card(name)
        })
    }

    /// What is known of the work of a mission on the branch it has in each
    /// repository, with the name of that repository.
    fn landings(&self, card: &MissionCard) -> Vec<(String, Option<Landed>)> {
        if card.trees.is_empty() {
            // Of before a mission had a branch: each agent has its own.
            let team = self.snapshot.agents.iter().filter(|a| works_for(a, card));
            let wrote = team.filter(|a| a.wrote || Landed::of(a).is_some());
            return wrote
                .map(|a| (a.repo.clone().unwrap_or_default(), Landed::of(a)))
                .collect();
        }
        let shown = card.trees.iter().filter(|tree| tree.shown);
        shown
            .map(|tree| {
                let landed = self.reads(card, tree).and_then(Landed::of);
                (folder_name(&tree.repo).unwrap_or_default(), landed)
            })
            .collect()
    }

    /// The agent whose numbers are those of the branch `tree`: it works, or
    /// worked, right on it. Whoever coordinates the mission may be that one.
    pub(super) fn reads(&self, card: &MissionCard, tree: &TreeCard) -> Option<&UiAgent> {
        let repo = folder_name(&tree.repo);
        // The branch has the same name in every repository of the mission.
        let names = card.trees.iter().map(|tree| folder_name(&tree.repo));
        let one = names.filter(|name| *name == repo).count() == 1;
        let here = |a: &UiAgent| {
            a.folder().starts_with(&tree.folder) || card.trees.len() == 1 || one && a.repo == repo
        };
        let on = |a: &&UiAgent| {
            is_of(a, card)
                && !on_its_own(a)
                && a.changes.is_some()
                && a.branch.as_ref() == Some(&tree.branch)
                && here(a)
        };
        let team = self.snapshot.agents.iter().filter(on);
        team.max_by_key(|a| (a.alive, a.since))
    }

    /// Whether an agent of the mission has something that is not on its
    /// branches: a change not committed, or a commit it did not deliver. Whoever
    /// coordinates it counts when it is on one of them.
    fn holds_work(&self, card: &MissionCard) -> bool {
        let on = |a: &UiAgent| {
            let mut trees = card.trees.iter();
            let its = |t: &TreeCard| a.branch.as_ref() == Some(&t.branch) && !on_its_own(a);
            card.trees.is_empty() || trees.any(its)
        };
        let left = |a: &UiAgent, c: Changes| c.dirty || c.ahead > 0 && !c.merged && !on(a);
        let mut shown = card.trees.iter().filter(|tree| tree.shown);
        let mut team = self.snapshot.agents.iter().filter(|a| works_for(a, card));
        team.any(|a| a.changes.is_some_and(|changes| left(a, changes)))
            || shown.any(|tree| {
                let changes = self.reads(card, tree).and_then(|a| a.changes);
                changes.is_some_and(|changes| changes.dirty)
            })
    }

    /// Whether nothing is missing for its merge, all of it known: every action is
    /// done, nobody works or waits, whoever coordinates it included, everything is
    /// committed and delivered, and a version has its tests.
    fn is_ready(&self, card: &MissionCard) -> bool {
        let mut asked = card.actions.iter().filter(|a| !a.release);
        let done = asked.clone().any(|a| a.state == Step::Done)
            && asked.all(|a| a.state == Step::Done || super::doer::is_offered(a));
        let rests = |a: &UiAgent| {
            let status = self.own_status(a);
            status != Status::Working
                && !status.waits_for_you()
                && crate::draw::zoom::running(a) == 0
        };
        let known = |a: &UiAgent| a.place != Place::Worker || a.changes.is_some();
        let work = self.landings(card);
        // An agent that is stuck on the last of them did not do it.
        let stuck = newest_result(card).is_some_and(|a| a.stuck);
        done && !stuck
            && !work.is_empty()
            && work.iter().all(|(_, w)| *w == Some(Landed::Not))
            && !self.holds_work(card)
            && self
                .snapshot
                .agents
                .iter()
                .filter(|a| is_of(a, card))
                .all(|a| rests(a) && known(a))
            && card.version.as_ref().is_none_or(VersionCard::ready)
    }

    /// What became of the work of a mission, in a sentence, in every repository
    /// it has a branch in. Only what is known: nobody reads the branch of a
    /// mission once those who worked right on it are gone, and nothing is said of
    /// it then.
    pub(crate) fn published(&self, card: &MissionCard) -> Option<String> {
        const NOT: &str = "Not published yet.";
        let version = card.version.as_ref();
        let number = version.map(|version| version.version.number.as_str());
        if let Some(number) = number.filter(|_| version.is_some_and(VersionCard::released)) {
            return Some(format!("Published, {number}."));
        }
        let (mut merged, mut open, mut unknown) = (Vec::new(), Vec::new(), 0);
        let mut into = Vec::new();
        for (repo, landed) in self.landings(card) {
            match landed {
                Some(Landed::In(base)) => {
                    merged.push(repo);
                    into.push(base);
                }
                Some(Landed::Not) => open.push(repo),
                None => unknown += 1,
            }
        }
        let held = self.holds_work(card);
        let said = if merged.is_empty() {
            if open.is_empty() {
                return None;
            } else if self.is_ready(card) {
                "Ready to merge.".to_owned()
            } else if unknown > 0 && !open.is_empty() {
                format!("Not published yet in {}.", listed(open))
            } else {
                NOT.to_owned()
            }
        } else if merged.iter().any(|repo| open.contains(repo)) {
            // Two branches in one repository: neither can be named.
            NOT.to_owned()
        } else if !open.is_empty() {
            format!("Merged in {}, not in {}.", listed(merged), listed(open))
        } else if unknown > 0 {
            format!("Merged in {}.", listed(merged))
        } else if held {
            MERGED_IN_PART.to_owned()
        } else if let Some(number) = number {
            format!("Merged, {number}.")
        } else {
            let base = into.pop().flatten();
            let base = base.filter(|base| into.iter().all(|other| other.as_ref() == Some(base)));
            base.map_or_else(
                || "Merged.".to_owned(),
                |base| format!("Merged into {base}."),
            )
        };
        Some(said)
    }

    /// The same for one of its branches, beside its name.
    pub(crate) fn published_in(&self, card: &MissionCard, tree: &TreeCard) -> Option<String> {
        if card.trees.iter().filter(|tree| tree.shown).count() < 2 {
            return self.published(card);
        }
        let on_it = self.reads(card, tree)?;
        let dirty = on_it.changes.is_some_and(|changes| changes.dirty);
        Some(match Landed::of(on_it)? {
            Landed::In(_) if dirty => MERGED_IN_PART.to_owned(),
            Landed::In(Some(base)) => format!("Merged into {base}."),
            Landed::In(None) => "Merged.".to_owned(),
            Landed::Not if self.is_ready(card) => "Ready to merge.".to_owned(),
            Landed::Not => "Not published yet.".to_owned(),
        })
    }

    /// The mission this line is: the one its only agent works for, or the one
    /// written above its agents.
    pub(crate) fn mission_shown(&self, agent: &UiAgent) -> Option<&MissionCard> {
        let card = self.mission_of(agent)?;
        // Under its line, it is one of several.
        let one = agent.parent.as_deref().is_none_or(|p| !p.starts_with(NODE));
        one.then_some(card)
    }

    /// The line that is this mission now: another agent may have taken over, or
    /// several work for it.
    pub(crate) fn line_of(&self, mission: &str) -> Option<&UiAgent> {
        let mut agents = self.snapshot.agents.iter();
        agents.find(|a| self.mission_shown(a).is_some_and(|c| c.name == mission))
    }

    /// The same, with a coordinator too.
    pub(crate) fn line_or_coordinator_of(&self, mission: &str) -> Option<&UiAgent> {
        let mut agents = self.snapshot.agents.iter();
        self.line_of(mission).or_else(|| {
            agents.find(|a| a.place == Place::Mission && a.mission.as_deref() == Some(mission))
        })
    }

    /// The agent that volee tells when an action of `card` has nobody, while it is there:
    /// its coordinator, else the lead that asked for the mission.
    fn told_first(&self, card: &MissionCard) -> Option<&UiAgent> {
        let above = if card.no_session {
            self.agent(card.parent.as_deref()?)
        } else {
            self.line_or_coordinator_of(&card.name)
        };
        above.filter(|agent| {
            let gone = matches!(
                agent.state,
                Some(volee_core::AgentState::Stopped | volee_core::AgentState::Lost)
            );
            agent.alive && agent.ended.is_none() && !gone
        })
    }

    /// The actions of `card` that nobody has, once they are for the person: whoever is
    /// above has them first, as a question that ends a turn (ADR 0065).
    pub(crate) fn unassigned_in(&self, card: &MissionCard) -> Vec<u32> {
        let above = self.told_first(card).is_some();
        // Without the time, who is above was not told yet.
        let had_time = |at: i64| self.now - at >= ABOVE_FIRST_MS;
        let lost = card.actions.iter();
        lost.filter(|action| action.nobody_has_it().is_some())
            .filter(|action| !above || action.nobody_at.is_some_and(had_time))
            .map(|action| action.id)
            .collect()
    }

    /// Whether it was all of an open mission, wrote something, stopped, and has
    /// nobody that runs above it: the daemon judges the rest.
    pub(crate) fn left_whole(&self, agent: &UiAgent) -> bool {
        let above = agent.parent.as_deref().and_then(|id| self.agent(id));
        !agent.alive
            && agent.wrote
            && self.mission_shown(agent).is_some()
            && above.is_none_or(|above| !above.alive)
    }

    /// Whether this line is a mission: a coordinator, or [`App::mission_shown`].
    pub(crate) fn is_mission(&self, agent: &UiAgent) -> bool {
        agent.place == Place::Mission && !self.second(agent) || self.mission_shown(agent).is_some()
    }

    /// Whether another coordinator of its mission is the line of that mission.
    pub(crate) fn second(&self, agent: &UiAgent) -> bool {
        let above = agent.parent.as_deref().and_then(|id| self.agent(id));
        agent.place == Place::Mission
            && above.is_some_and(|a| a.place == Place::Mission && a.mission == agent.mission)
    }

    /// Whether it carries the mark of what others hang from: a lead or a
    /// mission.
    pub(crate) fn leads(&self, agent: &UiAgent) -> bool {
        agent.place == Place::Lead || self.is_mission(agent)
    }

    /// The name a line has: that of the mission it is, else the agent's. The
    /// session of a coordinator keeps its name when its mission is given another
    /// one: its line has the new one.
    pub(crate) fn title(&self, agent: &UiAgent) -> String {
        let renamed = || {
            let name = agent.mission.as_deref();
            let name = name.filter(|_| agent.place == Place::Mission)?;
            self.card(name).filter(|card| card.shown.is_some())
        };
        self.mission_shown(agent)
            .or_else(renamed)
            .map_or_else(|| Self::name(agent), title_of)
    }

    /// What people call the mission opened as `name` (ADR 0068).
    pub(crate) fn mission_called<'a>(&'a self, name: &'a str) -> &'a str {
        volee_proto::mission::called(&self.snapshot.missions, name)
    }

    /// The same for the mission of `agent`, empty when it has none.
    pub(crate) fn mission_named<'a>(&'a self, agent: &'a UiAgent) -> &'a str {
        let name = agent.mission.as_deref();
        name.map_or("", |name| self.mission_called(name))
    }

    /// The branch of an agent, once something is written on it: before that,
    /// nobody has to be told that a mission has one.
    pub(crate) fn branch_of<'a>(&self, agent: &'a UiAgent) -> Option<&'a str> {
        let branch = agent.branch.as_deref()?;
        let hidden = |card: &&MissionCard| {
            Some(&card.name) == agent.mission.as_ref()
                && card.trees.iter().any(|t| t.branch == branch && !t.shown)
        };
        let cards = &self.snapshot.missions;
        (!cards.iter().any(|card| hidden(&card))).then_some(branch)
    }

    /// What git says of its work, within `width` columns; nothing before
    /// something is written on the branch of its mission.
    pub(crate) fn changes_of(&self, agent: &UiAgent, width: u16) -> Work {
        if agent.branch.is_some() && self.branch_of(agent).is_none() {
            return Work::default();
        }
        self.work_of(agent, width)
    }

    /// The same, wherever it is. In a mission nobody coordinates, nobody ends an
    /// agent because it handed its work over, and its work is in no base yet:
    /// the numbers of the mission are said where the mission is.
    pub(crate) fn work_of(&self, agent: &UiAgent, width: u16) -> Work {
        let Some(card) = self.mission_of(agent) else {
            return crate::draw::changes_within(agent, width);
        };
        if is_node(agent) || self.mission_shown(agent).is_some() && !on_its_own(agent) {
            let line = agent;
            return self.work_on(card).map_or_else(Work::default, |agent| {
                let on_mission = None;
                let agent = UiAgent {
                    on_mission,
                    ..agent.clone()
                };
                let said = crate::draw::changes_within(&agent, width);
                // A line above its agents says only what there is.
                if is_node(line) && said.text == "no commit" {
                    return Work::default();
                }
                said
            });
        }
        let clean = |c: Changes| c.files == 0 && c.ahead == 0 && !c.dirty;
        match &agent.branch {
            Some(branch)
                if on_its_own(agent) && agent.wrote && agent.changes.is_some_and(clean) =>
            {
                format!("in {branch}").into()
            }
            _ => crate::draw::changes_within(agent, width),
        }
    }

    /// The agent that works, or worked, right on the branch of the mission: its
    /// numbers are those of the mission.
    pub(crate) fn work_on(&self, card: &MissionCard) -> Option<&UiAgent> {
        // One linked to it by hand is on a branch the mission knows nothing of.
        let known = |a: &UiAgent| {
            let mut trees = card.trees.iter();
            card.trees.is_empty() || trees.any(|tree| Some(&tree.branch) == a.branch.as_ref())
        };
        let on =
            |a: &&UiAgent| works_for(a, card) && !on_its_own(a) && a.changes.is_some() && known(a);
        let team = self.snapshot.agents.iter().filter(on);
        team.max_by_key(|a| (a.alive, a.since))
    }

    /// `2 done · 1 doing · 1 next` for the line of a mission.
    pub(crate) fn counts_of(&self, agent: &UiAgent, room: usize) -> String {
        let next = if self.to_close(agent) {
            "proposed"
        } else {
            "next"
        };
        self.mission_shown(agent)
            .map(|card| Counts::of(card).words(next, room))
            .unwrap_or_default()
    }

    /// `2 next`, or `to close`, for a line with no room for the rest.
    pub(crate) fn next_of(&self, agent: &UiAgent) -> Option<String> {
        let card = self.mission_shown(agent)?;
        if self.to_close(agent) {
            return Some(TO_CLOSE.to_owned());
        }
        Counts::of(card).next_words("next")
    }

    /// Whether its mission is over: nothing is asked or on its way, somebody
    /// said what came of it and that was read, and the sessions that did it
    /// ended with nothing left to take. What was proposed and never chosen does
    /// not hold it.
    pub(crate) fn to_close(&self, agent: &UiAgent) -> bool {
        self.mission_of(agent)
            .is_some_and(|card| self.is_over(card))
    }

    fn is_over(&self, card: &MissionCard) -> bool {
        let version = card.version.as_ref();
        let waits = |a: &Action| {
            let left = a.origin == Origin::Proposed && a.state == Step::Next;
            !(a.state == Step::Done || a.release || left && a.started_by.is_none())
        };
        if !stands_alone(card)
            || newest_result(card).is_none()
            || self.result_to_read(card).is_some()
            || version.is_some_and(|version| !version.released())
            || card.actions.iter().any(waits)
        {
            return false;
        }
        let team = self.snapshot.agents.iter().filter(|a| works_for(a, card));
        let team: Vec<&UiAgent> = team.collect();
        // Nobody is left to say what became of what its branch holds.
        if team.is_empty() && card.trees.iter().any(|tree| tree.shown) {
            return false;
        }
        // An agent cut in the middle of a turn did not finish, and may have left
        // work all the same.
        let holds = |c: Changes| c.dirty || c.ahead > 0 && !c.merged;
        team.iter().all(|agent| {
            !agent.alive
                && self.own_status(agent) == Status::Gone
                && !agent.changes.is_some_and(holds)
        })
    }

    /// The missions that are over, by name.
    pub(crate) fn over(&self) -> Vec<String> {
        let open = self.snapshot.missions.iter().filter(|c| stands_alone(c));
        let mut over: Vec<String> = open
            .filter(|card| self.is_over(card))
            .map(|card| card.name.clone())
            .collect();
        over.sort();
        over
    }

    /// Why a mission that was over is not any more, for the person who asked to
    /// close it.
    pub(crate) fn went_on(&self, name: &str) -> Option<String> {
        let mut open = self.snapshot.missions.iter();
        let Some(card) = open.find(|c| c.name == name && c.closed_on.is_none()) else {
            return Some("it is closed already".to_owned());
        };
        runs_again(&self.snapshot, name)
            .or_else(|| (!self.is_over(card)).then(|| "it went on meanwhile".to_owned()))
    }

    /// Whether the selection is one of them.
    pub(crate) fn on_one_over(&self) -> bool {
        !self.reading_work()
            && self
                .selected_agent()
                .is_some_and(|agent| self.stands(agent) && self.to_close(agent))
    }

    /// What is to read of a mission: the newest thing that came of it and that
    /// the person did not open.
    pub(crate) fn result_to_read<'a>(&self, card: &'a MissionCard) -> Option<&'a Action> {
        let read = self.kept.read.get(key(card)).copied().unwrap_or(0);
        newest_result(card).filter(|action| action.done_at.unwrap_or(0) > read)
    }

    /// The person opened what came of an action. A newer one stays to read, and
    /// an older one opened again changes nothing. Whether it was the newest.
    pub(crate) fn result_is_read(&mut self, mission: &str, id: u32) -> bool {
        let cards = &self.snapshot.missions;
        let Some(card) = cards.iter().find(|c| c.name == mission) else {
            return false;
        };
        let done = card.actions.iter().find(|a| a.id == id);
        if let Some(at) = done.and_then(|a| a.done_at) {
            let read = self.kept.read.entry(key(card).to_owned()).or_insert(at);
            *read = at.max(*read);
        }
        newest_result(card).is_none_or(|a| a.id == id)
    }

    /// Whether the last thing said of its mission is that its agent is stuck,
    /// read or not: such a mission is not finished (ADR 0079, 5.15). On the line
    /// [`Self::has_result`] would say it on.
    pub(crate) fn is_stuck(&self, agent: &UiAgent) -> bool {
        let last = self.mission_of(agent).and_then(newest_result);
        last.is_some_and(|action| action.stuck && self.is_said_on(agent, action))
    }

    /// Whether what came of its mission is to read on the line of this agent.
    pub(crate) fn has_result(&self, agent: &UiAgent) -> bool {
        let Some(action) = self
            .mission_of(agent)
            .and_then(|card| self.result_to_read(card))
        else {
            return false;
        };
        self.is_said_on(agent, action)
    }

    /// Whether what came of `action` is said on the line of this agent.
    fn is_said_on(&self, agent: &UiAgent, action: &Action) -> bool {
        // One of several answers for what it did itself.
        self.mission_shown(agent).is_some() && !is_node(agent)
            || action.agent.is_some() && action.agent == agent.launch
    }

    /// What a line of what is to read says under the name.
    pub(crate) fn left_to_read(&self, agent: &UiAgent) -> String {
        let card = self.mission_of(agent).filter(|_| !agent.finished);
        let result = card.and_then(|card| self.result_to_read(card));
        result.map_or_else(|| self.work_of(agent, u16::MAX).text, |a| a.goal.clone())
    }

    /// What the agents of a mission do, for the line above them: it has no
    /// state of its own.
    pub(crate) fn state_of_all(&self, node: &UiAgent) -> Status {
        let states: Vec<Status> = self
            .under(&node.session_id)
            .iter()
            .map(|a| self.own_status(a))
            .collect();
        let waiting = states.iter().filter(|s| s.waits_for_you()).count();
        if waiting > 0 {
            return Status::Waits(waiting);
        }
        // While one of them works the mission is not finished: what is to read is
        // counted beside, see `first_of_all`.
        [
            Status::Working,
            Status::Stuck,
            Status::Finished,
            Status::Result,
        ]
        .into_iter()
        .find(|s| states.contains(s))
        .unwrap_or(Status::Idle)
    }

    /// `1 finished`: what comes first in a mission without a coordinator where others
    /// still work, for where its whole count has no room. With its count it does not
    /// say that the mission is finished, and what is for the person is before who works.
    pub(crate) fn first_of_all(&self, node: &UiAgent) -> Option<String> {
        if !is_node(node) || self.state_of_all(node) != Status::Working {
            return None;
        }
        let first = self.sums(node).into_iter().next()?;
        (!first.ends_with(&Status::Working.words())).then_some(first)
    }

    /// `3 at work`: how many agents of a mission work while whoever coordinates it
    /// rests, or has ended its turn with something to read. The mission is neither
    /// idle nor finished then, and every place says it with the sign and the color
    /// of [`Status::Working`]. `None` when its own state says more.
    pub(crate) fn at_work(&self, mission: &UiAgent) -> Option<String> {
        let rests = matches!(
            self.status(mission),
            Status::Idle | Status::Merged | Status::Finished | Status::Result | Status::Stuck
        );
        // The other coordinator of a mission has agents of its own under it too.
        let leads = self.is_mission(mission) || self.second(mission);
        if !rests || !leads || is_node(mission) {
            return None;
        }
        let under = self.under(&mission.session_id);
        let works = |a: &&&UiAgent| self.own_status(a) == Status::Working;
        let working = under.iter().filter(works).count();
        (working > 0).then(|| format!("{working} at work"))
    }

    /// What the agent of this line said when it stopped on its action, stuck.
    pub(crate) fn stuck_on(&self, agent: &UiAgent) -> Option<&Action> {
        let last = self.mission_of(agent).and_then(newest_result);
        last.filter(|_| self.is_stuck(agent))
    }

    /// The same in words, the most urgent first: `1 waits · 2 working · 1 idle`.
    pub(crate) fn summary(&self, node: &UiAgent) -> String {
        let parts = self.sums(node);
        if parts.is_empty() {
            return self.no_agent(node).to_owned();
        }
        parts.join(BETWEEN)
    }

    /// The same in `room` columns: a part that does not fit is left out whole,
    /// the least urgent first, and `…` says that there is more.
    pub(crate) fn summary_within(&self, node: &UiAgent, room: usize) -> String {
        let parts = self.sums(node);
        let Some(first) = parts.first() else {
            return self.no_agent(node).to_owned();
        };
        let mut said = None;
        for kept in 1..=parts.len() {
            let mut words = parts[..kept].join(BETWEEN);
            if kept < parts.len() {
                words.push_str(BETWEEN);
                words.push('…');
            }
            if words.width() > room {
                break;
            }
            said = Some(words);
        }
        said.unwrap_or_else(|| first.clone())
    }

    /// How many agents under it are in each state, those that wait first.
    fn sums(&self, node: &UiAgent) -> Vec<String> {
        let mut said: Vec<(String, usize)> = Vec::new();
        let mut waiting = 0;
        let mut under = self.under(&node.session_id);
        under.sort_by_key(|agent| self.urgency(agent));
        for agent in under {
            let status = self.own_status(agent);
            if status.waits_for_you() {
                waiting += 1;
                continue;
            }
            let words = status.words();
            match said.iter_mut().find(|(known, _)| *known == words) {
                Some((_, n)) => *n += 1,
                None => said.push((words, 1)),
            }
        }
        let first = (waiting > 0).then(|| Status::Waits(waiting).words());
        let others = said.iter().map(|(words, n)| format!("{n} {words}"));
        first.into_iter().chain(others).collect()
    }

    /// What is said of a mission nobody is under.
    fn no_agent(&self, node: &UiAgent) -> &'static str {
        let begun = |a: &Action| a.state != Step::Next;
        let card = self.mission_of(node);
        if card.is_some_and(|c| c.actions.iter().any(Action::on_its_way)) {
            "its agent starts"
        } else if card.is_some_and(|c| c.actions.iter().any(begun)) {
            "no agent"
        } else {
            "no agent yet"
        }
    }
}

/// What is between two parts of a count.
const BETWEEN: &str = " · ";

/// Who runs for the mission `name`, in words, when somebody does.
pub(crate) fn runs_again(snapshot: &Snapshot, name: &str) -> Option<String> {
    let runs = |a: &&UiAgent| a.alive && !is_node(a) && a.mission.as_deref() == Some(name);
    let agent = snapshot.agents.iter().find(runs)?;
    Some(format!("its agent {} is back", App::name(agent)))
}

/// What names a mission for good: another one may take its name later.
fn key(card: &MissionCard) -> &str {
    card.launch.as_deref().unwrap_or(&card.name)
}

fn newest_result(card: &MissionCard) -> Option<&Action> {
    let said = |a: &&Action| a.state == Step::Done && !a.release && a.result.is_some();
    card.actions
        .iter()
        .filter(said)
        .max_by_key(|a| (a.done_at, a.id))
}
