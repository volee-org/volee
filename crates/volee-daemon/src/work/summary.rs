//! `change.summary`: what a work is, in three parts (ADR 0089).
//!
//! * ASKED: the request, as the agent received it. For the result of a
//!   mission, the objective of the mission.
//! * DONE: what the agent said itself. Its word, not a proof.
//! * TO KNOW: what volee read or checked itself: the proof of the check, the
//!   counts, the parts touched, the first file in reading order, what the
//!   person read and approved.
//!
//! Every line says which of the three voices it is, and where it was read:
//! the word of an agent never stands beside a fact without its label.
//!
//! No model is called and nothing is spent. The one sentence of ASKED is the
//! first sentence of the request, cut cleanly, in the language it was
//! written in. The line volee already has for the agent (ADR 0033) is given
//! beside it, as what it is.

use std::sync::Arc;

use volee_git::GitCli;
use volee_proto::change::{
    Facts, Piece, SummaryParams, Told, TreeParams, Voice, WHOLE_MAX, WorkSummary, Writer, from,
};
use volee_proto::methods::AgentCard;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{MissionCard, Place, UiAgent};
use volee_proto::work::{Action, Asker, Step};

use crate::acts::{one_shown, services};
use crate::error::DaemonError;
use crate::review::Target;
use crate::server::Shared;
use crate::services::Services;
use crate::support::blocking;

/// The longest sentence given for a request, in characters.
const SENTENCE: usize = 200;

/// `change.summary`.
pub(crate) async fn summary(
    shared: &Arc<Shared>,
    params: SummaryParams,
) -> Result<WorkSummary, DaemonError> {
    let services = services(shared)?;
    let card = one_shown(&services.agents, &params.session_id).await?;
    let ui = shared.ui.get();
    let snapshot = ui.and_then(|ui| ui.with_roles()).unwrap_or_default();
    let launches = ui.map(|ui| ui.launch_store());
    blocking(move || {
        let open = launches.as_ref().and_then(|store| store.open().ok());
        let launch = open
            .iter()
            .flatten()
            .find(|record| record.is_of(&card.session_id));
        let launched_at =
            launch.and_then(|launch| launches.as_ref()?.opened_at(&launch.id).ok()?);
        let first_prompt = launches
            .as_ref()
            .and_then(|store| store.digest(&card.session_id).first_request.clone());
        let target = Target::of(&card);
        let tip = target.as_ref().and_then(Target::tip);
        let mut notes = Vec::new();
        let last_words = last_words(&services, &card, tip.as_deref());
        let said = Said {
            agent: snapshot
                .agents
                .iter()
                .find(|agent| agent.session_id == card.session_id),
            missions: &snapshot.missions,
            agents: &snapshot.agents,
            launch,
            launched_at,
            first_prompt,
            last_words,
        };
        let facts = if let (Some(target), Some(tip)) = (&target, &tip) {
            let place = shared_place(&services, target);
            facts(&services, place.as_ref(), target, tip, &card, &mut notes)
        } else {
            notes.push("this agent has no branch with a known base: nothing to count".into());
            Facts::default()
        };
        WorkSummary {
            session_id: card.session_id.clone(),
            tip,
            subject: said.agent.and_then(|agent| agent.description.clone()),
            asked: asked_of(&said),
            done: done_of(&said),
            know: know_of(&facts),
            facts,
            notes,
        }
    })
    .await
}

/// Where the reading of the branch of `target` is kept.
fn shared_place(services: &Services, target: &Target) -> Option<super::kept::Place> {
    let database = services.database.as_ref()?;
    Some(super::kept::Place::of(
        database.parent()?,
        &target.repo_root,
        &target.branch,
    ))
}

/// The last words of the conversation of `card`, when it can be read.
fn last_words(services: &Services, card: &AgentCard, tip: Option<&str>) -> Option<String> {
    let crew = services
        .actions
        .as_ref()
        .map(|actions| actions.crew(&card.session_id))
        .unwrap_or_default();
    super::build(card, &crew, services.projects.as_deref(), tip)
        .summary
        .text
}

