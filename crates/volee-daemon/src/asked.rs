//! What becomes of a request when the client that sent it leaves: what acts for
//! somebody goes to its end, what only tells the client something ends with it.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, PoisonError};

use volee_mux::process::{Line, ReadLine};
use volee_proto::again::{AgainClaim, AgainDone};
use volee_proto::change::{RemarkWrite, RemarksSend};
use volee_proto::methods::{Method, Shutdown, Status, ViewAgents};
use volee_proto::records::{
    LaunchCame, LaunchStarts, RecordsClose, RecordsCloseMission, RecordsEnding, RecordsPut,
};
use volee_proto::rpc::RpcError;
use volee_proto::{
    act, anomaly, between, conversation, disk, film, letters, notice, prepare, questions, roles,
    settings, subject, trees, tune, ui, waits, work,
};
use volee_store::NewJournalEntry;

use serde_json::Value;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::server::Shared;
use crate::support::blocking;

/// What becomes of a request once its client left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    /// It goes to its end, and the Journal says how it ended. What was asked, in
    /// words.
    ToItsEnd(&'static str),
    /// It ends with its client: a reading, or what is held for that client alone.
    WithItsClient,
}

/// What becomes of `method`. The one place that says it: a method that is not here is
/// refused as unknown ([`crate::server`]), so that a new one is never forgotten.
#[allow(clippy::match_same_arms, clippy::too_many_lines)] // Apart, with why: one line a method.
pub(crate) fn fate_of(method: &str) -> Option<Fate> {
    use Fate::{ToItsEnd, WithItsClient};
    Some(match method {
        // What the person decides, and what they or an agent say.
        act::Decide::NAME | act::AnswerAgent::NAME => ToItsEnd("the answer to an agent"),
        act::Extend::NAME => ToItsEnd("more time for a request"),
        act::Merge::NAME => ToItsEnd("a merge"),
        act::Fix::NAME => ToItsEnd("a fix request"),
        act::SetRisk::NAME => ToItsEnd("the risk of a work"),
        volee_proto::change::MarkRead::NAME => ToItsEnd("a file marked read"),
        volee_proto::change::Approve::NAME => ToItsEnd("the approval of a work"),
        volee_proto::change::ApproveBack::NAME => ToItsEnd("taking an approval back"),
        volee_proto::language::LanguageSkip::NAME => ToItsEnd("the language of the AI"),
        RemarkWrite::NAME | RemarksSend::NAME => ToItsEnd("remarks on a change"),
        act::ReviewRequest::NAME => ToItsEnd("a review"),
        volee_proto::explain::ExplainRequest::NAME => ToItsEnd("the explanation of a change"),
        volee_proto::explain::ExplainStop::NAME => ToItsEnd("the stop of an explanation"),
        letters::LettersSend::NAME => ToItsEnd("a message"),
        letters::LettersTakeBack::NAME => ToItsEnd("taking a message back"),
        questions::Ask::NAME => ToItsEnd("a question of an agent"),
        questions::AskFeedback::NAME => ToItsEnd("what an agent asks the person to look at"),
        questions::WithdrawFeedback::NAME | questions::SetFeedbackAside::NAME => {
            ToItsEnd("the end of what an agent asked")
        }
        questions::AnswerFeedback::NAME => ToItsEnd("what the person thinks"),
        waits::WaitsDeclare::NAME => ToItsEnd("a wait for the person"),
        waits::WaitsSetAside::NAME => ToItsEnd("setting a wait aside"),
        waits::WaitsBringBack::NAME => ToItsEnd("bringing a wait back"),
        // Missions, roles and launches.
        work::MissionDone::NAME => ToItsEnd("the end of an action"),
        work::MissionFix::NAME => ToItsEnd("a fix"),
        work::MissionAct::NAME => ToItsEnd("a change of a mission"),
        work::MissionRename::NAME => ToItsEnd("another name for a mission"),
        work::LeadRename::NAME => ToItsEnd("another name for a lead"),
        subject::SubjectAnswer::NAME => ToItsEnd("the answer to a launch that waits"),
        volee_proto::grow::MissionGrow::NAME => ToItsEnd("a coordinator above a mission"),
        volee_proto::grow::MissionGrowBack::NAME => ToItsEnd("taking a coordinator back"),
        volee_proto::hand::MissionHandOver::NAME => ToItsEnd("handing an agent over"),
        volee_proto::split::MissionSplit::NAME => ToItsEnd("splitting an action off"),
        trees::MissionDeliver::NAME => ToItsEnd("a delivery"),
        trees::MissionRelease::NAME => ToItsEnd("the release of a worker"),
        roles::RolesLink::NAME => ToItsEnd("a role"),
        notice::RolesTell::NAME => ToItsEnd("telling an agent its role"),
        notice::RolesInstruct::NAME => ToItsEnd("the text of a role"),
        RecordsPut::NAME | RecordsClose::NAME | LaunchStarts::NAME => ToItsEnd("a launch"),
        RecordsCloseMission::NAME => ToItsEnd("closing a mission"),
        RecordsEnding::NAME => ToItsEnd("ending an agent"),
        volee_proto::report::ReportsSendNow::NAME => ToItsEnd("sending held reports now"),
        AgainDone::NAME => ToItsEnd("an agent started again"),
        tune::TuneAsk::NAME => ToItsEnd("a change of the settings of an agent"),
        tune::TuneCancel::NAME => ToItsEnd("letting a change of settings go"),
        volee_proto::fresh::FreshReplace::NAME => ToItsEnd("a fresh conversation for a lead"),
        volee_proto::fresh::FreshBack::NAME => ToItsEnd("the way back of a fresh lead"),
        volee_proto::fresh::FreshNote::NAME => ToItsEnd("a note of a lead"),
        volee_proto::fresh::FreshNext::NAME | volee_proto::fresh::FreshNextBack::NAME => {
            ToItsEnd("a fresh agent for the next action")
        }
        // The disk and the settings.
        settings::SettingsSet::NAME => ToItsEnd("a setting"),
        volee_proto::practice::PracticeSet::NAME
        | volee_proto::practice::PracticeAsked::NAME
        | volee_proto::practice::PracticeGiveBack::NAME
        | volee_proto::practice::PracticeAnswer::NAME
        | volee_proto::share::ShareLetGo::NAME
        | volee_proto::practice::PracticeNotNow::NAME => {
            ToItsEnd("what volee does of good practice")
        }
        // Its client leaves without the answer: it is the line of an agent.
        volee_proto::limit::LimitSeen::NAME => ToItsEnd("a reading of the limit"),
        volee_proto::limit::LimitLetGo::NAME => ToItsEnd("letting go what waits for the limit"),
        // Asked again by the client that is about to start an agent.
        volee_proto::limit::LimitStart::NAME => WithItsClient,
        act::WorktreesTidy::NAME => ToItsEnd("tidying a worktree"),
        act::WorktreesSetAside::NAME => ToItsEnd("setting a work aside"),
        disk::DiskClean::NAME => ToItsEnd("making room on the disk"),
        act::ProjectsIgnore::NAME | act::ProjectsRestore::NAME => ToItsEnd("a project"),
        prepare::PrepareChoose::NAME => ToItsEnd("what prepares a project"),
        prepare::PrepareStart::NAME
        | prepare::PrepareCancel::NAME
        | prepare::PrepareAbandon::NAME
        | prepare::PrepareUnstarted::NAME => ToItsEnd("the preparation of a worktree"),
        Shutdown::NAME => ToItsEnd("the stop of volee"),
        // Held for the client that is about to start an agent: with that client gone,
        // nobody starts it, and a place or a name kept for it would only stand in the way
        // of whoever asks next.
        trees::MissionSeat::NAME | subject::LaunchOpen::NAME | AgainClaim::NAME => WithItsClient,
        // What an interface shows or looks at now.
        ui::UiSubscribe::NAME | waits::UiFocus::NAME | trees::LiveLooking::NAME => WithItsClient,
        // Read in the parents of a hook: once it left, there is nothing to read. The next
        // hook of that agent says it again.
        LaunchCame::NAME => WithItsClient,
        // Readings.
        Status::NAME
        | ViewAgents::NAME
        | ui::AgentPanes::NAME
        | questions::Answers::NAME
        | subject::SubjectList::NAME
        | subject::SubjectJudge::NAME
        | questions::OpenFeedback::NAME
        | letters::LettersList::NAME
        | act::WorkGet::NAME
        | volee_proto::change::Tree::NAME
        | volee_proto::change::File::NAME
        | volee_proto::change::RemarksRead::NAME
        | volee_proto::change::TouchedParts::NAME
        | volee_proto::change::Summary::NAME
        | volee_proto::language::LanguageGet::NAME
        | act::ReviewGet::NAME
        | volee_proto::explain::ExplainGet::NAME
        | act::EditorCommand::NAME
        | act::UiSettings::NAME
        | settings::SettingsList::NAME
        | volee_proto::practice::PracticeStance::NAME
        | volee_proto::practice::PracticeRead::NAME
        | tune::TuneRead::NAME
        | act::JournalList::NAME
        | act::WorktreesList::NAME
        | act::ProjectsList::NAME
        | anomaly::Anomalies::NAME
        | volee_proto::usage::UsageRead::NAME
        | between::Between::NAME
        | film::FilmRead::NAME
        | prepare::PrepareLook::NAME
        | prepare::PrepareState::NAME
        | disk::DiskRead::NAME => WithItsClient,
        // What a closed mission was, read when the person opens its line in History.
        volee_proto::history::MissionPast::NAME => WithItsClient,
        // A reading for the person only, in an interface that is open
        // (`ui::conversation::may_read`): an agent is refused, whatever it says it is, and
        // so is a command.
        conversation::ConversationTail::NAME => WithItsClient,
        // What a command writes, read the same way and for the same callers (ADR 0074).
        volee_proto::output::LaunchedOutput::NAME | volee_proto::output::LaunchedTails::NAME => {
            WithItsClient
        }
        _ => return None,
    })
}

