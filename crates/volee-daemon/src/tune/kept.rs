//! What is kept of the settings of agents, in one file of the state directory:
//! the changes asked, how far each got, and what the person said of one agent
//! alone. It survives a restart of the daemon.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use volee_proto::tune::{Change, Progress, Wanted};

use super::change::{Plan, Stage};
use crate::follow::Ways;

/// The file, in the state directory.
pub(crate) const FILE: &str = "tune.json";

/// How many changes that are over are kept, the newest: they say how they ended.
const OVER: usize = 100;

/// A change, and what the daemon needs to finish it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    /// What is shown of it.
    pub(crate) change: Change,
    /// The session of the lead that asked; `None` for the person.
    #[serde(default)]
    pub(crate) by: Option<String>,
    /// The ids of what was shown to end with the agent.
    #[serde(default)]
    pub(crate) seen: Vec<String>,
    /// How far it got.
    #[serde(default)]
    pub(crate) stage: Stage,
    /// How it is made, once it is.
    #[serde(default)]
    pub(crate) plan: Option<Plan>,
    /// The launch of the agent, once it is made.
    #[serde(default)]
    pub(crate) launch: Option<String>,
    /// What the agent ran with before.
    #[serde(default)]
    pub(crate) was: Option<Given>,
    /// What it runs with after.
    #[serde(default)]
    pub(crate) gets: Option<Given>,
    /// The change was made and its model does not exist: this puts it back.
    #[serde(default)]
    pub(crate) undo: Option<Undo>,
    /// The sessions the person was shown when they said that the agent is gone.
    #[serde(default)]
    pub(crate) shown: Option<Vec<String>>,
}

/// Putting an agent back after a change that only its first turn could prove
/// wrong.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Undo {
    /// What it ran with before.
    pub(crate) to: Given,
    /// The message that failed, handed over once more.
    pub(crate) words: Option<String>,
    /// What was wrong.
    pub(crate) why: String,
}

/// What the last change gave an agent, until a turn says it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Given {
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    pub(crate) permission_mode: Option<String>,
    /// The mode its conversation was left in, when none was given: the person had
    /// changed it in the session.
    pub(crate) left_in: Option<String>,
    pub(crate) at: i64,
}

/// All of it, by session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    /// The newest change of each agent.
    pub(crate) changes: BTreeMap<String, Entry>,
    /// Whether its lead answers for it, once the person said it of a running
    /// agent; `None` when they said that it is as for all.
    pub(crate) answers: BTreeMap<String, Option<bool>>,
    /// What its last change gave it.
    pub(crate) given: BTreeMap<String, Given>,
}

/// `new` over `old`: the settings it does not name stay asked.
fn over(old: &Wanted, new: &Wanted) -> Wanted {
    let new = new.clone();
    Wanted {
        model: new.model.or_else(|| old.model.clone()),
        effort: new.effort.or_else(|| old.effort.clone()),
        permission_mode: new.permission_mode.or_else(|| old.permission_mode.clone()),
        lead_answers: new.lead_answers,
    }
}

impl Kept {
    /// Notes a request for `session`. One that still waits takes its place, for
    /// what both do not name; a lead does not touch what the person asked.
    pub(crate) fn ask(
        &mut self,
        session: &str,
        wanted: &Wanted,
        by: Option<(String, String)>,
        seen: Vec<String>,
        why: String,
        now: i64,
    ) -> Result<(), String> {
        let mut wanted = wanted.clone();
        if let Some(open) = self
            .changes
            .get(session)
            .filter(|e| e.change.progress.open())
        {
            if !open.change.progress.can_be_cancelled() {
                return Err("a change is being made: wait for its end".to_owned());
            }
            if open.undo.is_some() {
                return Err("volee is putting it back as it was: wait for its end".to_owned());
            }
            if by.is_some() && open.by.is_none() {
                return Err("refused: the person asked for a change that still waits".to_owned());
            }
            wanted = over(&open.change.wanted, &wanted);
        }
        let (by, name) = by.unzip();
        let entry = Entry {
            change: Change {
                wanted,
                by: name,
                asked_at: now,
                since: now,
                progress: Progress::Waiting { why },
                doubt: None,
                gone: false,
            },
            by,
            seen,
            stage: Stage::Untouched,
            plan: None,
            launch: None,
            was: None,
            gets: None,
            undo: None,
            shown: None,
        };
        self.changes.insert(session.to_owned(), entry);
        self.let_go();
        Ok(())
    }

