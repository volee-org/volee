//! The names missions are shown with (ADR 0068). A mission is told apart by the name
//! it was opened with: its launches, its branch, its folder and the journal have it,
//! and none of them moves. What it is called since is a list the daemon keeps, and
//! this module says what it means now.
//!
//! A name may be used again once its mission is closed. A line of the list is then
//! of the mission that lived at that moment, which the closes tell.

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use volee_proto::mission::meant;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::MissionCard;
use volee_proto::work::{Answer, RenameParams};
use volee_store::{NewJournalEntry, Store};

use super::rights::open_one;
use super::{asker, may_lead, not_closing, record_of};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;

/// Where the list is, in what the daemon keeps of its own.
const KEY: &str = "mission-names";

/// One mission was given a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Given {
    /// The name it was opened with.
    mission: String,
    /// What it is called from then on.
    shown: String,
    /// When: for a closed one, the moment it was closed.
    at: i64,
}

/// Every name that was given, the oldest first, and when each mission was closed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Names {
    given: Vec<Given>,
    closed: Vec<(String, i64)>,
}

impl Names {
    /// What `store` holds. The names it cannot read are an error: nothing is
    /// written over them.
    pub(crate) fn read(store: &Store) -> Result<Self, String> {
        let failed = |error: volee_store::StoreError| error.to_string();
        let given: Vec<Given> = match store.kept(KEY).map_err(failed)? {
            Some(text) => serde_json::from_str(&text)
                .map_err(|error| format!("the names of the missions cannot be read: {error}"))?,
            None => Vec::new(),
        };
        // Most never rename one: nothing more is read then.
        let closed = if given.is_empty() {
            Vec::new()
        } else {
            let closed = store.closed_missions(u32::MAX).map_err(failed)?;
            closed.into_iter().map(|m| (m.name, m.closed_at)).collect()
        };
        Ok(Self { given, closed })
    }

    /// The names of the mission opened as `name`, the oldest first: of the one
    /// closed at `closed_at`, else of the open one.
    fn of(&self, name: &str, closed_at: Option<i64>) -> Vec<&str> {
        let until = closed_at.unwrap_or(i64::MAX);
        let closes = self.closed.iter().filter(|(closed, _)| closed == name);
        let from = closes.map(|(_, at)| *at).filter(|at| *at < until).max();
        self.given
            .iter()
            .filter(|given| given.mission == name && given.at <= until)
            .filter(|given| from.is_none_or(|from| given.at > from))
            .map(|given| given.shown.as_str())
            .collect()
    }

    /// Says on each card what its mission is called.
    pub(crate) fn mark(&self, missions: &mut [MissionCard]) {
        for card in missions {
            let of = self.of(&card.name, card.closed_at);
            let now = of.last().filter(|now| **now != card.name);
            let mut before: Vec<String> = Vec::new();
            for name in &of {
                if Some(name) != now && *name != card.name && !before.iter().any(|b| b == name) {
                    before.push((*name).to_owned());
                }
            }
            card.shown = now.map(|&now| now.to_owned());
            card.before = before;
        }
    }

    /// The open mission of `launches` that has, or had, the name `said` without
    /// having been opened with it.
    pub(crate) fn holder<'a>(&self, launches: &'a [LaunchRecord], said: &str) -> Option<&'a str> {
        launches
            .iter()
            .filter_map(|launch| launch.mission.as_deref())
            .find(|name| *name != said && self.of(name, None).contains(&said))
    }
}

/// Whether the mission opened as `name`, open or closed at `closed_at`, may be
/// called `wanted`. `missions` are all of them, open and closed, with their names.
fn may_be_called(
    missions: &[MissionCard],
    (name, closed_at): (&str, Option<i64>),
    wanted: &str,
) -> Result<(), String> {
    volee_proto::work::check_name(wanted)?;
    let other = missions.iter().find(|card| {
        let itself = card.name == name && card.closed_at == closed_at;
        !itself
            && (card.name == wanted
                || card.shown.as_deref() == Some(wanted)
                || card.before.iter().any(|before| before == wanted))
    });
    let Some(other) = other else {
        return Ok(());
    };
    let which = if other.closed_on.is_some() {
        "a closed mission"
    } else {
        "an open mission"
    };
    let had = if other.called() == wanted {
        "is called"
    } else {
        "was called"
    };
    Err(format!(
        "{which} {had} {wanted} already: choose another name"
    ))
}

/// Puts in the place of `said` the name the mission it means was opened with, so
/// that whoever was told another one, before or after, goes on with it.
pub(crate) fn resolve(shared: &Shared, said: &mut String) {
    let Some(ui) = shared.ui.get() else {
        return;
    };
    let opened_with = |missions: &[MissionCard]| {
        let mut open = missions.iter().filter(|card| card.closed_on.is_none());
        open.any(|card| card.name == *said)
    };
    if ui.newest().is_some_and(|now| opened_with(&now.missions)) {
        return;
    }
    if let Some(now) = ui.with_roles()
        && let Some(card) = meant(&now.missions, said)
        && card.name != *said
    {
        said.clone_from(&card.name);
    }
}