/// What acts for somebody and did not end yet, of every client.
#[derive(Debug, Default)]
pub(crate) struct UnderWay(Mutex<(u64, BTreeMap<u64, &'static str>)>);

impl UnderWay {
    /// Counts `what` in until the answer is dropped.
    pub(crate) fn begin(&self, what: &'static str) -> Doing<'_> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.0 += 1;
        let id = all.0;
        all.1.insert(id, what);
        Doing { all: self, id }
    }

    /// What is under way, in words, the oldest first.
    pub(crate) fn all(&self) -> Vec<&'static str> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.1.values().copied().collect()
    }
}

/// One thing [`UnderWay`].
#[derive(Debug)]
pub(crate) struct Doing<'a> {
    all: &'a UnderWay,
    id: u64,
}

impl Drop for Doing<'_> {
    fn drop(&mut self) {
        let mut all = self.all.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.1.remove(&self.id);
    }
}

/// The requests of one client that are being answered.
#[derive(Debug, Default)]
pub(crate) struct Requests {
    acts: JoinSet<()>,
    others: JoinSet<()>,
}

impl Requests {
    pub(crate) fn start(&mut self, fate: Fate, work: impl Future<Output = ()> + Send + 'static) {
        match fate {
            Fate::ToItsEnd(_) => self.acts.spawn(work),
            Fate::WithItsClient => self.others.spawn(work),
        };
    }

