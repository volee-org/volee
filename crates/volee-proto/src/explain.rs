//! The explanation of a change (ADR 0092): what it does, why, where to look
//! first and, when the change has one, a path through the code whose every
//! link volee looked for.
//!
//! It is written by the read-only session of the AI review, and it is an
//! **opinion**: nothing here gates a merge, an approval or a rule. What volee
//! checked itself is said field by field ([`Step::found`], [`Place`], the
//! words); everything else is the session's word.
//!
//! What a session costs is given in the order the person cares about: the
//! seconds they wait, then the tokens, which are their quota, and last the
//! dollars, which are an equivalent and not a bill for somebody on a
//! subscription.

use serde::{Deserialize, Serialize};

use crate::methods::Method;

macro_rules! method {
    ($(#[$meta:meta])* $name:ident, $wire:literal, $params:ty, $output:ty) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy)]
        pub struct $name;

        impl Method for $name {
            const NAME: &'static str = $wire;
            type Params = $params;
            type Output = $output;
        }
    };
}

method!(
    /// The explanation of the branch of an agent, as it is now. Anybody may
    /// read it; nothing is asked and nothing is spent.
    ExplainGet,
    "explain.get",
    ExplainRef,
    ExplainView
);
method!(
    /// Asks the review session for the explanation, alone or with the review
    /// in one pass. Only the person asks: the daemon checks who calls.
    ExplainRequest,
    "explain.request",
    ExplainAsk,
    ExplainView
);
method!(
    /// Stops the writing that is going on. Only the person stops it.
    ExplainStop,
    "explain.stop",
    ExplainRef,
    ExplainView
);

/// The largest diff, in bytes, one session is asked to explain. Twice the
/// largest change of the trial, and not itself a measure.
pub const MOST_DIFF_BYTES: u64 = 250 * 1024;

/// The longest fixed word of the screen the session may give.
pub const WORD_MAX: usize = 28;

/// The fixed words of the screen, with the English volee shows when the
/// session gave none, or one that is too long.
pub const WORDS: [(&str, &str); 19] = [
    ("what", "What changes"),
    ("why", "Why"),
    ("look_first", "Look at first"),
    ("not_in_it", "Not in it"),
    ("parts", "The parts touched"),
    ("no_flow", "No flow"),
    ("file", "file"),
    ("files", "files"),
    ("touched", "touched"),
    ("not_touched", "not touched"),
    ("depends_on", "depends on"),
    ("new_link", "new link"),
    ("added_in", "added in"),
    ("link_added", "added link"),
    ("added", "added"),
    ("removed", "removed"),
    ("changed", "changed"),
    ("renamed", "renamed"),
    ("not_found", "not found"),
];

/// An agent whose branch is explained.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplainRef {
    /// The session id.
    pub session_id: String,
}

/// What can be asked of the review session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// The findings of the review, as `review.request` asks them.
    Review,
    /// The explanation alone.
    #[default]
    Explain,
    /// The review, then the explanation, in one session.
    Both,
}

impl Ask {
    /// The three asks, in the order the screen offers them.
    pub const ALL: [Self; 3] = [Self::Both, Self::Explain, Self::Review];

    /// Its name on the wire and in what is kept.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Explain => "explain",
            Self::Both => "both",
        }
    }
}

/// Parameters of [`ExplainRequest`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplainAsk {
    /// The session id.
    pub session_id: String,
    /// The explanation alone, or with the review. [`Ask::Review`] is refused
    /// here: it is `review.request`.
    #[serde(default)]
    pub ask: Ask,
    /// Writes again what this tip already has. It costs a session.
    #[serde(default)]
    pub again: bool,
}

/// Where the explanation of a branch is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Nothing was asked for this branch.
    #[default]
    Nothing,
    /// A session writes it, since [`ExplainView::since`].
    Writing,
    /// It is written; see [`ExplainView::current`] for whether it is of the
    /// tip of now.
    Written,
    /// The last session failed; [`ExplainView::message`] says why.
    Failed,
    /// The change is too large for one session: nothing is asked.
    TooLarge,
}

