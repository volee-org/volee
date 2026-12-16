//! `volee mission ls`.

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
