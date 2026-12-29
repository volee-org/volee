//! The first words of an agent volee launched (ADR 0061). A program that is started may
//! come long after everybody gave it up, and nothing outside says which launch it is of:
//! the hook of its own settings does (ADR 0059), with the words it was launched with,
//! before it does anything. Its action is then its own, or somebody else's, and it is
//! told so. Nothing is blocked and nobody is stopped.

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use tokio::sync::oneshot;
use volee_proto::records::{FirstTurn, FirstWords, LaunchRecord, LaunchedFor};
use volee_proto::ui::Snapshot;
use volee_proto::work::{Action, Step};

use super::under_way::is_seen;
use super::{begin, next, who_is_told};
use crate::asides::{self, Aside};
use crate::letters::{Post, VOLEE};
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// How long the hook waits for its answer, less than it does itself. What is known later
/// goes with the next hook of that session.
const ANSWERS: Duration = Duration::from_secs(1);

/// What an agent that came too late has to do.
const CHANGE_NOTHING: &str = "Do not do it: change nothing, say so and end your turn.";

/// What becomes of an agent that reads its first words.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Verdict {
    /// It works, as any other.
    Goes,
    /// It works, and nobody can tell whether that is still wanted: why, for who is above.
    Doubt(String),
    /// Its action was nobody's any more, and is its own again.
    Takes,
    /// It is not to do it, and why.
    Late(String),
}

/// What is known when it comes.
struct Known<'a> {
    open: &'a [LaunchRecord],
    /// The closed ones too. Read only when its mission is not open.
    all: &'a [LaunchRecord],
    /// Whether links alone make a mission of its name.
    is_linked: bool,
    /// Whether the session that read its first words before said that it ended.
    has_left: bool,
    snapshot: &'a Snapshot,
}

/// Why nobody can say whether an agent whose mission was closed is still wanted.
const SAME_NAME: &str = "its mission was closed, and one of that name is open";

/// The action a launch was for, not another that got its number since.
fn is_it(of: &LaunchedFor, action: &Action) -> bool {
    (action.id, action.at) == (of.action, of.at)
}

fn dropped(name: &str, id: u32) -> Verdict {
    Verdict::Late(format!("action {id} of the mission \"{name}\" was dropped"))
}

fn done(name: &str, action: &Action) -> Verdict {
    let by = action.done_by.as_ref().map(next::whose);
    let by = by.map(|by| format!(", by {by}")).unwrap_or_default();
    let id = action.id;
    Verdict::Late(format!(
        "action {id} of the mission \"{name}\" is done already{by}"
    ))
}

/// Judges the agent of `launch`, which reads the words it was launched with. Nothing is
/// read from git or from the running programs.
fn judge(launch: &LaunchRecord, known: &Known<'_>) -> Verdict {
    let (Some(of), Some(name)) = (&launch.launched_for, launch.mission.as_deref()) else {
        return Verdict::Goes;
    };
    if launch.done_at.is_some() {
        return Verdict::Goes;
    }
    if launch.first_turn.is_some() {
        // Its launch was started twice, or the person cleared it and asks the same again.
        return if known.has_left {
            Verdict::Goes
        } else {
            Verdict::Doubt(
                "two sessions of it read the same task, and nothing says that the first one ended"
                    .to_owned(),
            )
        };
    }
    let Some(mission) = known.open.iter().find(|l| l.id == of.mission) else {
        return of_a_closed_mission(name, of, known);
    };
    let its = |a: &Action| a.agent.as_ref() == Some(&launch.id) && a.state != Step::Done;
    if mission.actions.iter().any(its) {
        // This one, or another it was given in its place.
        return Verdict::Goes;
    }
    let id = of.action;
    let Some(action) = mission.actions.iter().find(|a| is_it(of, a)) else {
        return dropped(name, id);
    };
    if action.state == Step::Done {
        return done(name, action);
    }
    let Some(other) = &action.agent else {
        // Put back without its yes, a release waits for another one.
        return if action.release && action.started_by.is_none() {
            Verdict::Late(format!(
                "the release of the mission \"{name}\" waits for a new yes"
            ))
        } else {
            Verdict::Takes
        };
    };
    let other = known.open.iter().find(|l| l.id == *other);
    // A new agent that read nothing yet leaves it to the first that speaks. One that was
    // there got it by a letter, and keeps it.
    let is_coming = other.is_some_and(|l| {
        l.action == Some(id) && l.first_turn.is_none() && !is_seen(known.snapshot, l)
    });
    if is_coming && action.state == Step::Next && !action.release {
        return Verdict::Takes;
    }
    let whose = other.map_or("another agent", |l| l.name.as_str());
    Verdict::Late(format!(
        "action {id} of the mission \"{name}\" is {whose}'s now"
    ))
}

