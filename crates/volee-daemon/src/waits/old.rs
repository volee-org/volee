//! Old guessed waits are forgotten (ADR 0079, 5.13).
//!
//! A wait read in the last words of an agent is a guess (ADR 0065), and old
//! ones pile up in front of the person. Under "propose" an advice offers to
//! set one aside once it is older than [`GUESSED_WAIT_OLD_MS`]; under "volee
//! looks after it" volee sets it aside itself; under "never" nothing changes.
//!
//! **Only a guess.** A question volee holds or held, a permission, a question
//! an agent asked the one above it, and what an agent said itself with
//! `volee waits` are never judged here: [`judge`] gives
//! them a refusal with its sentence, or never sees them at all.
//!
//! **Nothing is lost.** Setting a wait aside sends nothing and stops nobody: it
//! is what `x` does. The Journal says it with the way back
//! ([`bring_back`], `volee waits --back <agent>`), the words stay in the
//! conversation of the agent, and the wait comes back by itself when a later
//! turn says it again.

use std::sync::Arc;

use volee_proto::act::Acted;
use volee_proto::ui::{Snapshot, UiAgent};
use volee_proto::waits::BringWaitBack;
use volee_store::{NewJournalEntry, Store, StoreError};

use super::{Kept, caller_of, no};
use crate::acts::now_ms;
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::ui::LaunchStore;

/// `guessed_wait_old`: from when a guessed wait is old. A default, to become
/// the person's: 24 hours.
pub(crate) const GUESSED_WAIT_OLD_MS: i64 = 24 * 60 * 60 * 1000;

/// A guessed wait that is old enough to be set aside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Old {
    /// The session of the agent.
    pub(crate) session: String,
    /// The agent, as the person reads it.
    pub(crate) name: String,
    /// Since when it seems to wait.
    pub(crate) since: i64,
    /// Its words.
    pub(crate) why: String,
    /// The project and the mission it works in, for the setting.
    pub(crate) project: Option<String>,
    pub(crate) mission: Option<String>,
}

/// Why a wait is left where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Left {
    /// The agent said it itself.
    Declared,
    /// It is a question it asked the agent above, which did not answer.
    AskedAbove,
    /// It is not about its words: nobody knows where its work went on.
    Doubt,
    /// The guess is not old yet.
    Recent,
    /// The person brought this very wait back.
    BroughtBack,
}

impl Left {
    /// Why, in a sentence.
    pub(crate) const fn says(self) -> &'static str {
        match self {
            Self::Declared => {
                "it said itself that it waits for you: only your word, or its own, ends that"
            }
            Self::AskedAbove => {
                "it asked the agent above it, which did not answer: that is a question, not a \
                 guess from its words, and only your word ends it"
            }
            Self::Doubt => {
                "nobody but you knows where its work went on: that is not a guess from its words"
            }
            Self::Recent => "the guess is not old enough yet",
            Self::BroughtBack => "you brought this wait back: volee does not set it aside again",
        }
    }
}

/// What volee may do of the wait of `agent`, when it has one. `brought_back`
/// is the `since` of the wait the person took back for it. `None`: it waits
/// for nothing that is on its card, a question and a permission included,
/// which are never there.
pub(crate) fn judge(
    agent: &UiAgent,
    brought_back: Option<i64>,
    now: i64,
    old: i64,
) -> Option<Result<Old, Left>> {
    let wait = agent.waits_for_person.as_ref()?;
    let left = if wait.declared {
        Some(Left::Declared)
    } else if agent.unanswered_above.is_some() {
        Some(Left::AskedAbove)
    } else if agent.doubt.is_some() {
        Some(Left::Doubt)
    } else if brought_back == Some(wait.since) {
        Some(Left::BroughtBack)
    } else if now - wait.since < old {
        Some(Left::Recent)
    } else {
        None
    };
    Some(left.map_or_else(
        || {
            Ok(Old {
                session: agent.session_id.clone(),
                name: volee_proto::mission::display_name(agent),
                since: wait.since,
                why: wait.why.clone(),
                project: agent.repo.clone(),
                mission: agent.mission.clone(),
            })
        },
        Err,
    ))
}

/// How long, in the largest unit that fits.
pub(crate) fn lasted(ms: i64) -> String {
    let hours = ms / (60 * 60 * 1000);
    if hours >= 48 {
        format!("{} days", hours / 24)
    } else if hours >= 1 {
        format!("{hours} h")
    } else if ms >= 60_000 {
        format!("{} min", ms / 60_000)
    } else {
        format!("{} s", ms / 1000)
    }
}

