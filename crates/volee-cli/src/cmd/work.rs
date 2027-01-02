//! `volee done` and the changes to what a mission has to do (ADR 0061). The
//! daemon judges who asks. An action that needs a new agent is launched here:
//! the daemon starts none.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use volee_proto::client::ClientError;
use volee_proto::methods::Method;
use volee_proto::split::{MissionSplit, SplitParams};
use volee_proto::ui::{MissionCard, UiAgent};
use volee_proto::work::{
    ActParams, Action, ActionRef, Answer, Change, DoneParams, FixParams, LeadRename,
    LeadRenameParams, MissionAct, MissionDone, MissionFix, MissionRename, NewAgent, Origin,
    RenameParams, Step,
};

use super::lead_acts::by;
use crate::connect::connect_or_start;
use crate::text::printable;

/// `<mission>/<number>`.
fn action_named(text: &str) -> Result<ActionRef> {
    text.rsplit_once('/')
        .and_then(|(mission, id)| {
            Some(ActionRef {
                mission: mission.to_owned(),
                id: id.parse().ok()?,
            })
        })
        .filter(|action| !action.mission.is_empty())
        .with_context(|| format!("{} is not <mission>/<number>", printable(text)))
}

/// The key of this request: the daemon takes it once, whatever is sent again.
fn key() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let since = since.unwrap_or_default().as_millis();
    format!("ask-{}-{since}", std::process::id())
}

/// Asks the daemon, and once more when it stopped before it answered.
async fn asked<M: Method>(params: M::Params) -> Result<M::Output>
where
    M::Params: Clone,
{
    let client = connect_or_start().await?;
    match client.call::<M>(params.clone()).await {
        Err(ClientError::Closed | ClientError::Io(_)) => {
            let client = connect_or_start().await?;
            Ok(client.call::<M>(params).await?)
        }
        said => Ok(said?),
    }
}

pub(crate) async fn done(
    result: String,
    next: Vec<String>,
    action: Option<String>,
    stuck: bool,
) -> Result<()> {
    let action = action.as_deref().map(action_named).transpose()?;
    let client = connect_or_start().await?;
    let params = DoneParams {
        result,
        next,
        action,
        by: by(),
        stuck,
    };
    said(client.call::<MissionDone>(params).await?).await
}

pub(crate) async fn fix(
    repo: String,
    words: String,
    model: Option<String>,
    effort: Option<String>,
) -> Result<()> {
    let setup = super::launch::setup(&crate::connect::paths()?)?;
    let found =
        volee_tui::launch::repo_named(&setup, &repo, &setup.here).map_err(anyhow::Error::msg)?;
    let params = FixParams {
        repo: found.path,
        words,
        model,
        effort,
        by: by(),
        key: key(),
    };
    said(asked::<MissionFix>(params).await?).await
}

pub(crate) async fn act(mission: String, what: Change) -> Result<()> {
    let params = ActParams {
        mission,
        what,
        by: by(),
        key: key(),
    };
    said(asked::<MissionAct>(params).await?).await
}

/// `volee mission split <mission>/<number>`: sent once, for a second one would say that
/// the action is gone.
pub(crate) async fn split(action: &str, into: Option<String>) -> Result<()> {
    let action = action_named(action)?;
    let params = SplitParams {
        mission: action.mission,
        id: action.id,
        into,
        by: by(),
    };
    let client = connect_or_start().await?;
    said(client.call::<MissionSplit>(params).await?).await
}

pub(crate) async fn rename(mission: String, name: String) -> Result<()> {
    let params = RenameParams {
        mission,
        name,
        by: by(),
    };
    let client = connect_or_start().await?;
    said(client.call::<MissionRename>(params).await?).await
}

/// `volee rename <lead> <new name>`: the daemon finds the lead, and refuses an
/// agent that asks.
pub(crate) async fn rename_lead(lead: String, name: String) -> Result<()> {
    let params = LeadRenameParams {
        session_id: lead,
        name,
        by: by(),
    };
    let client = connect_or_start().await?;
    said(client.call::<LeadRename>(params).await?).await
}

pub(crate) async fn show(mission: String, json: bool) -> Result<()> {
    let snapshot = crate::connect::snapshot().await?;
    let card = volee_proto::mission::meant(&snapshot.missions, &mission).with_context(|| {
        format!(
            "no mission is called {}: see `{} mission ls --all`",
            printable(&mission),
            super::name()
        )
    })?;
    if json {
        println!("{}", serde_json::to_string_pretty(card)?);
    } else {
        print!("{}", shown(card, &snapshot.agents));
    }
    Ok(())
}

