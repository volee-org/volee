//! `volee tune`: the settings of one agent, and changing them (ADR 0067). The
//! daemon checks who calls: a lead changes the model and the effort of the
//! agents under it, the rest is the person's.

use anyhow::{Result, bail};
use volee_proto::act::AgentRef;
use volee_proto::mission::{agents_named, display_name, each_named};
use volee_proto::tune::{
    AskParams, CancelParams, Ends, MODE_ASKS, Progress, Source, TuneAsk, TuneCancel, TuneRead,
    Tuning, Wanted, Way, asks_before_a_command,
};
use volee_proto::ui::{Snapshot, UiAgent};

use crate::connect::{connect_or_start, snapshot};
use crate::table::align;
use crate::text::printable;

fn by() -> Option<String> {
    std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty())
}

/// The agent called `asked`, by its name, the one its session has in Claude Code
/// or the start of its session id. One that runs goes before a stopped one of the
/// same name, but not before the card of one that did not start: a session of its
/// name may be the person's.
fn named<'a>(snapshot: &'a Snapshot, asked: &str) -> Result<&'a UiAgent> {
    let mut found = agents_named(&snapshot.agents, asked);
    let by_name = |a: &&UiAgent| [&a.name, &a.session_name].contains(&&Some(asked.to_owned()));
    found.retain(|a| asked.len() >= 6 || by_name(a));
    if found.iter().any(|agent| agent.alive) {
        found.retain(|agent| agent.alive || agent.preparation.is_some());
    }
    match found[..] {
        [one] => Ok(one),
        [] => bail!("volee sees no agent called {}", printable(asked)),
        _ => bail!(
            "several agents are called {}: give the name of one, or the start of its session id: {}",
            printable(asked),
            printable(&each_named(&found))
        ),
    }
}

fn progress(progress: &Progress) -> String {
    match progress {
        Progress::Waiting { why } => format!("waits: {why}"),
        Progress::AskAgain { why } => format!("needs a new yes: {why}"),
        Progress::Stopped => "stopped for it, back in a few seconds".to_owned(),
        Progress::Back {
            model_to_confirm: true,
            ..
        } => "back; its model is certain once it has answered".to_owned(),
        Progress::Back { .. } => "back".to_owned(),
        Progress::Failed {
            why,
            restored: true,
        } => format!("did not take, it runs as before: {why}"),
        Progress::Failed { why, .. } => format!("did not take, and it does not run: {why}"),
        Progress::Dropped { why } => format!("let go: {why}"),
    }
}

/// The settings of an agent, one per line.
fn told(tuning: &Tuning) -> String {
    let rows: Vec<[String; 3]> = (tuning.settings.iter())
        .map(|setting| {
            let known = match setting.source {
                Source::Turn => "its last turn",
                Source::Launch => "asked at its launch",
                Source::Change => "asked by the last change",
                Source::Agent => "chosen for it",
                Source::General => "as for all",
                Source::Unknown => "nothing says it",
            };
            let fixed = setting.fixed.as_ref();
            [
                setting.field.word().to_owned(),
                printable(setting.value.as_deref().unwrap_or("unknown")).into_owned(),
                fixed.map_or(known.to_owned(), |why| format!("{known}; stays: {why}")),
            ]
        })
        .collect();
    let mut said = align(&rows);
    if let Some(change) = &tuning.change {
        let line = format!(
            "\nchange asked ({}): {}",
            change.wanted.words(),
            match &change.doubt {
                Some(doubt) => format!("not known: {doubt}"),
                None => progress(&change.progress),
            }
        );
        said.push_str(&printable(&line));
        if change.is_lost() {
            said.push_str(&printable(&format!(
                "\nif it is gone, say so: volee tune {} --cancel",
                tuning.name
            )));
        }
    }
    said
}