/// The same, for a name that may not be there.
pub(crate) fn resolve_some(shared: &Shared, said: &mut Option<String>) {
    if let Some(said) = said {
        resolve(shared, said);
    }
}

/// The same, for the mission a role names.
pub(crate) fn resolve_role(shared: &Shared, role: &mut volee_proto::roles::Role) {
    use volee_proto::roles::Role;
    match role {
        Role::Coordinator { mission, .. } => resolve(shared, mission),
        Role::Worker { mission, .. } => resolve_some(shared, mission),
        Role::Lead | Role::Alone => {}
    }
}

/// `mission.rename`.
pub(crate) async fn rename(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: RenameParams,
) -> Result<Answer, DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, params.by.clone()).await;
    let store = crate::ui::launch_store(shared)?;
    let wanted = params.name.trim().to_owned();
    let asked = wanted.clone();
    let done = blocking(move || {
        // One at a time: of two that ask for one name at once, the second reads
        // that it is taken.
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        let missions = store.missions(&snapshot.missions)?;
        let card = meant(&missions, &params.mission)
            .ok_or_else(|| format!("no mission is called {}", params.mission))?;
        let (name, before) = (card.name.clone(), card.called().to_owned());
        let record = if card.closed_on.is_some() {
            LaunchRecord {
                parent: store.closed_parent(&name),
                ..LaunchRecord::default()
            }
        } else {
            let record = record_of(&launches, &name).cloned();
            record
                .or_else(|| open_one(&snapshot, &launches, &name))
                .ok_or_else(|| format!("no mission is called {}", params.mission))?
        };
        // As for a release: never its coordinator, nor a worker of it.
        may_lead(&snapshot, &caller, &record, true, "renames a mission")?;
        if card.closed_on.is_none() {
            not_closing(&store, &name)?;
        }
        if before == asked {
            return Err(format!("this mission is called {asked} already"));
        }
        may_be_called(&missions, (&name, card.closed_at), &asked)?;
        // An agent that is left of a mission nobody lists any more has it too.
        let left = launches.iter().any(|l| l.mission.as_ref() == Some(&asked));
        if asked != name && (left || store.is_linked(&asked)) {
            return Err(format!(
                "an agent is still there from another mission called {asked}: choose another name"
            ));
        }
        store.name(&name, &asked, card.closed_at)?;
        Ok((name, before, asker(&snapshot, &caller)))
    })
    .await?;
    let (name, before, by) = match done {
        Ok(done) => done,
        Err(why) => {
            return Ok(Answer {
                message: why,
                ..Answer::default()
            });
        }
    };
    let said = format!("renamed from {before} to {wanted}");
    if let Some(actions) = shared.services.get().and_then(|s| s.actions.clone()) {
        actions.note(&NewJournalEntry {
            at: crate::acts::now_ms(),
            repo: "",
            branch: &wanted,
            tip: "",
            kind: "rename",
            ok: true,
            automatic: false,
            message: &format!(
                "{said}, by {}",
                if by.is_person() {
                    "you".to_owned()
                } else {
                    by.spoken()
                }
            ),
        });
    }
    crate::ui::launches_changed(shared);
    shown_as(shared, &name, &wanted).await;
    let stays = if wanted == name {
        String::new()
    } else {
        format!(". Its branch and its folder keep the name {name}, which still means it")
    };
    Ok(Answer {
        ok: true,
        message: format!("{said}{stays}"),
        ..Answer::default()
    })
}

/// Waits until what the interfaces and `mission ls` read says the new name, so
/// that the next command finds it. It is written all the same when they are late.
async fn shown_as(shared: &Arc<Shared>, name: &str, wanted: &str) {
    let Some(ui) = shared.ui.get() else {
        return;
    };
    let mut latest = ui.snapshots();
    let shown = latest.wait_for(|snapshot| {
        snapshot.as_ref().is_some_and(|snapshot| {
            let mut cards = snapshot.missions.iter();
            cards.any(|card| card.name == name && card.called() == wanted)
        })
    });
    if tokio::time::timeout(Duration::from_secs(5), shown)
        .await
        .is_err()
    {
        tracing::warn!(
            name,
            wanted,
            "the view is late to show the name of a mission"
        );
    }
}