/// What was said of a work: by whoever asked for it, and by its agent.
struct Said<'a> {
    /// The agent, as the list shows it.
    agent: Option<&'a UiAgent>,
    /// The missions shown.
    missions: &'a [MissionCard],
    /// Every agent shown: who asked is named by its session.
    agents: &'a [UiAgent],
    /// The launch of the agent.
    launch: Option<&'a LaunchRecord>,
    /// When that launch was first written.
    launched_at: Option<i64>,
    /// The first request among the first prompts of its session.
    first_prompt: Option<String>,
    /// The last words of its conversation.
    last_words: Option<String>,
}

impl Said<'_> {
    fn mission(&self) -> Option<&MissionCard> {
        let name = self.agent?.mission.as_deref()?;
        self.missions.iter().find(|mission| mission.name == name)
    }

    /// The action of its mission this agent does, or the last one it did.
    fn action(&self) -> Option<&Action> {
        let (agent, mission) = (self.agent?, self.mission()?);
        if let Some(id) = agent.action {
            return mission.actions.iter().find(|action| action.id == id);
        }
        let launch = agent.launch.as_deref()?;
        mission
            .actions
            .iter()
            .filter(|action| action.agent.as_deref() == Some(launch) && action.state != Step::Next)
            .max_by_key(|action| action.started_at.unwrap_or(action.at))
    }

    /// The name of the agent of `session`, as it is shown.
    fn name_of(&self, session: &str) -> Option<String> {
        let agent = self.agents.iter().find(|a| a.session_id == session)?;
        agent.shown.clone().or_else(|| agent.name.clone())
    }

    /// Who launched `launch`, as the daemon saw who called.
    fn launched(&self, launch: &LaunchRecord) -> Option<Writer> {
        launch.asked_by.as_ref().map(|asker| self.asker(asker))
    }

    /// Who wrote the task of `launch`. An agent whose words the daemon keeps,
    /// and the task holds them; else the agent that launched it. **Never the
    /// person for having launched it**: they may have started what an agent
    /// wrote, so with nobody else proven it is not known. A launch without
    /// the fact (an older one, a caller nobody could tell) was asked by the
    /// session above when its client knew one.
    fn wrote(&self, launch: &LaunchRecord) -> Writer {
        let above = launch.launched_by.as_deref().or(launch.parent.as_deref());
        if let Some(agent) = &launch.written_by {
            return self.asker(agent);
        }
        match (&launch.asked_by, above) {
            (Some(by), _) if !by.is_person() => self.asker(by),
            (None, Some(session)) => Writer::agent(self.name_of(session)),
            _ => Writer::Unknown,
        }
    }

    /// Who an action is by. The daemon checked who asked when it wrote the
    /// action: with no session it is the person. The word `volee` is no
    /// session, and nobody's words.
    fn asker(&self, asker: &Asker) -> Writer {
        match asker.session.as_deref() {
            None => Writer::Person,
            Some("volee") => Writer::Unknown,
            Some(session) => Writer::agent(asker.name.clone().or_else(|| self.name_of(session))),
        }
    }
}

/// A text as it was written, with its first sentence.
fn told(text: &str, voice: Voice, from: &str, by: Writer, at: Option<i64>) -> Option<Told> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    // What travels is bounded, and says when it is cut.
    let end = text.char_indices().nth(WHOLE_MAX).map(|(at, _)| at);
    let whole = end.map_or(text, |end| &text[..end]);
    Some(Told {
        sentence: crate::describe::first_sentence(whole, SENTENCE),
        whole: whole.to_owned(),
        cut: end.is_some()
            || (from == from::FIRST_PROMPT && text.chars().count() >= crate::digest::REQUEST),
        voice,
        from: from.to_owned(),
        by,
        at,
        launched: None,
        // No model is asked here: a line in the person's language comes later.
        line: None,
    })
}

fn request(text: &str, from: &str, by: Writer, at: Option<i64>) -> Option<Told> {
    told(text, Voice::Request, from, by, at)
}

