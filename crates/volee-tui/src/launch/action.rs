//! Launching the agent an action needs (ADR 0061): the daemon says which, and
//! starts none.

use std::time::Duration;

use volee_mux::Multiplexer;
use volee_proto::blocking;
use volee_proto::fresh::{FreshNext, FreshNextBack, Next, NextBackParams};
use volee_proto::methods::Empty;
use volee_proto::mission::display_name;
use volee_proto::ui::UiSubscribe;
use volee_proto::work::NewAgent;

use super::{Busy, Done, Kind, Repo, Request, Setup, Where, choose, launch, new_session_id, plan};
use crate::close::{Reach, programs};
use crate::release::{self, Asked};

/// How long the daemon has to answer.
const ANSWER: Duration = Duration::from_secs(30);

fn reach(setup: &Setup) -> Reach {
    Reach {
        socket: setup.socket.clone(),
        home: setup.env.get("HOME").cloned().unwrap_or_default().into(),
        claude: setup.claude.clone(),
        env: setup.env.clone(),
        machine: programs::read_machine,
    }
}

/// What to launch for `agent`, asked by the agent this client runs in, if any.
/// `above` is the name of whom it reports to.
pub(super) fn request(agent: &NewAgent, setup: &Setup, above: Option<String>) -> Request {
    let record = &agent.record;
    let known = setup.repos.iter().find(|repo| repo.path == record.cwd);
    Request {
        kind: Kind::Worker,
        name: record.name.clone(),
        task: record.task.clone().unwrap_or_default(),
        repos: vec![known.cloned().unwrap_or_else(|| Repo::at(&record.cwd))],
        mission: record.mission.clone(),
        parent: setup.env.get("CLAUDE_CODE_SESSION_ID").cloned(),
        parent_name: above,
        model: agent.model.clone(),
        effort: agent.effort.clone(),
        action: record.action,
        words: Some(agent.words.clone()).filter(|words| !words.is_empty()),
        from_outside: agent.from_outside,
        ..Request::default()
    }
}

/// Takes the launch of a fresh agent that an open interface is asked for (ADR 0094,
/// point 3). `None` when another interface has it, or when the daemon, which judges
/// again, gives the action to the agent there: its Journal says so.
pub(crate) fn take(setup: &Setup, next: &Next) -> Option<NewAgent> {
    let answer = blocking::call::<FreshNext>(&setup.socket, next.clone(), ANSWER).ok()?;
    answer.launch.filter(|_| answer.ok).map(|agent| *agent)
}

/// Gives back an action no fresh agent does: what volee does with it now.
fn back(agent: &NewAgent, why: &str, setup: &Setup) -> String {
    let record = &agent.record;
    let params = NextBackParams {
        mission: record.mission.clone().unwrap_or_default(),
        action: record.action.unwrap_or_default(),
        why: why.to_owned(),
        by: setup.env.get("CLAUDE_CODE_SESSION_ID").cloned(),
    };
    match blocking::call::<FreshNextBack>(&setup.socket, params, ANSWER) {
        Ok(answer) => answer.message,
        Err(error) => format!(
            "the daemon did not answer ({error}): within two minutes it says that nobody has the \
             action"
        ),
    }
}