    /// Lets go of the change of `session`, while nothing was touched. `by` is
    /// the lead that asks; the person cancels any.
    pub(crate) fn cancel(
        &mut self,
        session: &str,
        by: Option<&str>,
        now: i64,
    ) -> Result<Wanted, String> {
        let entry = self
            .changes
            .get_mut(session)
            .filter(|entry| entry.change.progress.open())
            .ok_or("no change waits for it")?;
        if entry.change.is_lost() {
            return Err("refused: only the person says that it is gone".to_owned());
        }
        if !entry.change.progress.can_be_cancelled() {
            return Err("too late: it is stopped for the change, and comes back".to_owned());
        }
        if entry.undo.is_some() {
            return Err("too late: volee is putting it back as it was".to_owned());
        }
        if by.is_some() && entry.by.is_none() {
            return Err("refused: only the person cancels what they asked".to_owned());
        }
        entry.change.progress = Progress::Dropped {
            why: "cancelled".to_owned(),
        };
        entry.change.since = now;
        Ok(entry.change.wanted.clone())
    }

    /// The person says that the agent of `session`, not seen since it was stopped, is
    /// gone. `there` are the sessions that may be it all the same: they are shown first,
    /// and the answer holds for those only. Whether it is let go.
    pub(crate) fn gone(&mut self, session: &str, there: &[String]) -> Result<bool, String> {
        let entry = self
            .changes
            .get_mut(session)
            .filter(|entry| entry.change.is_lost())
            .ok_or("it is not lost: look at it again")?;
        let shown = entry.shown.as_deref().unwrap_or_default();
        entry.change.gone = there.iter().all(|id| shown.contains(id));
        entry.shown = Some(there.to_vec());
        Ok(entry.change.gone)
    }

    /// Notes how far the change of `session` got. Whether that is new.
    pub(crate) fn progress(&mut self, session: &str, progress: Progress, now: i64) -> bool {
        let Some(entry) = self.changes.get_mut(session) else {
            return false;
        };
        if entry.change.progress == progress {
            return false;
        }
        entry.change.progress = progress;
        entry.change.since = now;
        true
    }

    /// Moves what is known of `old` to `new`, the session its conversation goes
    /// on in. Everything else of the agent moves with the rest of volee.
    pub(crate) fn follow(&mut self, old: &str, new: &str) {
        if old == new {
            return;
        }
        if let Some(entry) = self.changes.remove(old) {
            self.changes.insert(new.to_owned(), entry);
        }
        if let Some(answers) = self.answers.remove(old) {
            self.answers.insert(new.to_owned(), answers);
        }
        if let Some(given) = self.given.remove(old) {
            self.given.insert(new.to_owned(), given);
        }
    }

    /// Moves what is known of the sessions that went on in another one, and of
    /// the leads that asked. Whether something moved.
    ///
    /// A change that is being made stays with the session that was stopped for
    /// it: who makes it moves it once it is made.
    pub(crate) fn carry(&mut self, ways: &Ways) -> bool {
        let before = self.clone();
        for entry in self.changes.values_mut() {
            ways.lead_some(&mut entry.by);
        }
        let known = (self.changes.keys())
            .chain(self.answers.keys())
            .chain(self.given.keys());
        let left: BTreeSet<String> = known.filter(|id| ways.left(id)).cloned().collect();
        for old in left {
            let new = ways.end(&old).to_owned();
            if let Some(entry) = self.changes.get_mut(&old) {
                if entry.stage != Stage::Untouched {
                    // Who answers for it is known at once: in doubt the general
                    // choice would speak for the person.
                    if let Some(answers) = self.answers.get(&old).copied() {
                        self.answers.insert(new, answers);
                    }
                    continue;
                }
                if entry.undo.is_none() && entry.change.progress.open() {
                    let why = "its conversation went on in another session since the yes";
                    let why = why.to_owned();
                    entry.change.progress = Progress::AskAgain { why };
                }
            }
            self.follow(&old, &new);
        }
        *self != before
    }

