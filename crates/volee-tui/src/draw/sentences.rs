//! What the zoom says of an agent and of a mission: sentences a person reads,
//! each only when it teaches something, and only from what volee knows.

use volee_proto::tune::Change;
use volee_proto::ui::{DecisionKind, OnMission, Place, UiAgent};

use crate::app::{App, Status};
use crate::launched;
use crate::missions::facts::is_node;
use crate::tree;

/// How many agents are named in a sentence before they are counted.
const NAMED: usize = 3;

/// The sentence with the mark that ends it.
fn ended(mut sentence: String) -> String {
    sentence.truncate(sentence.trim_end().len());
    if !sentence.ends_with(['.', '!', '?', '…', ':']) {
        sentence.push('.');
    }
    sentence
}

fn capital(sentence: &str) -> String {
    let mut chars = sentence.chars();
    let first = chars.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(chars).collect()
}

/// `1 commit`, `3 commits`.
fn commits_words(n: u32) -> String {
    format!("{n} commit{}", if n == 1 { "" } else { "s" })
}

/// The first sentence of an objective, on one line.
pub(crate) fn first_sentence(text: &str) -> String {
    let line = text.lines().find(|line| !line.trim().is_empty());
    let line = line.unwrap_or_default().trim();
    let ends = line
        .char_indices()
        .filter(|(_, c)| matches!(*c, '.' | '!' | '?'));
    let mut ends = ends.filter(|(at, _)| {
        let rest = &line[at + 1..];
        // `0.27.0`, `e.g. this` and `config.lua` end nothing.
        let next = rest.trim_start().chars().next();
        rest.starts_with(' ') && next.is_some_and(|c| !c.is_lowercase())
    });
    let end = ends.next().map_or(line.len(), |(at, _)| at + 1);
    line[..end].to_owned()
}

/// What an agent at work does, when its tool call says so in words: `Now:
/// changes query.rs.`. A raw command and the name of a tool say nothing.
fn now(app: &App, agent: &UiAgent) -> Option<String> {
    if app.own_status(agent) != Status::Working {
        return None;
    }
    if let Some(what) = &agent.doing_for {
        return Some(ended(format!("Now: {what}")));
    }
    let doing = agent.doing.as_deref()?.trim();
    // Who a message is for, by the name the person knows.
    let written = || {
        let sent = agent.sent.iter().max_by_key(|sent| sent.at)?;
        let to = app.agent(&app.addressed(&sent.to)?)?;
        Some(format!("writes to {}", App::name(to)))
    };
    let written = (doing == "SendMessage").then(written).flatten();
    let what = match (written, doing.split_once(": ")) {
        (Some(what), _) => what,
        // The daemon says every call in words since 0.31.0.
        _ if !agent.did.is_empty() => launched::now(agent)?,
        (_, Some(("Edit" | "MultiEdit" | "Write" | "NotebookEdit", path))) => {
            format!("changes {}", path.rsplit(['/', '\\']).next()?)
        }
        // The name of a tool, or a tool and what it was given.
        (_, Some(_)) => return None,
        (_, None) if !doing.contains(' ') => return None,
        (_, None) => doing.to_owned(),
    };
    Some(ended(format!("Now: {what}")))
}

/// What it does now, else the last thing it said that teaches something.
pub(crate) fn does(app: &App, agent: &UiAgent) -> Option<String> {
    now(app, agent).or_else(|| last_said(agent))
}

pub(crate) fn last_said(agent: &UiAgent) -> Option<String> {
    let said = agent.last_said.as_deref()?;
    // Its wait is said in the same words, with whom it waits for.
    let bare = |text: &str| text.trim_end_matches(['.', '…', ' ']).to_owned();
    let wait = agent.waits_for_person.as_ref().map(|wait| &wait.why);
    let wait = wait.or(agent.asks_above.as_ref().map(|asked| &asked.why));
    let again = wait.is_some_and(|why| bare(why) == bare(said));
    (!again).then(|| format!("Last said: {said}"))
}

/// What keeps an agent from going on, those the person can unblock first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stuck {
    You,
    Stopped,
    Lead,
    /// The agent above has its question.
    Above,
}

