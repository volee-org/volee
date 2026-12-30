//! `volee mission ls` and `volee mission close`.

use anyhow::Result;

use crate::connect::snapshot;

/// Lists the missions of the interface, open ones only unless `all`.
pub(crate) async fn list(all: bool, json: bool) -> Result<()> {
    let snapshot = snapshot().await?;
    if json {
        let missions: Vec<_> = snapshot
            .missions
            .iter()
            .filter(|m| all || m.closed_on.is_none())
            .collect();
        println!("{}", serde_json::to_string_pretty(&missions)?);
    } else {
        print!(
            "{}",
            volee_tui::list::missions(&snapshot, all, &super::name())
        );
    }
    Ok(())
}

/// How `volee mission close` was asked.
#[derive(Debug, Default)]
pub(crate) struct How {
    pub(crate) summary: Option<String>,
    pub(crate) dry_run: bool,
    pub(crate) json: bool,
    pub(crate) remove: Vec<String>,
    pub(crate) frozen: bool,
    pub(crate) undone: Vec<u32>,
    /// Only when it is entirely over (`--finished`), and what it may do then.
    pub(crate) finished: Option<volee_tui::close::finished::Asked>,
}

/// `volee mission close`: the same rule and the same tidying as `space a c`
/// (ADR 0028). The refusal goes to stderr with a non-zero exit. When an agent
/// runs it, that agent is named in the journal and is never stopped itself.
pub(crate) async fn close(name: String, how: How) -> Result<()> {
    use anyhow::{Context, bail};
    let How {
        summary,
        dry_run,
        json,
        remove,
        frozen,
        undone,
        finished,
    } = how;
    let snapshot = snapshot().await?;
    let name = volee_proto::mission::identity(&snapshot.missions, &name).to_owned();
    if !snapshot
        .missions
        .iter()
        .any(|m| m.name == name && m.closed_on.is_none())
        && !volee_proto::mission::resumed(&snapshot, &name)
    {
        bail!(
            "no open mission is called {name}: see `{} mission ls`",
            super::name()
        );
    }
    let paths = crate::connect::paths()?;
    let reach = super::launch::reach(&paths);
    // Typed by an agent in its session, that session is who asks.
    let by = reach.env.get("CLAUDE_CODE_SESSION_ID").cloned();
    // Each step as it happens, on stderr: the report alone is the output.
    let say = |line: &str| eprintln!("{line}");
    say(&format!("Looking at what {name} holds..."));
    let plan = {
        let (snapshot, name, by, reach) =
            (snapshot.clone(), name.clone(), by.clone(), reach.clone());
        tokio::task::spawn_blocking(move || {
            volee_tui::close::plan_for(&snapshot, &name, by.as_deref(), &remove, &reach)
        })
        .await
        .context("the look at the mission did not finish")?
    };
    let plan = match plan {
        Ok(plan) => plan,
        // The refusal is for people: the lines say why.
        Err(lines) => bail!("{}", lines.join("\n")),
    };
    // Entirely over, or nothing at all: judged on the plan, before anybody is stopped.
    if let Some(asked) = finished {
        // Read now: the plan read git and the forge, and that takes a while.
        let (plan, reach) = (plan.clone(), reach.clone());
        let why = tokio::task::spawn_blocking(move || {
            match volee_tui::close::finished::look(&plan, &reach) {
                Ok(now) => volee_tui::close::finished::refusals(&plan, &now, asked),
                Err(why) => vec![why],
            }
        })
        .await
        .context("judging the mission did not finish")?;
        if !why.is_empty() {
            bail!(
                "{}",
                volee_tui::close::finished::refusal(&name, &why).join("\n")
            );
        }
    }
    let report = if dry_run {
        plan.expected()
    } else {
        let closing = volee_tui::close::Closing {
            summary: summary.unwrap_or_default(),
            by,
            frozen,
            undone,
            finished,
        };
        tokio::task::spawn_blocking(move || volee_tui::close::run(&plan, &closing, &reach, &say))
            .await
            .context("closing the mission did not finish")?
            .map_err(anyhow::Error::msg)?
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report.json())?);
    } else {
        for line in report.lines() {
            println!("{line}");
        }
    }
    Ok(())
}

/// `volee mission coordinate`: a fresh coordinator above the agents of a
/// mission that has none (ADR 0084), started by this command as `volee launch`
/// starts any agent; with `back`, the mission is again as it was. The daemon
/// checks who asks: the person, or the lead above the mission.
pub(crate) async fn coordinate(
    mission: String,
    back: bool,
    model: Option<String>,
    effort: Option<String>,
) -> Result<()> {
    use anyhow::{Context, bail};
    use volee_proto::grow::{BackParams, MissionGrowBack};
    use volee_tui::launch::grow;
    let by = std::env::var("CLAUDE_CODE_SESSION_ID").ok();
    if back {
        let params = BackParams {
            mission,
            failed: None,
            by,
        };
        let client = crate::connect::connect_or_start().await?;
        let acted = client.call::<MissionGrowBack>(params).await?;
        if !acted.ok {
            bail!("{}", acted.message);
        }
        println!("{}", acted.message);
        return Ok(());
    }
    let snapshot = snapshot().await?;
    let setup = super::launch::setup(&crate::connect::paths()?)?;
    let asked = grow::Asked {
        mission,
        model,
        effort,
        by_setting: false,
    };
    // It talks to the daemon and to `claude` without the runtime.
    let done = tokio::task::spawn_blocking(move || grow::coordinate(&asked, &setup, &snapshot))
        .await
        .context("the launch of the coordinator stopped")?;
    let text = done.report.lines.join("\n");
    if !done.ok {
        bail!("{text}");
    }
    println!("{text}");
    Ok(())
}

/// `volee mission handover`: the agent and the commits it still holds go to
/// another mission (ADR 0085); with `back`, it is of its first mission again.
/// The daemon checks who asks, reads git, and moves no commit.
pub(crate) async fn handover(
    agent: String,
    mission: Option<String>,
    back: bool,
    dry_run: bool,
) -> Result<()> {
    use volee_proto::hand::{HandOverParams, MissionHandOver};
    let params = HandOverParams {
        agent,
        to: mission,
        back,
        dry_run,
        by: std::env::var("CLAUDE_CODE_SESSION_ID").ok(),
    };
    let client = crate::connect::connect_or_start().await?;
    let acted = client.call::<MissionHandOver>(params).await?;
    if !acted.ok {
        anyhow::bail!("{}", acted.message);
    }
    println!("{}", acted.message);
    Ok(())
}
