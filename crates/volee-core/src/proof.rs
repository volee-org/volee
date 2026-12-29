//! The proof tied to what is delivered (ADR 0079, 5.4).
//!
//! A project declares one check command. volee never runs it: it sees an
//! agent run it, reads how it ended, and writes down with it the tree of the
//! files at that moment. At delivery one question is left: is the tree that
//! is delivered the very one the check passed on? [`verdict`] answers it from
//! facts alone, and in doubt it takes the weaker word: it never says
//! [`Verdict::Tested`] of anything but a pass seen on exactly that tree.

use serde::{Deserialize, Serialize};

/// Why a run of the check, or the whole question, says nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Doubt {
    /// The project declares no check command.
    NotDeclared,
    /// The line hides the exit code of the check: a pipe, `;`, a redirection,
    /// another program that launches it, options added to it.
    Hidden,
    /// It ran in another folder than the root of the worktree.
    OtherFolder,
    /// It started, and nothing said how it ended.
    NoAnswer,
    /// It was cut, or went on in the background.
    Cut,
    /// The files changed while it ran, or right as it ended.
    Moved,
    /// The files could not be read in time, or a merge or a rebase was under
    /// way there.
    NoTree,
    /// A line that ran it with other commands failed: nothing says which.
    NotAlone,
}

impl Doubt {
    /// Every doubt, for what stores one as a word.
    pub const ALL: [Self; 8] = [
        Self::NotDeclared,
        Self::Hidden,
        Self::OtherFolder,
        Self::NoAnswer,
        Self::Cut,
        Self::Moved,
        Self::NoTree,
        Self::NotAlone,
    ];

    /// The word it is stored as.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::NotDeclared => "not-declared",
            Self::Hidden => "hidden",
            Self::OtherFolder => "other-folder",
            Self::NoAnswer => "no-answer",
            Self::Cut => "cut",
            Self::Moved => "moved",
            Self::NoTree => "no-tree",
            Self::NotAlone => "not-alone",
        }
    }

    /// The doubt a stored word names.
    #[must_use]
    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|doubt| doubt.word() == word)
    }

    /// Why nothing is known, for a person.
    #[must_use]
    pub fn says(self) -> &'static str {
        match self {
            Self::NotDeclared => "no check is declared for this project",
            Self::Hidden => "the check ran in a line that hides how it ended",
            Self::OtherFolder => "the check ran in another folder than the root of the worktree",
            Self::NoAnswer => "the check started and nothing said how it ended",
            Self::Cut => "the check was cut, or went on in the background",
            Self::Moved => "the files changed while the check ran",
            Self::NoTree => "the files could not be read when the check ran",
            Self::NotAlone => "a line that ran the check with other commands failed",
        }
    }
}

/// How one run of the check ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ended {
    /// Exit code 0, of the check itself.
    Passed,
    /// Another exit code, of the check itself.
    Failed,
    /// Nothing sure.
    Unknown(Doubt),
}

/// One run of the check that volee saw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub ended: Ended,
    /// The tree of the files it ran on, when it is known and did not move
    /// during the run.
    pub tree: Option<String>,
    /// Whether the agent whose work is delivered, or one that works with it,
    /// ran it. A pass by anybody on the very tree is a proof; what another
    /// agent ran on another tree says nothing of this work.
    pub own: bool,
}

/// What volee can say of a finished work before it is merged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// The check passed on exactly the tree that is delivered.
    Tested,
    /// The check passed on the tree named here, and what is delivered is
    /// another.
    Changed(String),
    /// The last run that counts failed. `true` when what is delivered is not
    /// known to be the tree it failed on.
    Failed(bool),
    /// No run of the check was seen.
    Never,
    /// Nothing can be told.
    Unknown(Doubt),
}

impl Verdict {
    /// The words agreed with the person.
    #[must_use]
    pub fn word(&self) -> &'static str {
        match self {
            Self::Tested => "tested on this result",
            Self::Changed(_) => "changed since the test",
            Self::Failed(_) => "the check failed",
            Self::Never => "never tested",
            Self::Unknown(_) => "unknown",
        }
    }

    /// One short word, for a card or a column.
    #[must_use]
    pub fn short(&self) -> &'static str {
        match self {
            Self::Tested => "tested",
            Self::Changed(_) => "changed",
            Self::Failed(_) => "failed",
            Self::Never => "untested",
            Self::Unknown(_) => "unknown",
        }
    }

    /// The word a machine reads (`volee agents --json`).
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            Self::Tested => "tested",
            Self::Changed(_) => "changed",
            Self::Failed(_) => "failed",
            Self::Never => "never",
            Self::Unknown(_) => "unknown",
        }
    }
}