fn stuck(app: &App, agent: &UiAgent) -> Option<Stuck> {
    let status = app.own_status(agent);
    if status == Status::AsksAbove {
        return Some(Stuck::Above);
    }
    if !status.waits_for_you() {
        return None;
    }
    let card = app.decision(&agent.session_id);
    let first = card.and_then(|card| app.snapshot.lead_first.get(&card.id));
    Some(if first.is_some_and(|until| *until > app.now) {
        Stuck::Lead
    } else if status == Status::Failed {
        Stuck::Stopped
    } else {
        Stuck::You
    })
}

/// What it waits for and from whom, after its name: `waits for you: Which
/// port?`.
fn waiting(app: &App, agent: &UiAgent) -> Option<String> {
    if app.own_status(agent) == Status::AsksAbove {
        let asked = agent.asks_above.as_ref()?;
        return Some(ended(format!(
            "asked {}: {}",
            app.above_it(agent),
            asked.why
        )));
    }
    let stuck = stuck(app, agent)?;
    let status = app.own_status(agent);
    if status == Status::Interrupted {
        let words = crate::draw::panel::INTERRUPTED;
        return Some(words.replacen('I', "i", 1));
    }
    if let Some(card) = app.decision(&agent.session_id) {
        let whom = if stuck == Stuck::Lead {
            "its lead"
        } else {
            "you"
        };
        let what = match card.kind {
            DecisionKind::Question => format!(": {}", card.summary),
            // The panel shows the whole command.
            DecisionKind::Permission if card.tool_name == "Bash" => {
                " to allow a command".to_owned()
            }
            DecisionKind::Permission => format!(" to allow {}", card.summary),
        };
        return Some(ended(format!("waits for {whom}{what}")));
    }
    let lost = agent.change.as_ref().is_some_and(Change::is_lost);
    let lost = lost.then_some(crate::draw::panel::OUT_OF_SIGHT);
    let wait = agent.waits_for_person.as_ref();
    let why = wait.map(|wait| wait.why.as_str());
    let why = why.or(agent.waiting_for.as_deref()).or(lost);
    let what = why.map_or_else(String::new, |why| format!(": {why}"));
    let words = match status {
        Status::Failed => "stopped",
        Status::InWords { declared: false } => "seems to wait for you",
        _ => "waits for you",
    };
    Some(ended(format!("{words}{what}")))
}

/// [`waiting`], for the card of the agent itself.
pub(crate) fn waits(app: &App, agent: &UiAgent) -> Option<String> {
    waiting(app, agent).map(|words| capital(&words))
}

/// What became of its commits, only when it has a sure count of its own: one that
/// works right on the branch of its mission has none.
pub(crate) fn commits(app: &App, agent: &UiAgent) -> Option<String> {
    let changes = agent.changes?;
    if matches!(agent.place, Place::Lead | Place::Mission) || app.branch_of(agent).is_none() {
        return None;
    }
    let left = changes.ahead;
    let said = match (agent.on_mission, agent.delivered) {
        // `ahead` is then that of the branch of the mission.
        (Some(_), None) | (Some(OnMission::Shared), _) => None,
        (Some(_), Some(0)) if left == 0 => None,
        (Some(_), Some(0)) => Some(format!("{}, not delivered yet.", commits_words(left))),
        (Some(_), Some(done)) => {
            let left = match left {
                0 => "none left to deliver".to_owned(),
                n => format!("{n} not delivered yet"),
            };
            Some(format!(
                "{} delivered to the mission, {left}.",
                commits_words(done)
            ))
        }
        (None, _) => match (&agent.merged_commit, crate::draw::merged_into(agent)) {
            (Some(_), Some(base)) if changes.merged => Some(format!("Merged into {base}.")),
            _ if left > 0 => {
                let base = agent.base.as_deref().unwrap_or("its base");
                Some(format!("{}, not in {base} yet.", commits_words(left)))
            }
            _ => None,
        },
    };
    let dirty = changes
        .dirty
        .then_some("Some of its changes are not committed.");
    match (said, dirty) {
        (Some(said), Some(dirty)) => Some(format!("{said} {dirty}")),
        (said, dirty) => said.or(dirty.map(str::to_owned)),
    }
}