/// The mission in lines.
fn shown(card: &MissionCard, agents: &[UiAgent]) -> String {
    let mut lines = vec![match &card.objective {
        Some(goal) => format!("{}: {}", card.called(), volee_proto::work::one_line(goal)),
        None => card.called().to_owned(),
    }];
    if card.shown.is_some() {
        lines.push(format!("opened as  {}", card.name));
    }
    if !card.before.is_empty() {
        lines.push(format!("also       {}", card.before.join(", ")));
    }
    for tree in card.trees.iter().filter(|tree| tree.shown) {
        lines.push(format!("branch     {}", tree.branch));
    }
    if let Some(version) = &card.version {
        let state = if version.released() {
            "released: the mission can be closed".to_owned()
        } else if version.frozen {
            "its release started".to_owned()
        } else if let Some(why) = version
            .tests_unknown
            .as_ref()
            .filter(|_| version.can_release())
        {
            format!("tests not known: {why}")
        } else if version.can_release() {
            "ready".to_owned()
        } else {
            format!("waits for: {}", version.waits_for.join(", "))
        };
        lines.push(format!("version    {}, {state}", version.version.number));
    }
    let rows: Vec<[String; 4]> = card.actions.iter().map(|a| row(a, agents)).collect();
    if rows.is_empty() {
        lines.push("no action: it was opened before missions had some".to_owned());
        return format!("{}\n", printable(&lines.join("\n")));
    }
    format!(
        "{}\n{}",
        printable(&lines.join("\n")),
        crate::table::align(&rows)
    )
}

/// One action: its number, where it is, its goal, and who or what came of it.
fn row(action: &Action, agents: &[UiAgent]) -> [String; 4] {
    // An agent reads this too: "you" would be nobody.
    let by = if action.by.is_person() {
        "the person".to_owned()
    } else {
        action.by.spoken()
    };
    let verb = match action.origin {
        Origin::Asked => "asked",
        Origin::Proposed => "proposed",
    };
    let state = match action.state {
        Step::Done if action.stuck => "stuck",
        Step::Done => "done",
        Step::Doing if action.silent_at.is_some() => "doing, no result yet",
        Step::Doing if action.given_at_rest() => "given by a hand over, no result yet",
        Step::Doing => "doing",
        Step::Next if action.missed.is_some() => "not received",
        Step::Next if action.on_its_way() => "on its way",
        Step::Next if action.release => "the release",
        Step::Next if action.started_by.is_some() => "started, waits for its agent",
        Step::Next if action.origin == Origin::Proposed => "proposed",
        Step::Next => "next",
    };
    let more = match &action.result {
        // Whose words the goal is, always: an agent reads this too.
        Some(result) => {
            let result = volee_proto::work::one_line(result);
            // Its agent says it, else whoever ended it for it.
            let said = match &action.done_by {
                Some(who) if who.is_person() => " (in the person's words)".to_owned(),
                Some(who) => format!(" (in the words of {})", who.spoken()),
                None => String::new(),
            };
            format!("{verb} by {by}{said} -> {result}")
        }
        None if action.release => String::new(),
        None => match &action.missed {
            Some(why) if action.agent.is_none() => {
                format!("{verb} by {by}. Nobody has it: {why}")
            }
            Some(why) => format!("{verb} by {by}. Its agent did not get it: {why}"),
            None => format!("{verb} by {by}"),
        },
    };
    // Who it waits for, once somebody asked for it or chose it.
    let waits = action.waits_for().map(|launch| {
        let mut all = agents.iter();
        let agent = all.find(|a| a.launch.as_deref() == Some(launch));
        agent.map_or_else(
            || "its agent".to_owned(),
            volee_proto::mission::display_name,
        )
    });
    let state = match waits {
        Some(name) if action.release || action.started_by.is_none() => {
            format!("{state}, waits for {name}")
        }
        Some(name) => format!("started, waits for {name}"),
        None => state.to_owned(),
    };
    [action.id.to_string(), state, action.goal.clone(), more]
        .map(|cell| crate::text::one_line(&cell).into_owned())
}

/// Prints what came of it, and launches the agent it needs.
pub(super) async fn said(answer: Answer) -> Result<()> {
    if !answer.ok {
        bail!("{}", printable(&answer.message));
    }
    println!("{}", printable(&answer.message));
    match answer.launch {
        Some(agent) => launched(*agent).await,
        None => Ok(()),
    }
}

/// How an action whose new agent did not start is given again.
fn waits(program: &str, mission: &str, action: u32) -> String {
    let start = format!("{program} mission start {mission} {action}");
    format!(
        "Action {action} of {mission} waits: `{start} --now` launches a new agent for it, and \
         `{start}` gives it to one that is free, if there is one"
    )
}