    /// Ends what ends with the client, and waits for the rest. Whoever drops this cuts all
    /// of it.
    pub(crate) async fn finish(mut self) {
        self.others.abort_all();
        while self.acts.join_next().await.is_some() {}
    }
}

/// The processes that were read for a client. `None`: nobody can say who it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Seen(pub(crate) Option<Line>);

/// Who is at the other end, being read: the process may be gone by the time a request
/// needs it.
#[derive(Clone, Debug)]
pub(crate) struct Arrived(watch::Receiver<Option<Seen>>);

tokio::task_local! {
    static ARRIVED: Arrived;
}

impl Arrived {
    /// Starts to read the process `peer` now. When it is gone already, it is who it was
    /// `before`, when that is known ([`Openers`]): never a guess.
    pub(crate) fn read(callers: ReadLine, peer: Option<u32>, before: Option<Self>) -> Self {
        let (say, read) = watch::channel(None);
        tokio::spawn(async move {
            let mut line = match peer {
                Some(pid) => blocking(move || callers(pid)).await.unwrap_or_default(),
                None => None,
            };
            if line.is_none()
                && let Some(before) = before
            {
                line = before.line().await;
            }
            let _ = say.send(Some(Seen(line)));
        });
        Self(read)
    }

    async fn line(mut self) -> Option<Line> {
        let read = self.0.wait_for(Option::is_some).await;
        read.ok().and_then(|seen| seen.clone()?.0)
    }