/// The same when its mission, called `name`, is not open any more.
fn of_a_closed_mission(name: &str, of: &LaunchedFor, known: &Known<'_>) -> Verdict {
    let Some(mission) = known.all.iter().find(|l| l.id == of.mission) else {
        return Verdict::Goes;
    };
    let Some(action) = mission.actions.iter().find(|a| is_it(of, a)) else {
        return dropped(name, of.action);
    };
    if action.state == Step::Done {
        return done(name, action);
    }
    if known.is_linked || super::record_of(known.open, name).is_some() {
        return Verdict::Doubt(SAME_NAME.to_owned());
    }
    let again = |l: &&LaunchRecord| l.actions.iter().any(|a| a.goal == action.goal);
    if let Some(other) = known.open.iter().find(again) {
        return Verdict::Doubt(format!(
            "its mission is closed, and the mission \"{}\" asks for the same",
            other.mission.as_deref().unwrap_or(&other.name)
        ));
    }
    Verdict::Late(format!("the mission \"{name}\" is closed"))
}

/// An agent that reads its first words, as it is known now.
struct Seen {
    launch: LaunchRecord,
    is_open: bool,
    /// Whether it reads what it was launched with.
    is_opening: bool,
    /// Its mission, open or closed.
    mission: Option<LaunchRecord>,
    verdict: Verdict,
}

/// Tells `session` that it came too late: through `say` while its hook still waits, else
/// with its next one, from `file`.
fn tell(file: Option<&Path>, say: Option<oneshot::Sender<String>>, session: &str, why: &str) {
    let text = format!("You came too late: {why}. {CHANGE_NOTHING}");
    let left = match say {
        Some(say) => say.send(text).err(),
        None => Some(text),
    };
    if let (Some(text), Some(file)) = (left, file) {
        let aside = Aside {
            session: session.to_owned(),
            text,
            at: crate::acts::now_ms(),
            about: Some("came too late".to_owned()),
        };
        asides::put(file, aside);
    }
}

/// What the door reads and writes.
struct Door {
    store: LaunchStore,
    post: Arc<Post>,
    ui: Arc<crate::ui::Ui>,
    asides: Option<PathBuf>,
}

impl Door {
    /// Judges the agent of the launch `id`. `None` when it is not at its first words: an
    /// agent that was resumed, cleared or moved is never judged.
    fn look(&self, id: &str, words: &FirstWords) -> Result<Option<Seen>, String> {
        let open = self.store.open()?;
        let known = open.iter().find(|l| l.id == id).cloned();
        let is_open = known.is_some();
        let known = match known {
            Some(launch) => Some(launch),
            None => self.store.closed(id)?,
        };
        let Some(launch) = known else {
            return Ok(None);
        };
        let task = launch.task.as_deref().unwrap_or_default().trim();
        let is_opening = !task.is_empty() && words.prompt.trim() == task;
        match &launch.first_turn {
            Some(first) if first.session == words.session || !is_opening => return Ok(None),
            _ => {}
        }
        let of = launch.launched_for.as_ref();
        let find = |all: &[LaunchRecord]| {
            let of = of?;
            all.iter().find(|l| l.id == of.mission).cloned()
        };
        let mission = find(&open);
        let all = if mission.is_none() && of.is_some() && is_opening {
            self.store.all()?
        } else {
            Vec::new()
        };
        let verdict = if is_opening {
            let snapshot = self.ui.with_roles().unwrap_or_default();
            let known = Known {
                open: &open,
                all: &all,
                is_linked: (launch.mission.as_ref()).is_some_and(|m| self.store.is_linked(m)),
                has_left: (launch.first_turn.as_ref())
                    .is_some_and(|first| self.store.has_left(&first.session)),
                snapshot: &snapshot,
            };
            judge(&launch, &known)
        } else {
            Verdict::Goes
        };
        Ok(Some(Seen {
            mission: mission.or_else(|| find(&all)),
            launch,
            is_open,
            is_opening,
            verdict,
        }))
    }

