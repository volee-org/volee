//! What the person decides, in the window that closes a mission, of the work
//! nothing proves (ADR 0058). Without a decision it stays, in Worktrees.
//!
//! A branch is never deleted here: a worktree goes, its branch stays.

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use volee_proto::act::{
    Aside, SetAside, TidyWorktree, WorktreeRow, WorktreesSetAside, WorktreesTidy,
};
use volee_proto::blocking::{self, BlockingError};
use volee_proto::ui::TakenOver;

use super::{Note, Plan, Reach, Report};

/// How many workers of the mission are offered as who went on with the work.
const OTHERS: usize = 5;

/// What becomes of a work nothing proves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Fate {
    /// It stays as it is, listed under the mission.
    #[default]
    Stays,
    /// It landed by a proof that only the person may agree to: the worktree
    /// goes.
    Agreed(String),
    /// Somebody went on with it: noted, and the worktree goes.
    Taken(TakenOver),
    /// Nobody will: the worktree goes.
    Aside,
}

/// A work nothing proves, which nothing else keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Open {
    /// The main checkout.
    pub repo: PathBuf,
    /// The worktree.
    pub path: PathBuf,
    /// The commit it was at when the person was shown it.
    pub tip: Option<String>,
    /// What the person may choose, staying first.
    pub fates: Vec<Fate>,
    /// The one chosen.
    pub chosen: usize,
}

impl Open {
    /// What is chosen for it.
    #[must_use]
    pub fn fate(&self) -> &Fate {
        self.fates.get(self.chosen).unwrap_or(&Fate::Stays)
    }
}

impl Fate {
    /// What the window says of it.
    #[must_use]
    pub fn words(&self, mission: &str) -> String {
        match self {
            Self::Stays => format!("stays, in Worktrees, left by {mission}"),
            Self::Agreed(proof) => format!("remove its worktree: {proof}"),
            Self::Taken(taken) => format!("remove its worktree: {}", taken.words()),
            Self::Aside => "set aside: remove its worktree".to_owned(),
        }
    }
}

/// The choices for the worktree of `row`, whose other workers are `others`.
/// `None` when something else than a proof keeps it.
pub(super) fn open(row: &WorktreeRow, only_proof: bool, others: &[String]) -> Option<Open> {
    if !only_proof || row.branch.is_none() || row.main {
        return None;
    }
    let mut fates = vec![Fate::Stays];
    if let Some(proof) = &row.if_agreed {
        fates.push(Fate::Agreed(proof.clone()));
    } else {
        let taken = |by: &String, noted| {
            Fate::Taken(TakenOver {
                by: by.clone(),
                noted,
            })
        };
        fates.extend(row.taken_by.iter().map(|by| taken(by, false)));
        fates.push(Fate::Aside);
        let others = others.iter().filter(|by| row.taken_by.as_ref() != Some(by));
        fates.extend(others.take(OTHERS).map(|by| taken(by, true)));
    }
    Some(Open {
        repo: row.repo.clone(),
        path: row.path.clone(),
        tip: None,
        fates,
        chosen: 0,
    })
}

impl Plan {
    /// The kept worktrees the person decides of, in order.
    #[must_use]
    pub fn undecided(&self) -> Vec<(&Note, &Open)> {
        self.kept
            .iter()
            .filter_map(|note| Some((note, note.open.as_ref()?)))
            .collect()
    }

    /// Moves to another of them.
    pub(crate) fn turn_to(&mut self, down: bool) {
        let last = self.undecided().len().saturating_sub(1);
        self.on = if down {
            (self.on + 1).min(last)
        } else {
            self.on.saturating_sub(1)
        };
    }

    /// The next choice, or the one before, for the one the keys are on.
    pub(crate) fn choose(&mut self, forward: bool) {
        let on = self.on;
        let mut open = self.kept.iter_mut().filter_map(|note| note.open.as_mut());
        if let Some(open) = open.nth(on) {
            let many = open.fates.len().max(1);
            open.chosen = (open.chosen + if forward { 1 } else { many - 1 }) % many;
        }
    }
}

/// What the daemon answered: done, or why not.
type Said = Result<String, String>;

