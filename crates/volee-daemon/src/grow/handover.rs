//! What a fresh coordinator reads of a mission that was at work before it
//! came (ADR 0084): its objective, its actions, its agents, its branches, the
//! last report of each agent, the questions that wait and what the Journal
//! says. Pure, and each line comes from a record: none from a model.
//!
//! It goes whole inside the brief: a fresh agent does not open a file it is
//! told to read (ADR 0080, what the trial showed).

use std::fmt::Write as _;

use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::Step;
use volee_store::JournalEntry;

/// The most bytes of it that go in a brief: its end is cut first, where the
/// Journal is.
pub(crate) const LIMIT: usize = 16_000;
/// How many lines of the Journal are given.
const DECIDED: usize = 15;
/// How much of a result, a report or a task is quoted.
const QUOTED: usize = 300;

/// The last report of an agent of the mission.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Last {
    /// The session it is about.
    pub(crate) child: String,
    /// When it was made.
    pub(crate) at: i64,
    /// Its line.
    pub(crate) summary: String,
}

/// What the text names beside the records.
pub(crate) struct Named<'a> {
    /// The volee command an agent can run.
    pub(crate) volee: &'a str,
    /// The name the coordinator is given.
    pub(crate) coordinator: &'a str,
    /// A date as a person reads it.
    pub(crate) when: &'a dyn Fn(i64) -> String,
    /// Now.
    pub(crate) now: i64,
    /// Whether a launch is still under way: its agent may come.
    pub(crate) under_way: &'a dyn Fn(&LaunchRecord) -> bool,
}

fn quoted(words: &str) -> String {
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= QUOTED {
        return line;
    }
    let cut: String = line.chars().take(QUOTED).collect();
    format!("{cut}…")
}

fn state(agent: &UiAgent) -> String {
    if agent.ended.is_some() || !agent.alive {
        return "stopped".to_owned();
    }
    let word = agent.state.as_ref().map_or("not seen", |s| s.label());
    match &agent.waiting_for {
        Some(what) => format!("{word}, waits for {what}"),
        None => word.to_owned(),
    }
}

/// The agents of `mission` that are not its coordinator, in the order of the
/// snapshot.
pub(crate) fn agents_of<'a>(snapshot: &'a Snapshot, mission: &str) -> Vec<&'a UiAgent> {
    let of_it = |agent: &&UiAgent| {
        agent.mission.as_deref() == Some(mission) && agent.place == Place::Worker
    };
    snapshot.agents.iter().filter(of_it).collect()
}

/// The handover of the mission `record` makes, as `snapshot`, the `launches`,
/// the last reports and the `journal` (newest first) say it. `above` is who
/// asked for the mission, by name; nobody for the person.
/// Whether somebody asked for `action`, which is then to be started: what was
/// only proposed waits for somebody to choose it (ADR 0061).
fn asked(action: &volee_proto::work::Action) -> bool {
    action.origin == volee_proto::work::Origin::Asked && !action.release
}