/// What stopping the agent does, for the one who asks.
fn warned(tuning: &Tuning, wanted: &Wanted) -> Vec<String> {
    let mut lines: Vec<String> = Ends::sorted(&tuning.ends_with_it)
        .map(|ends| printable(&ends.said()).into_owned())
        .collect();
    lines.push("lost: what is typed in its prompt and not sent".to_owned());
    if let Some(files) = tuning.temporary.said(tuning.way) {
        lines.push(printable(&files).into_owned());
    }
    if tuning.way == Way::Copy {
        lines.push(
            "it goes on in a copy of its conversation; the old one stays, stopped".to_owned(),
        );
    }
    if let Some(moved) = &tuning.mode_moved
        && wanted.permission_mode.is_none()
    {
        lines.push(printable(&moved.said()).into_owned());
    }
    let mode = wanted.permission_mode.as_deref();
    if mode.is_some_and(asks_before_a_command) {
        lines.push(MODE_ASKS.to_owned());
    }
    lines
}

/// Shows the settings of an agent, or asks to change those named.
pub(crate) async fn run(agent: &str, wanted: Wanted, yes: bool, json: bool) -> Result<()> {
    let session_id = named(&snapshot().await?, agent)?.session_id.clone();
    let client = connect_or_start().await?;
    let tuning = client
        .call::<TuneRead>(AgentRef {
            session_id: session_id.clone(),
        })
        .await?;
    if wanted.fields().is_empty() {
        if json {
            println!("{}", serde_json::to_string_pretty(&tuning)?);
        } else {
            println!("{}", told(&tuning));
        }
        return Ok(());
    }
    if wanted.restarts() {
        for line in warned(&tuning, &wanted) {
            println!("{line}");
        }
        if !tuning.ends_with_it.is_empty() && !yes {
            bail!("nothing was asked: --yes says that you agree to what ends with it");
        }
    }
    let acted = client
        .call::<TuneAsk>(AskParams {
            session_id,
            wanted,
            seen: (tuning.ends_with_it.into_iter())
                .map(|ends| ends.id)
                .collect(),
            by: by(),
        })
        .await?;
    if !acted.ok {
        bail!("{}", printable(&acted.message));
    }
    println!("{}", printable(&acted.message));
    Ok(())
}

/// Lets go of the change that waits.
pub(crate) async fn cancel(agent: &str) -> Result<()> {
    let snapshot = snapshot().await?;
    let agent = named(&snapshot, agent)?;
    let acted = connect_or_start()
        .await?
        .call::<TuneCancel>(CancelParams {
            session_id: agent.session_id.clone(),
            by: by(),
        })
        .await?;
    if !acted.ok {
        bail!("{}: {}", display_name(agent), printable(&acted.message));
    }
    println!("{}", printable(&acted.message));
    Ok(())
}

#[cfg(test)]
mod tests {
    use volee_proto::tune::{Change, Ends, Field, Setting};

    use super::*;

