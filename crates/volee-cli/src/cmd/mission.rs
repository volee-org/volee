//! `volee mission ls` and `volee mission close`.

use std::path::PathBuf;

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

/// `volee mission close`: the same rule and the same tidying as `space a c`
/// (ADR 0028). The refusal goes to stderr with a non-zero exit. When an agent
/// runs it, that agent is named in the journal and is never stopped itself.
pub(crate) async fn close(
    name: String,
    summary: Option<String>,
    dry_run: bool,
    json: bool,
    remove: Vec<String>,
    frozen: bool,
) -> Result<()> {
    use anyhow::{Context, bail};
    let snapshot = snapshot().await?;
    if !snapshot
        .missions
        .iter()
        .any(|m| m.name == name && m.closed_on.is_none())
    {
        bail!(
            "no open mission is called {name}: see `{} mission ls`",
            super::name()
        );
    }
    let paths = crate::connect::paths()?;
    let setup = super::launch::setup(&paths)?;
    let reach = volee_tui::close::Reach {
        socket: paths.socket.clone(),
        home: PathBuf::from(setup.env.get("HOME").cloned().unwrap_or_default()),
        claude: setup.claude.clone(),
        env: setup.env.clone(),
    };
    // Typed by an agent in its session, that session is who asks.
    let by = setup.env.get("CLAUDE_CODE_SESSION_ID").cloned();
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
    let report = if dry_run {
        plan.expected()
    } else {
        let closing = volee_tui::close::Closing {
            summary: summary.unwrap_or_default(),
            by,
            frozen,
        };
        tokio::task::spawn_blocking(move || volee_tui::close::run(&plan, &closing, &reach))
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
