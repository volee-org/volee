//! `volee practice`: what volee does of good practice by itself (ADR 0079),
//! read and chosen from a terminal. The daemon keeps it and knows who asks: an
//! agent is refused.

use anyhow::{Result, bail};
use volee_core::practice::{Part, Place, Position, Scope, Verdict, shown};
use volee_proto::methods::{Empty, Method};
use volee_proto::practice::{
    About, PracticeGiveBack, PracticeRead, PracticeSet, SetParams, Silenced, Subject, View,
};

use crate::connect::connect_or_start;
use crate::text::printable;

/// Asks the daemon, started when none runs.
fn ask<M: Method>(params: M::Params) -> Result<M::Output> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async { Ok(connect_or_start().await?.call::<M>(params).await?) })
}

/// The scope two options name: a project, a mission, or everything.
pub(crate) fn scope(project: Option<String>, mission: Option<String>) -> Result<Scope> {
    match (project, mission) {
        (Some(_), Some(_)) => bail!("name a project or a mission, not both"),
        (Some(project), None) => Ok(Scope::Project(project)),
        (None, Some(mission)) => Ok(Scope::Mission(mission)),
        (None, None) => Ok(Scope::All),
    }
}

fn subject(subject: &Subject) -> String {
    match subject {
        Subject::Agent(id) => format!("agent {}", id.chars().take(8).collect::<String>()),
        Subject::Project(name) => format!("project {name}"),
        Subject::Account => "your account".to_owned(),
        Subject::Mission(name) => format!("mission {name}"),
    }
}

fn silenced(one: &Silenced) -> String {
    match &one.name {
        Some(name) => format!("{} ({name})", subject(&one.subject)),
        None => subject(&one.subject),
    }
}

/// What `volee practice` prints for `scope`.
fn lines(view: &View, scope: &Scope) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(why) = &view.said.unreadable {
        lines.push(format!(
            "{why}: volee does nothing new until it can be read"
        ));
    }
    if !view.said.answered() {
        lines.push(
            "not chosen yet: volee does and says nothing new. `volee practice set \
             <look_after|propose|never>` chooses."
                .to_owned(),
        );
    }
    for entry in view
        .said
        .entries
        .iter()
        .filter(|entry| entry.practice.is_none())
    {
        lines.push(format!(
            "{:<24} {}",
            entry.scope.says(),
            entry.position.says()
        ));
    }
    let place = Place {
        project: match scope {
            Scope::Project(name) => volee_core::practice::Project::Named(name),
            _ => volee_core::practice::Project::Everything,
        },
        mission: match scope {
            Scope::Mission(name) => Some(name),
            _ => None,
        },
    };
    lines.push(String::new());
    lines.push(format!("for {}:", scope.says()));
    for practice in shown() {
        let stance = view.said.stance(practice, Part::Act, &place);
        let does = match stance.verdict {
            // A coordinator above a mission that grows is started only on a yes.
            Verdict::Do
                if practice.name == volee_core::practice::COORDINATOR_WORTH
                    && volee_proto::grow::ONLY_ON_A_YES =>
            {
                "proposes"
            }
            // What only a launch reads does the same under both positions.
            Verdict::Do | Verdict::Propose
                if [
                    volee_core::practice::MODEL_BY_TASK,
                    volee_core::practice::AGENTS_AT_ONCE,
                ]
                .contains(&practice.name) =>
            {
                "at a launch"
            }
            Verdict::Do => "does it",
            Verdict::Propose => "proposes",
            Verdict::Nothing => "nothing",
        };
        // What this version does not do at all, whatever is chosen, says so.
        let off = practice.name == volee_core::practice::HAND_OVER
            && volee_proto::hand::ONLY_BY_THE_COMMAND;
        if off {
            let why = volee_proto::hand::WHY_ONLY_BY_THE_COMMAND;
            lines.push(format!("  {:<20} {:<12} {why}", practice.name, "nothing"));
            continue;
        }
        lines.push(format!(
            "  {:<20} {does:<12} {}",
            practice.name,
            stance.because()
        ));
    }
    if !view.silenced.is_empty() {
        lines.push(String::new());
        lines.push(
            "no longer said, after two \"not now\" (`volee practice give-back <number>`):"
                .to_owned(),
        );
        for (at, one) in view.silenced.iter().enumerate() {
            lines.push(format!(
                "  {}  {:<20} {}",
                at + 1,
                one.practice,
                silenced(one)
            ));
        }
    }
    lines
}

/// Prints the setting, as it holds in `scope`.
pub(crate) fn show(scope: &Scope) -> Result<()> {
    let view = ask::<PracticeRead>(Empty {})?;
    for line in lines(&view, scope) {
        println!("{}", printable(&line));
    }
    Ok(())
}

fn said(done: &volee_proto::act::Acted) -> Result<()> {
    if !done.ok {
        bail!("{}", printable(&done.message));
    }
    println!("{}", printable(&done.message));
    Ok(())
}

