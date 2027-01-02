//! The automatic merge under the setting of good practice (ADR 0079, 5.12).
//! For the project of a finished work, the setting says never, propose or do
//! it. `auto_merge_repos` of `rules.lua` keeps working: a project it lists is
//! one where the practice is set apart, unless the person chose something for
//! that very project.
//!
//! Whatever the position, the merge itself is the one of the rules: it asks
//! for the checks twice and refuses a red or an unknown one, a guessed base,
//! a high risk and what a rule refuses. This module only decides whether the
//! try is made, proposed, or not made at all.

use std::collections::HashMap;
use std::sync::Arc;

use volee_core::practice::{AUTO_MERGE, Part, Place, Scope, Subject, Verdict, Why, find};
use volee_rules::Risk;

use super::{Actions, By};
use crate::assess::RiskView;
use crate::practice::{Offer, Practices};
use crate::review::Target;
use volee_proto::methods::AgentCard;

/// What the default rule answers when `auto_merge` is not turned on in
/// `rules.lua`: nobody refused the change, the switch is simply off, and the
/// setting of the project is that switch.
const RULE_OFF: &str = "automatic merge is off";

/// The kind of the Journal line that says why a work was not merged by itself:
/// its check did not pass on what is delivered.
const NOT_PROVEN: &str = "proof";

/// What the Journal is to say of a try the proof was read for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Say {
    /// How to declare a check, once: this merge goes on without one.
    Declare,
    /// Why this work is not merged by itself.
    NotProven,
}

/// What is left of `asked` with what `said` of the work, and what to say.
/// Only a project that declares a check is asked for the proof: one that
/// declares none keeps the merge it had (an update changes nobody's
/// behaviour), and nothing but "tested on this result" passes.
fn with_proof(asked: Try, said: &crate::proof::Said) -> (Try, Option<Say>) {
    if asked == Try::No {
        return (asked, None);
    }
    if !said.declared() {
        let say = matches!(asked, Try::Merge(_)).then_some(Say::Declare);
        return (asked, say);
    }
    if said.verdict == volee_core::proof::Verdict::Tested {
        return (asked, None);
    }
    (Try::No, Some(Say::NotProven))
}

/// What to do with a finished work that could be merged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Try {
    /// Not by itself, and nothing is said.
    No,
    /// Merge it, for this reason.
    Merge(String),
    /// Propose it, for this reason.
    Propose(String),
}

/// Why this change may be merged without a person, when it may: the rules
/// allow it, or its risk is low and only their switch is off.
fn allowed(view: &RiskView, listed: bool) -> Option<String> {
    if view.level == Risk::High {
        return None;
    }
    if listed && view.auto_merge.allowed {
        return Some(view.auto_merge.reason.clone());
    }
    let rule = &view.rule;
    if rule.allowed {
        return Some(rule.reason.clone());
    }
    (rule.reason == RULE_OFF && view.level == Risk::Low)
        .then(|| "low risk, and the automatic merge is set for this project".to_owned())
}

/// What the setting says of the finished work of `target`. Without the
/// setting (a daemon built without it), the rules decide as they always did.
pub(super) fn decide(practices: Option<&Practices>, target: &Target, view: &RiskView) -> Try {
    let by_rules = view.auto_merge.allowed && view.level != Risk::High;
    let (Some(practices), Some(practice)) = (practices, find(AUTO_MERGE)) else {
        return if by_rules {
            Try::Merge(view.auto_merge.reason.clone())
        } else {
            Try::No
        };
    };
    let place = Place {
        project: volee_core::practice::Project::Named(&target.repo_name),
        mission: None,
    };
    let subject = Subject::Project(target.repo_name.clone());
    let stance = practices.stance(practice, Part::Act, &place, Some(&subject));
    let Some(reason) = allowed(view, by_rules) else {
        return Try::No;
    };
    // Listed in `auto_merge_repos`, and nothing was chosen for this very
    // practice: rules.lua decides, as it always did, even for a repository
    // the list of projects does not know.
    let chosen = matches!(&stance.why, Why::Says(entry) if entry.practice.is_some());
    if by_rules && !chosen {
        return Try::Merge(reason);
    }
    match stance.verdict {
        Verdict::Do => Try::Merge(reason),
        Verdict::Propose => Try::Propose(reason),
        Verdict::Nothing => Try::No,
    }
}