    /// Does `work` for whoever this is: see [`who`].
    pub(crate) async fn doing<T>(self, work: impl Future<Output = T>) -> T {
        ARRIVED.scope(self, work).await
    }
}

/// Who the interfaces open now are, each read when it opened. An interface asks on a
/// connection of its own, and its terminal may be closed right after a key: its process is
/// gone before it is read. While its first connection is open, its process id is no other's.
#[derive(Debug, Default)]
pub(crate) struct Openers(Mutex<HashMap<u32, (usize, Arrived)>>);

impl Openers {
    /// Reads `peer`, which opens an interface, and keeps it until the answer is dropped.
    pub(crate) fn enter(&self, callers: ReadLine, peer: Option<u32>) -> Option<Opener<'_>> {
        let pid = peer?;
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let one = all
            .entry(pid)
            .or_insert_with(|| (0, Arrived::read(callers, peer, None)));
        one.0 += 1;
        Some(Opener { all: self, pid })
    }

    /// Who the interface `peer` is, while it is open.
    pub(crate) fn of(&self, peer: Option<u32>) -> Option<Arrived> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(&peer?).map(|(_, arrived)| arrived.clone())
    }
}

/// One connection of [`Openers`].
#[derive(Debug)]
pub(crate) struct Opener<'a> {
    all: &'a Openers,
    pid: u32,
}

impl Drop for Opener<'_> {
    fn drop(&mut self) {
        let mut all = self.all.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(one) = all.get_mut(&self.pid) {
            one.0 -= 1;
            if one.0 == 0 {
                all.remove(&self.pid);
            }
        }
    }
}

/// The processes of whoever asked for what is being done, as they were when they asked.
/// `None` when nothing was read then.
pub(crate) async fn who() -> Option<Seen> {
    let arrived = ARRIVED.try_with(Clone::clone).ok()?;
    Some(Seen(arrived.line().await))
}

/// Says in the Journal how a request ended that nobody waited for.
pub(crate) fn note(shared: &Shared, what: &str, result: &Result<Value, RpcError>) {
    let (ok, message) = ended(what, result);
    write(shared, "left", ok, &message);
}

/// Says in the Journal what the stop of the daemon is about to cut. Work on another
/// thread, such as a merge, may still end after that: then it says so itself.
pub(crate) fn note_cut(shared: &Shared) {
    for what in shared.under_way.all() {
        let message = format!(
            "{what}: cut by the stop of volee before its end. Look where it is before you ask again"
        );
        write(shared, "cut", false, &message);
    }
}

fn write(shared: &Shared, kind: &str, ok: bool, message: &str) {
    let actions = shared.services.get().and_then(|s| s.actions.clone());
    let Some(actions) = actions else {
        return;
    };
    actions.note(&NewJournalEntry {
        at: crate::acts::now_ms(),
        repo: "",
        branch: "",
        tip: "",
        kind,
        ok,
        automatic: true,
        message,
    });
}

