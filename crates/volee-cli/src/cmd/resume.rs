//! `volee resume`: the agents a restart or a cut ended, and starting them
//! again where they were (ADR 0052). This client starts them, never the
//! daemon, which only says which ones and gives each to one client.

use std::io::{BufRead as _, IsTerminal as _, Write as _};

use anyhow::{Context as _, Result, bail};
use volee_proto::again::{Again, Hold};
use volee_proto::ui::Snapshot;
use volee_tui::again;

use crate::connect::paths;
use crate::text::printable;

/// One line per agent, those "all" takes first.
fn listed(rows: &[Again]) -> Vec<String> {
    let mark = |row: &Again| match row.hold {
        None => "cut",
        Some(Hold::Ask(_)) => "you choose",
        Some(Hold::Cannot(_)) => "cannot",
    };
    let mut lines = Vec::new();
    for wanted in ["cut", "you choose", "cannot"] {
        for row in rows.iter().filter(|row| mark(row) == wanted) {
            let mission = row.mission.as_ref().filter(|m| **m != row.name);
            let mission = mission.map_or_else(String::new, |m| format!(" ({})", printable(m)));
            lines.push(format!(
                "{wanted:<11} {}{mission}: {}",
                printable(&row.name),
                printable(&row.words())
            ));
        }
    }
    lines
}

/// The agent `asked` names: its name, or the start of its session id.
fn named<'a>(rows: &'a [Again], asked: &str) -> Result<&'a Again> {
    let mut found: Vec<&Again> = rows.iter().filter(|row| row.name == asked).collect();
    if found.is_empty() && asked.len() >= 4 {
        found.extend(rows.iter().filter(|row| row.session_id.starts_with(asked)));
    }
    match found.as_slice() {
        [one] => Ok(one),
        [] => bail!(
            "{} is not to resume: it runs, you ended it, its mission is closed or its work landed. \
             `{} resume` lists those that are.",
            printable(asked),
            super::name()
        ),
        several => bail!(
            "several agents have this name: use the start of a session id, {}",
            several
                .iter()
                .map(|row| row.session_id.chars().take(8).collect::<String>())
                .collect::<Vec<_>>()
                .join(" or ")
        ),
    }
}

async fn start(these: Vec<(String, String)>, all: bool) -> Result<()> {
    let setup = super::launch::setup(&paths()?)?;
    let by = super::lead_acts::by();
    let acted =
        tokio::task::spawn_blocking(move || again::resume_all(&setup, &these, all, by.as_deref()))
            .await
            .context("the resume was cut")?;
    if !acted.ok && acted.message.contains("refused:") {
        bail!("{}", acted.message);
    }
    for line in acted.message.lines() {
        println!("{}", printable(line));
    }
    if !acted.ok {
        bail!("not every agent was resumed");
    }
    Ok(())
}

pub(crate) async fn run(agent: Option<String>, all: bool, yes: bool, json: bool) -> Result<()> {
    let snapshot: Snapshot = crate::connect::snapshot().await?;
    if !snapshot.looks_again {
        bail!("{}", volee_proto::rpc::older_daemon());
    }
    let rows = snapshot.again;
    let who = |row: &Again| (row.session_id.clone(), row.name.clone());
    if let Some(asked) = agent {
        // One with nothing left to do is not proposed, and starts when named.
        let row = named(&rows, &asked).or_else(|why| {
            let named = named(&snapshot.rested, &asked);
            if snapshot.rested.is_empty() {
                Err(why)
            } else {
                named
            }
        })?;
        return start(vec![who(row)], false).await;
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(());
    }
    let ready: Vec<&Again> = rows.iter().filter(|row| row.ready()).collect();
    if !all {
        if rows.is_empty() {
            println!("Nothing to resume: no agent was cut.");
            return Ok(());
        }
        for line in listed(&rows) {
            println!("{line}");
        }
        println!(
            "\n`{0} resume <agent>` resumes one; `{0} resume --all` the {1} cut.",
            super::name(),
            ready.len()
        );
        return Ok(());
    }
    if ready.is_empty() {
        println!(
            "None was cut for sure. `{} resume` lists the others.",
            super::name()
        );
        return Ok(());
    }
    println!("{} to resume:", ready.len());
    for row in &ready {
        println!("  {}: {}", printable(&row.name), printable(&row.words()));
    }
    if !yes {
        if !std::io::stdin().is_terminal() {
            bail!("nothing was started: --yes says that you agree");
        }
        print!("Resume these {}? [y/N] ", ready.len());
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().lock().read_line(&mut answer)?;
        if !matches!(answer.trim(), "y" | "Y" | "yes") {
            println!("Nothing was started.");
            return Ok(());
        }
    }
    start(ready.into_iter().map(who).collect(), true).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, id: &str, hold: Option<Hold>) -> Again {
        Again {
            session_id: id.to_owned(),
            name: name.to_owned(),
            how: "the machine stopped".to_owned(),
            hold,
            ..Again::default()
        }
    }

    #[test]
    fn the_list_says_what_all_takes() {
        let rows = [
            row(
                "old",
                "aaaa1",
                Some(Hold::Cannot("no conversation".to_owned())),
            ),
            row("api", "bbbb1", None),
        ];
        assert_eq!(
            listed(&rows),
            [
                "cut         api: the machine stopped",
                "cannot      old: cannot be resumed: no conversation"
            ]
        );
    }

    #[test]
    fn an_agent_is_named_or_given_by_its_session() {
        let rows = [
            row("api", "bbbb1", None),
            row("api", "cccc1", None),
            row("web", "dddd1", None),
        ];
        assert_eq!(named(&rows, "web").unwrap().session_id, "dddd1");
        assert_eq!(named(&rows, "cccc").unwrap().session_id, "cccc1");
        assert!(
            named(&rows, "api")
                .unwrap_err()
                .to_string()
                .contains("bbbb1 or cccc1")
        );
        assert!(named(&rows, "ddd").is_err());
    }
}