/// What the runs seen say of the tree `delivered`. `declared` is whether the
/// project declares a check; `runs` are in the order they started, and only
/// those of the check as it is declared now.
///
/// A pass on the very tree is the only thing that says [`Verdict::Tested`],
/// whoever ran it, unless a failure seen later may be on that tree too. With
/// none, the last run of the agents of this work says the rest.
#[must_use]
pub fn verdict(declared: bool, runs: &[Run], delivered: Option<&str>) -> Verdict {
    if !declared {
        return Verdict::Unknown(Doubt::NotDeclared);
    }
    // What is known of the delivered tree itself: the last pass or failure on
    // it. A failure whose tree nobody read may be on it too.
    let on_it = |run: &Run| delivered.is_some() && run.tree.as_deref() == delivered;
    // A pass of this work on other files, met first, is later than any
    // failure whose tree nobody read: that failure was answered.
    let mut answered = false;
    for run in runs.iter().rev() {
        match run.ended {
            Ended::Passed if on_it(run) => return Verdict::Tested,
            Ended::Passed if run.own => answered = true,
            Ended::Failed if on_it(run) => return Verdict::Failed(false),
            Ended::Failed if run.tree.is_none() && run.own && !answered => {
                return Verdict::Failed(true);
            }
            _ => {}
        }
    }
    let Some(last) = runs.iter().rev().find(|run| run.own) else {
        return Verdict::Never;
    };
    match (last.ended, &last.tree, delivered) {
        (Ended::Unknown(doubt), _, _) => Verdict::Unknown(doubt),
        (Ended::Failed, _, _) => Verdict::Failed(true),
        (Ended::Passed, Some(tree), Some(_)) => Verdict::Changed(tree.clone()),
        (Ended::Passed, _, _) => Verdict::Unknown(Doubt::NoTree),
    }
}