/// Adds a line to the list, for [`crate::ui::LaunchStore::name`].
pub(crate) fn give(store: &Store, mission: &str, shown: &str, at: i64) -> Result<(), String> {
    let mut names = Names::read(store)?;
    names.given.push(Given {
        mission: mission.to_owned(),
        shown: shown.to_owned(),
        at,
    });
    let text = serde_json::to_string(&names.given).map_err(|error| error.to_string())?;
    store.keep(KEY, &text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(given: &[(&str, &str, i64)], closed: &[(&str, i64)]) -> Names {
        let given = given.iter().map(|&(mission, shown, at)| Given {
            mission: mission.to_owned(),
            shown: shown.to_owned(),
            at,
        });
        let closed = closed.iter().map(|&(name, at)| (name.to_owned(), at));
        Names {
            given: given.collect(),
            closed: closed.collect(),
        }
    }

    fn card(name: &str, closed_at: Option<i64>) -> MissionCard {
        MissionCard {
            name: name.to_owned(),
            closed_on: closed_at.map(|_| "2026-12-27".to_owned()),
            closed_at,
            ..MissionCard::default()
        }
    }

    fn called(card: &MissionCard) -> (Option<&str>, Vec<&str>) {
        (
            card.shown.as_deref(),
            card.before.iter().map(String::as_str).collect(),
        )
    }

    #[test]
    fn a_mission_keeps_its_names_and_goes_back_to_the_first() {
        let mut one = [card("proto", None)];
        names(&[], &[]).mark(&mut one);
        assert_eq!(called(&one[0]), (None, vec![]));
        let given = [("proto", "draft", 1), ("proto", "v28", 2), ("cart", "x", 3)];
        names(&given, &[]).mark(&mut one);
        assert_eq!(called(&one[0]), (Some("v28"), vec!["draft"]));
        // Back to the name it was opened with: none is shown, the others still
        // mean it.
        let back = [&given[..], &[("proto", "proto", 4)]].concat();
        names(&back, &[]).mark(&mut one);
        assert_eq!(called(&one[0]), (None, vec!["draft", "v28"]));
    }

    #[test]
    fn a_name_used_again_after_a_close_does_not_take_the_names_of_the_other() {
        let mut all = [
            card("cart", None),
            card("cart", Some(20)),
            card("cart", Some(10)),
        ];
        // Closed at 10, opened again and closed at 20, then open. The first was
        // named once more when it was closed already: at the moment it was.
        let given = [("cart", "one", 5), ("cart", "two", 15), ("cart", "uno", 10)];
        names(&given, &[("cart", 20), ("cart", 10)]).mark(&mut all);
        assert_eq!(called(&all[0]), (None, vec![]));
        assert_eq!(called(&all[1]), (Some("two"), vec![]));
        assert_eq!(called(&all[2]), (Some("uno"), vec!["one"]));
    }

    #[test]
    fn a_name_somebody_has_or_had_is_refused() {
        let mut all = [
            card("proto", None),
            card("cart", None),
            card("shop", Some(9)),
        ];
        names(&[("cart", "basket", 1), ("cart", "bag", 2)], &[("shop", 9)]).mark(&mut all);
        let may = |wanted: &str| may_be_called(&all, ("proto", None), wanted);
        for taken in ["cart", "bag", "basket", "shop"] {
            assert!(may(taken).is_err(), "{taken}");
        }
        assert!(
            may("cart")
                .unwrap_err()
                .starts_with("an open mission was called")
        );
        assert!(
            may("bag")
                .unwrap_err()
                .starts_with("an open mission is called")
        );
        assert!(
            may("shop")
                .unwrap_err()
                .starts_with("a closed mission is called")
        );
        assert!(may("my mission").is_err() && may("").is_err() && may("../x").is_err());
        // Its own, now or before, and a free one.
        assert!(may("proto").is_ok() && may("v28").is_ok());
        assert!(may_be_called(&all, ("cart", None), "basket").is_ok());
        assert!(may_be_called(&all, ("cart", None), "cart").is_ok());
    }

    #[test]
    fn what_cannot_be_read_is_not_written_over() {
        let store = Store::open_in_memory().unwrap();
        give(&store, "proto", "v28", 1).unwrap();
        assert_eq!(
            Names::read(&store).unwrap(),
            names(&[("proto", "v28", 1)], &[])
        );
        store.keep(KEY, "{ not a list").unwrap();
        assert!(give(&store, "proto", "v29", 2).is_err());
        assert_eq!(store.kept(KEY).unwrap().as_deref(), Some("{ not a list"));
    }

    #[test]
    fn a_new_mission_does_not_take_a_name_an_open_one_shows() {
        let launch = |mission: &str| LaunchRecord {
            mission: Some(mission.to_owned()),
            ..LaunchRecord::default()
        };
        let launches = [launch("proto")];
        let names = names(&[("proto", "v28", 1), ("gone", "v27", 1)], &[]);
        assert_eq!(names.holder(&launches, "v28"), Some("proto"));
        assert_eq!(names.holder(&launches, "proto"), None);
        assert_eq!(names.holder(&launches, "v27"), None);
    }
}
