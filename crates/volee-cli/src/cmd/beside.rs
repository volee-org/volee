//! `volee mission beside`: the launches that wait for the person to say whether
//! theirs is another subject than an open mission (ADR 0093). The daemon checks
//! that it is the person who answers.

use anyhow::{Context, Result, bail};
use volee_proto::methods::Empty;
use volee_proto::subject::{AnswerParams, SubjectAnswer, SubjectList, Waiting};
use volee_proto::work::one_line;

use super::lead_acts::by;
use crate::connect::connect_or_start;
use crate::text::printable;

/// What becomes of a launch that waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Becomes {
    /// It is another subject: its mission opens, and its agent starts.
    Open,
    /// It is the same one: it joins that mission, as an action.
    Join,
    /// Nobody does it.
    Drop,
}

/// The launches that wait, for the person to read.
fn listed(all: &[Waiting], program: &str) -> String {
    if all.is_empty() {
        return "no launch waits for you".to_owned();
    }
    let one = |one: &Waiting| {
        let task = one_line(one.record.task.as_deref().unwrap_or_default());
        let (id, by) = (one.id, one.by.spoken());
        let mut lines = vec![
            format!("{id}  {}: {task}", one.record.name),
            format!(
                "   launched by {by}, as another subject: \"{}\"",
                one.because
            ),
        ];
        lines.extend(
            (one.beside.iter())
                .map(|m| format!("   beside {}: {} ({})", m.name, m.objective, m.fact)),
        );
        lines.push(format!(
            "   another subject   {program} mission beside {id} open"
        ));
        let joins = one.beside.iter();
        lines.extend(joins.map(|m| {
            format!(
                "   the same subject  {program} mission beside {id} join {}",
                m.name
            )
        }));
        lines.push(format!(
            "   nobody does it    {program} mission beside {id} drop"
        ));
        lines.join("\n")
    };
    all.iter().map(one).collect::<Vec<_>>().join("\n\n")
}

/// The mission that `waiting` joins: the one that is named, or the only one.
fn joins(waiting: &Waiting, mission: Option<String>) -> Result<String> {
    match (mission, waiting.beside.as_slice()) {
        (Some(mission), _) => Ok(mission),
        (None, [only]) => Ok(only.name.clone()),
        (None, several) => {
            let names: Vec<&str> = several.iter().map(|one| one.name.as_str()).collect();
            bail!("say which mission it joins: {}", names.join(", "))
        }
    }
}

pub(crate) async fn beside(
    request: Option<u32>,
    becomes: Option<Becomes>,
    mission: Option<String>,
    json: bool,
) -> Result<()> {
    let client = connect_or_start().await?;
    let mut all = client.call::<SubjectList>(Empty {}).await?;
    if let Some(id) = request {
        all.retain(|one| one.id == id);
        if all.is_empty() {
            bail!(
                "no launch waits as {id}: see `{} mission beside`",
                super::name()
            );
        }
    }
    let (Some(becomes), Some(waiting)) = (becomes, all.first()) else {
        if json {
            println!("{}", serde_json::to_string_pretty(&all)?);
        } else {
            println!("{}", printable(&listed(&all, &super::name())));
        }
        return Ok(());
    };
    let params = |join| AnswerParams {
        id: waiting.id,
        join,
        by: by(),
    };
    let params = match becomes {
        Becomes::Open => {
            let waiting = waiting.clone();
            return tokio::task::spawn_blocking(move || super::launch::beside(&waiting))
                .await
                .context("the launch did not finish")?;
        }
        Becomes::Join => params(Some(joins(waiting, mission)?)),
        Becomes::Drop => params(None),
    };
    super::work::said(client.call::<SubjectAnswer>(params).await?).await
}

#[cfg(test)]
mod tests {
    use volee_proto::subject::Candidate;
    use volee_proto::work::Asker;

    use super::*;

    #[test]
    fn what_waits_is_listed_with_its_reason_and_the_three_answers() {
        assert_eq!(listed(&[], "volee"), "no launch waits for you");
        let mut waiting = Waiting {
            id: 3,
            because: "only the text".to_owned(),
            beside: vec![Candidate {
                name: "landing".to_owned(),
                objective: "Redesign the landing page".to_owned(),
                fact: "its name: words in common (landing)".to_owned(),
                ..Candidate::default()
            }],
            by: Asker::agent("s-1", "boss"),
            ..Waiting::default()
        };
        waiting.record.name = "texts".to_owned();
        waiting.record.task = Some("Write the texts of the landing page\nall of them".to_owned());
        let expected = "3  texts: Write the texts of the landing page
   launched by boss, as another subject: \"only the text\"
   beside landing: Redesign the landing page (its name: words in common (landing))
   another subject   volee mission beside 3 open
   the same subject  volee mission beside 3 join landing
   nobody does it    volee mission beside 3 drop";
        assert_eq!(listed(&[waiting.clone()], "volee"), expected);
        assert_eq!(joins(&waiting, None).unwrap(), "landing");
        waiting.beside.push(Candidate::default());
        assert!(joins(&waiting, None).is_err());
        assert_eq!(joins(&waiting, Some("a".to_owned())).unwrap(), "a");
    }
}