    /// Judges the agent of the launch `id`, answers through `say`, and writes what came of
    /// it. Whether something was written. What only says that it is late is said before the
    /// launches are held: somebody may hold them for long.
    fn pass(
        &self,
        id: &str,
        words: &FirstWords,
        say: oneshot::Sender<String>,
    ) -> Result<bool, String> {
        let Some(first) = self.look(id, words)? else {
            return Ok(false);
        };
        let mut say = Some(say);
        let told = match first.verdict {
            Verdict::Late(why) => {
                tell(self.asides.as_deref(), say.take(), &words.session, &why);
                Some(why)
            }
            // Another may take it first.
            Verdict::Takes => None,
            Verdict::Goes | Verdict::Doubt(_) => {
                drop(say.take());
                None
            }
        };
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(mut seen) = self.look(id, words)? else {
            return Ok(false);
        };
        if let Some(why) = told {
            seen.verdict = Verdict::Late(why);
        } else if let Verdict::Late(why) = &seen.verdict {
            tell(self.asides.as_deref(), say.take(), &words.session, why);
        }
        self.write(&seen, &words.session)
    }

    fn write(&self, seen: &Seen, session: &str) -> Result<bool, String> {
        let (launch, now) = (&seen.launch, crate::acts::now_ms());
        let turn = FirstTurn {
            session: session.to_owned(),
            at: now,
        };
        let name = &launch.name;
        match (&seen.verdict, &seen.mission) {
            (Verdict::Takes, Some(mission)) => return self.take(launch, mission, turn, now),
            (Verdict::Late(why), Some(mission)) => {
                let text = format!(
                    "\"{name}\" came too late: {why}. It was told to change nothing. Look at what \
                     it does: an agent may do it all the same"
                );
                self.say(launch, mission, &text, now)?;
            }
            (Verdict::Doubt(why), Some(mission)) => {
                let text = format!(
                    "\"{name}\" goes on, and volee cannot tell whether its work is still wanted: \
                     {why}. Look at what it does"
                );
                self.say(launch, mission, &text, now)?;
            }
            _ => {}
        }
        if !seen.is_open {
            return Ok(false);
        }
        if !seen.is_opening {
            // Were it always so, the door would guard nothing: that has to show.
            tracing::info!(
                launch = launch.id,
                "the first words of an agent are not those it was launched with: it is not judged"
            );
        }
        let goes = seen.verdict == Verdict::Goes;
        self.store.rewrite(&launch.id, |record| {
            // The first one stays, until it is known to have ended.
            if goes || record.first_turn.is_none() {
                record.first_turn = Some(turn);
            }
        })
    }

    /// Gives its action back to the agent of `launch`, whose launch is open again. Who
    /// was told that somebody else would do it reads that it is there.
    fn take(
        &self,
        launch: &LaunchRecord,
        mission: &LaunchRecord,
        turn: FirstTurn,
        now: i64,
    ) -> Result<bool, String> {
        let Some(LaunchedFor { action: id, .. }) = launch.launched_for else {
            return Ok(false);
        };
        let back = |record: &mut LaunchRecord| {
            let Some(action) = record.actions.iter().find(|a| a.id == id) else {
                return;
            };
            let by = action.started_by.clone();
            let by = by.unwrap_or_else(|| action.by.clone());
            let was_given = action.agent.is_some() || action.named.is_some();
            begin(record, id, &launch.id, by, now);
            let mut actions = record.actions.iter_mut();
            if let Some(action) = actions.find(|a| a.id == id && was_given) {
                action.lost_at.get_or_insert(now);
            }
        };
        let launch = LaunchRecord {
            first_turn: Some(turn),
            ..launch.clone()
        };
        self.store.came_back(&launch, &mission.id, back, now)
    }

