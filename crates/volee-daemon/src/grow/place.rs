//! The projects of a mission, for the setting (ADR 0079): where the stance of
//! a coordinator above it is asked, and what "always" is offered for. Pure.
//!
//! The same reading as the judge of a finished mission
//! (`missions::finished`): from what the mission holds, never guessed.

use volee_core::practice::{Project, Scope};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::Snapshot;

/// The projects of a mission, and whether they are all known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Projects {
    /// Their names, sorted, each once.
    pub(crate) names: Vec<String>,
    /// Whether no repository of the mission is left unnamed.
    pub(crate) sure: bool,
}

/// The projects of the mission `record` makes: those of every agent listed in
/// it, and of each repository it has a branch in, named by an agent that works
/// under it. A repository nobody names is not guessed.
pub(crate) fn projects(record: &LaunchRecord, snapshot: &Snapshot) -> Projects {
    let name = record.mission.as_ref().unwrap_or(&record.name);
    let of_it = |agent: &&volee_proto::ui::UiAgent| {
        agent.mission.as_ref() == Some(name) || agent.left_by.as_ref() == Some(name)
    };
    let agents = snapshot.agents.iter().filter(of_it);
    let mut names: Vec<String> = agents.filter_map(|agent| agent.repo.clone()).collect();
    let mut sure = true;
    for tree in record.trees.iter().flatten() {
        let mut under = snapshot.agents.iter().filter(|agent| {
            agent.cwd.starts_with(&tree.repo) || agent.cwd.starts_with(&tree.folder)
        });
        match under.find_map(|agent| agent.repo.clone()) {
            Some(name) => names.push(name),
            None => sure = false,
        }
    }
    names.sort_unstable();
    names.dedup();
    let sure = sure && !names.is_empty();
    Projects { names, sure }
}

impl Projects {
    /// Where the setting is asked. Not all known: volee never looks after it
    /// by itself there.
    pub(crate) fn project(&self) -> Project<'_> {
        if self.sure {
            Project::among(&self.names)
        } else {
            Project::NotSure(&self.names)
        }
    }

    /// The one project an advice is filed under, when there is one and only
    /// one, and it is sure.
    pub(crate) fn one(&self) -> Option<&str> {
        match (&self.names[..], self.sure) {
            ([one], true) => Some(one),
            _ => None,
        }
    }

    /// What "always" is offered for: the project when there is exactly one,
    /// and else this mission. Never everything.
    pub(crate) fn always(&self, mission: &str) -> Scope {
        match self.one() {
            Some(one) => Scope::Project(one.to_owned()),
            None => Scope::Mission(mission.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use volee_proto::records::MissionTree;
    use volee_proto::ui::{Place, UiAgent};

    use super::*;

    fn agent(name: &str, repo: Option<&str>, cwd: &str) -> UiAgent {
        UiAgent {
            session_id: name.to_owned(),
            place: Place::Worker,
            mission: Some("refunds".to_owned()),
            repo: repo.map(str::to_owned),
            cwd: PathBuf::from(cwd),
            ..UiAgent::default()
        }
    }

    fn mission(repos: &[&str]) -> LaunchRecord {
        let tree = |repo: &&str| MissionTree {
            repo: PathBuf::from(repo),
            folder: PathBuf::from(repo).join(".claude/worktrees/refunds"),
            ..MissionTree::default()
        };
        LaunchRecord {
            kind: Place::Mission,
            name: "refunds".to_owned(),
            mission: Some("refunds".to_owned()),
            trees: Some(repos.iter().map(tree).collect()),
            ..LaunchRecord::default()
        }
    }

    fn snapshot(agents: Vec<UiAgent>) -> Snapshot {
        Snapshot {
            agents,
            ..Snapshot::default()
        }
    }

    #[test]
    fn one_project_is_asked_there_and_always_is_for_it() {
        let agents = vec![
            agent("a", Some("shop"), "/code/shop/.claude/worktrees/a"),
            agent("b", Some("shop"), "/code/shop/.claude/worktrees/b"),
        ];
        let found = projects(&mission(&["/code/shop"]), &snapshot(agents));
        assert_eq!(found.project(), Project::Named("shop"));
        assert_eq!(found.one(), Some("shop"));
        assert_eq!(found.always("refunds"), Scope::Project("shop".to_owned()));
    }

    #[test]
    fn several_projects_are_all_asked_and_always_is_for_the_mission() {
        let agents = vec![
            agent("a", Some("shop"), "/code/shop/x"),
            agent("b", Some("site"), "/code/site/x"),
        ];
        let found = projects(&mission(&["/code/shop", "/code/site"]), &snapshot(agents));
        assert!(matches!(found.project(), Project::Several(names) if names.len() == 2));
        assert_eq!(found.one(), None);
        assert_eq!(
            found.always("refunds"),
            Scope::Mission("refunds".to_owned())
        );
    }

    #[test]
    fn a_repository_nobody_names_is_not_guessed_and_never_everything() {
        // A branch in a repository no agent of it works under.
        let agents = vec![agent("a", Some("shop"), "/code/shop/x")];
        let found = projects(&mission(&["/code/shop", "/code/site"]), &snapshot(agents));
        assert_eq!(found.project(), Project::NotSure(&["shop".to_owned()]));
        assert_eq!(
            found.always("refunds"),
            Scope::Mission("refunds".to_owned())
        );
        // No project known at all.
        let none = projects(&mission(&[]), &snapshot(vec![agent("a", None, "/x")]));
        assert_eq!(none.project(), Project::NotSure(&[]));
        assert_ne!(none.always("refunds"), Scope::All);
    }
}
