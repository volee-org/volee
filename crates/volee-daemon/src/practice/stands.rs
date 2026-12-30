//! Where one agent stands, for the setting (ADR 0079): its project and its
//! mission, as whoever asks about it knows them.
//!
//! An agent whose project volee cannot name is not "about everything": it is in
//! a project volee does not know, and nothing is then done for it by itself. The
//! same answer is given to the advice that is made for it, and its "always" is
//! never wider than what is known.

use volee_core::practice::{Place, Project, Scope};

/// The project and the mission of one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stands {
    pub(crate) project: Option<String>,
    pub(crate) mission: Option<String>,
    /// It is truly in no project: a lead that works in no repository.
    nowhere: bool,
}

impl Stands {
    pub(crate) fn of(project: Option<&str>, mission: Option<&str>) -> Self {
        Self {
            project: project.map(str::to_owned),
            mission: mission.map(str::to_owned),
            nowhere: false,
        }
    }

    /// One that is in no project and no mission, and that volee knows to be so:
    /// what was said for everything holds for it.
    pub(crate) fn nowhere() -> Self {
        Self {
            project: None,
            mission: None,
            nowhere: true,
        }
    }

    /// Where the setting is asked.
    pub(crate) fn place(&self) -> Place<'_> {
        if self.nowhere {
            return Place::EVERYTHING;
        }
        Place {
            project: Project::of(self.project.as_deref()),
            mission: self.mission.as_deref(),
        }
    }

    /// What an advice about it carries beside its project, so that it is judged
    /// as it was made: `None` when its project is known.
    pub(crate) fn unsure(&self) -> Option<(Vec<String>, bool)> {
        (self.project.is_none() && !self.nowhere).then(|| (Vec::new(), false))
    }

    /// Where "always" sets the practice: its project, else its mission, and
    /// everything only for an agent that is in neither.
    pub(crate) fn always(&self) -> Scope {
        let mission = || self.mission.clone().map_or(Scope::All, Scope::Mission);
        self.project.clone().map_or_else(mission, Scope::Project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_in_no_known_project_is_not_about_everything() {
        let known = Stands::of(Some("shop"), Some("refunds"));
        assert_eq!(known.place().project, Project::Named("shop"));
        assert_eq!(known.unsure(), None);
        assert_eq!(known.always(), Scope::Project("shop".to_owned()));
        // Its project is not known: never as for everything.
        let unknown = Stands::of(None, Some("refunds"));
        assert_eq!(unknown.place().project, Project::NotSure(&[]));
        assert_eq!(unknown.place().mission, Some("refunds"));
        assert_eq!(unknown.unsure(), Some((Vec::new(), false)));
        assert_eq!(unknown.always(), Scope::Mission("refunds".to_owned()));
        // In no mission either: nothing narrower exists.
        let alone = Stands::of(None, None);
        assert_eq!(alone.place().project, Project::NotSure(&[]));
        assert_eq!(alone.always(), Scope::All);
        // A lead in no repository is known to be in none: everything holds.
        let lead = Stands::nowhere();
        assert_eq!(lead.place(), Place::EVERYTHING);
        assert_eq!((lead.unsure(), lead.always()), (None, Scope::All));
    }

    #[test]
    fn volee_looks_after_nothing_by_itself_for_an_agent_it_cannot_place() {
        use volee_core::practice::{
            Entry, OLD_GUESSED_WAITS, Part, Position, Said, Source, Verdict, find,
        };
        let entry = |practice: Option<&str>| Entry {
            scope: Scope::All,
            practice: practice.map(str::to_owned),
            position: Position::LookAfter,
            source: Source::Chosen,
            config: None,
        };
        let said = Said {
            entries: vec![entry(None), entry(Some(OLD_GUESSED_WAITS))],
            known: volee_core::practice::KNOWN,
            ..Said::default()
        };
        let practice = find(OLD_GUESSED_WAITS).unwrap();
        let of = |stands: &Stands| said.stance(practice, Part::Act, &stands.place()).verdict;
        assert_eq!(of(&Stands::of(Some("shop"), None)), Verdict::Do);
        assert_eq!(of(&Stands::of(None, None)), Verdict::Propose);
    }
}
