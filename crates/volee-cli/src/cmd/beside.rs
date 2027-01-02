//! `volee mission choose`, or `beside`: the launches that wait for the person, in one
//! list. One question each: whether it is another subject than an open mission (ADR
//! 0093), then whether it may have the model or the effort it names (ADR 0094). The
//! daemon checks that it is the person who answers.

use anyhow::{Context, Result, bail};
use volee_proto::above::{Above, Door, Pick, What};
use volee_proto::methods::Empty;
use volee_proto::subject::{AnswerParams, SubjectAnswer, SubjectList, Waiting};
use volee_proto::work::one_line;

use super::lead_acts::by;
use crate::connect::connect_or_start;
use crate::table::align;
use crate::text::printable;

/// What becomes of a launch that waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Becomes {
    /// It is another subject: its mission opens, and its agent starts.
    Open,
    /// It is the same one: it joins that mission, as an action.
    Join,
    /// Effort high, and not max.
    High,
    /// Effort max, this time.
    Max,
    /// The model of the table.
    Table,
    /// The model that was named, this time.
    Named,
    /// The model that was named, each time in this mission.
    Always,
    /// Nobody does it.
    Drop,
}

/// The word that answers `pick` to a question about `what`.
const fn word(what: What, pick: Pick) -> &'static str {
    match (what, pick) {
        (What::Effort, Pick::Table) => "high",
        (What::Effort, Pick::Named | Pick::Always) => "max",
        (What::Model, Pick::Table) => "table",
        (What::Model, Pick::Named) => "named",
        (What::Model, Pick::Always) => "always",
    }
}

/// What `becomes` answers to `above`, when it is one of its answers.
fn picks(above: &Above, becomes: Becomes) -> Result<Pick> {
    let said = match becomes {
        Becomes::High => "high",
        Becomes::Max => "max",
        Becomes::Table => "table",
        Becomes::Named => "named",
        Becomes::Always => "always",
        Becomes::Open | Becomes::Join | Becomes::Drop => "",
    };
    let all = above.picks();
    let found = all.iter().find(|(pick, _)| word(above.what, *pick) == said);
    if let Some((pick, _)) = found {
        return Ok(*pick);
    }
    let words: Vec<&str> = all
        .iter()
        .map(|(pick, _)| word(above.what, *pick))
        .collect();
    bail!(
        "it waits for another answer: {} Say {} or drop",
        above.asks(),
        words.join(", ")
    )
}

/// The answers to `one`, each with the command that gives it.
fn answers(one: &Waiting, program: &str) -> Vec<[String; 2]> {
    let id = one.id;
    let line = |says: &str, word: &str| {
        let says = format!("   {says}");
        [says, format!("{program} mission choose {id} {word}")]
    };
    let mut all: Vec<[String; 2]> = match &one.above {
        Some(above) => (above.picks().into_iter())
            .map(|(pick, says)| line(&says, word(above.what, pick)))
            .collect(),
        None => std::iter::once(line("another subject", "open"))
            .chain(
                (one.beside.iter()).map(|m| line("the same subject", &format!("join {}", m.name))),
            )
            .collect(),
    };
    all.push(line("nobody does it", "drop"));
    all
}

/// The launches that wait, for the person to read.
fn listed(all: &[Waiting], program: &str) -> String {
    if all.is_empty() {
        return "no launch waits for you".to_owned();
    }
    let one = |one: &Waiting| {
        let task = one_line(one.record.task.as_deref().unwrap_or_default());
        let (id, by) = (one.id, one.by.spoken());
        let mut lines = vec![format!("{id}  {}: {task}", one.record.name)];
        if let Some(above) = &one.above {
            let did = match one.door {
                Door::Launch => "launched",
                _ => "asked",
            };
            lines.push(format!("   {did} by {by}: {}", above.asks()));
            lines.extend(above.facts().iter().map(|fact| format!("   {fact}")));
        } else {
            lines.push(format!(
                "   launched by {by}, as another subject: \"{}\"",
                one.because
            ));
            lines.extend(
                (one.beside.iter())
                    .map(|m| format!("   beside {}: {} ({})", m.name, m.objective, m.fact)),
            );
        }
        lines.push(align(&answers(one, program)).trim_end().to_owned());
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
                "no launch waits as {id}: see `{} mission choose`",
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
    let (join, pick) = match (becomes, &waiting.above) {
        (Becomes::Drop, _) | (Becomes::Open, None) => (None, None),
        (_, Some(above)) => (None, Some(picks(above, becomes)?)),
        (Becomes::Join, None) => (Some(joins(waiting, mission)?), None),
        (_, None) => bail!(
            "it waits to know whether it is another subject: say open, join or drop. Its model \
             and its effort come after"
        ),
    };
    if becomes == Becomes::Open || pick.is_some() && waiting.door == Door::Launch {
        let waiting = waiting.clone();
        return tokio::task::spawn_blocking(move || super::launch::goes_on(&waiting, pick))
            .await
            .context("the launch did not finish")?;
    }
    let params = AnswerParams {
        id: waiting.id,
        join,
        pick,
        by: by(),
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
   another subject   volee mission choose 3 open
   the same subject  volee mission choose 3 join landing
   nobody does it    volee mission choose 3 drop";
        assert_eq!(listed(&[waiting.clone()], "volee"), expected);
        assert_eq!(joins(&waiting, None).unwrap(), "landing");
        waiting.beside.push(Candidate::default());
        assert!(joins(&waiting, None).is_err());
        assert_eq!(joins(&waiting, Some("a".to_owned())).unwrap(), "a");
    }

    #[test]
    fn a_launch_above_the_table_is_listed_with_its_price_and_its_answers() {
        let above = Above {
            model: "fable".to_owned(),
            table: "opus".to_owned(),
            line: "ordinary work, opus, medium effort: writes code".to_owned(),
            price: "list price".to_owned(),
            ..Above::default()
        };
        let mut waiting = Waiting {
            id: 4,
            by: Asker::agent("s-1", "boss"),
            above: Some(above),
            ..Waiting::default()
        };
        waiting.record.name = "cart".to_owned();
        waiting.record.task = Some("Fix the total".to_owned());
        let expected = "4  cart: Fix the total
   launched by boss: effort max on fable?
   by its words: ordinary work, opus, medium effort: writes code
   list price
   what it will use: nobody can tell before
   high effort, and it starts  volee mission choose 4 high
   max, this time              volee mission choose 4 max
   nobody does it              volee mission choose 4 drop";
        assert_eq!(listed(&[waiting.clone()], "volee"), expected);
        let above = waiting.above.as_mut().unwrap();
        assert_eq!(picks(above, Becomes::Max).unwrap(), Pick::Named);
        assert!(picks(above, Becomes::Always).is_err());
        above.what = What::Model;
        assert_eq!(picks(above, Becomes::Always).unwrap(), Pick::Always);
        let why = picks(above, Becomes::Open).unwrap_err().to_string();
        assert!(why.contains("table, named, always or drop"), "{why}");
    }
}
