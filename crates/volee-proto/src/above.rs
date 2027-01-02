//! A launch that names more than the table of ADR 0094 gives its work: effort `max`,
//! or the strongest model for ordinary or light work. Named by an agent, it waits for
//! the person, beside those that wait for their subject ([`crate::subject`]).

use serde::{Deserialize, Serialize};

use crate::work::{ActParams, FixParams};

/// What is asked about: one thing at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum What {
    /// The effort is `max`.
    #[default]
    Effort,
    /// The model is the strongest one.
    Model,
}

/// What was named and is asked about, with what the table gives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Above {
    /// Which of the two.
    pub what: What,
    /// The model it would run on: the one named, else the one of the table.
    pub model: String,
    /// The model of the table.
    pub table: String,
    /// What the table says of the work: `ordinary work, opus, medium effort: writes
    /// code`.
    pub line: String,
    /// The list price of a token on [`Self::model`], with its date.
    pub price: String,
    /// What an agent that runs so uses, when something says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<String>,
}

/// What nobody can say of a use, and is said instead of a number.
pub const NOBODY_CAN_TELL: &str = "nobody can tell before";

impl Above {
    /// The question, in one sentence.
    #[must_use]
    pub fn asks(&self) -> String {
        match self.what {
            What::Effort => format!("effort max on {}?", self.model),
            What::Model => format!("{} for this, and not {}?", self.model, self.table),
        }
    }

    /// What to know before choosing, one line each.
    #[must_use]
    pub fn facts(&self) -> Vec<String> {
        let used = self.used.as_deref().unwrap_or(NOBODY_CAN_TELL);
        vec![
            format!("by its words: {}", self.line),
            self.price.clone(),
            format!("what it will use: {used}"),
        ]
    }

    /// The answers, the one volee advises first, each with what it does. To drop it
    /// is always one more.
    #[must_use]
    pub fn picks(&self) -> Vec<(Pick, String)> {
        match self.what {
            What::Effort => vec![
                (Pick::Table, "high effort, and it starts".to_owned()),
                (Pick::Named, "max, this time".to_owned()),
            ],
            What::Model => vec![
                (Pick::Table, format!("{}, and it starts", self.table)),
                (Pick::Named, format!("{}, this time", self.model)),
                (
                    Pick::Always,
                    format!("{}, each time it is named in this mission", self.model),
                ),
            ],
        }
    }
}

/// What the person answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pick {
    /// What volee advises: effort `high`, or the model of the table.
    Table,
    /// What was named, this time.
    Named,
    /// The model that was named, each time in this mission. Never for `max`.
    Always,
}

/// What the person agreed to already, of a launch that is asked about twice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreed {
    /// Effort `max`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub max: bool,
    /// The model that was named.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub model: bool,
    /// That one, each time in this mission.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub always: bool,
}

/// What the answer lets go on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Door {
    /// A launch: the client of the person makes it.
    #[default]
    Launch,
    /// A launch the person joined to this open mission.
    Join(String),
    /// Something asked of an open mission, or started there.
    Act {
        /// As the agent asked it.
        params: Box<ActParams>,
        /// It may only propose it there.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        proposes: bool,
        /// volee was not sure that it has the subject of that mission.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        unsure: bool,
    },
    /// What is wrong in a repository, for its next version.
    Fix(Box<FixParams>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_has_no_always_and_what_nobody_knows_is_said() {
        let mut above = Above {
            model: "fable".to_owned(),
            table: "opus".to_owned(),
            ..Above::default()
        };
        assert_eq!(above.asks(), "effort max on fable?");
        assert!(above.facts()[2].ends_with(NOBODY_CAN_TELL));
        let picks = |above: &Above| {
            let all = above.picks().into_iter();
            all.map(|(pick, _)| pick).collect::<Vec<_>>()
        };
        assert_eq!(picks(&above), [Pick::Table, Pick::Named]);
        above.what = What::Model;
        assert_eq!(above.asks(), "fable for this, and not opus?");
        assert_eq!(picks(&above), [Pick::Table, Pick::Named, Pick::Always]);
    }
}