    fn agent(id: &str, name: &str, alive: bool) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            alive,
            ..UiAgent::default()
        }
    }

    #[test]
    fn the_agent_that_runs_goes_before_the_session_it_left() {
        let snapshot = Snapshot {
            agents: vec![
                agent("aaaaaaaa-1", "api", false),
                agent("bbbbbbbb-1", "api", true),
                agent("cccccccc-1", "web", true),
                agent("dddddddd-1", "web", true),
            ],
            ..Snapshot::default()
        };
        let found = |asked| named(&snapshot, asked).map(|a| a.session_id.as_str());
        assert_eq!(found("api").unwrap(), "bbbbbbbb-1");
        assert_eq!(found("aaaaaaaa").unwrap(), "aaaaaaaa-1");
        let two = found("web").unwrap_err().to_string();
        assert!(two.contains("web (cccccccc), web (dddddddd)"), "{two}");
        assert!(found("a").is_err());
        // One that did not start, and a session of its name: neither is chosen.
        let mut card = agent("launch:l1", "till", false);
        card.preparation = Some(volee_proto::prepare::Preparation::default());
        let both = Snapshot {
            agents: vec![card, agent("eeeeeeee-1", "till", true)],
            ..Snapshot::default()
        };
        let two = named(&both, "till").unwrap_err().to_string();
        assert!(two.contains("several agents are called till"), "{two}");
        assert_eq!(named(&both, "eeeeeeee").unwrap().session_id, "eeeeeeee-1");
        // The name Claude Code gives a session: of one agent only.
        let renamed = |id: &str, name: &str, now: &str| UiAgent {
            session_name: Some(now.to_owned()),
            ..agent(id, name, true)
        };
        let snapshot = Snapshot {
            agents: vec![
                renamed("aaaaaaaa-1", "cart", "river"),
                renamed("bbbbbbbb-1", "till", "both"),
                renamed("cccccccc-1", "docs", "both"),
            ],
            ..Snapshot::default()
        };
        let found = |asked| named(&snapshot, asked).map(|a| a.session_id.as_str());
        assert_eq!(found("cart").unwrap(), "aaaaaaaa-1");
        assert_eq!(found("river").unwrap(), "aaaaaaaa-1");
        let two = found("both").unwrap_err().to_string();
        assert!(two.contains("till (bbbbbbbb), docs (cccccccc)"), "{two}");
    }

    #[test]
    fn what_is_not_known_and_what_ends_are_said() {
        let tuning = Tuning {
            settings: vec![Setting {
                field: Field::Effort,
                value: None,
                source: Source::Unknown,
                fixed: Some("volee did not launch it".to_owned()),
            }],
            ends_with_it: vec![Ends {
                id: "1".to_owned(),
                what: "command: npm run dev".to_owned(),
                uncertain: false,
            }],
            change: Some(Change {
                wanted: Wanted {
                    model: Some("sonnet".to_owned()),
                    ..Wanted::default()
                },
                by: None,
                asked_at: 0,
                since: 0,
                progress: Progress::Waiting {
                    why: "it works".to_owned(),
                },
                doubt: None,
                gone: false,
            }),
            temporary: volee_proto::tune::Temporary::Empty,
            ..Tuning::default()
        };
        // Before the yes: its temporary files stay with the old session, by number
        // and folder, and when volee cannot tell it says so too.
        let holds = Tuning {
            temporary: volee_proto::tune::Temporary::Holds {
                count: 2,
                folder: "/jobs/0a1b2c3d/tmp".into(),
            },
            ..tuning.clone()
        };
        let lines = warned(&holds, &Wanted::default());
        assert!(lines[2].contains("2 in /jobs/0a1b2c3d/tmp"), "{lines:?}");
        assert!(lines[2].contains("stay there"), "{lines:?}");
        let unknown = Tuning {
            temporary: volee_proto::tune::Temporary::Unknown,
            ..tuning.clone()
        };
        let lines = warned(&unknown, &Wanted::default());
        assert!(lines[2].contains("if it wrote some"), "{lines:?}");
        let said = told(&tuning);
        assert!(said.contains("unknown"), "{said}");
        assert!(said.contains("stays: volee did not launch it"), "{said}");
        assert!(said.contains("model sonnet): waits: it works"), "{said}");
        let wanted = Wanted::default();
        let lines = warned(&tuning, &wanted);
        assert_eq!(lines.len(), 3);
        assert!(lines[1].contains("not sent"), "{lines:?}");
        let moved = Tuning {
            mode_moved: Some(volee_proto::tune::ModeMoved {
                chosen: "auto".to_owned(),
                now: "plan".to_owned(),
            }),
            ..tuning
        };
        let lines = warned(&moved, &wanted);
        assert!(lines[3].contains("is plan today"), "{lines:?}");
        for (mode, says) in [("manual", true), ("plan", true), ("auto", false)] {
            let wanted = Wanted {
                permission_mode: Some(mode.to_owned()),
                ..Wanted::default()
            };
            let lines = warned(&moved, &wanted);
            assert_eq!(lines.iter().any(|line| line == MODE_ASKS), says, "{mode}");
        }
    }
}