/// What the Journal says of a merge, by who asked for it.
pub(super) fn merged(by: &By<'_>, message: String) -> String {
    match by {
        By::Rule(reason) => format!("Merged automatically by your rules ({reason}). {message}"),
        By::Advice(reason) => format!("Merged on your yes to the advice ({reason}). {message}"),
        By::Lead(name) => format!("merged by agent {name}: {message}"),
        By::Person => message,
    }
}

/// The finished works whose merge was proposed, by session: the project and
/// the tip the advice was about.
pub(super) type Proposed = HashMap<String, (String, String)>;

impl Actions {
    /// Lets the setting of good practice decide of the automatic merge.
    pub(crate) fn following(self, practices: Arc<Practices>) -> Self {
        let _ = self.practices.set(practices);
        self
    }

    pub(super) fn practices(&self) -> Option<&Practices> {
        self.practices.get().map(Arc::as_ref)
    }

    /// Reads again what the checks prove of each finished work, for the
    /// cards, the lists and the reports. Blocking: one question to git for
    /// each, two when its tree is not the one tested.
    pub(super) fn look_at_proofs(&self, cards: &[AgentCard]) {
        if self.proofs.get().is_none() {
            return;
        }
        let mut said = HashMap::new();
        for card in cards.iter().filter(|card| card.finished_work) {
            let Some(target) = Target::of(card) else {
                continue;
            };
            let Some(tip) = target.tip() else {
                continue;
            };
            if let Some(proof) = self.proof(&target, &tip, &card.session_id) {
                said.insert(card.session_id.clone(), proof.view());
            }
        }
        let mut latest =
            (self.agents.proofs.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        if *latest != said {
            *latest = said;
            drop(latest);
            self.changed();
        }
    }

    /// A run of a check was just kept: the loop of the merges looks again.
    pub(crate) fn proof_recorded(&self) {
        self.changed();
    }

    /// What is left of `asked` once the proof of the work is read (ADR 0079,
    /// 5.4): in a project that declares a check, nothing is merged or
    /// proposed by itself but what that check passed on, exactly. A project
    /// that declares none keeps what it had, and the first merge says how to
    /// declare one. The person merges what they want, whatever it says.
    pub(super) fn proven(&self, agent: &AgentCard, target: &Target, tip: &str, asked: Try) -> Try {
        if asked == Try::No {
            return asked;
        }
        let Some(said) = self.proof(target, tip, &agent.session_id) else {
            return asked;
        };
        let told = |kind: &str| {
            let said = self.lock().journal_has(&target.repo_key(), tip, kind);
            said.unwrap_or(true)
        };
        match with_proof(asked, &said) {
            (left, None) => left,
            (left, Some(Say::Declare)) => {
                // Said once, in the words of the merge itself: one entry, not two.
                let first =
                    (self.proofs.get()).is_some_and(|proofs| proofs.first(&said.project, tip));
                let more = |reason: String| {
                    format!(
                        "{reason} · {} declares no check, so nothing says whether this was \
                         tested: `volee repos check {} \"<command>\"` declares one, and the \
                         automatic merge then asks for \"tested on this result\"",
                        said.project, said.project
                    )
                };
                match left {
                    Try::Merge(reason) if first => Try::Merge(more(reason)),
                    Try::Propose(reason) if first => Try::Propose(more(reason)),
                    left => left,
                }
            }
            (left, Some(Say::NotProven)) => {
                // Said once for this tip: the same tree, checked later, merges.
                if !told(NOT_PROVEN) {
                    let words = format!(
                        "Not merged by itself, nothing changed: {}. Once the check passes on \
                         these very files it is; you can merge it yourself at any time.",
                        said.sentence()
                    );
                    self.write(target, tip, NOT_PROVEN, true, true, &words);
                }
                left
            }
        }
    }

    /// Withdraws the advice of a merge whose fact is no longer true: the work
    /// moved, was merged, or its agent went back to work.
    pub(super) fn withdraw_merges(&self, cards: &[AgentCard]) {
        let Some(practices) = self.practices() else {
            return;
        };
        let mut proposed = self.proposed();
        proposed.retain(|session, (project, tip)| {
            let card = cards.iter().find(|card| card.session_id == *session);
            let target = card.filter(|card| card.finished_work).and_then(Target::of);
            let same = target.as_ref().and_then(Target::tip).as_ref() == Some(tip);
            let merged = target.as_ref().is_some_and(|target| {
                (self.lock())
                    .journal_has(&target.repo_key(), tip, "merge")
                    .unwrap_or(false)
            });
            if same && !merged {
                return true;
            }
            practices.withdraw(AUTO_MERGE, &Subject::Project(project.clone()));
            false
        });
    }

    /// Proposes the merge of the finished work of `agent`, once per tip, and
    /// only when it would pass now: its checks are asked for as a merge does.
    pub(super) fn propose_merge(
        self: &Arc<Self>,
        agent: &AgentCard,
        target: &Target,
        tip: &str,
        reason: &str,
    ) {
        let Some(practices) = self.practices() else {
            return;
        };
        let known = (self.proposed().get(&agent.session_id)).is_some_and(|(_, t)| t == tip);
        if known {
            return;
        }
        // The same questions as the merge, and nothing is merged: a red or an
        // unknown check gives no advice.
        let would = self.merge(agent, By::Rule(reason), tip, true);
        if !would.ok {
            return;
        }
        let project = target.repo_name.clone();
        (self.proposed()).insert(agent.session_id.clone(), (project.clone(), tip.to_owned()));
        let (actions, card, why) = (Arc::clone(self), agent.clone(), reason.to_owned());
        // The yes answers the commit the advice was about, and no other (ADR 0083).
        let judged = tip.to_owned();
        let name = agent.name.clone().unwrap_or_else(|| target.branch.clone());
        practices.offer(Offer {
            practice: AUTO_MERGE,
            part: Part::Act,
            subject: Subject::Project(project.clone()),
            about: format!("{name}, in {project}"),
            event: tip.to_owned(),
            agent: Some(agent.session_id.clone()),
            project: Some(project.clone()),
            mission: None,
            projects: None,
            seen: format!(
                "{name} is done: {} can merge into {}",
                target.branch, target.base
            ),
            why: format!("it passes what a merge asks ({reason}), and only waits for your key"),
            cost: 0,
            yes: Some((
                format!("merges {} into {} now", target.branch, target.base),
                Arc::new(move || {
                    let done = actions.merge(&card, By::Advice(&why), &judged, false);
                    if done.ok {
                        let undo = "To undo it: revert that merge on its base";
                        Ok(format!("{} {undo}", done.message))
                    } else {
                        Err(done.message)
                    }
                }),
            )),
            always: Scope::Project(project),
        });
    }
}

#[cfg(test)]
mod tests {
    use volee_core::practice::Position;
    use volee_proto::practice::SetParams;