#[allow(clippy::too_many_lines)] // one part of the text after the other
pub(crate) fn text(
    snapshot: &Snapshot,
    record: &LaunchRecord,
    launches: &[LaunchRecord],
    last: &[Last],
    journal: &[JournalEntry],
    above: Option<&str>,
    named: &Named<'_>,
) -> String {
    let name = record.mission.as_deref().unwrap_or(&record.name);
    let card = snapshot.missions.iter().find(|card| card.name == name);
    let shown = card.map_or(name, |card| card.called());
    let agents = agents_of(snapshot, name);
    let by_launch = |launch: &str| {
        let mut all = snapshot.agents.iter();
        all.find(|agent| agent.launch.as_deref() == Some(launch))
    };
    let mut out = String::new();
    let above = above.map_or_else(
        || "the person asked for it, and nobody is between them and you".to_owned(),
        |lead| format!("the lead \"{lead}\" asked for it, and you report to it"),
    );
    let _ = writeln!(
        out,
        "# Handover of the mission {shown}\n\n\
         Written by volee on {}, from what it stores: each line below comes from a record, none \
         from a model. You are \"{}\", its coordinator, and you start now: the mission was at \
         work before you came, with no coordinator. Its agents were not stopped and go on with \
         what they do; volee tells each of them, once, that it reports to you from now on. \
         Nothing below is the person's yes for anything. Before you launch anybody, read what \
         each agent does: {above}.\n",
        (named.when)(named.now),
        named.coordinator
    );

    let goal = record.objective.as_deref().unwrap_or("none is written");
    let _ = writeln!(out, "## Objective\n\n{goal}\n");

    out.push_str("## Actions\n\n");
    for action in &record.actions {
        let step = match action.state {
            // What the keeper hands to nobody once somebody coordinates (ADR 0061).
            Step::Next if action.agent.is_some() => "next",
            Step::Next if action.started_by.is_some() || asked(action) => {
                "asked, not started: yours to start"
            }
            Step::Next => "proposed, nobody chose it",
            Step::Doing => "in progress",
            Step::Done => "done",
        };
        let by = action.agent.as_deref().and_then(by_launch);
        let by = by.map_or_else(String::new, |by| format!(", {}", display_name(by)));
        let _ = writeln!(out, "- {} ({step}{by}): {}", action.id, action.goal);
        if let Some(result) = &action.result {
            let _ = writeln!(
                out,
                "  Its result, as its agent said it: {}",
                quoted(result)
            );
        }
    }
    if record.actions.is_empty() {
        out.push_str("None is written.\n");
    }
    let _ = writeln!(out, "See them: {} mission show {name}", named.volee);

    out.push_str("\n## Agents of the mission\n\n");
    for agent in &agents {
        let launch = agent.launch.as_deref();
        let launch = launch.and_then(|id| launches.iter().find(|l| l.id == id));
        let doing = agent
            .action
            .map_or_else(String::new, |n| format!(", on action {n}"));
        let _ = writeln!(
            out,
            "- {} ({}{doing}, in {})",
            display_name(agent),
            state(agent),
            agent.folder().display()
        );
        if let Some(task) = launch.and_then(|launch| launch.task.as_deref()) {
            let _ = writeln!(out, "  It was asked: {}", quoted(task));
        }
        let report = last.iter().filter(|one| one.child == agent.session_id);
        if let Some(report) = report.max_by_key(|one| one.at) {
            let _ = writeln!(
                out,
                "  Its last report, {}: {}",
                (named.when)(report.at),
                quoted(&report.summary)
            );
        }
    }
    // One that was just launched: the coordinator may start before volee sees it.
    let seen = |launch: &&LaunchRecord| {
        agents
            .iter()
            .any(|a| a.launch.as_deref() == Some(&launch.id))
    };
    let coming = launches.iter().filter(|launch| {
        launch.kind == Place::Worker
            && launch.mission.as_deref() == Some(name)
            && launch.done_at.is_none()
            && !seen(launch)
            // One that failed and was not closed comes no more.
            && (named.under_way)(launch)
    });
    let mut none = agents.is_empty();
    for launch in coming {
        none = false;
        let _ = writeln!(
            out,
            "- {} (launched, its session is not seen yet)",
            launch.name
        );
        if let Some(task) = launch.task.as_deref() {
            let _ = writeln!(out, "  It was asked: {}", quoted(task));
        }
    }
    if none {
        out.push_str("None is seen.\n");
    }

    out.push_str("\n## Branches\n\n");
    let trees = record.trees.iter().flatten().filter(|t| t.made_at != 0);
    let mut any = false;
    for tree in trees {
        any = true;
        let _ = writeln!(
            out,
            "- {}: {} in {}, from {}",
            tree.repo.display(),
            tree.branch,
            tree.folder.display(),
            tree.base
        );
    }
    if !any {
        out.push_str("None is made yet: the first agent of a repository makes it.\n");
    }

    out.push_str("\n## Questions that wait\n\n");
    let is_of_it = |session: &str| agents.iter().any(|agent| agent.session_id == session);
    let cards = snapshot.decisions.iter();
    let cards: Vec<_> = cards.filter(|card| is_of_it(&card.session_id)).collect();
    for card in &cards {
        let mut all = snapshot.agents.iter();
        let who = all.find(|agent| agent.session_id == card.session_id);
        let who = who.map_or_else(String::new, display_name);
        let _ = writeln!(
            out,
            "- {who} asks ({}): {}\n  It is for the person: volee refuses an answer from you.",
            card.id, card.summary
        );
    }
    if cards.is_empty() {
        out.push_str("None.\n");
    }

    out.push_str("\n## What the Journal says of it\n\n");
    let called: Vec<String> = agents.iter().map(|agent| display_name(agent)).collect();
    let about = |entry: &&JournalEntry| {
        !entry.automatic
            && (entry.branch == name
                || entry.branch == shown
                || entry.branch == format!("mission/{name}")
                || called.contains(&entry.branch))
    };
    let decided: Vec<_> = journal.iter().filter(about).take(DECIDED).collect();
    for entry in decided.iter().rev() {
        let ok = if entry.ok { "" } else { " (failed)" };
        let _ = writeln!(
            out,
            "- {}, {} {}{ok}: {}",
            (named.when)(entry.at),
            entry.kind,
            entry.branch,
            quoted(&entry.message)
        );
    }
    if decided.is_empty() {
        out.push_str("Nothing is written there.\n");
    }
    cut(out)
}