/// The words of a wait, short enough for one line.
fn quoted(why: &str) -> String {
    const MOST: usize = 120;
    let line = why.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= MOST {
        return line.to_owned();
    }
    let cut: String = line.chars().take(MOST).collect();
    format!("{cut}...")
}

/// What the Journal says of a wait volee set aside, with the way back.
pub(crate) fn told(old: &Old, (now, value): (i64, i64), command: &str) -> String {
    format!(
        "{} seemed to wait for you for {} (\"{}\"): a guess from its last words, older than {}, \
         set aside. Nothing was sent to it and it was not stopped. To get it back: `{command} \
         waits --back {}`; it also comes back when it says so again",
        old.name,
        lasted(now - old.since),
        quoted(&old.why),
        lasted(value),
        old.name,
    )
}

/// The brought back waits, by session.
pub(crate) fn brought_back(store: &LaunchStore) -> std::collections::BTreeMap<String, i64> {
    store
        .with(|store| Ok(Kept::read(store).back))
        .unwrap_or_default()
}

/// Forgets the marks of the agents that left the picture long ago
/// ([`Kept::forget_gone`]). Nothing is written when nothing goes. Blocking.
pub(crate) fn forget_gone(store: &LaunchStore, snapshot: &Snapshot, now: i64) {
    let shown = snapshot
        .agents
        .iter()
        .map(|agent| agent.session_id.as_str());
    let shown: std::collections::HashSet<&str> = shown.collect();
    let done = store.with(|store| {
        let mut kept = Kept::read(store);
        if kept.forget_gone(&shown, now) {
            kept.write(store, now)?;
        }
        Ok(())
    });
    if let Err(why) = done {
        tracing::debug!(%why, "the marks of agents that left were not forgotten");
    }
}

/// Sets `old` aside, when the agent still seems to wait for that very thing:
/// `snapshot` is read right before, and `value` is `guessed_wait_old`. What was done, in words, or why not.
/// Blocking.
pub(crate) fn set_aside(
    store: &LaunchStore,
    snapshot: &Snapshot,
    old: &Old,
    (now, value): (i64, i64),
    command: &str,
) -> Result<String, String> {
    let agent = (snapshot.agents.iter()).find(|agent| agent.session_id == old.session);
    let back = brought_back(store).get(&old.session).copied();
    let same = match agent.and_then(|agent| judge(agent, back, now, value)) {
        Some(Ok(seen)) if seen.since == old.since => seen,
        Some(Err(left)) => return Err(format!("kept: {}", left.says())),
        _ => return Err("it no longer waits for that: nothing was set aside".to_owned()),
    };
    let done = store.with(|store| put(store, &same, now))?;
    if !done {
        return Err("it is set aside already".to_owned());
    }
    Ok(told(&same, (now, value), command))
}

/// Writes that `old` is set aside. `false`: it is already, and nothing is
/// written: the screen may be a moment late, and once is enough.
fn put(store: &Store, old: &Old, now: i64) -> Result<bool, StoreError> {
    let mut kept = Kept::read(store);
    if kept.aside.get(&old.session) == Some(&old.since) {
        return Ok(false);
    }
    kept.forget(old.session.clone(), old.since);
    kept.write(store, now).map(|()| true)
}

/// Takes back what was set aside for `session`, and remembers that the person
/// wants to see it. The `since` of that wait, when there was one.
fn take_back(store: &Store, session: &str, now: i64) -> Result<Option<i64>, StoreError> {
    let mut kept = Kept::read(store);
    let since = kept.aside.remove(session);
    kept.forgot.remove(session);
    if let Some(since) = since {
        kept.back.insert(session.to_owned(), since);
        kept.write(store, now)?;
    }
    Ok(since)
}

/// A line of the Journal for what volee did by itself.
pub(crate) fn entry<'a>(old: &'a Old, message: &'a str, at: i64) -> NewJournalEntry<'a> {
    NewJournalEntry {
        at,
        repo: old.project.as_deref().unwrap_or_default(),
        branch: &old.name,
        tip: "",
        kind: "waits",
        ok: true,
        automatic: true,
        message,
    }
}