/// Chooses a position (`None` takes the choice away), for a scope, or for one
/// practice set apart in it.
pub(crate) fn set(position: Option<&str>, scope: Scope, only: Option<String>) -> Result<()> {
    let position = match position {
        None => None,
        Some(word) => match Position::parse(word) {
            Some(position) => Some(position),
            None => bail!("`{word}` is no position: look_after, propose or never"),
        },
    };
    said(&ask::<PracticeSet>(SetParams {
        guided: false,
        scope,
        practice: only,
        position,
    })?)
}

/// Gives back the advice at `number` of the list `volee practice` prints.
pub(crate) fn give_back(number: usize) -> Result<()> {
    let view = ask::<PracticeRead>(Empty {})?;
    let Some(one) = number.checked_sub(1).and_then(|at| view.silenced.get(at)) else {
        bail!("no advice has the number {number}: `volee practice` lists them");
    };
    said(&ask::<PracticeGiveBack>(About {
        practice: one.practice.clone(),
        subject: one.subject.clone(),
    })?)
}

#[cfg(test)]
mod tests {
    use volee_core::practice::{AUTO_MERGE, Entry, KNOWN, QUIET_REPORTS, Said, Source};

    use super::*;

    fn view() -> View {
        let entry = |scope, practice: Option<&str>, position| Entry {
            scope,
            practice: practice.map(str::to_owned),
            position,
            source: Source::Chosen,
            config: None,
        };
        View {
            said: Said {
                entries: vec![
                    entry(Scope::All, None, Position::Propose),
                    entry(Scope::Project("shop".to_owned()), None, Position::LookAfter),
                    entry(
                        Scope::Project("shop".to_owned()),
                        Some(AUTO_MERGE),
                        Position::LookAfter,
                    ),
                ],
                known: KNOWN,
                ..Said::default()
            },
            silenced: vec![Silenced {
                practice: QUIET_REPORTS.to_owned(),
                subject: Subject::Agent("0123456789abcdef".to_owned()),
                name: Some("builder".to_owned()),
                at: 1,
            }],
            known: true,
            advice: None,
            starts: Vec::new(),
        }
    }

    #[test]
    fn the_setting_is_printed_for_a_scope_with_what_was_silenced() {
        let shop = lines(&view(), &Scope::Project("shop".to_owned())).join("\n");
        assert!(shop.contains("volee proposes"), "{shop}");
        assert!(shop.contains("for the project shop:"), "{shop}");
        let line = |text: &str, name: &str| {
            let found = text
                .lines()
                .find(|line| line.trim_start().starts_with(name));
            found.map(str::to_owned).unwrap_or_default()
        };
        assert!(line(&shop, AUTO_MERGE).contains("does it"), "{shop}");
        assert!(line(&shop, QUIET_REPORTS).contains("does it"), "{shop}");
        assert!(shop.contains("1  quiet_reports"), "{shop}");
        assert!(shop.contains("agent 01234567 (builder)"), "{shop}");
        let all = lines(&view(), &Scope::All).join("\n");
        assert!(line(&all, AUTO_MERGE).contains("proposes"), "{all}");
        assert!(line(&all, QUIET_REPORTS).contains("proposes"), "{all}");
    }

    /// What is not in this version is not printed, under any scope.
    #[test]
    fn what_is_not_in_this_version_is_not_printed() {
        use volee_core::practice::NOT_IN_THIS_VERSION;
        for scope in [Scope::Project("shop".to_owned()), Scope::All] {
            let all = lines(&view(), &scope);
            let rows = all.iter().filter(|line| line.starts_with("  ")).count();
            assert_eq!(rows, shown().count() + view().silenced.len(), "{all:?}");
            for name in NOT_IN_THIS_VERSION {
                assert!(
                    !all.iter().any(|line| line.contains(name)),
                    "{name}: {all:?}"
                );
            }
        }
    }

    /// In this version the hand over is said as nothing, with why, whatever
    /// is chosen.
    #[test]
    fn the_hand_over_is_said_as_nothing_with_why_in_this_version() {
        let name = volee_core::practice::HAND_OVER;
        for scope in [Scope::Project("shop".to_owned()), Scope::All] {
            let all = lines(&view(), &scope);
            let line = all.iter().find(|line| line.trim_start().starts_with(name));
            let line = line.unwrap();
            assert!(line.contains(" nothing "), "{line}");
            assert!(line.contains("volee mission handover"), "{line}");
        }
    }

    #[test]
    fn before_anybody_chose_it_says_how_to_choose() {
        let nothing = View {
            known: true,
            ..View::default()
        };
        let said = lines(&nothing, &Scope::All).join("\n");
        assert!(said.contains("not chosen yet"), "{said}");
    }

    #[test]
    fn a_scope_is_a_project_a_mission_or_everything() {
        assert_eq!(scope(None, None).unwrap(), Scope::All);
        assert_eq!(
            scope(None, Some("refunds".to_owned())).unwrap(),
            Scope::Mission("refunds".to_owned())
        );
        assert!(scope(Some("a".to_owned()), Some("b".to_owned())).is_err());
    }
}