/// Does what was decided, once the mission is closed and its agents are gone.
/// The daemon judges each again.
pub(super) fn carry_out(plan: &Plan, report: &mut Report, reach: &Reach, pause: Duration) {
    for (note, open) in plan.undecided() {
        let done = match open.fate() {
            Fate::Stays => continue,
            Fate::Agreed(_) => patiently(pause, || agreed(open, reach)),
            // What volee deduced stays a deduction.
            Fate::Taken(taken) => {
                let by = taken.noted.then(|| taken.by.clone());
                patiently(pause, || set_aside(open, by.as_ref(), reach))
            }
            Fate::Aside => patiently(pause, || set_aside(open, None, reach)),
        };
        let kept = report.kept.iter().position(|kept| kept == note);
        match (done, kept) {
            (Ok(message), Some(at)) => {
                report.kept.remove(at);
                report.decided.push(message);
            }
            (Ok(message), None) => report.decided.push(message),
            (Err(why), Some(at)) => report.kept[at].why = why,
            (Err(why), None) => tracing::warn!(%why, "a decision was not carried out"),
        }
    }
}

/// Asks again while the daemon still lists what was just stopped.
fn patiently(pause: Duration, ask: impl Fn() -> Said) -> Said {
    let mut attempt = 1;
    loop {
        match ask() {
            Err(why) if attempt < super::SETTLE.0 && why.contains(" is in it") => {
                attempt += 1;
                thread::sleep(pause);
            }
            said => return said.map_err(|why| why.trim_start_matches("Kept: ").to_owned()),
        }
    }
}

fn in_words(error: &BlockingError) -> String {
    format!("the daemon did not remove it: {error}")
}

fn agreed(open: &Open, reach: &Reach) -> Said {
    let params = TidyWorktree {
        repo: open.repo.clone(),
        path: open.path.clone(),
        not_noted: true,
        ..TidyWorktree::default()
    };
    let done = blocking::call::<WorktreesTidy>(&reach.socket, params, super::SLOW)
        .map_err(|error| in_words(&error))?;
    if done.ok {
        Ok(done.message)
    } else {
        Err(done.message)
    }
}

fn set_aside(open: &Open, taken_by: Option<&String>, reach: &Reach) -> Said {
    let tip = open.tip.clone();
    let params = SetAside {
        path: open.path.clone(),
        tip: Some(tip.ok_or("volee could not read at which commit it was")?),
        taken_by: taken_by.cloned(),
        by: None,
    };
    let done: Aside = blocking::call::<WorktreesSetAside>(&reach.socket, params, super::SLOW)
        .map_err(|error| in_words(&error))?;
    if done.ok {
        Ok(done.message)
    } else {
        Err(done.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> WorktreeRow {
        WorktreeRow {
            path: "/r/.wt/api".into(),
            branch: Some("api".to_owned()),
            ..WorktreeRow::default()
        }
    }

    #[test]
    fn staying_is_the_first_choice_and_the_keys_go_round() {
        let mut row = row();
        row.taken_by = Some("ui".to_owned());
        let others = ["ui".to_owned(), "docs".to_owned()];
        let open = open(&row, true, &others).unwrap();
        let words: Vec<String> = open.fates.iter().map(|fate| fate.words("shop")).collect();
        assert_eq!(
            words,
            [
                "stays, in Worktrees, left by shop",
                "remove its worktree: taken over (deduced) by ui",
                "set aside: remove its worktree",
                "remove its worktree: taken over (noted) by docs",
            ]
        );
        let mut plan = Plan {
            kept: vec![
                Note::default(),
                Note {
                    open: Some(open),
                    ..Note::default()
                },
            ],
            ..Plan::default()
        };
        assert_eq!(plan.undecided()[0].1.fate(), &Fate::Stays);
        plan.turn_to(true);
        plan.choose(false);
        assert!(matches!(plan.undecided()[0].1.fate(), Fate::Taken(t) if t.by == "docs"));
        plan.choose(true);
        plan.choose(true);
        assert!(matches!(plan.undecided()[0].1.fate(), Fate::Taken(t) if t.by == "ui"));
    }

    #[test]
    fn a_proof_to_agree_to_is_not_called_an_abandon() {
        let mut row = row();
        row.if_agreed = Some("held by pull request #7, merged into main".to_owned());
        let open_ = open(&row, true, &["docs".to_owned()]).unwrap();
        assert_eq!(open_.fates.len(), 2);
        assert!(matches!(open_.fates[1], Fate::Agreed(_)));
        assert!(open(&row, false, &[]).is_none(), "something else keeps it");
    }
}