/// One line for a person: the word, then what it rests on. `check` is the
/// declared command, `project` the name to declare one under, and `files` how
/// many files differ between what was tested and what is delivered, when it
/// was counted.
#[must_use]
pub fn sentence(
    verdict: &Verdict,
    check: Option<&str>,
    project: &str,
    files: Option<usize>,
) -> String {
    let word = verdict.word();
    let check = check.unwrap_or("the check");
    match verdict {
        Verdict::Tested => format!("{word}: `{check}` passed on exactly these files"),
        Verdict::Changed(_) => match files {
            Some(1) => format!("{word}: `{check}` passed, and 1 file differs from what it ran on"),
            Some(count) => {
                format!("{word}: `{check}` passed, and {count} files differ from what it ran on")
            }
            None => format!("{word}: `{check}` passed on other files than these"),
        },
        Verdict::Failed(false) => format!("{word}: the last run of `{check}` on these files"),
        Verdict::Failed(true) => {
            format!("{word}: the last run of `{check}`, and nothing passed on these files since")
        }
        Verdict::Never => format!("{word}: no run of `{check}` was seen"),
        Verdict::Unknown(Doubt::NotDeclared) => format!(
            "{word}: {} (`volee repos check {project} \"<command>\"` declares one)",
            Doubt::NotDeclared.says()
        ),
        Verdict::Unknown(doubt) => format!("{word}: {}", doubt.says()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ended: Ended, tree: Option<&str>) -> Run {
        Run {
            ended,
            tree: tree.map(str::to_owned),
            own: true,
        }
    }

    fn other(ended: Ended, tree: Option<&str>) -> Run {
        Run {
            own: false,
            ..run(ended, tree)
        }
    }

    const HIDDEN: Ended = Ended::Unknown(Doubt::Hidden);

    #[test]
    fn a_pass_on_the_very_tree_is_the_only_thing_that_says_tested() {
        let passed = [run(Ended::Passed, Some("a"))];
        assert_eq!(verdict(true, &passed, Some("a")), Verdict::Tested);
        // Whoever ran it: the tree is the same content.
        let theirs = [other(Ended::Passed, Some("a"))];
        assert_eq!(verdict(true, &theirs, Some("a")), Verdict::Tested);
        // A line that hides its exit code, later, takes no proof away.
        let then = [run(Ended::Passed, Some("a")), run(HIDDEN, None)];
        assert_eq!(verdict(true, &then, Some("a")), Verdict::Tested);
        // It failed, then passed, on the same files.
        let again = [run(Ended::Failed, Some("a")), run(Ended::Passed, Some("a"))];
        assert_eq!(verdict(true, &again, Some("a")), Verdict::Tested);
        // The tree of an earlier run, delivered as it was.
        let back = [run(Ended::Passed, Some("a")), run(Ended::Passed, Some("b"))];
        assert_eq!(verdict(true, &back, Some("a")), Verdict::Tested);
    }

    #[test]
    fn a_pass_on_another_tree_says_changed_and_names_it() {
        let passed = [run(Ended::Passed, Some("a"))];
        assert_eq!(
            verdict(true, &passed, Some("b")),
            Verdict::Changed("a".to_owned())
        );
        let twice = [run(Ended::Passed, Some("a")), run(Ended::Passed, Some("c"))];
        assert_eq!(
            verdict(true, &twice, Some("b")),
            Verdict::Changed("c".to_owned())
        );
    }

    #[test]
    fn a_failing_last_run_says_that_it_failed() {
        let on_it = [run(Ended::Passed, Some("a")), run(Ended::Failed, Some("a"))];
        assert_eq!(verdict(true, &on_it, Some("a")), Verdict::Failed(false));
        let before = [run(Ended::Failed, Some("a"))];
        assert_eq!(verdict(true, &before, Some("b")), Verdict::Failed(true));
        // A failure nobody knows the tree of may be on what is delivered.
        let blind = [run(Ended::Passed, Some("a")), run(Ended::Failed, None)];
        assert_eq!(verdict(true, &blind, Some("a")), Verdict::Failed(true));
        // Fixed, and run again on other files: the pass is the last word.
        for failed_on in [Some("a"), None] {
            let fixed = [run(Ended::Failed, failed_on), run(Ended::Passed, Some("b"))];
            assert_eq!(
                verdict(true, &fixed, Some("c")),
                Verdict::Changed("b".to_owned())
            );
        }
    }

    #[test]
    fn no_run_seen_says_never_and_what_others_ran_elsewhere_is_no_run() {
        assert_eq!(verdict(true, &[], Some("a")), Verdict::Never);
        let theirs = [
            other(Ended::Passed, Some("x")),
            other(Ended::Failed, None),
            other(HIDDEN, None),
        ];
        assert_eq!(verdict(true, &theirs, Some("a")), Verdict::Never);
    }

    #[test]
    fn every_doubt_says_unknown_and_never_tested() {
        assert_eq!(
            verdict(false, &[run(Ended::Passed, Some("a"))], Some("a")),
            Verdict::Unknown(Doubt::NotDeclared)
        );
        for doubt in Doubt::ALL {
            // Even with the tree of the delivery written beside it.
            for tree in [None, Some("a")] {
                let runs = [run(Ended::Unknown(doubt), tree)];
                assert_eq!(verdict(true, &runs, Some("a")), Verdict::Unknown(doubt));
            }
            // After a pass on other files, the doubt is the last word.
            let runs = [
                run(Ended::Passed, Some("b")),
                run(Ended::Unknown(doubt), None),
            ];
            assert_eq!(verdict(true, &runs, Some("a")), Verdict::Unknown(doubt));
        }
        // The delivered tree could not be read: a pass proves nothing of it.
        let passed = [run(Ended::Passed, Some("a"))];
        assert_eq!(
            verdict(true, &passed, None),
            Verdict::Unknown(Doubt::NoTree)
        );
        // A pass whose own tree nobody read.
        let blind = [run(Ended::Passed, None)];
        assert_eq!(
            verdict(true, &blind, Some("a")),
            Verdict::Unknown(Doubt::NoTree)
        );
        assert_eq!(verdict(true, &blind, None), Verdict::Unknown(Doubt::NoTree));
    }

    #[test]
    fn the_words_are_the_ones_agreed() {
        let words: Vec<&str> = [
            Verdict::Tested,
            Verdict::Changed(String::new()),
            Verdict::Failed(false),
            Verdict::Never,
            Verdict::Unknown(Doubt::Hidden),
        ]
        .iter()
        .map(Verdict::word)
        .collect();
        assert_eq!(
            words,
            [
                "tested on this result",
                "changed since the test",
                "the check failed",
                "never tested",
                "unknown"
            ]
        );
        for doubt in Doubt::ALL {
            assert_eq!(Doubt::of(doubt.word()), Some(doubt));
        }
        assert_eq!(Doubt::of("passed"), None);
    }

    #[test]
    fn the_sentence_says_the_word_first_and_what_it_rests_on() {
        let say = |verdict: &Verdict, files| sentence(verdict, Some("just check"), "shop", files);
        assert_eq!(
            say(&Verdict::Tested, None),
            "tested on this result: `just check` passed on exactly these files"
        );
        assert_eq!(
            say(&Verdict::Changed("a".to_owned()), Some(2)),
            "changed since the test: `just check` passed, and 2 files differ from what it ran on"
        );
        assert_eq!(
            say(&Verdict::Changed("a".to_owned()), Some(1)),
            "changed since the test: `just check` passed, and 1 file differs from what it ran on"
        );
        assert_eq!(
            say(&Verdict::Never, None),
            "never tested: no run of `just check` was seen"
        );
        assert_eq!(
            sentence(&Verdict::Unknown(Doubt::NotDeclared), None, "shop", None),
            "unknown: no check is declared for this project (`volee repos check shop \
             \"<command>\"` declares one)"
        );
        assert!(say(&Verdict::Unknown(Doubt::Hidden), None).starts_with("unknown: "));
        assert!(say(&Verdict::Failed(true), None).starts_with("the check failed: "));
    }
}
