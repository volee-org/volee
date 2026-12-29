//! Delivery evidence and the cleanup rule (ADR 0006).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::time::Timestamp;

/// Lines and files changed against the merge base with the base branch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffStat {
    /// Files changed.
    pub files: u32,
    /// Lines added.
    pub insertions: u32,
    /// Lines removed.
    pub deletions: u32,
}

impl fmt::Display for DiffStat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "+{} \u{2212}{}", self.insertions, self.deletions)
    }
}

/// Whether the agent's commits reached the remote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "push")]
pub enum PushState {
    /// The branch has no upstream.
    #[default]
    NoUpstream,
    /// Every local commit is on the remote.
    UpToDate,
    /// Some commits are only local.
    Ahead {
        /// Commits not pushed yet.
        commits: u32,
    },
    /// The repository has no remote: there is nowhere to push and no pull
    /// request to open. Work is ready once it is committed, and lands when
    /// its branch is merged into its base branch.
    NoRemote,
}

/// The state of a pull request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PrState {
    /// Opened as a draft.
    Draft,
    /// Open for review.
    Open,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
}

/// The combined state of a pull request's checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChecksState {
    /// The forge's answer does not say, or volee does not understand it: this proves
    /// nothing, and is not [`ChecksState::None`].
    #[default]
    Unread,
    /// None is listed, and the commit is too new on the forge to say that none will be.
    Unknown,
    /// There are no checks: none is listed, a while after the commit arrived.
    None,
    /// Some checks still run.
    Pending,
    /// Every check listed passed, but the list was not read twice yet: another one may
    /// still be missing from it.
    PassingOnce,
    /// Every check passed.
    Passing,
    /// At least one check failed.
    Failing,
}

/// A pull request opened from the agent's branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequest {
    /// The forge's number.
    pub number: u64,
    /// The web address.
    pub url: String,
    /// Its state.
    pub state: PrState,
    /// Its checks.
    pub checks: ChecksState,
    /// The commit at the head of the pull request when volee read it. volee
    /// keeps only a pull request opened from `origin` whose head is the tip
    /// of the agent's branch, so this is the tip the pull request proves
    /// something about; `None` in evidence recorded before volee read heads.
    #[serde(default)]
    pub head: Option<String>,
    /// The branch it goes into: it proves nothing about any other. `None` in
    /// evidence recorded before volee read it.
    #[serde(default)]
    pub base: Option<String>,
}

/// What volee can prove about an agent's work.
///
/// The evidence is about the agent's branch, not about wherever its worktree
/// happens to point. Proving a merge needs memory: a branch whose commits
/// were merged has no commit left that its base branch lacks, which looks
/// exactly like a branch that never had any. `unmerged_tip` is that memory,
/// carried from one check to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivery {
    /// Commits on the agent's branch that its base branch does not have.
    pub commits: u32,
    /// Uncommitted changes in the worktree.
    pub dirty: bool,
    /// Changes against the merge base with the base branch.
    pub diff: DiffStat,
    /// Push state of the branch.
    pub push: PushState,
    /// The branch is merged into its base branch: a tip once seen with
    /// commits of its own (`unmerged_tip`) is now part of the base branch.
    pub merged_into_base: bool,
    /// The pull request opened from the branch, if any.
    pub pull_request: Option<PullRequest>,
    /// A report message delivered for analysis work.
    pub report_delivered: bool,
    /// The tip of the agent's branch this evidence was computed from;
    /// `None` when the branch has no commit or no longer exists.
    #[serde(default)]
    pub tip: Option<String>,
    /// The last tip of the agent's branch seen with commits its base branch
    /// did not have. Once this commit is part of the base branch, the work is
    /// merged, even if the branch moved or was deleted afterwards.
    #[serde(default)]
    pub unmerged_tip: Option<String>,
    /// When the daemon started reading this evidence from git and the forge;
    /// `None` when it was never checked (no git source configured).
    #[serde(default)]
    pub checked_at: Option<Timestamp>,
}

impl Delivery {
    /// The pull request, when its head is the branch's current tip. A pull
    /// request read for an older tip says nothing about the commits made
    /// since, and one recorded without its head proves nothing: neither
    /// counts as evidence.
    pub fn pull_request_at_tip(&self) -> Option<&PullRequest> {
        self.pull_request
            .as_ref()
            .filter(|pr| pr.head.is_some() && pr.head == self.tip)
    }