/// ASKED. The result of a mission answers its objective. An agent answers
/// the action it does, else the task it was launched with, else the first
/// request it was given in its session.
fn asked_of(said: &Said) -> Option<Told> {
    let agent = said.agent;
    if agent.is_some_and(|agent| agent.place == Place::Mission) {
        let mission = said.mission();
        let objective = mission
            .and_then(|mission| mission.objective.as_deref())
            .or_else(|| agent.and_then(|agent| agent.objective.as_deref()));
        // The lead above opened it. With nobody above, the person did or an
        // agent whose session was not known: nothing proves which.
        let by = match mission.and_then(|mission| mission.parent.as_deref()) {
            Some(parent) => Writer::agent(said.name_of(parent)),
            None => Writer::Unknown,
        };
        if let Some(asked) = objective.and_then(|text| request(text, from::OBJECTIVE, by, None)) {
            return Some(asked);
        }
    }
    let launch = said.launch;
    if let Some(action) = said.action() {
        let text = action.words.as_deref().unwrap_or(&action.goal);
        // An action this launch made has the words of its task: who launched
        // is not who wrote them.
        let made_here = launch.filter(|launch| {
            launch.asked_by.is_some()
                && (launch.launched_for.as_ref()).is_some_and(|made| made.action == action.id)
        });
        let by = match made_here {
            Some(launch) => said.wrote(launch),
            None => said.asker(&action.by),
        };
        if let Some(mut asked) = request(text, from::ACTION, by, Some(action.at)) {
            asked.launched = made_here.and_then(|launch| said.launched(launch));
            return Some(asked);
        }
    }
    if let Some(launch) = launch
        && let Some(task) = launch.task.as_deref()
    {
        let by = said.wrote(launch);
        if let Some(mut asked) = request(task, from::LAUNCH_TASK, by, said.launched_at) {
            asked.launched = said.launched(launch);
            return Some(asked);
        }
    }
    // A prompt says its text, not who typed it.
    request(
        said.first_prompt.as_deref()?,
        from::FIRST_PROMPT,
        Writer::Unknown,
        None,
    )
}

/// DONE: what the agent said when it ended its action, then the last words
/// of its conversation when they say something else.
fn done_of(said: &Said) -> Vec<Told> {
    let name = Writer::agent(
        said.agent
            .and_then(|agent| agent.shown.clone().or_else(|| agent.name.clone())),
    );
    let mut done: Vec<Told> = Vec::new();
    if let Some(action) = said.action()
        && let Some(result) = action.result.as_deref()
    {
        let stuck = if action.stuck { "stuck: " } else { "" };
        let text = format!("{stuck}{}", result.trim());
        // Whoever said it is done: its agent, or somebody else for it.
        let by = match &action.done_by {
            Some(asker) => said.asker(asker),
            None => name.clone(),
        };
        let from = from::RESULT;
        done.extend(told(&text, Voice::Agent, from, by, action.done_at));
    }
    if let Some(last) = said.last_words.as_deref()
        && done.iter().all(|piece| piece.whole != last.trim())
    {
        done.extend(told(last, Voice::Agent, from::LAST_WORDS, name, None));
    }
    done
}

/// What volee reads itself of the change of `target` at `tip`.
fn facts(
    services: &Services,
    place: Option<&super::kept::Place>,
    target: &Target,
    tip: &str,
    card: &AgentCard,
    notes: &mut Vec<String>,
) -> Facts {
    let git = GitCli::new();
    let mut facts = Facts {
        commits: card.git.as_ref().map_or(0, |git| git.ahead),
        proof: services
            .actions
            .as_ref()
            .and_then(|actions| actions.proof(target, tip, &card.session_id))
            .map(|said| said.view()),
        ..Facts::default()
    };
    let params = TreeParams {
        to: Some(tip.to_owned()),
        ..TreeParams::default()
    };
    let mut tree = match super::change::read_tree(&git, target, &params) {
        Ok(tree) => tree,
        Err(error) => {
            notes.push(format!("the change could not be counted: {error}"));
            return facts;
        }
    };
    if let Some(place) = place {
        super::marks::read_into(place, &mut tree);
        super::approval::read_into(place, target, &mut tree);
    }
    let mut to_read = tree.files.iter().filter(|file| !file.group.folded());
    if let Some(first) = to_read.next() {
        facts.start = Some(first.path.clone());
        facts.start_group = Some(first.group);
        facts.to_read = u32::try_from(to_read.count() + 1).unwrap_or(u32::MAX);
    }
    facts.counts = tree.counts;
    facts.approved = tree.approved.take();
    match git.change_parts(&target.cwd, &tree.from, &tree.to, &tree.files) {
        Ok(parts) if parts.declared > 0 => facts.parts = Some(parts.touched),
        Ok(_) => {}
        Err(error) => tracing::debug!(%error, "the parts of a change could not be read"),
    }
    facts
}