    use super::*;
    use crate::assess::MergeView;

    fn view(level: Risk, listed: (bool, &str), rule: (bool, &str)) -> RiskView {
        RiskView {
            tip: "abc".to_owned(),
            level,
            reasons: Vec::new(),
            computed: level,
            overridden: false,
            auto_merge: MergeView {
                allowed: listed.0,
                reason: listed.1.to_owned(),
            },
            rule: MergeView {
                allowed: rule.0,
                reason: rule.1.to_owned(),
            },
        }
    }

    fn target() -> Target {
        Target {
            repo_name: "shop".to_owned(),
            repo_root: "/work/shop".into(),
            cwd: "/work/shop".into(),
            branch: "fix/cart".to_owned(),
            base: "main".to_owned(),
            guessed: false,
        }
    }

    const NOT_LISTED: (bool, &str) = (false, "auto merge not enabled for this repo");
    const OFF: (bool, &str) = (false, RULE_OFF);

    fn practices(dir: &std::path::Path, listed: &[&str]) -> Practices {
        std::fs::write(dir.join("config.lua"), "return {}").unwrap();
        let listed: Vec<String> = listed.iter().map(|s| (*s).to_owned()).collect();
        Practices::new(
            dir.join("config.lua"),
            Box::new(move || listed.clone()),
            None,
        )
    }

    fn set(practices: &Practices, scope: Scope, practice: Option<&str>, position: Position) {
        let done = practices.set(
            &SetParams {
                guided: false,
                scope,
                practice: practice.map(str::to_owned),
                position: Some(position),
            },
            crate::practice::By::Interface,
        );
        assert!(done.ok, "{}", done.message);
    }