/// Launches the agent an action needs, as `volee launch worker` does. The agent
/// it takes over from is released first, so that it works in the worktree of the
/// mission; when that is refused, it gets a worktree of its own, and the report
/// says why. The last line says the model, when volee chose it.
///
/// One launched instead of an agent that is heavy ([`NewAgent::instead`]) starts only
/// once that one is released: else the action goes to it, and nobody is launched.
pub fn for_action(
    agent: &NewAgent,
    setup: &Setup,
    adapters: &[Box<dyn Multiplexer>],
    place: Where,
) -> Done {
    let mut said = Vec::new();
    if let Some(before) = &agent.release_first {
        let asked = Asked {
            by: setup.env.get("CLAUDE_CODE_SESSION_ID").cloned(),
            ..Asked::default()
        };
        match release::release(before, &asked, &reach(setup)) {
            Ok(lines) => said.extend(lines),
            Err(why) if agent.instead => {
                let went = back(agent, &why, setup);
                let mut done = Done::refused(format!("new worker {}", agent.record.name), why);
                done.report.lines.push(went);
                return done;
            }
            Err(why) => said.push(why),
        }
    }
    let setup_of = setup;
    let mut setup = setup.clone();
    let mut above = None;
    if let Ok(now) = blocking::call::<UiSubscribe>(&setup.socket, Empty {}, ANSWER) {
        setup.busy = Busy::of(&now);
        let parent = agent.record.parent.as_ref();
        let mut agents = now.agents.iter();
        above = agents
            .find(|a| Some(&a.session_id) == parent)
            .map(display_name);
    }
    let mut request = request(agent, &setup, above);
    let chosen = choose(&mut request, &setup);
    let mut done = match plan(&request, &setup, &new_session_id(), place) {
        Ok(plan) => launch(&plan, &setup, adapters),
        Err(why) => Done::refused(format!("new worker {}", request.name), why),
    };
    if agent.instead && !done.ok {
        let went = back(agent, &done.report.lines.join(". "), setup_of);
        done.report.lines.push(went);
    }
    said.append(&mut done.report.lines);
    if done.ok {
        said.extend(chosen.map(|line| format!("model      {line}")));
    }
    done.report.lines = said;
    done
}

#[cfg(test)]
mod tests {
    use super::super::taken;
    use super::*;
    use volee_proto::records::LaunchRecord;

    /// Neither from the result before it, which its task holds, nor the most from
    /// the words of an agent that leads nothing.
    #[test]
    fn the_model_is_chosen_from_the_words_of_the_action_alone() {
        let chosen = |words: &str, from_outside: bool| {
            let agent = NewAgent {
                record: LaunchRecord {
                    name: "cart-2".to_owned(),
                    task: Some(format!(
                        "{words}\n\nWhat was done right before:\nDid a deep analysis of the cart"
                    )),
                    cwd: "/shop".into(),
                    ..LaunchRecord::default()
                },
                words: words.to_owned(),
                from_outside,
                ..NewAgent::default()
            };
            let mut request = request(&agent, &Setup::default(), None);
            choose(&mut request, &Setup::default());
            request.effort.unwrap()
        };
        assert_eq!(chosen("Fix the total", false), "medium");
        assert_eq!(chosen("Rename the files of the folder", true), "low");
        assert_eq!(chosen("Do a deep analysis of the cart", false), "high");
        assert_eq!(chosen("Do a deep analysis of the cart", true), "high");
    }

    #[test]
    fn the_agent_of_an_action_is_launched_on_what_the_daemon_said() {
        let folder = tempfile::tempdir().unwrap();
        let shop = folder.path().join("shop");
        std::fs::create_dir_all(shop.join(".claude/worktrees/cart")).unwrap();
        let mut agent = NewAgent {
            record: LaunchRecord {
                name: "cart".to_owned(),
                mission: Some("cart".to_owned()),
                action: Some(2),
                task: Some("the task, with what came before".to_owned()),
                cwd: shop.clone(),
                ..LaunchRecord::default()
            },
            model: Some("haiku".to_owned()),
            ..NewAgent::default()
        };
        let setup = Setup {
            repos: vec![Repo {
                name: "the shop".to_owned(),
                path: shop,
            }],
            ..Setup::default()
        };
        let asked = request(&agent, &setup, Some("chief".to_owned()));
        assert_eq!(asked.repos[0].name, "the shop");
        assert_eq!(
            (asked.action, asked.model.as_deref()),
            (Some(2), Some("haiku"))
        );
        // The first agent of a mission has its name, and works in its folder.
        assert_eq!(taken(&asked, &setup), None);
        let plan = plan(&asked, &setup, "u-1", Where::Background).unwrap();
        assert_eq!(plan.record.action, Some(2));
        // Another one never starts in a folder that is there.
        agent.record.mission = Some("refunds".to_owned());
        assert!(taken(&request(&agent, &setup, None), &setup).is_some());
    }
}