/// Whether what was asked was done, and the words that say it.
fn ended(what: &str, result: &Result<Value, RpcError>) -> (bool, String) {
    let (ok, said) = match result {
        Ok(value) => (
            value.get("ok").and_then(Value::as_bool).unwrap_or(true),
            value.get("message").and_then(Value::as_str),
        ),
        Err(error) => (false, Some(error.message.as_str())),
    };
    let done = if ok { "It is done" } else { "It is NOT done" };
    let said = said.filter(|said| !said.is_empty());
    let said = said.map_or_else(String::new, |said| format!(": {said}"));
    (
        ok,
        format!("{what}: who asked for it left before the end. {done}{said}"),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn what_acts_goes_to_its_end_and_a_reading_ends_with_its_client() {
        for method in [act::Decide::NAME, act::WorkGet::NAME] {
            let fate = fate_of(method).unwrap();
            let ended = Arc::new(AtomicBool::new(false));
            let mut requests = Requests::default();
            let says = Arc::clone(&ended);
            requests.start(fate, async move {
                tokio::time::sleep(Duration::from_millis(100)).await;
                says.store(true, SeqCst);
            });
            requests.finish().await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let acts = matches!(fate, Fate::ToItsEnd(_));
            assert_eq!(acts, method == act::Decide::NAME);
            assert_eq!(ended.load(SeqCst), acts, "{method}");
        }
    }

    #[tokio::test]
    async fn an_interface_that_left_is_who_it_was_when_it_opened() {
        let there: ReadLine = |pid| Some(Line::typed(pid));
        let gone: ReadLine = |_| None;
        let openers = Openers::default();
        let open = (openers.enter(there, Some(7)), openers.enter(there, Some(7)));
        drop(open.0);
        let now = Arrived::read(gone, Some(7), openers.of(Some(7)));
        drop(open.1);
        assert!(openers.of(Some(7)).is_none(), "another may have its number");
        assert_eq!(now.doing(who()).await, Some(Seen(Some(Line::typed(7)))));
        // One that nobody read is nobody.
        let unknown = Arrived::read(gone, Some(7), None);
        assert_eq!(unknown.doing(who()).await, Some(Seen(None)));
        assert_eq!(who().await, None);
    }

    #[test]
    fn what_ended_is_not_under_way() {
        let all = UnderWay::default();
        let first = all.begin("a merge");
        let second = all.begin("a message");
        assert_eq!(all.all(), ["a merge", "a message"]);
        drop(first);
        assert_eq!(all.all(), ["a message"]);
        drop(second);
        assert_eq!(all.all(), [] as [&str; 0]);
    }

    #[test]
    fn the_journal_says_whether_it_was_done() {
        let merged = serde_json::json!({"ok": true, "message": "merged"});
        let (ok, said) = ended("a merge", &Ok(merged));
        assert!(ok && said.ends_with("It is done: merged"), "{said}");
        let refused = serde_json::json!({"ok": false, "message": "refused"});
        let (ok, said) = ended("a merge", &Ok(refused));
        assert!(!ok && said.ends_with("NOT done: refused"), "{said}");
        assert!(ended("a role", &Ok(Value::Null)).0);
        assert_eq!(fate_of("no.such"), None);
        // A method with no fate is answered "unknown method" before the dispatch.
        for method in [
            volee_proto::practice::PracticeSet::NAME,
            volee_proto::practice::PracticeAsked::NAME,
            volee_proto::practice::PracticeGiveBack::NAME,
            volee_proto::practice::PracticeNotNow::NAME,
            volee_proto::practice::PracticeStance::NAME,
            volee_proto::practice::PracticeAnswer::NAME,
            volee_proto::share::ShareLetGo::NAME,
            volee_proto::limit::LimitSeen::NAME,
            volee_proto::limit::LimitStart::NAME,
            volee_proto::limit::LimitLetGo::NAME,
            volee_proto::practice::PracticeRead::NAME,
            volee_proto::grow::MissionGrow::NAME,
            volee_proto::grow::MissionGrowBack::NAME,
            volee_proto::fresh::FreshNext::NAME,
            volee_proto::fresh::FreshNextBack::NAME,
            volee_proto::hand::MissionHandOver::NAME,
            volee_proto::split::MissionSplit::NAME,
            volee_proto::history::MissionPast::NAME,
            volee_proto::output::LaunchedOutput::NAME,
            volee_proto::output::LaunchedTails::NAME,
        ] {
            assert!(fate_of(method).is_some(), "{method}");
        }
    }
}