/// The text within [`LIMIT`], on a whole line, and saying that it was cut.
fn cut(text: String) -> String {
    if text.len() <= LIMIT {
        return text;
    }
    let mut end = LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let kept = &text[..end];
    let kept = kept.rfind('\n').map_or(kept, |at| &kept[..at]);
    format!("{kept}\n(The end was cut here: `mission show` and `ls` say the rest.)\n")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use volee_core::state::AgentState;
    use volee_proto::records::MissionTree;
    use volee_proto::ui::{DecisionCard, MissionCard};
    use volee_proto::work::Action;

    use super::*;

    fn worker(session: &str, name: &str, launch: &str, action: u32) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            name: Some(name.to_owned()),
            place: Place::Worker,
            mission: Some("refunds".to_owned()),
            launch: Some(launch.to_owned()),
            action: Some(action),
            alive: true,
            state: Some(AgentState::Working),
            cwd: PathBuf::from("/code/shop/.claude/worktrees").join(name),
            ..UiAgent::default()
        }
    }

    fn mission() -> LaunchRecord {
        LaunchRecord {
            id: "m".to_owned(),
            kind: Place::Mission,
            name: "refunds".to_owned(),
            mission: Some("refunds".to_owned()),
            objective: Some("Refunds end to end".to_owned()),
            no_session: true,
            actions: vec![
                Action {
                    id: 1,
                    goal: "Rewrite the cart".to_owned(),
                    state: Step::Doing,
                    agent: Some("l1".to_owned()),
                    ..Action::default()
                },
                Action {
                    id: 2,
                    goal: "Add the totals".to_owned(),
                    state: Step::Done,
                    agent: Some("l2".to_owned()),
                    result: Some("totals are there, 12 tests pass".to_owned()),
                    ..Action::default()
                },
                Action {
                    id: 3,
                    goal: "Write the guide".to_owned(),
                    origin: volee_proto::work::Origin::Asked,
                    ..Action::default()
                },
                Action {
                    id: 4,
                    goal: "Tidy the tests".to_owned(),
                    origin: volee_proto::work::Origin::Proposed,
                    ..Action::default()
                },
            ],
            trees: Some(vec![MissionTree {
                repo: "/code/shop".into(),
                branch: "mission/refunds".to_owned(),
                folder: "/code/shop/.claude/worktrees/refunds".into(),
                base: "main".to_owned(),
                made_at: 5,
                ..MissionTree::default()
            }]),
            ..LaunchRecord::default()
        }
    }

    /// A worker that was launched a moment ago: its session is not seen yet.
    fn coming(id: &str, name: &str, mission: &str, done_at: Option<i64>) -> LaunchRecord {
        LaunchRecord {
            id: id.to_owned(),
            kind: Place::Worker,
            name: name.to_owned(),
            mission: Some(mission.to_owned()),
            task: Some("Add the taxes".to_owned()),
            done_at,
            ..LaunchRecord::default()
        }
    }

    fn said() -> String {
        let snapshot = Snapshot {
            agents: vec![
                worker("w1", "refunds", "l1", 1),
                worker("w2", "totals", "l2", 2),
            ],
            missions: vec![MissionCard {
                name: "refunds".to_owned(),
                ..MissionCard::default()
            }],
            decisions: vec![DecisionCard {
                id: "q7".to_owned(),
                kind: volee_proto::ui::DecisionKind::Question,
                session_id: "w2".to_owned(),
                tool_name: String::new(),
                summary: "Which currency?".to_owned(),
                tool_input: serde_json::Value::Null,
                suggestions: Vec::new(),
                questions: serde_json::Value::Null,
                created_at: 0,
                expires_at: 0,
                asked_by: None,
            }],
            ..Snapshot::default()
        };
        let launches = [
            mission(),
            LaunchRecord {
                id: "l1".to_owned(),
                task: Some("Rewrite the cart\nin src/cart.rs".to_owned()),
                ..LaunchRecord::default()
            },
            coming("l3", "taxes", "refunds", None),
            // Gone, and of another mission: neither is one of its agents.
            coming("l4", "gone", "refunds", Some(4)),
            coming("l5", "stranger", "elsewhere", None),
            // Its launch failed, and its record was not closed.
            coming("l6", "failed", "refunds", None),
        ];
        let last = [
            Last {
                child: "w2".to_owned(),
                at: 3,
                summary: "an old one".to_owned(),
            },
            Last {
                child: "w2".to_owned(),
                at: 9,
                summary: "totals ended its turn".to_owned(),
            },
        ];
        let journal = [
            JournalEntry {
                id: 2,
                at: 8,
                repo: String::new(),
                branch: "refunds".to_owned(),
                tip: String::new(),
                kind: "mission".to_owned(),
                ok: true,
                automatic: false,
                message: "action 2 is done".to_owned(),
            },
            JournalEntry {
                id: 1,
                at: 7,
                repo: String::new(),
                branch: "elsewhere".to_owned(),
                tip: String::new(),
                kind: "merge".to_owned(),
                ok: true,
                automatic: false,
                message: "not of this mission".to_owned(),
            },
        ];
        let when = |at: i64| format!("t{at}");
        let named = Named {
            volee: "volee",
            coordinator: "refunds-coordinator",
            when: &when,
            now: 10,
            under_way: &|launch| launch.id == "l3",
        };
        text(
            &snapshot,
            &mission(),
            &launches,
            &last,
            &journal,
            Some("lead-shop"),
            &named,
        )
    }

    #[test]
    fn it_says_what_volee_knows_of_the_mission_and_nothing_else() {
        let said = said();
        for line in [
            "# Handover of the mission refunds",
            "You are \"refunds-coordinator\", its coordinator",
            "Its agents were not stopped",
            "the lead \"lead-shop\" asked for it, and you report to it",
            "Refunds end to end",
            "- 1 (in progress, refunds): Rewrite the cart",
            "- 2 (done, totals): Add the totals",
            "Its result, as its agent said it: totals are there, 12 tests pass",
            "- 3 (asked, not started: yours to start): Write the guide",
            "- 4 (proposed, nobody chose it): Tidy the tests",
            "- refunds (working, on action 1, in /code/shop/.claude/worktrees/refunds)",
            "It was asked: Rewrite the cart in src/cart.rs",
            "Its last report, t9: totals ended its turn",
            "- /code/shop: mission/refunds in /code/shop/.claude/worktrees/refunds, from main",
            "- taxes (launched, its session is not seen yet)\n  It was asked: Add the taxes",
            "- totals asks (q7): Which currency?",
            "- t8, mission refunds: action 2 is done",
        ] {
            assert!(said.contains(line), "missing {line:?} in:\n{said}");
        }
        assert!(!said.contains("an old one"), "{said}");
        assert!(
            !said.contains("- gone") && !said.contains("stranger"),
            "{said}"
        );
        assert!(!said.contains("- failed"), "{said}");
        assert!(!said.contains("not of this mission"), "{said}");
        assert!(!said.contains('\u{2014}'));
    }

    #[test]
    fn a_long_one_is_cut_at_its_end_and_says_so() {
        let long = format!("{}\n{}", "a line\n".repeat(LIMIT / 4), "the end");
        let kept = cut(long);
        assert!(kept.len() <= LIMIT + 80, "{}", kept.len());
        assert!(kept.ends_with("say the rest.)\n"), "{kept}");
        assert!(!kept.contains("the end\n"));
        assert_eq!(cut("short".to_owned()), "short");
    }
}
