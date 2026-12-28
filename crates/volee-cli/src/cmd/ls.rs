//! `volee ls`: every agent of the interface, the ones that need you first.

use anyhow::Result;

use crate::connect::snapshot;

/// Prints the agents as a table, or as JSON with `--json`.
pub(crate) async fn run(json: bool) -> Result<()> {
    let snapshot = snapshot().await?;
    if json {
        let agents = volee_tui::list::listed_json(&snapshot)?;
        println!("{}", serde_json::to_string_pretty(&agents)?);
    } else {
        print!("{}", volee_tui::list::agents(&snapshot, &super::name()));
    }
    Ok(())
}