    /// Says `text` once to who is above in `mission`, and in the Journal for the person.
    fn say(
        &self,
        launch: &LaunchRecord,
        mission: &LaunchRecord,
        text: &str,
        now: i64,
    ) -> Result<(), String> {
        let snapshot = self.ui.with_roles().unwrap_or_default();
        if let Some(above) = who_is_told(mission) {
            let key = format!("late:{}:{}", mission.id, launch.id);
            let text = format!("From volee: {text}.");
            if !super::keep::leave(&self.post, &snapshot, above, (key, VOLEE), text, now)? {
                return Ok(());
            }
        }
        let of = mission.mission.as_deref().unwrap_or(&mission.name);
        self.post.note_action(of, text);
        Ok(())
    }
}

/// What the agent of the launch `id` has to be told at once, now that it reads `words`.
pub(crate) async fn first_words(
    shared: &Arc<Shared>,
    id: String,
    words: FirstWords,
) -> Option<String> {
    let services = shared.services.get()?;
    let door = Door {
        store: crate::ui::launch_store(shared).ok()?,
        post: Arc::clone(services.post.as_ref()?),
        ui: Arc::clone(shared.ui.get()?),
        asides: (services.notices_file.as_ref()).map(|file| file.with_file_name(asides::FILE)),
    };
    let (say, mut said) = oneshot::channel();
    let shared = Arc::clone(shared);
    // To its end, though the hook is gone.
    tokio::spawn(async move {
        match blocking(move || door.pass(&id, &words, say)).await {
            Ok(Ok(true)) => crate::ui::launches_changed(&shared),
            Ok(Ok(false)) => {}
            Ok(Err(why)) => tracing::warn!(why, "cannot judge an agent that comes"),
            Err(error) => tracing::warn!(%error, "cannot judge an agent that comes"),
        }
    });
    if let Ok(said) = tokio::time::timeout(ANSWERS, &mut said).await {
        return said.ok();
    }
    // Said right now, it is not lost. After this, it goes with the next hook.
    said.close();
    said.try_recv().ok()
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::{Place, UiAgent};
    use volee_proto::work::Asker;

    use super::*;

    fn worker(id: &str, action: u32) -> LaunchRecord {
        LaunchRecord {
            id: id.to_owned(),
            name: id.to_owned(),
            kind: Place::Worker,
            mission: Some("cart".to_owned()),
            session_id: Some(id.to_owned()),
            action: Some(action),
            launched_for: Some(LaunchedFor {
                mission: "mission-cart".to_owned(),
                action,
                at: 50,
            }),
            ..LaunchRecord::default()
        }
    }

    fn mission(name: &str, actions: Vec<Action>) -> LaunchRecord {
        LaunchRecord {
            id: format!("mission-{name}"),
            name: name.to_owned(),
            kind: Place::Mission,
            mission: Some(name.to_owned()),
            actions,
            ..LaunchRecord::default()
        }
    }

    fn action(agent: Option<&str>, state: Step) -> Action {
        Action {
            id: 2,
            goal: "Fix the total".to_owned(),
            agent: agent.map(str::to_owned),
            state,
            at: 50,
            started_by: Some(Asker::person()),
            ..Action::default()
        }
    }

    /// The agent "a", launched for the action 2 of "cart", among `others`.
    fn comes(launch: &LaunchRecord, others: &[LaunchRecord], alive: &[&str]) -> Verdict {
        let agent = |id: &&str| UiAgent {
            session_id: (*id).to_owned(),
            alive: true,
            ..UiAgent::default()
        };
        let snapshot = Snapshot {
            agents: alive.iter().map(agent).collect(),
            ..Snapshot::default()
        };
        let known = Known {
            open: others,
            all: &[],
            is_linked: false,
            has_left: false,
            snapshot: &snapshot,
        };
        judge(launch, &known)
    }

    /// The same, when the action is `of`, and "b" was launched for it.
    fn finds(of: Action) -> Verdict {
        let all = [mission("cart", vec![of]), worker("b", 2)];
        comes(&worker("a", 2), &all, &[])
    }

    fn late(why: &str) -> Verdict {
        Verdict::Late(why.to_owned())
    }

    #[test]
    fn an_action_nobody_got_is_its_own_again() {
        assert_eq!(finds(action(None, Step::Next)), Verdict::Takes);
        // Only said to go to somebody.
        let named = Action {
            named: Some("b".to_owned()),
            ..action(None, Step::Next)
        };
        assert_eq!(finds(named), Verdict::Takes);
        // Given to a new agent, which read nothing yet.
        assert_eq!(finds(action(Some("b"), Step::Next)), Verdict::Takes);
    }

    #[test]
    fn an_action_another_agent_got_is_not_done_twice() {
        let theirs = late("action 2 of the mission \"cart\" is b's now");
        assert_eq!(finds(action(Some("b"), Step::Doing)), theirs);
        let of = |other: LaunchRecord, alive: &[&str]| {
            let cart = mission("cart", vec![action(Some("b"), Step::Next)]);
            comes(&worker("a", 2), &[cart, other], alive)
        };
        // It read its task, or is there already.
        let read = LaunchRecord {
            first_turn: Some(FirstTurn {
                session: "b".to_owned(),
                at: 1,
            }),
            ..worker("b", 2)
        };
        assert_eq!(of(read, &[]), theirs);
        assert_eq!(of(worker("b", 2), &["b"]), theirs);
        // A letter takes it to one that was launched for something else.
        assert_eq!(of(worker("b", 1), &[]), theirs);
    }

    #[test]
    fn an_action_that_is_done_says_by_whom() {
        let by = |who: Asker| Action {
            done_by: Some(who),
            ..action(Some("a"), Step::Done)
        };
        let done = "action 2 of the mission \"cart\" is done already, by ";
        let person = late(&format!("{done}the person"));
        assert_eq!(finds(by(Asker::person())), person);
        let agent = late(&format!("{done}the agent \"boss\""));
        assert_eq!(finds(by(Asker::agent("s", "boss"))), agent);
    }

    #[test]
    fn an_action_that_came_back_to_it_or_a_new_one_is_its_work() {
        for state in [Step::Next, Step::Doing] {
            assert_eq!(finds(action(Some("a"), state)), Verdict::Goes);
        }
        let other = Action {
            id: 3,
            ..action(Some("a"), Step::Next)
        };
        let cart = mission("cart", vec![action(Some("b"), Step::Doing), other]);
        assert_eq!(comes(&worker("a", 2), &[cart], &[]), Verdict::Goes);
    }

    #[test]
    fn a_release_waits_for_a_new_yes() {
        let release = |agent: Option<&str>, by: Option<Asker>| Action {
            release: true,
            started_by: by,
            ..action(agent, Step::Next)
        };
        let waits = late("the release of the mission \"cart\" waits for a new yes");
        assert_eq!(finds(release(None, None)), waits);
        let theirs = late("action 2 of the mission \"cart\" is b's now");
        assert_eq!(finds(release(Some("b"), Some(Asker::person()))), theirs);
    }

    /// Dropped while it came, with or without another one that got its number.
    #[test]
    fn a_dropped_action_is_not_done_and_its_number_is_not_enough() {
        let dropped = late("action 2 of the mission \"cart\" was dropped");
        let of = |launch: &LaunchRecord, actions: Vec<Action>| {
            comes(launch, &[mission("cart", actions)], &[])
        };
        // What drops an action takes it from the launch that is open.
        let open = LaunchRecord {
            action: None,
            ..worker("a", 2)
        };
        assert_eq!(of(&open, vec![]), dropped);
        assert_eq!(of(&worker("a", 2), vec![]), dropped);
        let another = Action {
            at: 200,
            ..action(None, Step::Next)
        };
        assert_eq!(of(&worker("a", 2), vec![another]), dropped);
    }

    /// Two sessions of one launch read the same task: it was started twice, or cleared and
    /// asked again. Neither is stopped, whatever the list still shows.
    #[test]
    fn a_second_session_of_a_launch_is_never_stopped() {
        let twice = LaunchRecord {
            first_turn: Some(FirstTurn {
                session: "first".to_owned(),
                at: 1,
            }),
            ..worker("a", 2)
        };
        let all = [mission("cart", vec![action(Some("a"), Step::Doing)])];
        for alive in [&["first"][..], &[][..]] {
            let verdict = comes(&twice, &all, alive);
            assert!(matches!(verdict, Verdict::Doubt(_)), "{verdict:?}");
        }
        let left = Known {
            open: &all,
            all: &[],
            is_linked: false,
            has_left: true,
            snapshot: &Snapshot::default(),
        };
        assert_eq!(judge(&twice, &left), Verdict::Goes, "the first ended");
    }

    #[test]
    fn an_agent_with_no_action_or_no_mission_is_not_judged() {
        let none = |change: &dyn Fn(&mut LaunchRecord)| {
            let mut launch = worker("a", 2);
            change(&mut launch);
            let cart = mission("cart", vec![action(Some("b"), Step::Doing)]);
            comes(&launch, &[cart], &[])
        };
        assert!(matches!(none(&|_| ()), Verdict::Late(_)));
        assert_eq!(none(&|l| l.launched_for = None), Verdict::Goes);
        assert_eq!(none(&|l| l.mission = None), Verdict::Goes);
        assert_eq!(none(&|l| l.done_at = Some(1)), Verdict::Goes);
        // Nothing is known of its mission.
        assert_eq!(comes(&worker("a", 2), &[], &[]), Verdict::Goes);
    }

    /// The hook waits, or it left: what it did not hear goes with the next one, once.
    #[test]
    fn what_the_hook_did_not_wait_for_goes_with_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(asides::FILE);
        let next = || asides::take(&file, "s", "PreToolUse", crate::acts::now_ms());
        let (say, mut said) = oneshot::channel();
        tell(Some(&file), Some(say), "s", "it is b's now");
        let heard = said.try_recv().unwrap();
        assert!(heard.contains("it is b's now. Do not do it"), "{heard}");
        assert_eq!(next(), None, "said once");
        let (say, said) = oneshot::channel();
        drop(said);
        tell(Some(&file), Some(say), "s", "it is b's now");
        assert_eq!(next(), Some(format!("From volee: {heard}")));
        assert_eq!(next(), None, "said once");
    }

    /// Its mission was closed. Only when nothing took its place is that sure.
    #[test]
    fn in_a_closed_mission_nothing_is_changed_and_nothing_is_guessed() {
        let of = |closed: Vec<Action>, open: Vec<LaunchRecord>, is_linked: bool| {
            let known = Known {
                open: &open,
                all: &[mission("cart", closed)],
                is_linked,
                has_left: false,
                snapshot: &Snapshot::default(),
            };
            judge(&worker("a", 2), &known)
        };
        let left = || vec![action(None, Step::Next)];
        let closed = late("the mission \"cart\" is closed");
        assert_eq!(of(left(), vec![], false), closed);
        let done = late("action 2 of the mission \"cart\" is done already");
        assert_eq!(of(vec![action(None, Step::Done)], vec![], false), done);
        let dropped = late("action 2 of the mission \"cart\" was dropped");
        assert_eq!(of(vec![], vec![], false), dropped);
        let doubt = |verdict: &Verdict| matches!(verdict, Verdict::Doubt(_));
        // Another mission asks for the same.
        let other = of(left(), vec![mission("till", left())], false);
        assert!(doubt(&other), "{other:?}");
        // One of that name is open again, by links or by a new launch.
        assert!(doubt(&of(left(), vec![], true)));
        let again = LaunchRecord {
            id: "another".to_owned(),
            ..mission("cart", vec![])
        };
        assert!(doubt(&of(left(), vec![again], false)));
    }
}