/// `waits.bring_back`: the wait that was set aside for this agent is shown
/// again, whoever set it aside, and volee does not set that one aside again.
/// The person brings back any; an agent only its own.
pub(crate) async fn bring_back(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: BringWaitBack,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, params.by.clone()).await;
    let session = params.session_id;
    match &caller {
        Caller::Person => {}
        Caller::Agent(own) if *own == session => {}
        Caller::Agent(_) => {
            return Ok(no(
                "refused: an agent brings back only its own wait, and the person any",
            ));
        }
        Caller::Unknown(doubt) => {
            return Ok(no(format!(
                "refused: volee cannot tell who asks: {doubt}. The person brings a wait back, or \
                 the agent it is of"
            )));
        }
    }
    let agent = snapshot.agents.iter().find(|a| a.session_id == session);
    let name = agent.map_or_else(
        || session.chars().take(8).collect(),
        volee_proto::mission::display_name,
    );
    let store = crate::ui::launch_store(shared)?;
    let now = now_ms();
    let asked = session.clone();
    let since = blocking(move || store.with(|store| take_back(store, &asked, now)))
        .await?
        .map_err(DaemonError::Unavailable)?;
    if since.is_none() {
        return Ok(no(format!("nothing of {name} was set aside")));
    }
    let message = format!(
        "brought back: what {name} waited for is shown again when it still says so, and volee \
         does not set it aside by itself"
    );
    super::note(shared, agent, &message);
    crate::ui::launches_changed(shared);
    Ok(Acted { ok: true, message })
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::{Doubt, WaitsForPerson};

    use super::*;

    const HOUR: i64 = 60 * 60 * 1000;
    const NOW: i64 = 100 * HOUR;

    fn agent(since: i64, declared: bool) -> UiAgent {
        UiAgent {
            session_id: "s1".to_owned(),
            name: Some("wren".to_owned()),
            repo: Some("shop".to_owned()),
            mission: Some("refunds".to_owned()),
            alive: true,
            waits_for_person: Some(WaitsForPerson {
                since,
                why: "Shall I go on with the refunds?".to_owned(),
                declared,
            }),
            ..UiAgent::default()
        }
    }

    fn judged(agent: &UiAgent, back: Option<i64>) -> Option<Result<Old, Left>> {
        judge(agent, back, NOW, GUESSED_WAIT_OLD_MS)
    }

    #[test]
    fn a_guess_older_than_the_value_is_old() {
        let old = judged(&agent(NOW - 25 * HOUR, false), None)
            .unwrap()
            .unwrap();
        assert_eq!(old.session, "s1");
        assert_eq!(old.name, "wren");
        assert_eq!(old.since, NOW - 25 * HOUR);
        assert_eq!(old.project.as_deref(), Some("shop"));
        assert_eq!(old.mission.as_deref(), Some("refunds"));
        // Exactly the value is old; one millisecond less is not.
        let at = |since| judged(&agent(since, false), None).unwrap();
        assert!(at(NOW - GUESSED_WAIT_OLD_MS).is_ok());
        assert_eq!(at(NOW - GUESSED_WAIT_OLD_MS + 1), Err(Left::Recent));
    }

    #[test]
    fn what_an_agent_said_itself_is_never_old() {
        let said = agent(NOW - 30 * 24 * HOUR, true);
        assert_eq!(judged(&said, None), Some(Err(Left::Declared)));
    }

    #[test]
    fn a_doubt_on_where_the_work_went_on_is_no_guess() {
        let mut lost = agent(NOW - 30 * 24 * HOUR, false);
        lost.doubt = Some(Doubt::default());
        assert_eq!(judged(&lost, None), Some(Err(Left::Doubt)));
    }

    #[test]
    fn a_wait_the_person_brought_back_stays() {
        let since = NOW - 48 * HOUR;
        let waits = agent(since, false);
        assert_eq!(judged(&waits, Some(since)), Some(Err(Left::BroughtBack)));
        // Another wait of the same agent, said later, is judged on its own.
        assert!(judged(&waits, Some(since - 1)).unwrap().is_ok());
    }

    #[test]
    fn an_agent_that_waits_for_nothing_is_not_judged() {
        // A question or a permission is never on `waits_for_person`.
        let mut free = agent(0, false);
        free.waits_for_person = None;
        assert_eq!(judged(&free, None), None);
    }

    #[test]
    fn every_refusal_has_its_sentence() {
        for left in [
            Left::Declared,
            Left::AskedAbove,
            Left::Doubt,
            Left::Recent,
            Left::BroughtBack,
        ] {
            assert_ne!(left.says(), "");
        }
    }

    #[test]
    fn the_journal_says_what_was_seen_and_the_way_back() {
        let old = judged(&agent(NOW - 50 * HOUR, false), None)
            .unwrap()
            .unwrap();
        let said = told(&old, (NOW, GUESSED_WAIT_OLD_MS), "volee");
        assert!(
            said.contains("wren seemed to wait for you for 2 days"),
            "{said}"
        );
        assert!(said.contains("Shall I go on with the refunds?"), "{said}");
        assert!(said.contains("older than 24 h"), "{said}");
        assert!(said.contains("`volee waits --back wren`"), "{said}");
        assert!(said.contains("Nothing was sent"), "{said}");
    }

    #[test]
    fn a_wait_is_set_aside_once_and_comes_back_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("volee.db")).unwrap();
        let since = NOW - 30 * HOUR;
        let waits = agent(since, false);
        let old = judged(&waits, None).unwrap().unwrap();
        assert!(put(&store, &old, NOW).unwrap());
        assert_eq!(Kept::read(&store).aside.get("s1"), Some(&since));
        // It is volee that set it aside, and that is remembered.
        assert_eq!(Kept::read(&store).forgot.get("s1"), Some(&since));
        // A screen that is a moment late does not write it twice.
        assert!(!put(&store, &old, NOW).unwrap());
        // Nothing of another agent is there to take back.
        assert_eq!(take_back(&store, "other", NOW).unwrap(), None);
        // The person takes it back: it is shown again, and stays.
        assert_eq!(take_back(&store, "s1", NOW).unwrap(), Some(since));
        let kept = Kept::read(&store);
        assert_eq!((kept.aside.get("s1"), kept.forgot.get("s1")), (None, None));
        let back = kept.back.get("s1").copied();
        assert_eq!(judged(&waits, back), Some(Err(Left::BroughtBack)));
        // What the agent says in a later turn is another wait, old in its turn.
        let later = agent(since + HOUR, false);
        assert!(judged(&later, back).unwrap().is_ok());
    }

    #[test]
    fn a_wait_the_person_set_aside_themselves_is_not_one_volee_forgot() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("volee.db")).unwrap();
        let since = NOW - 30 * HOUR;
        let old = judged(&agent(since, false), None).unwrap().unwrap();
        assert!(put(&store, &old, NOW).unwrap());
        // The person sets the same wait aside: they looked at it.
        let mut kept = Kept::read(&store);
        kept.put_aside("s1".to_owned(), since, false);
        assert_eq!(kept.forgot.get("s1"), None);
        // What volee forgot goes with the wait it was about.
        let mut kept = Kept::read(&store);
        kept.aside.insert("s1".to_owned(), since + HOUR);
        kept.write(&store, NOW).unwrap();
        assert_eq!(Kept::read(&store).forgot.get("s1"), None);
    }

    #[test]
    fn a_very_old_wait_is_set_aside_once_and_stays_aside() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("volee.db")).unwrap();
        // Older than anything volee used to keep a mark for.
        let now = 400 * 24 * HOUR;
        let since = now - 45 * 24 * HOUR;
        let waits = agent(since, false);
        let old = judge(&waits, None, now, GUESSED_WAIT_OLD_MS)
            .unwrap()
            .unwrap();
        assert!(put(&store, &old, now).unwrap());
        // The mark is there: the wait is hidden, and the next round finds it done.
        assert_eq!(Kept::read(&store).aside.get("s1"), Some(&since));
        assert!(!put(&store, &old, now + 60_000).unwrap());
        // Brought back, it is left alone for good, however old it is.
        assert_eq!(take_back(&store, "s1", now).unwrap(), Some(since));
        let another = agent(now - 2 * HOUR, false);
        let mut other = judge(&another, None, now + 26 * HOUR, GUESSED_WAIT_OLD_MS)
            .unwrap()
            .unwrap();
        other.session = "s2".to_owned();
        assert!(put(&store, &other, now + 26 * HOUR).unwrap());
        let back = Kept::read(&store).back.get("s1").copied();
        assert_eq!(back, Some(since));
        assert_eq!(
            judge(&waits, back, now + 26 * HOUR, GUESSED_WAIT_OLD_MS),
            Some(Err(Left::BroughtBack))
        );
    }

    #[test]
    fn long_words_are_cut_to_one_line() {
        let long = format!("{}\nsecond line", "a".repeat(300));
        let cut = quoted(&long);
        assert_eq!(cut.chars().count(), 123);
        assert!(cut.ends_with("..."));
    }

    #[test]
    fn a_duration_is_said_in_the_unit_that_fits() {
        assert_eq!(lasted(5 * 60_000), "5 min");
        assert_eq!(lasted(20_000), "20 s");
        assert_eq!(lasted(25 * HOUR), "25 h");
        assert_eq!(lasted(72 * HOUR), "3 days");
    }
}