    /// Forgets the oldest changes that are over.
    fn let_go(&mut self) {
        let mut over: Vec<(i64, String)> = self
            .changes
            .iter()
            .filter(|(_, entry)| !entry.change.progress.open())
            .map(|(session, entry)| (entry.change.since, session.clone()))
            .collect();
        over.sort_unstable();
        let many = over.len().saturating_sub(OVER);
        for (_, session) in over.into_iter().take(many) {
            self.changes.remove(&session);
        }
    }
}

static LOCK: Mutex<()> = Mutex::new(());

/// Reads the file. One that is there and cannot be read is an error: written
/// over, it would lose the change of an agent that is stopped for it.
fn read_file(path: &Path) -> Result<Kept, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Kept::default()),
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    };
    serde_json::from_str(&text).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// What is kept now.
pub(crate) fn read(path: &Path) -> Result<Kept, String> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    read_file(path)
}

/// Lets `change` change what is kept, and writes it when it did, under the
/// lock. When this fails nothing changed, and nothing that depends on it may be
/// done.
pub(crate) fn update<T>(
    path: &Path,
    change: impl FnOnce(&mut Kept) -> Result<T, String>,
) -> Result<T, String> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let before = read_file(path)?;
    let mut kept = before.clone();
    let out = change(&mut kept)?;
    if kept != before {
        let write = || -> std::io::Result<()> {
            let temporary = path.with_extension("json.tmp");
            std::fs::write(&temporary, serde_json::to_string_pretty(&kept)?)?;
            std::fs::rename(&temporary, path)
        };
        write().map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(name: &str) -> Wanted {
        Wanted {
            model: Some(name.to_owned()),
            ..Wanted::default()
        }
    }

    fn lead() -> (String, String) {
        ("lead".to_owned(), "chief".to_owned())
    }

    fn asked(kept: &mut Kept, wanted: &Wanted, by: Option<(String, String)>) -> Result<(), String> {
        kept.ask("w", wanted, by, Vec::new(), "it works".to_owned(), 1)
    }

    #[test]
    fn a_change_survives_a_restart_and_is_cancelled_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        update(&path, |kept| asked(kept, &model("opus"), None)).unwrap();
        let again = read(&path).unwrap();
        assert!(again.changes["w"].change.progress.open());
        let cancel = |by: Option<&'static str>| update(&path, move |kept| kept.cancel("w", by, 2));
        assert!(cancel(Some("lead")).is_err(), "what the person asked");
        assert_eq!(cancel(None).unwrap(), model("opus"));
        assert!(cancel(None).is_err());
    }

    #[test]
    fn a_second_request_adds_to_the_one_that_waits() {
        let mut kept = Kept::default();
        asked(&mut kept, &model("opus"), None).unwrap();
        let effort = Wanted {
            effort: Some("high".to_owned()),
            ..Wanted::default()
        };
        asked(&mut kept, &effort, None).unwrap();
        assert_eq!(
            kept.changes["w"].change.wanted.words(),
            "model opus, effort high"
        );
        assert!(asked(&mut kept, &model("haiku"), Some(lead())).is_err());
    }

    #[test]
    fn nothing_is_asked_nor_cancelled_while_it_is_stopped() {
        let mut kept = Kept::default();
        asked(&mut kept, &model("opus"), None).unwrap();
        assert!(kept.progress("w", Progress::Stopped, 2));
        assert!(!kept.progress("w", Progress::Stopped, 3));
        assert!(asked(&mut kept, &model("haiku"), None).is_err());
        assert!(kept.cancel("w", None, 3).is_err());
    }

    #[test]
    fn only_the_person_lets_go_of_a_lost_agent_and_only_after_what_may_be_it() {
        let mut kept = Kept::default();
        asked(&mut kept, &model("opus"), Some(lead())).unwrap();
        kept.progress("w", Progress::Stopped, 2);
        assert!(
            kept.gone("w", &[]).is_err(),
            "it comes back in a few seconds"
        );
        kept.changes.get_mut("w").unwrap().change.doubt = Some("no answer".to_owned());
        let said = kept.cancel("w", Some("lead"), 3).unwrap_err();
        assert!(said.contains("only the person"), "{said}");
        // One runs in its folder: shown first. Another one since is shown too.
        let (one, two) = (["s1".to_owned()], ["s1".to_owned(), "s2".to_owned()]);
        assert_eq!(kept.gone("w", &one), Ok(false));
        assert_eq!(kept.gone("w", &two), Ok(false));
        assert!(!kept.changes["w"].change.gone);
        assert_eq!(kept.gone("w", &one), Ok(true));
        assert!(kept.changes["w"].change.gone);
    }

    #[test]
    fn what_is_known_follows_the_conversation() {
        let mut kept = Kept::default();
        asked(&mut kept, &model("opus"), Some(lead())).unwrap();
        kept.answers.insert("w".to_owned(), Some(false));
        kept.follow("w", "copy");
        assert!(kept.changes.contains_key("copy") && !kept.changes.contains_key("w"));
        assert_eq!(kept.answers.get("copy"), Some(&Some(false)));
        kept.follow("w", "copy");
        assert!(
            kept.changes.contains_key("copy"),
            "said twice, it changes nothing"
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        std::fs::write(&path, "{ cut").unwrap();
        assert!(update(&path, |kept| asked(kept, &model("opus"), None)).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ cut");
    }

    fn ways(steps: &[(&str, &str)]) -> Ways {
        let step = |(at, (from, into)): (usize, &(&str, &str))| volee_store::WentOn {
            session_id: (*from).to_owned(),
            into: (*into).to_owned(),
            via: "clear".to_owned(),
            at: i64::try_from(at).unwrap(),
        };
        Ways::of(steps.iter().enumerate().map(step).collect())
    }

    #[test]
    fn who_answers_and_what_is_asked_follow_a_cleared_conversation() {
        let mut kept = Kept::default();
        kept.answers.insert("w".to_owned(), Some(false));
        asked(&mut kept, &model("opus"), Some(lead())).unwrap();
        let ways = ways(&[("w", "w2"), ("lead", "lead2")]);
        assert!(kept.carry(&ways));
        assert_eq!(kept.answers.get("w2"), Some(&Some(false)));
        let entry = &kept.changes["w2"];
        assert_eq!(entry.by.as_deref(), Some("lead2"));
        assert!(matches!(entry.change.progress, Progress::AskAgain { .. }));
        assert!(!kept.changes.contains_key("w") && !kept.answers.contains_key("w"));
        assert!(!kept.carry(&ways), "said twice, nothing moves");
    }

    #[test]
    fn a_change_that_is_being_made_stays_with_who_makes_it() {
        let mut kept = Kept::default();
        kept.answers.insert("w".to_owned(), Some(false));
        asked(&mut kept, &model("opus"), None).unwrap();
        kept.changes.get_mut("w").unwrap().stage = Stage::Starting;
        kept.carry(&ways(&[("w", "copy")]));
        assert!(kept.changes.contains_key("w"));
        // The person's no holds in the copy from its first second.
        assert_eq!(kept.answers.get("copy"), Some(&Some(false)));
    }
}