/// The explanation of a branch and what asking costs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExplainView {
    /// Where it is.
    pub state: State,
    /// The tip of the branch now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<String>,
    /// The commit the explanation is of. It may be older than the tip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Whether it is of the tip of now. When it is not, it is shown as "of
    /// `of`", never as the explanation of the change.
    #[serde(default)]
    pub current: bool,
    /// Since when it is being written, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// What is being written: the explanation alone, or with the review.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Ask>,
    /// What was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<Explanation>,
    /// The size of the diff, in bytes: what the estimate is made from.
    #[serde(default)]
    pub diff_bytes: u64,
    /// What each of the three asks would cost, said before asking.
    #[serde(default)]
    pub estimates: Vec<Estimate>,
    /// Why it failed, why nothing is asked, or what asking did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The language an explanation asked now would be asked in: the
    /// person's, as a name. volee's own sentences inside the explanation are
    /// in it when it has them ([`crate::said`]).
    #[serde(default)]
    pub language: String,
    /// The person's setting for when an explanation is written without
    /// being asked: `on_a_key`, `several_parts` or `always`.
    #[serde(default)]
    pub when: String,
}

/// What the session wrote, and what volee checked of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Explanation {
    /// What the change does. The session's word.
    #[serde(default)]
    pub what: String,
    /// The reason. The session's word.
    #[serde(default)]
    pub why: String,
    /// Where to look first. Each was checked: its file exists at that commit
    /// and its line is in it.
    #[serde(default)]
    pub places: Vec<Place>,
    /// How many places the session gave that do not exist, and were dropped.
    #[serde(default)]
    pub places_dropped: u32,
    /// What the change leaves out. The session's word.
    #[serde(default)]
    pub not_in_it: String,
    /// One path through the code, when the session drew one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<Flow>,
    /// The fixed words of the screen, in the person's language where the
    /// session gave one that fits, in English otherwise. Every key of
    /// [`WORDS`] is there.
    #[serde(default)]
    pub words: std::collections::BTreeMap<String, String>,
    /// How many of the words are the session's.
    #[serde(default)]
    pub words_kept: u32,
    /// The answer as plain text, when its block did not parse: it is shown
    /// as text and said to be one, and the fields above are empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plain: Option<String>,
    /// The language asked.
    #[serde(default)]
    pub language_asked: String,
    /// The language volee read in what came back, by its most common short
    /// words: a language code (`en`, `fr`, `de`, `es`, `it`, `pt`, `nl`), or
    /// nothing when it could not tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_back: Option<String>,
    /// Whether the language that came back is another than the one asked.
    /// False when volee could not compare them.
    #[serde(default)]
    pub language_differs: bool,
    /// Whether the findings of the review came in the same session.
    #[serde(default)]
    pub with_review: bool,
    /// What the session cost.
    #[serde(default)]
    pub cost: Cost,
    /// When it was written, in milliseconds.
    #[serde(default)]
    pub at: i64,
}

/// A place to look at first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// The file, from the root of the repository.
    pub file: String,
    /// The line in that file at that commit.
    pub line: u32,
    /// Why to look there. The session's word.
    pub says: String,
}

/// One path through the code: an opinion, each link of which was looked for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flow {
    /// Its title. The session's word.
    pub title: String,
    /// Its steps, in the order they happen.
    pub steps: Vec<Step>,
    /// How many steps volee found on their line.
    pub found: u32,
    /// The other paths of the change the session named and did not draw. A
    /// flow is one path: on a change of several parts it is never the whole.
    #[serde(default)]
    pub other_paths: Vec<String>,
    /// How many parts the change touches, as volee counts them from git.
    /// With more than one, the screen says "one path, of N parts touched".
    #[serde(default)]
    pub parts: u32,
    /// How many steps the session gave beyond those kept here: said, never
    /// dropped in silence ("12 steps, 10 drawn").
    #[serde(default)]
    pub steps_left: u32,
    /// How many other paths it named beyond those kept here.
    #[serde(default)]
    pub paths_left: u32,
}

