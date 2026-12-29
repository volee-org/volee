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
        project: Some(&target.repo_name),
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
        let would = self.merge(agent, By::Rule(reason), true);
        if !would.ok {
            return;
        }
        let project = target.repo_name.clone();
        (self.proposed()).insert(agent.session_id.clone(), (project.clone(), tip.to_owned()));
        let (actions, card, why) = (Arc::clone(self), agent.clone(), reason.to_owned());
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
            seen: format!(
                "{name} is done: {} can merge into {}",
                target.branch, target.base
            ),
            why: format!("it passes what a merge asks ({reason}), and only waits for your key"),
            cost: 0,
            yes: Some((
                format!("merges {} into {} now", target.branch, target.base),
                Arc::new(move || {
                    let done = actions.merge(&card, By::Advice(&why), false);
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
                scope,
                practice: practice.map(str::to_owned),
                position: Some(position),
            },
            crate::practice::By::Interface,
        );
        assert!(done.ok, "{}", done.message);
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