fn count(n: u32, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// TO KNOW: the facts, one a line, in the order a reader needs them.
fn know_of(facts: &Facts) -> Vec<Piece> {
    let fact = |text: String, from: &str| Piece {
        text,
        voice: Voice::Volee,
        from: from.to_owned(),
    };
    let mut know = Vec::new();
    if let Some(proof) = &facts.proof {
        know.push(fact(proof.says.clone(), from::CHECK));
    }
    let counts = facts.counts;
    if counts.files > 0 || facts.commits > 0 {
        let mut size = vec![
            count(counts.files, "file", "files"),
            format!("+{} \u{2212}{}", counts.added, counts.removed),
            count(facts.commits, "commit", "commits"),
        ];
        if counts.edited > 0 {
            size.push(format!("{} edited, not committed", counts.edited));
        }
        know.push(fact(size.join(" \u{b7} "), from::GIT));
    }
    if let Some(parts) = facts.parts.filter(|parts| *parts > 1) {
        know.push(fact(format!("{parts} parts touched"), from::MANIFESTS));
    }
    if let Some(start) = &facts.start {
        let group = facts.start_group.unwrap_or_default();
        know.push(fact(
            format!("start with {start} ({})", group.title().to_lowercase()),
            from::ORDER,
        ));
    }
    if facts.to_read > 0 {
        let files = count(facts.to_read, "file", "files");
        know.push(fact(
            format!("{} of {files} read", counts.read),
            from::MARKS,
        ));
    }
    if let Some(approved) = &facts.approved {
        know.push(fact(approved.says(), from::APPROVAL));
    }
    know
}

#[cfg(test)]
mod tests {
    use volee_proto::act::ProofView;
    use volee_proto::change::{Approval, Approved, Counts, Group};

    use super::*;

    fn agent(id: &str, name: &str) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            ..UiAgent::default()
        }
    }

    fn said<'a>(agents: &'a [UiAgent], missions: &'a [MissionCard]) -> Said<'a> {
        Said {
            agent: agents.first(),
            missions,
            agents,
            launch: None,
            launched_at: None,
            first_prompt: None,
            last_words: None,
        }
    }

    #[test]
    fn the_request_is_the_task_of_the_launch_then_the_first_prompt() {
        let agents = [agent("s-1", "refunds-api"), agent("s-lead", "lead")];
        let launch = LaunchRecord {
            task: Some(
                "Let a customer be refunded from the order page, with the reason kept. \
                 Keep the old path until the migration ran."
                    .to_owned(),
            ),
            parent: Some("s-lead".to_owned()),
            ..LaunchRecord::default()
        };
        let mut known = said(&agents, &[]);
        known.launch = Some(&launch);
        known.first_prompt = Some("Something typed later in the session".to_owned());
        let asked = asked_of(&known).unwrap();
        assert_eq!(
            asked.sentence,
            "Let a customer be refunded from the order page, with the reason kept"
        );
        assert!(asked.whole.ends_with("until the migration ran."));
        assert_eq!(asked.from, from::LAUNCH_TASK);
        let lead = Writer::agent(Some("lead".to_owned()));
        assert_eq!(asked.by, lead, "the lead above wrote it");

        // Launched with nobody above: the person, or an agent nobody could
        // name. Not known, and never shown as the person's words.
        let own = LaunchRecord {
            parent: None,
            ..launch.clone()
        };
        known.launch = Some(&own);
        let mut own_words = asked_of(&known).unwrap();
        assert_eq!(own_words.by, Writer::Unknown);
        assert!(!own_words.own_words());

        // The daemon saw the person launch it: launched by them, with the
        // time, and never their words for that: nobody proved who wrote it,
        // even with an agent above.
        let by_the_person = [None, Some("s-lead".to_owned())].map(|parent| LaunchRecord {
            asked_by: Some(Asker::person()),
            parent,
            ..launch.clone()
        });
        known.launched_at = Some(1_700);
        for theirs in &by_the_person {
            known.launch = Some(theirs);
            let started = asked_of(&known).unwrap();
            assert_eq!(started.launched, Some(Writer::Person));
            assert_eq!(
                (started.by.clone(), started.at),
                (Writer::Unknown, Some(1_700))
            );
            assert!(!started.own_words());
        }
        // The task holds words the daemon keeps as an agent's: that agent
        // wrote it, the person launched it.
        let started = LaunchRecord {
            asked_by: Some(Asker::person()),
            written_by: Some(Asker::agent("s-lead", "lead")),
            parent: None,
            ..launch.clone()
        };
        known.launch = Some(&started);
        let both = asked_of(&known).unwrap();
        assert_eq!(
            (both.by.clone(), both.launched.clone()),
            (lead.clone(), Some(Writer::Person))
        );
        // It saw an agent launch it: that agent, whatever session is above,
        // and never the person.
        let its = LaunchRecord {
            asked_by: Some(Asker::agent("s-lead", "lead")),
            parent: None,
            ..launch.clone()
        };
        known.launch = Some(&its);
        let by_an_agent = asked_of(&known).unwrap();
        assert_eq!(
            (by_an_agent.by.clone(), by_an_agent.launched.clone()),
            (lead.clone(), Some(lead.clone()))
        );
        assert!(!by_an_agent.own_words());
        known.launched_at = None;
        // An agent named as the person is an agent.
        own_words.by = Writer::agent(Some("person".to_owned()));
        assert!(!own_words.own_words());
        own_words.by = Writer::Person;
        // The person's own words are shown as written, whatever line there is.
        let mut with_line = own_words.clone();
        with_line.line = Some(volee_proto::change::Restated {
            text: "Rembourser un client".to_owned(),
            ..volee_proto::change::Restated::default()
        });
        assert!(with_line.own_words());
        assert_eq!(with_line.shown(), own_words.sentence);
        let mut of_an_agent = with_line.clone();
        of_an_agent.by = lead;
        assert_eq!(of_an_agent.shown(), "Rembourser un client");

        // No launch: the first prompt, and nobody is named for it.
        known.launch = None;
        let asked = asked_of(&known).unwrap();
        assert_eq!(
            (asked.from.as_str(), asked.by),
            (from::FIRST_PROMPT, Writer::Unknown)
        );
        // What travels is bounded, and says when it is cut.
        known.first_prompt = Some("word ".repeat(WHOLE_MAX));
        let long = asked_of(&known).unwrap();
        assert!(long.cut);
        assert_eq!(long.whole.chars().count(), WHOLE_MAX);
        known.first_prompt = None;
        assert_eq!(asked_of(&known), None);
    }

    #[test]
    fn an_agent_of_a_mission_answers_its_action_and_the_result_is_its_word() {
        let mut worker = agent("s-1", "cart-totals");
        worker.mission = Some("checkout".to_owned());
        worker.launch = Some("l-1".to_owned());
        let agents = [worker, agent("s-c", "checkout-coordinator")];
        let action = Action {
            id: 2,
            goal: "Count the tax in the total".to_owned(),
            words: Some("Count the tax in the total of a cart. Round once, at the end.".into()),
            by: Asker {
                session: Some("s-c".to_owned()),
                name: None,
            },
            at: 1_000,
            state: Step::Done,
            agent: Some("l-1".to_owned()),
            result: Some("tax counted, rounded once; 14 tests pass".to_owned()),
            ..Action::default()
        };
        let missions = [MissionCard {
            name: "checkout".to_owned(),
            objective: Some("A cart shows what will be paid.".to_owned()),
            actions: vec![action],
            ..MissionCard::default()
        }];
        let mut known = said(&agents, &missions);
        known.last_words = Some("All done. The tax is counted and rounded once.".to_owned());
        let asked = asked_of(&known).unwrap();
        assert_eq!(asked.sentence, "Count the tax in the total of a cart");
        assert_eq!(asked.from, from::ACTION);
        assert_eq!(
            asked.by,
            Writer::agent(Some("checkout-coordinator".to_owned()))
        );
        assert_eq!(asked.at, Some(1_000));

        let done = done_of(&known);
        let read: Vec<(&str, &str)> = done
            .iter()
            .map(|piece| (piece.from.as_str(), piece.whole.as_str()))
            .collect();
        assert_eq!(
            read,
            [
                (from::RESULT, "tax counted, rounded once; 14 tests pass"),
                (
                    from::LAST_WORDS,
                    "All done. The tax is counted and rounded once."
                ),
            ]
        );
        assert!(done.iter().all(|piece| piece.voice == Voice::Agent));
        assert_eq!(done[0].by, Writer::agent(Some("cart-totals".to_owned())));
        // A sentence of two words is not one: the next goes with it.
        assert_eq!(
            done[1].sentence,
            "All done. The tax is counted and rounded once"
        );
        // Written by an agent: a line in the person's language may stand for it.
        assert!(!asked.own_words() && !done[0].own_words());
    }

    #[test]
    fn the_result_of_a_mission_answers_its_objective() {
        let mut coordinator = agent("s-c", "checkout");
        coordinator.mission = Some("checkout".to_owned());
        coordinator.place = Place::Mission;
        let agents = [coordinator];
        let missions = [MissionCard {
            name: "checkout".to_owned(),
            objective: Some("A cart shows what will be paid.".to_owned()),
            ..MissionCard::default()
        }];
        let asked = asked_of(&said(&agents, &missions)).unwrap();
        assert_eq!(asked.whole, "A cart shows what will be paid.");
        assert_eq!(asked.from, from::OBJECTIVE);
        assert_eq!(asked.by, Writer::Unknown, "nobody above proves nothing");
        assert!(done_of(&said(&agents, &missions)).is_empty());
    }

    #[test]
    fn what_volee_checked_is_said_apart_one_fact_a_line() {
        let approval = Approval {
            commit: "4f1c2ab".repeat(6),
            ..Approval::default()
        };
        let facts = Facts {
            proof: Some(ProofView {
                key: "tested".to_owned(),
                says: "tested on this result: bun test passed at 4f1c2ab".to_owned(),
            }),
            commits: 5,
            counts: Counts {
                files: 12,
                added: 363,
                removed: 74,
                read: 3,
                folded: 1,
                ..Counts::default()
            },
            to_read: 11,
            parts: Some(3),
            start: Some("tests/refunds.test.ts".to_owned()),
            start_group: Some(Group::Tests),
            approved: Some(Approved {
                approval,
                since: Some(1),
                ..Approved::default()
            }),
        };
        let know = know_of(&facts);
        assert!(know.iter().all(|piece| piece.voice == Voice::Volee));
        let read: Vec<(&str, &str)> = know
            .iter()
            .map(|piece| (piece.from.as_str(), piece.text.as_str()))
            .collect();
        assert_eq!(
            read,
            [
                (
                    from::CHECK,
                    "tested on this result: bun test passed at 4f1c2ab"
                ),
                (
                    from::GIT,
                    "12 files \u{b7} +363 \u{2212}74 \u{b7} 5 commits"
                ),
                (from::MANIFESTS, "3 parts touched"),
                (from::ORDER, "start with tests/refunds.test.ts (tests)"),
                (from::MARKS, "3 of 11 files read"),
                (from::APPROVAL, "approved at 4f1c2ab, 1 commit since"),
            ]
        );
        assert!(know_of(&Facts::default()).is_empty());
    }
}