/// One step of a flow.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Who calls.
    pub from: String,
    /// What it does. The session's word, in the person's language.
    pub verb: String,
    /// What is called or written.
    pub to: String,
    /// The file where it is.
    pub file: String,
    /// The line.
    pub line: u32,
    /// The name volee looked for on that line.
    pub name: String,
    /// Whether that name is on that exact line of that file at that commit,
    /// as a whole word. A step that is not found is kept, drawn dotted and
    /// counted.
    pub found: bool,
}

/// What a session cost, read from its result: the seconds first, then the
/// tokens, then the dollars.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// How long it took, in seconds.
    #[serde(default)]
    pub seconds: u32,
    /// Tokens read, every turn added, the cache included.
    #[serde(default)]
    pub read_tokens: u64,
    /// Of which not read from the cache.
    #[serde(default)]
    pub fresh_tokens: u64,
    /// Tokens written.
    #[serde(default)]
    pub written_tokens: u64,
    /// The models that really answered, whatever was asked: every one the
    /// result of the session names.
    #[serde(default)]
    pub models: Vec<ModelUse>,
    /// The equivalent in dollars Claude Code reports. Not a bill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
}

/// What one model read and wrote in a session.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelUse {
    /// Its name, as the result of the session gives it.
    pub model: String,
    /// Tokens read, the cache included.
    #[serde(default)]
    pub read_tokens: u64,
    /// Tokens written.
    #[serde(default)]
    pub written_tokens: u64,
    /// Its equivalent in dollars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
}

/// What an ask is expected to cost, said before asking.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estimate {
    /// What would be asked.
    pub ask: Ask,
    /// About how long, in seconds.
    pub seconds: u32,
    /// About how many tokens read, every turn added.
    pub read_tokens: u64,
    /// About how many tokens written.
    pub written_tokens: u64,
    /// How many sessions of this machine the figures come from. Zero: they
    /// are the figures of the trial of 2027-01-01.
    #[serde(default)]
    pub sessions: u32,
}

impl Estimate {
    /// Whether its figures are those of volee's trial, and not measures of
    /// this machine.
    #[must_use]
    pub const fn is_trial(&self) -> bool {
        self.sessions == 0
    }
}

/// A figure said as "about": two significant figures, rounded to the nearest
/// (30 415 gives 30 000, 18 321 gives 18 000, 4 862 gives 4 900). An estimate
/// is never said to the unit; what was really spent is.
#[must_use]
pub const fn about(number: u64) -> u64 {
    let mut unit = 1;
    while number / unit >= 100 {
        unit *= 10;
    }
    // The half of a unit is added before the cut: 4 862 is 4 900, not 4 800.
    (number.saturating_add(unit / 2) / unit) * unit
}

/// What the screen says of the money before asking: never a figure, since
/// the same session cost from one to five times as much in the trial.
pub const MONEY: &str = "a few cents at most";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_about_figure_has_two_significant_figures() {
        for (exact, said) in [
            (30_415, 30_000),
            (18_321, 18_000),
            (4_862, 4_900),
            (279_000, 280_000),
            (995, 1_000),
            (99, 99),
            (7, 7),
            (0, 0),
        ] {
            assert_eq!(about(exact), said, "{exact}");
        }
        assert_eq!(about(u64::MAX) / 10u64.pow(18), 18);
        assert!(Estimate::default().is_trial());
    }

    #[test]
    fn every_fixed_word_fits_in_english() {
        for (key, word) in WORDS {
            assert!(word.chars().count() <= WORD_MAX, "{key}");
        }
    }

    #[test]
    fn an_older_view_without_the_new_fields_is_still_read() {
        let view: ExplainView = serde_json::from_str(r#"{"state":"written"}"#).unwrap();
        assert_eq!(view.state, State::Written);
        assert!(!view.current && view.explanation.is_none());
    }

    #[test]
    fn the_ask_is_the_explanation_alone_when_it_is_not_said() {
        let ask: ExplainAsk = serde_json::from_str(r#"{"session_id":"s"}"#).unwrap();
        assert_eq!(ask.ask, Ask::Explain);
        assert!(!ask.again);
    }
}