    #[test]
    fn only_a_project_that_declares_a_check_is_asked_for_the_proof() {
        use volee_core::proof::{Doubt, Verdict};
        let said = |verdict: Verdict, check: Option<&str>| crate::proof::Said {
            verdict,
            check: check.map(str::to_owned),
            project: "shop".to_owned(),
            files: None,
        };
        let merge = || Try::Merge("low risk".to_owned());
        let propose = || Try::Propose("low risk".to_owned());
        // No check declared: as before, and how to declare one is said.
        let none = said(Verdict::Unknown(Doubt::NotDeclared), None);
        assert_eq!(with_proof(merge(), &none), (merge(), Some(Say::Declare)));
        assert_eq!(with_proof(propose(), &none), (propose(), None));
        assert_eq!(with_proof(Try::No, &none), (Try::No, None));
        // Declared: tested on this result, and nothing else.
        let tested = said(Verdict::Tested, Some("just check"));
        assert_eq!(with_proof(merge(), &tested), (merge(), None));
        assert_eq!(with_proof(propose(), &tested), (propose(), None));
        for verdict in [
            Verdict::Changed("a".to_owned()),
            Verdict::Failed(false),
            Verdict::Failed(true),
            Verdict::Never,
            Verdict::Unknown(Doubt::Hidden),
            Verdict::Unknown(Doubt::NoAnswer),
        ] {
            let not = said(verdict, Some("just check"));
            assert_eq!(with_proof(merge(), &not), (Try::No, Some(Say::NotProven)));
            assert_eq!(with_proof(propose(), &not), (Try::No, Some(Say::NotProven)));
            assert_eq!(with_proof(Try::No, &not), (Try::No, None));
        }
    }

    #[test]
    fn without_the_setting_the_rules_decide_as_before() {
        let listed = view(Risk::Low, (true, "low risk and automatic merge is on"), OFF);
        assert!(matches!(decide(None, &target(), &listed), Try::Merge(_)));
        let not = view(Risk::Low, NOT_LISTED, OFF);
        assert_eq!(decide(None, &target(), &not), Try::No);
    }

    #[test]
    fn a_general_position_never_merges_and_a_project_set_apart_does() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path(), &[]);
        let low = view(Risk::Low, NOT_LISTED, OFF);
        // Nobody answered: nothing new.
        assert_eq!(decide(Some(&practices), &target(), &low), Try::No);
        // "volee looks after it" for everything: the merge is only proposed.
        set(&practices, Scope::All, None, Position::LookAfter);
        assert!(matches!(
            decide(Some(&practices), &target(), &low),
            Try::Propose(_)
        ));
        // Set apart for the project: done.
        let shop = Scope::Project("shop".to_owned());
        set(
            &practices,
            shop.clone(),
            Some(AUTO_MERGE),
            Position::LookAfter,
        );
        assert!(matches!(
            decide(Some(&practices), &target(), &low),
            Try::Merge(_)
        ));
        // Never on a risk that is not low, nor on what a rule refuses.
        let medium = view(Risk::Medium, NOT_LISTED, OFF);
        assert_eq!(decide(Some(&practices), &target(), &medium), Try::No);
        let refused = view(Risk::Low, NOT_LISTED, (false, "touches the payments"));
        assert_eq!(decide(Some(&practices), &target(), &refused), Try::No);
        let high = view(Risk::High, NOT_LISTED, (true, "a rule said yes"));
        assert_eq!(decide(Some(&practices), &target(), &high), Try::No);
        // "never" for the project: nothing, and nothing is said.
        set(&practices, shop, Some(AUTO_MERGE), Position::Never);
        assert_eq!(decide(Some(&practices), &target(), &low), Try::No);
    }

    #[test]
    fn a_project_listed_in_rules_lua_keeps_merging_until_the_person_says_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("repos.json"),
            r#"{"repos": {"shop": {"path": "/work/shop"}}}"#,
        )
        .unwrap();
        let practices = practices(dir.path(), &["/work/shop"]);
        let listed = view(Risk::Low, (true, "low risk and automatic merge is on"), OFF);
        // Even before the question is answered: it is nothing new.
        assert!(matches!(
            decide(Some(&practices), &target(), &listed),
            Try::Merge(_)
        ));
        // And for a repository the list of projects does not know.
        let mut unknown = target();
        unknown.repo_name = "elsewhere".to_owned();
        assert!(matches!(
            decide(Some(&practices), &unknown, &listed),
            Try::Merge(_)
        ));
        let shop = Scope::Project("shop".to_owned());
        set(
            &practices,
            shop.clone(),
            Some(AUTO_MERGE),
            Position::Propose,
        );
        assert!(matches!(
            decide(Some(&practices), &target(), &listed),
            Try::Propose(_)
        ));
        set(&practices, shop, Some(AUTO_MERGE), Position::Never);
        assert_eq!(decide(Some(&practices), &target(), &listed), Try::No);
    }
}