/// Who works in a mission, when that teaches something its cards do not: who
/// waits for an answer, for that of the person first, and with `out`, because some of the cards
/// are out of the screen, what the others do.
pub(crate) fn crew(app: &App, on: &UiAgent, out: bool) -> Option<String> {
    let mut team = tree::subtree(app, on).split_off(1);
    team.retain(|agent| !is_node(agent));
    let mut held: Vec<(Stuck, &UiAgent)> = Vec::new();
    let mut others = Vec::new();
    for agent in team {
        match stuck(app, agent) {
            Some(by) => held.push((by, agent)),
            None => others.push(agent),
        }
    }
    held.sort_by_key(|(by, _)| *by);
    let more = held.split_off(held.len().min(NAMED));
    let mut said: Vec<String> = held
        .iter()
        .filter_map(|(_, agent)| Some(format!("{} {}", app.title(agent), waiting(app, agent)?)))
        .collect();
    for (by, one, several) in [
        (Stuck::You, "waits for you", "wait for you"),
        (Stuck::Stopped, "stopped", "stopped"),
        (Stuck::Lead, "waits for its lead", "wait for their lead"),
        (
            Stuck::Above,
            "asked the one above it",
            "asked the one above them",
        ),
    ] {
        match more.iter().filter(|(of, _)| *of == by).count() {
            0 => {}
            1 => said.push(format!("1 more {one}.")),
            n => said.push(format!("{n} more {several}.")),
        }
    }
    if out && !others.is_empty() {
        said.push(what_they_do(app, &others, !held.is_empty()));
    }
    (!said.is_empty()).then(|| said.join(" "))
}

/// `index works, taxes rests.`, or `8 agents: 5 work, 3 rest.`.
fn what_they_do(app: &App, agents: &[&UiAgent], after_others: bool) -> String {
    // For one, then for several.
    let words = |agent: &UiAgent| match app.own_status(agent) {
        Status::Working => ("works", "work"),
        Status::Finished | Status::Result => ("finished", "finished"),
        Status::Stuck => ("is stuck", "are stuck"),
        Status::Gone => ("ended", "ended"),
        _ => ("rests", "rest"),
    };
    if agents.len() <= NAMED {
        let each = agents.iter();
        let each = each.map(|agent| format!("{} {}", app.title(agent), words(agent).0));
        return format!("{}.", each.collect::<Vec<_>>().join(", "));
    }
    let mut counts: Vec<((&str, &str), usize)> = Vec::new();
    for agent in agents {
        let word = words(agent);
        match counts.iter_mut().find(|(known, _)| *known == word) {
            Some((_, n)) => *n += 1,
            None => counts.push((word, 1)),
        }
    }
    counts.sort_by_key(|((one, _), _)| match *one {
        "works" => 0,
        "finished" => 1,
        "rests" => 2,
        _ => 3,
    });
    let counts = counts
        .into_iter()
        .map(|((one, several), n)| format!("{n} {}", if n == 1 { one } else { several }));
    let who = if after_others { "others" } else { "agents" };
    let counts = counts.collect::<Vec<_>>().join(", ");
    format!("{} {who}: {counts}.", agents.len())
}

/// Who says what comes next, when nothing else does: nobody works, nobody
/// waits for an answer, and the one that coordinates said nothing.
pub(crate) fn next(app: &App, on: &UiAgent) -> Option<String> {
    let rests = |agent: &&UiAgent| {
        let status = app.own_status(agent);
        let waits = status.waits_for_you() || status == Status::AsksAbove;
        status != Status::Working && !waits
    };
    let team = tree::subtree(app, on);
    if on.last_said.is_some() || !team.iter().filter(|a| !is_node(a)).all(rests) {
        return None;
    }
    let who = if is_node(on) || on.place != Place::Mission {
        "you say"
    } else {
        "its coordinator says"
    };
    Some(format!("Everything rests: {who} what comes next."))
}