async fn launched(agent: NewAgent) -> Result<()> {
    let action = agent.record.action.unwrap_or_default();
    let mission = agent.record.mission.clone().unwrap_or_default();
    // Its agent is there, and has it again: the last line says so.
    let instead = agent.instead;
    let done = tokio::task::spawn_blocking(move || {
        let setup = super::launch::setup(&crate::connect::paths()?)?;
        let adapters = super::launch::adapters(&setup);
        let place = super::launch::typed_in(&setup, &adapters);
        Ok::<_, anyhow::Error>(volee_tui::launch::for_action(
            &agent, &setup, &adapters, place,
        ))
    })
    .await
    .context("the launch did not finish")??;
    let text = done.report.lines.join("\n");
    if !done.ok && instead {
        bail!("{}", printable(&text));
    }
    if !done.ok {
        // What was asked is not lost with the launch.
        bail!(
            "{}\n{}",
            printable(&text),
            printable(&waits(&super::name(), &mission, action)),
        );
    }
    println!("{}", printable(&text));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mission_says_where_each_action_is() {
        use volee_proto::work::{Asker, Version, VersionCard};
        let action = |id, goal: &str, state| Action {
            id,
            goal: goal.to_owned(),
            state,
            ..Action::default()
        };
        let card = MissionCard {
            name: "shop-1.2.1".to_owned(),
            objective: Some("the next patch".to_owned()),
            actions: vec![
                Action {
                    result: Some("the total is right".to_owned()),
                    done_by: Some(Asker::agent("s-1", "cart")),
                    ..action(1, "fix the total", Step::Done)
                },
                Action {
                    silent_at: Some(5),
                    ..action(2, "fix the tax", Step::Doing)
                },
                Action {
                    origin: Origin::Proposed,
                    by: Asker::agent("s-1", "cart"),
                    ..action(4, "test the refunds", Step::Next)
                },
                Action {
                    release: true,
                    origin: Origin::Proposed,
                    ..action(3, "release it", Step::Next)
                },
            ],
            version: Some(VersionCard {
                version: Version {
                    number: "1.2.1".to_owned(),
                    ..Version::default()
                },
                waits_for: vec!["1 in progress".to_owned()],
                ..VersionCard::default()
            }),
            ..MissionCard::default()
        };
        assert_eq!(
            shown(&card, &[]),
            "shop-1.2.1: the next patch\n\
             version    1.2.1, waits for: 1 in progress\n\
             1  done                  fix the total     asked by the person (in the words of cart) -> the total is right\n\
             2  doing, no result yet  fix the tax       asked by the person\n\
             4  proposed              test the refunds  proposed by cart\n\
             3  the release           release it\n"
        );
    }

    #[test]
    fn an_action_its_agent_does_not_have_is_said_so() {
        let sent = Action {
            agent: Some("w".to_owned()),
            started_by: Some(volee_proto::work::Asker::person()),
            ..Action::default()
        };
        assert_eq!(row(&sent, &[])[1], "on its way");
        let missed = Action {
            missed: Some("its session ended".to_owned()),
            ..sent
        };
        let missed = row(&missed, &[]);
        assert_eq!(missed[1], "not received");
        assert!(missed[3].ends_with("did not get it: its session ended"));
        let lost = Action {
            missed: Some(volee_proto::work::NEVER_CAME.to_owned()),
            started_by: Some(volee_proto::work::Asker::person()),
            ..Action::default()
        };
        let lost = row(&lost, &[]);
        assert_eq!(lost[1], "not received");
        let why = format!("Nobody has it: {}", volee_proto::work::NEVER_CAME);
        assert!(lost[3].ends_with(&why), "{}", lost[3]);
    }

    #[test]
    fn a_launch_that_failed_says_the_two_ways_to_give_its_action_again() {
        let said = waits("volee", "cart", 2);
        for command in [
            "`volee mission start cart 2 --now`",
            "`volee mission start cart 2`",
        ] {
            assert!(said.contains(command), "{said}");
        }
    }

    #[test]
    fn an_action_that_waits_says_for_whom() {
        use volee_proto::work::Asker;
        let agents = [UiAgent {
            launch: Some("l".to_owned()),
            name: Some("cart".to_owned()),
            ..UiAgent::default()
        }];
        let named = Action {
            named: Some("l".to_owned()),
            ..Action::default()
        };
        assert_eq!(row(&named, &agents)[1], "next, waits for cart");
        assert_eq!(row(&named, &[])[1], "next, waits for its agent");
        let chosen = Action {
            origin: Origin::Proposed,
            started_by: Some(Asker::person()),
            ..named
        };
        assert_eq!(row(&chosen, &agents)[1], "started, waits for cart");
        let release = Action {
            release: true,
            ..chosen.clone()
        };
        assert_eq!(row(&release, &agents)[1], "the release, waits for cart");
        // It is on its way: it waits for nobody.
        let sent = Action {
            agent: Some("l".to_owned()),
            ..chosen
        };
        assert_eq!(row(&sent, &agents)[1], "on its way");
    }

    #[test]
    fn an_action_is_named_by_its_mission_and_its_number() {
        let named = action_named("volee-0.25.1/12").unwrap();
        assert_eq!((named.mission.as_str(), named.id), ("volee-0.25.1", 12));
        for not in ["12", "/12", "cart/", "cart/x"] {
            assert!(action_named(not).is_err(), "{not}");
        }
    }
}