    /// Whether the agent's repository has no remote: nothing can be pushed
    /// and no pull request opened.
    pub fn no_remote(&self) -> bool {
        self.push == PushState::NoRemote
    }

    /// Whether the work has landed: merged, merged through a pull request
    /// whose head is the branch's tip, or reported.
    pub fn is_delivered(&self) -> bool {
        self.merged_into_base
            || self.report_delivered
            || self
                .pull_request_at_tip()
                .is_some_and(|pr| pr.state == PrState::Merged)
    }

    /// A one-line summary such as `3 commits · pushed · PR #42 open, checks passing`.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.commits > 0 {
            let plural = if self.commits == 1 { "" } else { "s" };
            parts.push(format!("{} commit{plural}", self.commits));
        }
        parts.push(match self.push {
            PushState::NoUpstream => "not pushed".to_owned(),
            PushState::UpToDate => "pushed".to_owned(),
            PushState::Ahead { commits } => format!("{commits} to push"),
            PushState::NoRemote => "no remote".to_owned(),
        });
        if let Some(pr) = &self.pull_request {
            let state = match pr.state {
                PrState::Draft => "draft",
                PrState::Open => "open",
                PrState::Merged => "merged",
                PrState::Closed => "closed",
            };
            let checks = match pr.checks {
                ChecksState::Unread => ", checks not read",
                ChecksState::Unknown => ", checks not known yet",
                ChecksState::None => "",
                ChecksState::Pending => ", checks pending",
                ChecksState::PassingOnce | ChecksState::Passing => ", checks passing",
                ChecksState::Failing => ", checks failing",
            };
            parts.push(format!("PR #{} {state}{checks}", pr.number));
        } else if self.merged_into_base {
            parts.push("merged".to_owned());
        }
        if self.dirty {
            parts.push("uncommitted changes".to_owned());
        }
        parts.join(" \u{b7} ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIP: &str = "c0ffee";

    fn merged_pr() -> PullRequest {
        PullRequest {
            number: 42,
            url: "https://example.com/pr/42".into(),
            state: PrState::Merged,
            checks: ChecksState::Passing,
            head: Some(TIP.into()),
            base: Some("main".into()),
        }
    }

    #[test]
    fn summary_reads_like_a_sentence() {
        let delivery = Delivery {
            commits: 3,
            push: PushState::UpToDate,
            pull_request: Some(PullRequest {
                state: PrState::Open,
                ..merged_pr()
            }),
            ..Delivery::default()
        };
        assert_eq!(
            delivery.summary(),
            "3 commits \u{b7} pushed \u{b7} PR #42 open, checks passing"
        );
        let local = Delivery {
            commits: 1,
            push: PushState::Ahead { commits: 1 },
            dirty: true,
            ..Delivery::default()
        };
        assert_eq!(
            local.summary(),
            "1 commit \u{b7} 1 to push \u{b7} uncommitted changes"
        );
    }

    #[test]
    fn evidence_recorded_before_the_branch_tips_still_reads() {
        // The event log keeps evidence written before `tip` and
        // `unmerged_tip` existed.
        let old = r#"{"commits":2,"dirty":false,"diff":{"files":1,"insertions":3,"deletions":0},
            "push":{"push":"up-to-date"},"merged_into_base":false,"pull_request":null,
            "report_delivered":false}"#;
        let delivery: Delivery = serde_json::from_str(old).unwrap();
        assert_eq!(delivery.commits, 2);
        assert_eq!(delivery.tip, None);
        assert_eq!(delivery.unmerged_tip, None);

        let recorded = Delivery {
            tip: Some("6adc11fa9619748617663ded520ce631e9292269".into()),
            unmerged_tip: Some("6adc11fa9619748617663ded520ce631e9292269".into()),
            ..delivery
        };
        let json = serde_json::to_string(&recorded).unwrap();
        assert_eq!(serde_json::from_str::<Delivery>(&json).unwrap(), recorded);
    }

    #[test]
    fn a_pull_request_recorded_before_heads_reads_without_one() {
        let old = r#"{"commits":0,"dirty":false,"diff":{"files":0,"insertions":0,"deletions":0},
            "push":{"push":"up-to-date"},"merged_into_base":false,
            "pull_request":{"number":42,"url":"u","state":"merged","checks":"passing"},
            "report_delivered":false,"tip":"c0ffee"}"#;
        let delivery: Delivery = serde_json::from_str(old).unwrap();
        assert_eq!(delivery.pull_request.as_ref().unwrap().head, None);
        assert!(!delivery.is_delivered(), "no head, no proof");
    }
}
