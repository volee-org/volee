//! `volee anomalies`: what volee finds wrong by itself (ADR 0045).

use anyhow::Result;
use volee_proto::anomaly::{Anomalies, Anomaly, AnomalyKind};
use volee_proto::methods::Empty;

use crate::connect::connect_or_start;
use crate::text::printable;

/// Prints the anomalies, or JSON with `--json`. Finding some is no error.
pub(crate) async fn run(json: bool) -> Result<()> {
    let found = connect_or_start()
        .await?
        .call::<Anomalies>(Empty {})
        .await?
        .anomalies;
    if json {
        println!("{}", serde_json::to_string_pretty(&found)?);
    } else if found.is_empty() {
        println!("Nothing wrong found.");
    } else {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        for anomaly in &found {
            println!("{}", line(anomaly, now));
        }
    }
    Ok(())
}

/// `no report      api (refunds)  2 h  it stopped, and coord was told nothing`
fn line(anomaly: &Anomaly, now: i64) -> String {
    let kind = match anomaly.kind {
        AnomalyKind::NoReport => "no report",
        AnomalyKind::NotDelivered => "not delivered",
        AnomalyKind::Unanswered => "unanswered",
        AnomalyKind::NotAsked => "not asked",
        AnomalyKind::Contradiction => "contradiction",
        AnomalyKind::Other => "other",
    };
    let mission = anomaly.mission.as_ref();
    let mission = mission.map_or_else(String::new, |mission| format!(" ({mission})"));
    let age = anomaly.since.map_or_else(
        || "?".to_owned(),
        |since| match (now - since).max(0) / 60_000 {
            minutes @ 0..=59 => format!("{minutes} min"),
            minutes @ 60..=1439 => format!("{} h", minutes / 60),
            minutes => format!("{} d", minutes / 1440),
        },
    );
    printable(&format!(
        "{kind:<13}  {}{mission}  {age}  {}",
        anomaly.agent, anomaly.what
    ))
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_what_who_since_when_and_why() {
        let mut anomaly = Anomaly {
            kind: AnomalyKind::NoReport,
            agent: "api".to_owned(),
            mission: Some("refunds".to_owned()),
            since: Some(0),
            what: "it stopped, and coord was told nothing".to_owned(),
            ..Anomaly::default()
        };
        assert_eq!(
            line(&anomaly, 2 * 3_600_000),
            "no report      api (refunds)  2 h  it stopped, and coord was told nothing"
        );
        (anomaly.mission, anomaly.since) = (None, None);
        assert_eq!(
            line(&anomaly, 0),
            "no report      api  ?  it stopped, and coord was told nothing"
        );
    }
}
