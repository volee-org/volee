//! The socket methods of `volee_proto::act`: what the terminal interface
//! does. Each one calls the services the hook server shares.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use volee_core::delivery::{PrState, PullRequest};
use volee_git::MergedPullRequest;
use volee_proto::act::{
    Acted, AgentRef, AnswerParams, BranchFate, ChangedFile, DecideParams, Decision, EditorInfo,
    EditorParams, EditorRun, Extended, Finding, FixParams, IdParams, JournalLine, JournalPage,
    JournalParams, MergeParams, ReviewView, Risk, RiskParams, RunIn, Settings, Tidied,
    TidyWorktree, WorkView, WorktreeRow, short_id,
};
use volee_proto::methods::{AgentCard, AgentsView};
use volee_proto::mission::display_name;
use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot};
use volee_store::{JournalEntry, NewJournalEntry};

use crate::actions::{Actions, By, Made, MissionWorker};
use crate::agents_view::{About, Agents};
use crate::delegation::{self, Caller};
use crate::error::DaemonError;
use crate::questions::CARD_PREFIX;
use crate::review::{Requested, Target};
use crate::server::Shared;
use crate::services::Services;
use crate::support::blocking;

pub(crate) fn services(shared: &Arc<Shared>) -> Result<Services, DaemonError> {
    shared.services.get().cloned().ok_or_else(|| {
        DaemonError::Unavailable(format!(
            "this needs the hook server and Claude Code, see `{} daemon status`",
            volee_proto::command_name()
        ))
    })
}

pub(crate) fn actions(shared: &Arc<Shared>) -> Result<Arc<Actions>, DaemonError> {
    services(shared)?.actions.ok_or_else(|| {
        DaemonError::Unavailable("the actions are unavailable (no database)".to_owned())
    })
}

async fn agent(shared: &Arc<Shared>, session: &str) -> Result<AgentCard, DaemonError> {
    one_of(services(shared)?.agents.latest().await, session)
}

/// The same with the state listed last, git read for it or not: for words of the
/// person, which merge and remove nothing and wait for no git.
async fn agent_shown(shared: &Arc<Shared>, session: &str) -> Result<AgentCard, DaemonError> {
    one_shown(&services(shared)?.agents, session).await
}

/// The agent as the screen shows it.
pub(crate) async fn one_shown(
    agents: &Arc<Agents>,
    session: &str,
) -> Result<AgentCard, DaemonError> {
    one_of(shown(agents).await, session)
}

/// The agents as the screen shows them.
async fn shown(agents: &Arc<Agents>) -> AgentsView {
    match agents.now().await {
        Some(now) => now.view,
        None => agents.latest().await,
    }
}

fn one_of(view: AgentsView, session: &str) -> Result<AgentCard, DaemonError> {
    let mut agents = view.agents.into_iter();
    agents
        .find(|agent| agent.session_id == session)
        .ok_or_else(|| DaemonError::NotFound("this agent is gone".to_owned()))
}

/// The same, once git was read there for every state listed before the call: the person
/// acts on the state they see, and nothing is done to an agent that went back to
/// work. Refused when git does not answer in time.
async fn agent_now(shared: &Arc<Shared>, session: &str) -> Result<AgentCard, DaemonError> {
    let about = About::Agent(session.to_owned());
    let agent = one_of(services(shared)?.agents.settled(&about).await?, session)?;
    // Read, and git gave up on it: what its work is now is not known.
    match &agent.git_error {
        Some(why) => Err(DaemonError::Unavailable(unread(&agent, why))),
        None => Ok(agent),
    }
}

/// What is said of an act on an agent git could not read: in the folder where it could
/// not, that of a worker of its mission maybe.
pub(crate) fn unread(agent: &AgentCard, why: &str) -> String {
    let silence = agent.git_silence.as_ref();
    let folder = silence.and_then(|silence| silence.folder.as_ref());
    let folder = folder.unwrap_or(&agent.cwd).display();
    format!("git could not read {folder}: {why}. Try again")
}

pub(crate) fn acted(ok: bool, message: impl Into<String>) -> Acted {
    Acted {
        ok,
        message: message.into(),
    }
}

// ---- decisions --------------------------------------------------------------

/// `decisions.decide`: a held hook, or a question asked with `ask_human`.
pub(crate) async fn decide(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: DecideParams,
) -> Result<Acted, DaemonError> {
    // An agent's own command never decides here: not a permission, and a
    // question only through `decisions.answer`, which checks its role.
    let caller = caller_of(shared, peer, None).await.0;
    if let Err(why) = delegation::may_decide(&caller) {
        tracing::warn!(?caller, "not the person, as far as volee can tell");
        return Ok(acted(false, why));
    }
    if let Some(id) = params.id.strip_prefix(CARD_PREFIX) {
        return answer_question(shared, id, params.decision).await;
    }
    if params.id.starts_with(crate::waits::CARD_PREFIX) {
        return crate::waits::answer(shared, peer, params).await;
    }
    if params.id.starts_with(volee_proto::tune::CARD_PREFIX) {
        return crate::tune::card::answer(shared, peer, params).await;
    }
    let services = services(shared)?;
    let card = services
        .decisions
        .cards()
        .into_iter()
        .find(|c| c.id == params.id);
    if let Some(card) = &card
        && crate::waits::is_gone(shared, card).await
    {
        services.decisions.let_go(|held| held.id == card.id);
        return crate::waits::answer_the_gone(shared, peer, card.clone(), params.decision).await;
    }
    let done = services
        .decisions
        .decide(&params.id, params.decision.clone());
    match done {
        Ok(()) => {
            if let Some(card) = card {
                record(shared, &card, &params.decision, None).await;
            }
            Ok(acted(true, ""))
        }
        Err(crate::decisions::DecideError::Gone) => Ok(acted(
            false,
            settled(&services, |s| s.id == params.id).map_or_else(
                || "this request is gone: it was answered in the terminal or it expired".to_owned(),
                |how| format!("this request is gone: it was {how}"),
            ),
        )),
        Err(crate::decisions::DecideError::Invalid(why)) => Ok(acted(false, why)),
    }
}

/// How the newest request `which` picks ended.
fn settled(
    services: &Services,
    which: impl Fn(&volee_proto::ui::Settled) -> bool,
) -> Option<String> {
    services
        .decisions
        .settled()
        .into_iter()
        .rev()
        .find(|s| which(s))
        .map(|s| s.how)
}

/// The same, for an act that the state of an agent allows or refuses: first waits
/// until the snapshot knows every state listed before the call, and what git says of
/// what the act is `about`.
///
/// # Errors
///
/// git did not answer in time: the act is refused, and nothing is done.
pub(crate) async fn caller_now(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    says: Option<String>,
    about: &About,
) -> Result<(Caller, Arc<Snapshot>), DaemonError> {
    if let Some(ui) = shared.ui.get() {
        ui.caught_up(about).await?;
    }
    Ok(caller_of(shared, peer, says).await)
}

/// Who calls, and what volee sees now. The process table is only read when
/// the process at the other end is known.
pub(crate) async fn caller_of(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    says: Option<String>,
) -> (Caller, Arc<Snapshot>) {
    let snapshot = shared
        .ui
        .get()
        .and_then(|ui| ui.with_roles())
        .unwrap_or_default();
    let read = shared.callers;
    let line = match peer {
        // As it was when it asked: it may have left since.
        Some(pid) => match crate::asked::who().await {
            Some(seen) => seen.0,
            None => blocking(move || read(pid)).await.unwrap_or_default(),
        },
        None => None,
    };
    let caller = delegation::caller(&snapshot, line.as_ref(), says.as_deref());
    (caller, snapshot)
}

/// `volee answer` for a question whose session ended while it asked: the answer
/// of the person goes as a message, and a lead has nothing to answer any more.
async fn answer_the_gone(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    card: DecisionCard,
    decision: Decision,
    by_a_lead: bool,
) -> Result<Acted, DaemonError> {
    if by_a_lead {
        return Ok(acted(
            false,
            "nothing was answered: that session ended while it asked. The question stays in the \
             person's For you, and only they answer it now",
        ));
    }
    let mut done = crate::waits::answer_the_gone(shared, peer, card, decision).await?;
    if done.ok {
        "its session ended while it asked: your answer goes to it as a message"
            .clone_into(&mut done.message);
    }
    Ok(done)
}

/// `decisions.answer`: the question an agent asked with its question tool,
/// answered by the person from a shell, or by the lead above it (ADR 0031).
pub(crate) async fn answer_agent(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: AnswerParams,
) -> Result<Acted, DaemonError> {
    let services = services(shared)?;
    let (caller, snapshot) = caller_of(shared, peer, params.by).await;
    let child = match crate::ui::session_named(&params.agent, &snapshot) {
        Ok(session) => session,
        Err(why) => return Ok(acted(false, why)),
    };
    let on = crate::tune::lead_answers_now(shared, child.clone()).await?;
    let lead = match delegation::may_answer(&snapshot, &caller, &child, on) {
        Ok(lead) => lead.map(|lead| (lead.session_id.clone(), display_name(lead))),
        Err(why) => return Ok(acted(false, why)),
    };
    let named = params.question.as_deref().map(str::to_lowercase);
    let is_named = |id: &str| {
        named
            .as_deref()
            .is_none_or(|n| short_id(id) == n || id.to_lowercase() == n)
    };
    let asked: Vec<DecisionCard> = services
        .decisions
        .cards()
        .into_iter()
        .filter(|c| c.session_id == child && c.kind == DecisionKind::Question)
        .collect();
    let late = |services: &Services| {
        settled(services, |s| {
            s.session_id == child && s.kind == DecisionKind::Question && is_named(&s.id)
        })
        .map_or_else(
            || {
                format!(
                    "no question of {} is held in volee now: it asks none, or its own terminal \
                     asks it, where only the person answers",
                    params.agent
                )
            },
            |how| format!("too late: the question of {} was {how}", params.agent),
        )
    };
    // The question to answer is the one that was read: an agent names it, and
    // the person does when there are several.
    let held = asked.iter().find(|c| is_named(&c.id)).cloned();
    if !asked.is_empty()
        && (held.is_none() || named.is_none() && (lead.is_some() || asked.len() > 1))
    {
        let now: Vec<String> = asked
            .iter()
            .map(|c| format!("--question {}: \"{}\"", short_id(&c.id), c.summary))
            .collect();
        let why = match &named {
            Some(id) => format!("{} no longer asks the question {id}", params.agent),
            None => "say which question you answer".to_owned(),
        };
        return Ok(acted(
            false,
            format!(
                "nothing was answered: {why}. {} asks now: {}",
                params.agent,
                now.join("; ")
            ),
        ));
    }
    let Some(card) = held else {
        let permission = services
            .decisions
            .cards()
            .into_iter()
            .any(|c| c.session_id == child && c.kind == DecisionKind::Permission);
        if permission {
            return Ok(acted(
                false,
                format!(
                    "refused: {} waits for a tool permission, not an answer. Only the person \
                     gives one, on its card or in the agent's terminal: it is the check on what \
                     agents may run, so no setting hands it over",
                    params.agent
                ),
            ));
        }
        return Ok(acted(false, late(&services)));
    };
    let answers = match volee_proto::act::answers_in_order(&card.questions, &params.answers) {
        Ok(answers) => answers,
        Err(why) => return Ok(acted(false, why)),
    };
    let decision = Decision::Answer { answers };
    if crate::waits::is_gone(shared, &card).await {
        services.decisions.let_go(|held| held.id == card.id);
        return answer_the_gone(shared, peer, card, decision, lead.is_some()).await;
    }
    let by = lead.as_ref().map(|(_, name)| name.as_str());
    match services.decisions.decide_as(&card.id, decision.clone(), by) {
        Ok(how) => {
            record(shared, &card, &decision, lead.as_ref()).await;
            // Said back, so that whoever answered sees what they answered.
            Ok(acted(true, format!("{how}: {}", said(&decision))))
        }
        Err(crate::decisions::DecideError::Gone) => Ok(acted(false, late(&services))),
        Err(crate::decisions::DecideError::Invalid(why)) => Ok(acted(false, why)),
    }
}

/// Each question with its answer.
fn said(decision: &Decision) -> String {
    let Decision::Answer { answers } = decision else {
        return String::new();
    };
    answers
        .iter()
        .map(|(question, answer)| format!("\"{question}\": {answer}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Writes a decision in the journal, with the agent's branch when it has one,
/// and an answer among the events. `lead` is the session and the name of the
/// lead that answered for the person.
async fn record(
    shared: &Arc<Shared>,
    card: &DecisionCard,
    decision: &Decision,
    lead: Option<&(String, String)>,
) {
    let Ok(actions) = actions(shared) else {
        return;
    };
    let (kind, message) = match decision {
        Decision::Allow { suggestion: None } => ("allow", format!("Allowed: {}", card.summary)),
        Decision::Allow {
            suggestion: Some(index),
        } => (
            "allow",
            format!(
                "Allowed ({}): {}",
                card.suggestions
                    .get(*index)
                    .map_or("a suggested rule", |s| s.label.as_str()),
                card.summary
            ),
        ),
        Decision::Deny { message } => (
            "deny",
            match message.as_deref().filter(|m| !m.trim().is_empty()) {
                Some(why) => format!("Denied: {} ({why})", card.summary),
                None => format!("Denied: {}", card.summary),
            },
        ),
        Decision::Answer { answers } => {
            let who = lead.map_or_else(String::new, |(_, name)| format!(" by the lead {name}"));
            (
                "answer",
                answers
                    .iter()
                    .map(|(question, answer)| format!("Answered{who} \"{question}\": {answer}"))
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        }
        Decision::Terminal => (
            "terminal",
            format!("Left to the terminal: {}", card.summary),
        ),
    };
    let target = agent(shared, &card.session_id)
        .await
        .ok()
        .and_then(|agent| Target::of(&agent));
    let name = card.asked_by.clone();
    let session = card.session_id.clone();
    let automatic = lead.is_some();
    let event = match decision {
        Decision::Answer { answers } if name.is_none() => Some(volee_store::NewHookEvent {
            received_at: now(),
            event: ANSWERED.to_owned(),
            session_id: Some(session.clone()),
            cwd: None,
            payload: json!({
                "by": lead.map_or("person", |_| "lead"),
                "by_session": lead.map(|(session, _)| session),
                "by_name": lead.map(|(_, name)| name),
                "answers": answers,
            })
            .to_string(),
        }),
        _ => None,
    };
    let _ = blocking(move || {
        let (repo, branch, tip) = target.map_or_else(
            || (String::new(), name.unwrap_or(session), String::new()),
            |target| {
                let tip = target.tip().unwrap_or_default();
                (target.repo_key(), target.branch.clone(), tip)
            },
        );
        actions.note(&NewJournalEntry {
            at: now(),
            repo: &repo,
            branch: &branch,
            tip: &tip,
            kind,
            ok: true,
            // Not the person's own hand when the lead answered for them.
            automatic,
            message: &message,
        });
        if let Some(event) = event {
            actions.event(&event);
        }
    })
    .await;
}

/// The event an answer given through volee leaves among the hooks.
const ANSWERED: &str = "Answered";

/// The person's answer to an `ask_human` question, which the agent reads
/// when it next asks for its answers.
async fn answer_question(
    shared: &Arc<Shared>,
    id: &str,
    decision: Decision,
) -> Result<Acted, DaemonError> {
    let body = match decision {
        Decision::Answer { answers } => answers.into_values().collect::<Vec<_>>().join("\n"),
        Decision::Deny { message } => message
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| "I will not answer this question.".to_owned()),
        Decision::Allow { .. } => return Ok(acted(false, "a question is answered, not allowed")),
        Decision::Terminal => {
            return Ok(acted(
                false,
                "this question was asked through volee: it has no terminal dialog",
            ));
        }
    };
    let id: i64 = id
        .parse()
        .map_err(|_| DaemonError::InvalidParams("not a question id".to_owned()))?;
    let Some(question) = shared.questions.open(id)? else {
        return Ok(acted(false, "this question is already answered"));
    };
    if !shared.questions.answer(id, &body, shared.now())? {
        return Ok(acted(false, "this question is already answered"));
    }
    let card = crate::questions::card(&question);
    record(
        shared,
        &card,
        &Decision::Answer {
            answers: BTreeMap::from([(question.question.clone(), body)]),
        },
        None,
    )
    .await;
    Ok(acted(true, ""))
}

/// `decisions.extend`.
pub(crate) fn extend(shared: &Arc<Shared>, params: &IdParams) -> Result<Extended, DaemonError> {
    Ok(Extended {
        expires_at: services(shared)?.decisions.extend(&params.id),
    })
}

// ---- finished work ----------------------------------------------------------

/// `work.get`.
pub(crate) async fn work(shared: &Arc<Shared>, params: AgentRef) -> Result<WorkView, DaemonError> {
    let agent = agent(shared, &params.session_id).await?;
    let services = services(shared)?;
    blocking(move || build_view(&services, &agent)).await
}

fn build_view(services: &Services, agent: &AgentCard) -> WorkView {
    let read_at = now().max(0).unsigned_abs();
    let target = Target::of(agent);
    // The tip first, then everything at that tip: one consistent read.
    let tip = target.as_ref().and_then(Target::tip);
    let crew = services
        .actions
        .as_ref()
        .map(|actions| actions.crew(&agent.session_id))
        .unwrap_or_default();
    let held = services.actions.as_ref().zip(target.as_ref());
    let held = held.is_some_and(|(actions, target)| actions.held(target).is_some());
    let projects = services.projects.as_deref();
    let mut work = crate::work::build(agent, &crew, projects, tip.as_deref());
    // While it is there to be read: the reason is of now, not of the Journal.
    if agent.finished_work
        && agent.git_error.is_none()
        && let Some((actions, tip)) = services.actions.as_ref().zip(tip.as_deref())
        && let Some(why) = actions.why_not_merged(&agent.session_id, tip)
    {
        work.open_points.insert(0, why.left_open());
    }
    let risk = services
        .assessments
        .as_ref()
        .zip(target.as_ref())
        .and_then(|(assessments, target)| assessments.assess(target))
        .map(|view| Risk {
            level: view.level.as_str().to_owned(),
            reasons: view.reasons,
            computed: view.computed.as_str().to_owned(),
            overridden: view.overridden,
        });
    let spelled = |value: &dyn erased::Word| value.word();
    let plan = work
        .plan
        .iter()
        .flat_map(|plan| &plan.steps)
        .map(|step| {
            let mark = match spelled(&step.status).as_str() {
                "done" | "completed" => "✓",
                "in-progress" | "in_progress" => "●",
                _ => "○",
            };
            format!("{mark} {}", step.text)
        })
        .collect();
    let tests = match (work.tests.ran, work.tests.last) {
        (0, _) => "no test run seen".to_owned(),
        (_, "passed") => "tests passed".to_owned(),
        (_, "failed") => "tests failed".to_owned(),
        _ => "tests ran, outcome unknown".to_owned(),
    };
    let proof = (services.actions.as_ref())
        .zip(target.as_ref())
        .zip(tip.as_deref())
        .and_then(|((actions, target), tip)| actions.proof(target, tip, &agent.session_id))
        .map(|said| said.view());
    WorkView {
        session_id: agent.session_id.clone(),
        branch: work.diff.branch.clone(),
        base: work.diff.base.clone(),
        base_source: agent
            .repo
            .as_ref()
            .and_then(|repo| repo.base_source.clone()),
        tip,
        read_at,
        summary: work.summary.text.clone().unwrap_or(work.summary.line),
        plan,
        open_points: work.open_points,
        commits: work
            .commits
            .iter()
            .map(|c| format!("{} {}", &c.sha[..c.sha.len().min(7)], c.subject))
            .collect(),
        files: work
            .files
            .into_iter()
            .map(|file| ChangedFile {
                status: spelled(&file.status)
                    .chars()
                    .next()
                    .map(|c| c.to_ascii_uppercase().to_string())
                    .unwrap_or_default(),
                path: file.path,
                insertions: file.insertions,
                deletions: file.deletions,
            })
            .collect(),
        tests,
        proof,
        risk,
        review: review_view(services, target.as_ref(), None),
        pull_request: agent
            .git
            .as_ref()
            .and_then(|git| git.pull_request.as_ref())
            .map(|pr| pr.number),
        diff_error: work.diff.error,
        mergeable: agent.finished_work && agent.git_error.is_none() && !held,
    }
}

/// The word a serializable enum is written as.
mod erased {
    pub(super) trait Word {
        fn word(&self) -> String;
    }

    impl<T: serde::Serialize> Word for T {
        fn word(&self) -> String {
            serde_json::to_value(self)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default()
        }
    }
}

fn review_view(
    services: &Services,
    target: Option<&Target>,
    message: Option<String>,
) -> ReviewView {
    let Some(reviews) = services.reviews.as_ref() else {
        return ReviewView {
            status: "disabled".to_owned(),
            message,
            ..ReviewView::default()
        };
    };
    let Some(review) = target.and_then(|target| reviews.current(target)) else {
        return ReviewView {
            status: if reviews.enabled() {
                "none"
            } else {
                "disabled"
            }
            .to_owned(),
            message,
            ..ReviewView::default()
        };
    };
    ReviewView {
        status: review.status,
        model: Some(review.model),
        findings: review
            .findings
            .into_iter()
            .map(|finding| {
                // The stored finding's types vary: read it through its JSON.
                let text = |value: &Value| match value {
                    Value::String(text) => Some(text.clone()),
                    Value::Null => None,
                    other => Some(other.to_string()),
                };
                let value = json!({
                    "file": finding.file,
                    "line": finding.line,
                    "severity": finding.severity,
                    "summary": finding.summary,
                });
                Finding {
                    file: text(&value["file"]).unwrap_or_default(),
                    line: value["line"].as_u64().and_then(|l| u32::try_from(l).ok()),
                    severity: text(&value["severity"]),
                    summary: text(&value["summary"]).unwrap_or_default(),
                }
            })
            .collect(),
        message: message.or(review.error),
    }
}

async fn review_target(shared: &Arc<Shared>, session: &str) -> Result<Target, DaemonError> {
    Target::of(&agent(shared, session).await?).ok_or_else(|| {
        DaemonError::InvalidParams("this agent has no branch and base to review".to_owned())
    })
}

/// `review.get`.
pub(crate) async fn review_get(
    shared: &Arc<Shared>,
    params: AgentRef,
) -> Result<ReviewView, DaemonError> {
    let target = review_target(shared, &params.session_id).await?;
    let services = services(shared)?;
    blocking(move || review_view(&services, Some(&target), None)).await
}

/// `review.request`.
pub(crate) async fn review_request(
    shared: &Arc<Shared>,
    params: AgentRef,
) -> Result<ReviewView, DaemonError> {
    let target = review_target(shared, &params.session_id).await?;
    let services = services(shared)?;
    let handle = tokio::runtime::Handle::current();
    blocking(move || {
        let Some(reviews) = services.reviews.clone() else {
            return review_view(&services, Some(&target), None);
        };
        // A failed review is asked again; a finished one is kept.
        let retry = reviews
            .current(&target)
            .is_some_and(|review| review.status == "failed");
        // A queued review says so itself: its status is "running".
        let said = match reviews.request(&handle, &target, retry) {
            Requested::Queued => return review_view(&services, Some(&target), None),
            Requested::Exists => "this tip has a review already",
            Requested::Skipped => "the rules skip the review of this change (0 reviewers)",
            Requested::Disabled => "reviews are switched off (review.enabled in config.lua)",
            Requested::NoTip => "the branch has no tip",
        };
        review_view(&services, Some(&target), Some(said.to_owned()))
    })
    .await
}

/// `work.set_risk`.
pub(crate) async fn set_risk(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: RiskParams,
) -> Result<Acted, DaemonError> {
    // A rule may merge by itself what is of low risk.
    let caller = caller_of(shared, peer, None).await.0;
    if let Err(why) = delegation::person_only(&caller, "changes the risk of a work") {
        return Ok(acted(false, why));
    }
    let level = match params.level.as_deref() {
        None => None,
        Some("low") => Some(volee_rules::Risk::Low),
        Some("medium") => Some(volee_rules::Risk::Medium),
        Some("high") => Some(volee_rules::Risk::High),
        Some(other) => {
            return Ok(acted(false, format!("{other:?} is not a risk level")));
        }
    };
    let target = review_target(shared, &params.session_id).await?;
    let Some(assessments) = services(shared)?.assessments else {
        return Ok(acted(false, "the risk of changes is unavailable"));
    };
    blocking(move || match assessments.set_override(&target, level) {
        Some(view) => acted(true, format!("risk: {}", view.level.as_str())),
        None => acted(false, "the branch has no tip"),
    })
    .await
}

/// `work.merge`: only the commit the person read.
pub(crate) async fn merge(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: MergeParams,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, params.by).await;
    let lead = match delegation::acting_lead(&snapshot, &caller, MERGES) {
        Ok(lead) => lead.map(|lead| (lead.session_id.clone(), display_name(lead))),
        Err(why) => return Ok(acted(false, why)),
    };
    if let Some((id, name)) = &lead
        && !delegation::is_under(&snapshot, id, &params.session_id, None)
    {
        return Ok(acted(
            false,
            format!("refused: this agent is not under the lead {name}. {MERGE_KEY}"),
        ));
    }
    let agent = match agent_now(shared, &params.session_id).await {
        Ok(agent) => agent,
        Err(DaemonError::Unavailable(why)) => {
            return Ok(acted(false, format!("Not merged, nothing changed: {why}")));
        }
        Err(error) => return Err(error),
    };
    let actions = actions(shared)?;
    blocking(move || {
        if Target::of(&agent)
            .and_then(|target| target.tip())
            .as_deref()
            != Some(&params.tip)
        {
            return acted(
                false,
                "Not merged, nothing changed: the branch moved since you read it, read it again",
            );
        }
        let base = agent.repo.as_ref().and_then(|repo| repo.base.as_deref());
        if params.base.is_some() && params.base.as_deref() != base {
            return acted(
                false,
                "Not merged, nothing changed: the base changed since you read the work, read it again",
            );
        }
        let by = lead
            .as_ref()
            .map_or(By::Person, |(_, name)| By::Lead(name));
        let done = actions.merge(&agent, by, &params.tip, params.dry_run);
        if lead.is_some() && !done.ok {
            return acted(false, format!("{}. {MERGE_KEY}", done.message));
        }
        acted(done.ok, done.message)
    })
    .await
}

/// What is known of an agent before something that may start it again is sent to it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Known {
    /// It runs, or it ended and nothing says that it goes on elsewhere.
    Enough,
    /// The screen is behind the listing: the next one says it.
    NotYet(String),
    /// It may go on elsewhere, or there is nobody to send to.
    Refused(String),
}

/// Whether volee knows that there would be only one of it (ADR 0063). `seen` is the
/// agent on the screen, which has the doubts; `runs` is what was listed last of its
/// session, `None` when it has no card.
fn known(seen: Option<&volee_proto::ui::UiAgent>, runs: Option<bool>) -> Known {
    let Some(seen) = seen else {
        return if runs.is_some() {
            Known::NotYet(
                "volee does not have this agent on its screen: it just came, or its work goes on \
                 in another session. Look at the screen, and try again"
                    .to_owned(),
            )
        } else {
            Known::Refused("volee has no agent with this session any more".to_owned())
        };
    };
    if let Some(doubt) = volee_proto::mission::doubt_of(seen) {
        return Known::Refused(doubt);
    }
    let name = display_name(seen);
    match runs {
        // The doubt is looked for with the next screen.
        Some(false) | None if seen.alive => Known::NotYet(format!(
            "{name} ended a moment ago, and volee still looks whether it goes on in another \
             session. Try again in a moment"
        )),
        None => Known::Refused(format!(
            "the session of {name} ended, and Claude Code lists it no more: `{} resume {name}` \
             starts it again",
            volee_proto::command_name()
        )),
        Some(_) => Known::Enough,
    }
}

/// How long a screen may be behind the listing. It waits for no git: a tenth of a
/// second, and what a loaded machine adds.
const SCREEN_CATCHES_UP: std::time::Duration = std::time::Duration::from_secs(5);

/// The agent and the screen that knows it, or why nothing is sent to it. A screen that
/// is only behind is waited for: a request is not refused for a tenth of a second.
async fn known_agent(
    shared: &Arc<Shared>,
    session: &str,
) -> Result<Result<(AgentCard, Arc<Snapshot>), String>, DaemonError> {
    let ui = shared.ui.get().ok_or_else(|| {
        DaemonError::Unavailable("volee just started: try again in a moment".to_owned())
    })?;
    let mut screens = ui.snapshots();
    let until = tokio::time::Instant::now() + SCREEN_CATCHES_UP;
    loop {
        // A screen published from here on wakes this up.
        screens.borrow_and_update();
        // The screen may be of an older listing than the agent: `known` compares them.
        let agent = agent_shown(shared, session).await.ok();
        let screen = ui.with_roles();
        let mut agents = screen.iter().flat_map(|now| &now.agents);
        let seen = agents.find(|agent| agent.session_id == session);
        let why = match (
            known(seen, agent.as_ref().map(|agent| agent.alive)),
            agent,
            &screen,
        ) {
            (Known::Enough, Some(agent), Some(screen)) => {
                return Ok(Ok((agent, Arc::clone(screen))));
            }
            (Known::Refused(why), ..) => return Ok(Err(why)),
            (Known::NotYet(why), ..) => why,
            // `known` says enough only of an agent on both.
            (Known::Enough, ..) => "volee does not know this agent".to_owned(),
        };
        let next = tokio::time::timeout_at(until, screens.changed()).await;
        if !matches!(next, Ok(Ok(()))) {
            return Ok(Err(why));
        }
    }
}

/// `work.fix`.
pub(crate) async fn fix(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: FixParams,
) -> Result<Acted, DaemonError> {
    // It is signed as the person's own request: an agent never sends one.
    let caller = caller_of(shared, peer, None).await.0;
    let what = "sends a fix request, which goes out in their name";
    if let Err(why) = delegation::person_only(&caller, what) {
        return Ok(acted(false, why));
    }
    let actions = actions(shared)?;
    let (mut agent, snapshot) = match known_agent(shared, &params.session_id).await? {
        Ok(known) => known,
        Err(why) => return Ok(acted(false, format!("Fix request NOT delivered: {why}"))),
    };
    let handle = tokio::runtime::Handle::current();
    let launches = crate::ui::launch_store(shared).ok();
    blocking(move || {
        if actions.claimed(&agent.session_id) {
            let why = "Fix request NOT delivered: it is being started or released right now";
            return acted(false, why.to_owned());
        }
        let mut taken = crate::places::Taken::default();
        if let Some(launches) = &launches {
            let subject = crate::actions::subject_of(&agent);
            let runs = || actions.runs(&subject);
            match crate::places::take_back(launches, &snapshot, &subject, runs) {
                Ok(place) => taken = place,
                Err(why) => return acted(false, format!("Fix request NOT delivered: {why}")),
            }
        }
        if let Some(folder) = &taken.folder {
            agent.cwd.clone_from(folder);
        }
        let done = actions.ask_fix(&handle, &agent, &params.text);
        if let Some(launches) = launches.filter(|_| !done.ok) {
            taken.give_back(&launches);
        }
        acted(done.ok, done.message)
    })
    .await
}

/// Adds the text of its role to the notice that waits for a session (ADR
/// 0078). Only the person does it, by naming a session: an agent that calls
/// is refused, and nothing is sent, the words go with the session's next hook.
pub(crate) async fn instruct_role(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: volee_proto::notice::InstructParams,
) -> Result<Acted, DaemonError> {
    let (caller, _) = caller_of(shared, peer, None).await;
    if caller != Caller::Person {
        let why = "only the person gives a session the text of its role";
        return Err(DaemonError::InvalidParams(why.to_owned()));
    }
    let path = services(shared)?
        .notices_file
        .ok_or_else(|| DaemonError::Unavailable("this daemon keeps no notices".to_owned()))?;
    let added = crate::notices::instruct(&path, &params.session_id, &params.text, now_ms());
    Ok(match added {
        Ok(()) => Acted {
            ok: true,
            message: "the text of its role goes with its next turn, once".to_owned(),
        },
        Err(why) => Acted {
            ok: false,
            message: why,
        },
    })
}

/// `roles.tell`: the person asks for the notice of a role now. The session
/// is told on its socket (their turn, not volee's); one that does not run is
/// never woken, and the notice keeps waiting.
pub(crate) async fn tell_role(
    shared: &Arc<Shared>,
    params: volee_proto::notice::TellParams,
) -> Result<Acted, DaemonError> {
    let agent = agent(shared, &params.session_id).await?;
    let actions = actions(shared)?;
    let path = services(shared)?
        .notices_file
        .ok_or_else(|| DaemonError::Unavailable("this daemon keeps no notices".to_owned()))?;
    let waiting = crate::notices::read(&path)
        .into_iter()
        .find(|n| {
            n.session_id == params.session_id
                && n.view(now_ms()).state == volee_proto::notice::NoticeState::Waiting
        })
        .ok_or_else(|| DaemonError::NotFound("no notice waits for this session".to_owned()))?;
    let handle = tokio::runtime::Handle::current();
    blocking(move || {
        let done = actions.tell_role(&handle, &agent, &waiting.text);
        if done.ok {
            let _ = crate::notices::delivered_now(&path, &waiting.session_id, "socket");
        }
        actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: "",
            branch: waiting.name.as_deref().unwrap_or(&waiting.session_id),
            tip: "",
            kind: "role",
            ok: done.ok,
            automatic: false,
            message: &if done.ok {
                "role told: delivered (asked for now, on its socket)".to_owned()
            } else {
                format!("role told: not delivered now, {}", done.message)
            },
        });
        acted(done.ok, done.message)
    })
    .await
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

// ---- editors and settings ---------------------------------------------------

/// The person's editors: `config.lua`, else their `rules.lua`, else `nvim`.
/// Never a repository's.
fn editors(shared: &Arc<Shared>) -> Vec<volee_config::EditorEntry> {
    let own = &shared.settings.editors;
    if !own.is_empty() {
        return own.clone();
    }
    let rules = shared
        .services
        .get()
        .and_then(Services::rules)
        .map(|rules| rules.info(None).editors)
        .unwrap_or_default();
    if !rules.is_empty() {
        return rules
            .into_iter()
            .map(|editor| volee_config::EditorEntry {
                name: editor.name,
                place: match editor.kind {
                    volee_rules::EditorKind::Terminal => volee_config::EditorPlace::Pane,
                    volee_rules::EditorKind::External => volee_config::EditorPlace::App,
                },
                open: editor.cmd,
                open_dir: None,
            })
            .collect();
    }
    vec![volee_config::EditorEntry {
        name: "nvim".to_owned(),
        place: volee_config::EditorPlace::Pane,
        open: "nvim +{line} {file}".to_owned(),
        open_dir: Some("nvim {dir}".to_owned()),
    }]
}

fn run_in(place: volee_config::EditorPlace) -> RunIn {
    match place {
        volee_config::EditorPlace::Pane => RunIn::Pane,
        volee_config::EditorPlace::App => RunIn::App,
    }
}

/// `ui.settings`.
pub(crate) async fn settings(shared: &Arc<Shared>) -> Result<Settings, DaemonError> {
    let shared = Arc::clone(shared);
    blocking(move || Settings {
        editors: editors(&shared)
            .into_iter()
            .map(|editor| EditorInfo {
                name: editor.name,
                run_in: run_in(editor.place),
            })
            .collect(),
        diff_set: shared.settings.diff.is_some(),
        diff: shared
            .settings
            .diff
            .clone()
            .unwrap_or_else(|| "delta".to_owned()),
        back: shared.settings.view.back.clone().unwrap_or_default(),
        requests: shared.settings.view.requests.clone().unwrap_or_default(),
        animations: shared.live.on("animations"),
    })
    .await
}

/// The command of `editor` for a file of the worktree `dir`, or for the
/// whole worktree.
#[allow(clippy::single_match_else)] // The two ways to open, side by side.
fn editor_words(
    editor: &volee_config::EditorEntry,
    dir: &Path,
    repo: &str,
    file: Option<&str>,
    line: u32,
) -> Result<Vec<String>, String> {
    let (cmd, path) = match file {
        Some(file) => (
            editor.open.clone(),
            crate::actions::editor::inside(dir, file)?,
        ),
        None => {
            let cmd = editor.open_dir.clone().unwrap_or_else(|| {
                let program = editor.open.split_whitespace().next().unwrap_or_default();
                format!("{program} {{dir}}")
            });
            (cmd, dir.to_path_buf())
        }
    };
    volee_rules::Editor {
        name: editor.name.clone(),
        kind: volee_rules::EditorKind::Terminal,
        cmd,
    }
    .command(&volee_rules::EditorTarget {
        file: path.to_string_lossy().into_owned(),
        line: line.max(1),
        dir: dir.to_string_lossy().into_owned(),
        repo: repo.to_owned(),
    })
    .map_err(|error| error.to_string())
}

/// `editor.command`: the daemon resolves, the client runs.
pub(crate) async fn editor_command(
    shared: &Arc<Shared>,
    params: EditorParams,
) -> Result<EditorRun, DaemonError> {
    let agent = match &params.session_id {
        Some(session) => Some(agent(shared, session).await?),
        None => None,
    };
    let dir = agent
        .as_ref()
        .map(|agent| {
            agent
                .repo
                .as_ref()
                .and_then(|repo| repo.worktree.clone())
                .unwrap_or_else(|| agent.cwd.clone())
        })
        .or_else(|| params.dir.clone())
        .ok_or_else(|| DaemonError::InvalidParams("no worktree to open".to_owned()))?;
    let repo = agent
        .as_ref()
        .and_then(|agent| agent.repo.as_ref())
        .map_or_else(String::new, |repo| repo.name.clone());
    let shared = Arc::clone(shared);
    blocking(move || {
        let mut run = EditorRun {
            argv: Vec::new(),
            cwd: dir.clone(),
            run_in: RunIn::Pane,
            error: None,
        };
        let Some(editor) = editors(&shared)
            .into_iter()
            .find(|editor| editor.name == params.editor)
        else {
            run.error = Some(format!("no editor named {:?}", params.editor));
            return run;
        };
        run.run_in = run_in(editor.place);
        match editor_words(&editor, &dir, &repo, params.file.as_deref(), params.line) {
            Ok(argv) => run.argv = argv,
            Err(why) => run.error = Some(why),
        }
        run
    })
    .await
}

// ---- journal ----------------------------------------------------------------

fn line(entry: JournalEntry) -> JournalLine {
    JournalLine {
        id: entry.id,
        at: entry.at,
        repo: entry.repo,
        branch: entry.branch,
        kind: entry.kind,
        ok: entry.ok,
        automatic: entry.automatic,
        message: entry.message,
    }
}

/// `journal.list`.
pub(crate) async fn journal(
    shared: &Arc<Shared>,
    params: JournalParams,
) -> Result<JournalPage, DaemonError> {
    let actions = actions(shared)?;
    let limit = params.limit.clamp(1, 500);
    blocking(move || {
        // ponytail: the journal is read newest first and cut here; a query by
        // id when it grows past a few hundred entries.
        let entries = actions
            .journal(if params.before.is_some() { 2000 } else { limit })
            .into_iter()
            .filter(|entry| params.before.is_none_or(|before| entry.id < before))
            .take(limit as usize)
            .map(line)
            .collect();
        JournalPage { entries }
    })
    .await
}

// ---- worktrees --------------------------------------------------------------

/// What the worktree list needs besides git.
pub(crate) struct Facts {
    /// The repositories: main checkouts, with the base the person set.
    pub(crate) repos: BTreeMap<PathBuf, Option<String>>,
    /// Live sessions: their directory, their name and their process.
    pub(crate) live: Vec<(PathBuf, String, Option<u32>)>,
    /// Tips volee merged: they say into which base, not that it still has them.
    pub(crate) merged: BTreeSet<String>,
    /// Branches the launches made.
    pub(crate) made: Vec<Made>,
    /// The workers of the open missions.
    pub(crate) missions: Vec<MissionWorker>,
    /// The branches of the missions, and what each started from.
    pub(crate) bases: crate::trees::Bases,
}

pub(crate) async fn facts(shared: &Arc<Shared>) -> Result<Facts, DaemonError> {
    let services = services(shared)?;
    // Somebody may have come since git was read, and a worktree is not free then.
    let view = shown(&services.agents).await;
    let unseen = services.agents.unseen();
    let mut repos = BTreeMap::new();
    let mut live = Vec::new();
    let mut unread = Vec::new();
    for agent in &view.agents {
        if let Some(repo) = &agent.repo {
            repos.entry(repo.root.clone()).or_insert(None);
        } else {
            unread.push(agent.cwd.clone());
        }
    }
    for agent in view.agents.iter().chain(&unseen) {
        if agent.alive {
            let dir = agent
                .repo
                .as_ref()
                .and_then(|repo| repo.worktree.clone())
                // That of its mission is where a coordinator's work is, not
                // where it lives.
                .filter(|worktree| inside_dir(&agent.cwd, worktree))
                .unwrap_or_else(|| agent.cwd.clone());
            live.push((
                dir,
                agent
                    .name
                    .clone()
                    .unwrap_or_else(|| agent.session_id.chars().take(8).collect()),
                agent.pid,
            ));
        }
    }
    for repo in shared.settings.current_repos().into_values() {
        repos.insert(repo.path, repo.base);
    }
    let actions = actions(shared)?;
    let (merged, made, missions, bases) = blocking(move || {
        let merged = actions
            .journal(2000)
            .into_iter()
            .filter(|entry| entry.ok && entry.kind == "merge")
            .map(|entry| entry.tip)
            .collect();
        (
            merged,
            actions.made_branches(),
            actions.mission_workers(),
            actions.bases(),
        )
    })
    .await?;
    // A card has no repository while git is silent, nor has an agent that is gone.
    unread.extend(missions.iter().map(|worker| worker.cwd.clone()));
    let repos = blocking(move || with_unread(repos, &unread)).await?;
    Ok(Facts {
        repos,
        live,
        merged,
        made,
        missions,
        bases,
    })
}

/// `repos`, and those of `folders` git did not name.
fn with_unread(
    mut repos: BTreeMap<PathBuf, Option<String>>,
    folders: &[PathBuf],
) -> BTreeMap<PathBuf, Option<String>> {
    for root in folders.iter().filter_map(|at| volee_git::main_checkout(at)) {
        if !repos.keys().any(|known| same(known, &root)) {
            repos.insert(root, None);
        }
    }
    repos
}

pub(crate) fn same(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Whether `path` is `dir` or inside it.
pub(crate) fn inside_dir(path: &Path, dir: &Path) -> bool {
    path.starts_with(dir)
        || matches!((path.canonicalize(), dir.canonicalize()), (Ok(a), Ok(b)) if a.starts_with(&b))
}

/// What `git` says in `repo`: its exit code and its output. `None` when it did
/// not answer in time (a network mount that is gone), which proves nothing. Only for what
/// reads: it ends with volee where the thread is on its [`volee_git::Leash`].
pub(crate) fn ask_git(repo: &Path, args: &[&str]) -> Option<(Option<i32>, String)> {
    volee_git::ask(repo, args).ok()
}

/// Whether `tip` is already part of `base`: an empty branch, a fast-forward
/// merge or a merged branch all leave the tip in the history of the base, so
/// nothing would be lost (ADR 0006).
pub(crate) fn part_of_base(repo: &Path, base: &str, tip: &str) -> bool {
    ask_git(repo, &["merge-base", "--is-ancestor", tip, base])
        .is_some_and(|(code, _)| code == Some(0))
}

/// Whether merging `tip` into `base` would change nothing although the branch
/// does change something: the merged tree is the tree of `base`. That is what a
/// squash merge or a cherry-pick leaves. A branch with no change of its own
/// (empty commits), a merge that conflicts, or a git older than 2.38 (no
/// `merge-tree --write-tree`), proves nothing.
fn adds_nothing_to(repo: &Path, base: &str, tip: &str) -> bool {
    let changes = ask_git(repo, &["diff", "--quiet", &format!("{base}...{tip}")])
        .is_some_and(|(code, _)| code == Some(1));
    if !changes {
        return false;
    }
    let git = |args: &[&str]| {
        ask_git(repo, args)
            .filter(|(code, _)| *code == Some(0))
            .map(|(_, out)| out)
    };
    match (
        git(&["merge-tree", "--write-tree", base, tip]),
        git(&["rev-parse", &format!("{base}^{{tree}}")]),
    ) {
        (Some(merged), Some(tree)) => merged.lines().next() == Some(tree.as_str()),
        _ => false,
    }
}

/// Whether a merge commit of `base` took `tip` in.
fn merged_by_commit(repo: &Path, base: &str, tip: &str) -> bool {
    let args = [
        "log",
        "--merges",
        "--max-count=500",
        "--format=%P",
        base,
        "--",
    ];
    ask_git(repo, &args).is_some_and(|(code, out)| {
        code == Some(0)
            && out
                .lines()
                .any(|parents| parents.split(' ').skip(1).any(|parent| parent == tip))
    })
}

/// The proof, by a merged pull request, that a commit is in a base.
type MergedProof<'a> = dyn Fn(Option<&str>, &str) -> Result<String, String> + Sync + 'a;

/// Whether the launch of its worker made this worktree, with its branch
/// checked out at `head`: only then does a merged pull request that holds
/// the work count (ADR 0035). `Err` says the doubt; it is empty when volee
/// launched nobody there.
pub(crate) fn worktree_is_ours(
    git: &dyn volee_git::Git,
    row: &WorktreeRow,
    head: Option<&str>,
    facts: &Facts,
) -> Result<(), Option<&'static str>> {
    let made = made_for(facts, &row.repo, &row.path).ok_or(None)?;
    match git.worktree_created_at(&row.path).ok().flatten() {
        None => return Err(Some("nothing says when its worktree was created")),
        Some(at) if !made.within.contains(&at) => {
            return Err(Some("it is not the worktree volee created"));
        }
        Some(_) => {}
    }
    let tip = row
        .branch
        .as_ref()
        .and_then(|branch| git.branch_tip(&row.repo, branch).ok().flatten());
    if tip.is_some() && tip.as_deref() == head {
        Ok(())
    } else {
        Err(Some("its worktree is not at the tip of its branch"))
    }
}

/// The branch the launch of the worker of this worktree made.
pub(crate) fn made_for<'a>(facts: &'a Facts, repo: &Path, path: &Path) -> Option<&'a Made> {
    facts.made.iter().rev().find(|made| {
        inside_dir(&made.cwd, repo)
            && path.ends_with(Path::new(".claude/worktrees").join(&made.worker))
    })
}

/// The open mission of the worker this worktree is for.
pub(crate) fn mission_of(facts: &Facts, repo: &Path, path: &Path) -> Option<String> {
    let mut workers = facts.missions.iter().rev();
    let own = workers.find(|worker| {
        path.ends_with(Path::new(".claude/worktrees").join(&worker.name))
            && inside_dir(&worker.cwd, repo)
    });
    own.map(|worker| worker.mission.clone())
}

/// Whether the branch that has the name today is the one that launch made
/// (ADR 0035), else why nobody can say so.
fn still_ours(git: &dyn volee_git::Git, repo: &Path, made: &Made) -> Result<(), &'static str> {
    match git.branch_created_at(repo, &made.branch).ok().flatten() {
        None => Err("nothing says when it was created"),
        Some(at) if !made.within.contains(&at) => Err("it is not the branch volee created"),
        Some(_) => Ok(()),
    }
}

/// The merged pull requests of a repository, or why they are not known.
pub(crate) type Merged = Result<Vec<MergedPullRequest>, String>;

/// Asks the forge for the merged pull requests of `repo`.
pub(crate) fn merged_pull_requests(forge: Option<&dyn volee_git::Forge>, repo: &Path) -> Merged {
    let forge = forge.ok_or("no gh to look for a merged pull request that holds it")?;
    forge
        .merged(repo)
        .map_err(|error| format!("the merged pull requests could not be read: {error}"))
}

/// The proof that a merged pull request took `tip` in, among the commits it
/// had when the forge merged it, or why there is none. To delete something, only
/// for a branch or a worktree volee created (ADR 0035).
pub(crate) fn held_by_merged(
    repo: &Path,
    base: Option<&str>,
    tip: &str,
    merged: &Merged,
) -> Result<String, String> {
    let base = base.ok_or("its base is only a guess")?;
    let at = format!("refs/remotes/origin/{base}");
    held_by_merged_within(repo, (base, &at), tip, merged, usize::MAX)
}

/// The same proof where the person has to agree, because volee has no record
/// or not that base: in the base, else in the default branch of `origin`,
/// which is where work ends. Replayed commits are not searched.
pub(crate) fn held_anyway(
    repo: &Path,
    base: Option<&str>,
    tip: &str,
    merged: &Merged,
) -> Result<String, String> {
    let held = |base: &str| {
        let at = format!("refs/remotes/origin/{base}");
        held_by_merged_within(repo, (base, &at), tip, merged, 0)
    };
    let said = base.map(held);
    if let Some(Ok(proof)) = said {
        return Ok(proof);
    }
    let default = default_of_origin(repo).filter(|default| base != Some(default));
    match (default, said) {
        (Some(default), _) => held(&default),
        (None, Some(said)) => said,
        (None, None) => Err("its base is only a guess".to_owned()),
    }
}

/// The default branch of `origin`, as git knows it here.
pub(crate) fn default_of_origin(repo: &Path) -> Option<String> {
    let args = ["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"];
    let (_, head) = ask_git(repo, &args).filter(|(code, _)| *code == Some(0))?;
    Some(head.strip_prefix("refs/remotes/origin/")?.to_owned())
}

/// Which of these commits, whole ids, have `tip` in their history, asked at
/// once: there can be a hundred for each worktree. When git does not say, each
/// is asked about alone.
pub(crate) fn that_have(repo: &Path, heads: &[&str], tip: &str) -> HashSet<String> {
    let mut args = vec!["rev-list", "--ancestry-path", "--ignore-missing"];
    args.extend(heads);
    args.extend(["--not", tip]);
    let after = ask_git(repo, &args).filter(|(code, _)| *code == Some(0));
    let after: Option<HashSet<&str>> = after.as_ref().map(|(_, out)| out.lines().collect());
    let has = |head: &&&str| match &after {
        Some(after) => **head == tip || after.contains(**head),
        None => part_of_base(repo, head, tip),
    };
    let have = heads.iter().filter(has);
    have.map(|&head| head.to_owned()).collect()
}

/// [`held_by_merged`], which searches only `replays` pull requests for
/// replayed commits, the newest first, and judges its base by the commit `at`.
pub(crate) fn held_by_merged_within(
    repo: &Path,
    (base, at): (&str, &str),
    tip: &str,
    merged: &Merged,
    replays: usize,
) -> Result<String, String> {
    let pulls = || {
        let pulls = merged.as_ref().map_err(Clone::clone)?.iter();
        Ok::<_, String>(pulls.filter(|pr| pr.state == PrState::Merged))
    };
    let mut how = "held by";
    let heads: Vec<&str> = pulls()?.map(|pr| pr.head.as_str()).collect();
    let have = that_have(repo, &heads, tip);
    let holds = |pr: &&MergedPullRequest| have.contains(&pr.head);
    let mut holding: Vec<&MergedPullRequest> = pulls()?.filter(holds).collect();
    if holding.is_empty()
        && replays > 0
        && let Some(own) = volee_git::Replay::of(repo, at, tip)
    {
        // Its commits may have been cherry-picked there instead.
        how = "its commits are in";
        holding = pulls()?
            .filter(|pr| pr.base == base)
            .take(replays)
            .find(|pr| own.is_in(&pr.head))
            .into_iter()
            .collect();
    }
    let Some(pr) = holding.iter().find(|pr| pr.base == base) else {
        return Err(holding.first().map_or_else(
            || "no merged pull request holds it".to_owned(),
            |pr| {
                format!(
                    "pull request #{} holds it, but went into {}, not {base}",
                    pr.number, pr.base
                )
            },
        ));
    };
    if how == "held by" {
        // Its commits are in the history of the pull request: is its work?
        let doubt = match volee_git::held(repo, at, tip, &pr.head) {
            Some(volee_git::Held::Yes) => None,
            Some(volee_git::Held::TakenBack) => {
                Some("a file they changed was put back, moved or removed there since".to_owned())
            }
            Some(volee_git::Held::ChangedAgain(files)) => Some(changed_again(&files)),
            None => Some("git could not say whether it still has their changes".to_owned()),
        };
        if let Some(doubt) = doubt {
            return Err(format!(
                "pull request #{} had its commits, but {doubt}",
                pr.number
            ));
        }
    }
    if part_of_base(repo, at, &pr.merge_commit) {
        Ok(format!(
            "{how} pull request #{}, merged into {base}",
            pr.number
        ))
    } else {
        Err(format!(
            "pull request #{} holds it, but origin/{base} does not have its merge here yet",
            pr.number
        ))
    }
}

/// Why a work whose files were changed again stays, and what to do about it.
fn changed_again(files: &[String]) -> String {
    let more = match files.len() {
        0 | 1 => String::new(),
        n => format!(" and {} more", n - 1),
    };
    let first = files.first().map_or("a file", String::as_str);
    format!(
        "{first}{more} was changed again there since, and too little of what they wrote is left \
         to say it was not undone: compare them, then set the work aside, which keeps its branch"
    )
}

/// What closing a mission does with the branches of a worktree whose work is
/// delivered: the one checked out at `tip`, and the one its launch made when
/// the agent moved to another.
pub(crate) fn branch_fates(
    git: &dyn volee_git::Git,
    row: &WorktreeRow,
    tip: &str,
    configured: Option<&str>,
    facts: &Facts,
    merged: &MergedProof<'_>,
) -> Vec<BranchFate> {
    let made = made_for(facts, &row.repo, &row.path);
    let fate = |name: &str, tip: &str, judged: Result<String, String>| {
        let goes = judged.is_ok();
        let (Ok(why) | Err(why)) = judged;
        BranchFate {
            name: name.to_owned(),
            tip: tip.to_owned(),
            goes,
            why,
        }
    };
    let mut fates = Vec::new();
    if let Some(name) = &row.branch {
        let judged = match made.filter(|made| &made.branch == name) {
            None if made.is_some() => Err("volee did not create it".to_owned()),
            None => Err("volee has no record that it created it".to_owned()),
            Some(made) => still_ours(git, &row.repo, made)
                .map_err(str::to_owned)
                .and_then(|()| {
                    let proof = row.delivered.clone();
                    proof.ok_or_else(|| "no proof that its work landed".to_owned())
                }),
        };
        fates.push(fate(name, tip, judged));
    }
    if let Some(made) = made.filter(|made| row.branch.as_ref() != Some(&made.branch))
        && let Ok(Some(tip)) = git.branch_tip(&row.repo, &made.branch)
    {
        let judged = still_ours(git, &row.repo, made)
            .map_err(str::to_owned)
            .and_then(|()| {
                let base = git
                    .base_of(
                        &row.repo,
                        Some(&made.branch),
                        facts
                            .bases
                            .base_of(&row.repo, Some(&made.branch))
                            .or(configured),
                    )
                    .ok()
                    .flatten();
                let guessed = base
                    .as_ref()
                    .is_some_and(|base| base.source == volee_git::BaseSource::Guess);
                let base = base.as_ref().map(|base| base.branch.as_str());
                let base = proving(base, guessed, &tip, facts);
                delivery_proof(&row.repo, base, &tip, None).map_or_else(
                    || {
                        merged(base, &tip)
                            .map_err(|why| format!("no proof that its work landed: {why}"))
                    },
                    Ok,
                )
            });
        fates.push(fate(&made.branch, &tip, judged));
    }
    fates
}

/// The names of the live agents that work in `worktree`.
pub(crate) fn agents_in(
    worktree: &volee_git::WorktreeInfo,
    worktrees: &[volee_git::WorktreeInfo],
    facts: &Facts,
) -> Vec<String> {
    facts
        .live
        .iter()
        .filter(|(dir, ..)| {
            inside_dir(dir, &worktree.path)
                // A linked worktree may live inside the main checkout.
                && !worktrees.iter().skip(1).any(|other| {
                    !same(&other.path, &worktree.path)
                        && other.path.starts_with(&worktree.path)
                        && inside_dir(dir, &other.path)
                })
        })
        .map(|(_, name, _)| name.clone())
        .collect()
}

/// What removing the worktree would lose, in words: the rule of every removal,
/// closing a mission too (ADR 0028). Asked right before one.
pub(crate) fn would_lose(path: &Path) -> Option<String> {
    let ignored = volee_git::sensitive::inspect(path, None).lost_words();
    ignored.or_else(|| volee_git::hidden(path))
}

/// The base that can prove something: a known one, or a guessed one volee
/// merged this very `tip` into, on the person's word. The journal only says
/// which base it is, never that the work is still there.
pub(crate) fn proving<'a>(
    base: Option<&'a str>,
    guessed: bool,
    tip: &str,
    facts: &Facts,
) -> Option<&'a str> {
    base.filter(|_| !guessed || facts.merged.contains(tip))
}

/// How the commit `at` of a base has the work of `tip`, when it does.
pub(crate) fn held_at(root: &Path, at: &str, tip: &str) -> Option<&'static str> {
    if part_of_base(root, at, tip) || merged_by_commit(root, at, tip) {
        Some("merged into")
    } else {
        // A squash or a cherry-pick leaves no link to the branch: the base
        // already has what merging it would add.
        adds_nothing_to(root, at, tip).then_some("its changes are already in")
    }
}

/// Whether the local `branch` has the commit `tip`. What `origin` had of it at
/// the last fetch is no proof: it may be gone from there.
pub(crate) fn has_commit(root: &Path, branch: &str, tip: &str) -> bool {
    part_of_base(root, &format!("refs/heads/{branch}"), tip)
}

/// Why the work at `tip` counts as delivered, when it does.
pub(crate) fn delivery_proof(
    root: &Path,
    base: Option<&str>,
    tip: &str,
    pull_request: Option<&PullRequest>,
) -> Option<String> {
    let into = pull_request
        .filter(|pr| pr.state == PrState::Merged && base.is_some() && pr.base.as_deref() == base);
    if let Some(pr) = into {
        Some(format!("pull request #{} is merged", pr.number))
    } else {
        // The local base can be behind: work merged on the forge is in the
        // remote's copy first.
        let bases: Vec<(String, String)> = base.map_or_else(Vec::new, |base| {
            [
                (format!("refs/heads/{base}"), base.to_owned()),
                (
                    format!("refs/remotes/origin/{base}"),
                    format!("origin/{base}"),
                ),
            ]
            .into()
        });
        let holding = |holds: &dyn Fn(&str) -> bool| {
            bases
                .iter()
                .find(|(reference, _)| holds(reference))
                .map(|(_, name)| name)
        };
        holding(&|base| part_of_base(root, base, tip) || merged_by_commit(root, base, tip))
            .map(|base| format!("merged into {base}"))
            // A squash or a cherry-pick leaves no link to the branch: the base
            // already has what merging it would add.
            .or_else(|| {
                holding(&|base| adds_nothing_to(root, base, tip))
                    .map(|base| format!("its changes are already in {base}"))
            })
    }
}

const MERGES: &str = "merges finished work, and a lead only what is under it";
const TIDIES: &str = "removes a worktree, and a lead only those of the agents under it";
/// How the person does what a lead was refused.
const MERGE_KEY: &str = "The person can look and merge it from their interface: select the \
                         agent, `space g m`, then `y`";
const TIDY_KEY: &str = "The person sees it in their Worktrees view, where `c` then `y` removes \
                        what is safe to remove";

/// Whether an agent under the lead `lead` works or worked in this worktree:
/// one listed there, or the worker volee made it for.
async fn worked_under(
    shared: &Arc<Shared>,
    snapshot: &Snapshot,
    lead: &str,
    asked: &TidyWorktree,
) -> Result<bool, DaemonError> {
    if snapshot.agents.iter().any(|agent| {
        // Where a last command was gives no right on a worktree.
        !agent.place_guessed
            && inside_dir(agent.folder(), &asked.path)
            && delegation::is_under(snapshot, lead, &agent.session_id, None)
    }) {
        return Ok(true);
    }
    let facts = facts(shared).await?;
    Ok(
        made_for(&facts, &asked.repo, &asked.path).is_some_and(|made| {
            delegation::is_under(snapshot, lead, &made.session, made.asked_by.as_deref())
        }),
    )
}

/// Whether the caller may remove this worktree because `mission` is closed, or
/// its worker released: by the rule of each (ADRs 0028 and 0050), and only a
/// worktree of that mission. The inner error is the refusal.
async fn may_tidy_after(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    asked: &TidyWorktree,
    mission: &str,
) -> Result<Result<(), String>, DaemonError> {
    if asked.not_noted {
        return Ok(Err(
            "refused: closing a mission removes only what is proven to have landed. The person \
             agrees to the rest worktree by worktree"
                .to_owned(),
        ));
    }
    let about = About::Folder(asked.repo.clone());
    let (caller, snapshot) = caller_now(shared, peer, asked.by.clone(), &about).await?;
    let store = crate::ui::launch_store(shared)?;
    let launches = blocking(move || store.open()).await?;
    let launches = launches.map_err(DaemonError::Unavailable)?;
    let released = launches.iter().rev().find(|record| {
        let seat = record.seat.as_ref().filter(|seat| seat.own);
        record.mission.as_deref() == Some(mission)
            && record.done_at.is_some()
            && seat.is_some_and(|seat| same(&seat.folder, &asked.path))
    });
    let closes = delegation::may_close(&snapshot, &caller, mission);
    let allowed = match released {
        Some(record) => closes.or_else(|_| {
            let of = crate::missions::record_of(&launches, mission);
            crate::release::may(&snapshot, &caller, record, of, false)
        }),
        None => closes,
    };
    if let Err(why) = allowed {
        return Ok(Err(why));
    }
    let its = mission_of(&facts(shared).await?, &asked.repo, &asked.path);
    let works_there = |agent: &&volee_proto::ui::UiAgent| {
        !agent.place_guessed && inside_dir(agent.folder(), &asked.path)
    };
    if its.as_deref() == Some(mission)
        || released.is_some()
        || volee_proto::mission::parts(&snapshot, mission)
            .iter()
            .any(works_there)
    {
        return Ok(Ok(()));
    }
    Ok(Err(format!(
        "refused: nothing says that this worktree is of the mission {mission}. {TIDY_KEY}"
    )))
}

/// `worktrees.tidy`: judged again from git right before it is removed, never
/// forced. Its branches stay, unless `delete_branches` asks for those volee
/// created and whose content is proven in the base (ADR 0035).
#[allow(clippy::too_many_lines)] // One story, told in order.
pub(crate) async fn tidy(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: TidyWorktree,
) -> Result<Tidied, DaemonError> {
    let acted = |ok: bool, message: &str| Tidied {
        ok,
        message: message.to_owned(),
        branches: Vec::new(),
    };
    let lead = if let Some(mission) = &params.closing {
        if let Err(why) = may_tidy_after(shared, peer, &params, mission).await? {
            return Ok(acted(false, &why));
        }
        None
    } else {
        let about = About::Folder(params.repo.clone());
        let (caller, snapshot) = caller_now(shared, peer, params.by.clone(), &about).await?;
        let lead = match delegation::acting_lead(&snapshot, &caller, TIDIES) {
            Ok(lead) => lead.map(|lead| (lead.session_id.clone(), display_name(lead))),
            Err(why) => return Ok(acted(false, &why)),
        };
        if let Some((id, name)) = &lead {
            if params.lose_ignored || params.not_noted || params.delete_branches {
                return Ok(acted(
                    false,
                    "refused: only the person agrees to lose files git ignores, or that a \
                     worktree volee did not note goes, and a branch goes only when its mission \
                     is closed",
                ));
            }
            if !worked_under(shared, &snapshot, id, &params).await? {
                return Ok(acted(
                    false,
                    &format!(
                        "refused: no agent under the lead {name} worked in this worktree. \
                         {TIDY_KEY}"
                    ),
                ));
            }
        }
        lead.map(|(_, name)| name)
    };
    // The person's way, for what a lead may not do.
    let kept = |why: &dyn std::fmt::Display| {
        let key = if lead.is_some() {
            format!(". {TIDY_KEY}")
        } else {
            String::new()
        };
        acted(false, &format!("Kept: {why}{key}"))
    };
    let list = crate::worktrees::read(shared, Some(params.clone())).await?;
    let Some(row) = list
        .rows
        .into_iter()
        .find(|row| same(&row.path, &params.path) && same(&row.repo, &params.repo))
    else {
        if !list.silent.is_empty() {
            let repo = params.repo.display();
            return Ok(kept(&format!("{repo} does not answer (git), try again")));
        }
        return Ok(acted(false, "this worktree is gone"));
    };
    let agreed =
        (params.lose_ignored && row.holds_ignored) || (params.not_noted && row.if_agreed.is_some());
    if let Some(why) = row.kept_because.as_ref().filter(|_| !agreed) {
        return Ok(kept(why));
    }
    let actions = actions(shared)?;
    let git = crate::support::git(shared)?;
    let (programs, dry_run) = (shared.programs, params.dry_run);
    let path = row.path.clone();
    let landed = row.delivered.is_some();
    let by = lead
        .as_ref()
        .map_or_else(String::new, |name| format!("removed by agent {name}: "));
    let harness = crate::missions::harness(shared);
    let store = crate::ui::launch_store(shared).ok();
    let snapshot = shared.ui.get().and_then(|ui| ui.with_roles());
    let key = lead.map_or_else(String::new, |_| format!(". {TIDY_KEY}"));
    let tidied = blocking(move || {
        let landed = row.delivered.as_ref().or(row.if_agreed.as_ref());
        let landed = landed.map(String::as_str).unwrap_or_default();
        // Reading every repository took a moment: a file may have come since.
        // Agreeing to lose what git ignores says nothing of the rest.
        let would_go = if params.lose_ignored {
            // Nor of what volee could not read.
            let there = volee_git::sensitive::inspect(&row.path, None);
            there.unknown().or_else(|| volee_git::hidden(&row.path))
        } else {
            would_lose(&row.path)
        };
        if let Some(why) = would_go {
            return acted(false, &format!("Kept: {why}{key}"));
        }
        // An agent started again since the list was read, for the same reason.
        let _going = if let (Some(store), Some(snapshot)) = (&store, &snapshot)
            && !params.dry_run
        {
            let all = crate::missions::Launches {
                store,
                snapshot,
                preparations: &[],
            };
            // One stopped for a moment comes back there, and none starts there from here
            // to the end.
            let agents = crate::missions::agents_of(&all, &row.path);
            let going = match actions.go_with_their_folder(&agents) {
                Ok(going) => going,
                Err(why) => return acted(false, &format!("Kept: {why}{key}")),
            };
            let there = match crate::missions::Alive::read(harness.as_deref()) {
                Ok(alive) => crate::missions::lives_in(&all, &row.path, &alive)
                    .map(|name| format!("{name} is in it")),
                Err(why) => Some(why),
            };
            if let Some(why) = there {
                return acted(false, &format!("Kept: {why}{key}"));
            }
            going
        } else {
            Vec::new()
        };
        // Whoever asks: the interface, a command or another client.
        if let Some(why) = volee_mux::programs::why_occupied(&row.path, programs) {
            return acted(false, &format!("Kept: {why}{key}"));
        }
        if params.dry_run {
            let branch = row.branch.as_ref().map_or("", |_| "; its branch is kept");
            return acted(
                true,
                &format!(
                    "Would remove the worktree {} ({landed}){branch}",
                    row.path.display()
                ),
            );
        }
        // Nothing names the commit of a worktree on no branch but the worktree.
        let at = match (&row.branch, volee_git::GitCli::new().head(&row.path)) {
            (Some(_), _) => None,
            (None, Ok(Some(at))) => Some(at),
            (None, _) => return acted(false, &format!("Kept: its commit could not be read{key}")),
        };
        unlock(&row, programs);
        if let Err(error) = git.remove_worktree(&row.repo, &row.path) {
            return acted(false, &format!("Kept: {error}{key}"));
        }
        let branch = row.branch.clone().unwrap_or_default();
        let mut message = format!(
            "{by}Removed the worktree {} ({})",
            row.path.display(),
            landed
        );
        if !params.delete_branches && !branch.is_empty() {
            let _ = write!(message, "; the branch {branch} is kept");
        }
        if let Some(at) = &at {
            let _ = write!(message, "; it was at the commit {at}");
        }
        actions.note(&NewJournalEntry {
            at: now(),
            repo: &row.repo.to_string_lossy(),
            branch: &branch,
            tip: at.as_deref().unwrap_or_default(),
            kind: "tidy",
            ok: true,
            automatic: !by.is_empty(),
            message: &message,
        });
        let branches = if params.delete_branches {
            row.branches
                .into_iter()
                .map(|fate| delete_branch(git.as_ref(), &actions, &row.repo, fate))
                .collect()
        } else {
            Vec::new()
        };
        Tidied {
            branches,
            ..acted(true, &message)
        }
    })
    .await?;
    if tidied.ok && !dry_run {
        shared.worktrees.forget(&path);
        if landed {
            crate::trees::tidied(shared, path).await?;
        }
    }
    Ok(tidied)
}

/// Takes off the lock Claude Code left on a worktree when its process is gone;
/// any other lock stays, and git then refuses.
pub(crate) fn unlock(row: &WorktreeRow, programs: volee_mux::programs::ReadMachine) {
    let git = volee_git::GitCli::new();
    let reason = volee_git::Git::worktrees(&git, &row.repo)
        .unwrap_or_default()
        .into_iter()
        .find(|worktree| same(&worktree.path, &row.path))
        .and_then(|worktree| worktree.locked);
    let left = reason
        .as_deref()
        .and_then(crate::worktrees::locked_by_claude)
        .is_some_and(|pid| volee_mux::programs::Occupants::new(programs).gone(pid));
    if left && let Err(error) = git.unlock_worktree(&row.repo, &row.path) {
        tracing::warn!(%error, "cannot unlock a worktree Claude Code left");
    }
}

/// A branch git did not delete, whether it refused or did not answer.
fn stays(fate: BranchFate, error: volee_git::GitError) -> BranchFate {
    let why = match error {
        volee_git::GitError::BranchKept { reason, .. } => reason,
        error => error.to_string(),
    };
    BranchFate {
        goes: false,
        why,
        ..fate
    }
}

/// Deletes a branch whose fate says so, at the commit it was judged at, and
/// writes in the journal how to bring it back. What git refuses stays.
fn delete_branch(
    git: &dyn volee_git::Git,
    actions: &Actions,
    repo: &Path,
    fate: BranchFate,
) -> BranchFate {
    if !fate.goes {
        return fate;
    }
    if let Err(error) = git.delete_branch(repo, &fate.name, &fate.tip) {
        return stays(fate, error);
    }
    actions.note(&NewJournalEntry {
        at: now(),
        repo: &repo.to_string_lossy(),
        branch: &fate.name,
        tip: &fate.tip,
        kind: "branch",
        ok: true,
        automatic: false,
        message: &format!(
            "Deleted the local branch {0} ({1}). To bring it back: git branch {0} {2}",
            fate.name, fate.why, fate.tip
        ),
    });
    fate
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod delivery_tests {
    use super::*;
    use crate::worktrees::worktree_rows;

    /// git went silent once the agents of a mission were stopped.
    #[test]
    fn a_branch_git_did_not_answer_for_stays_and_says_why() {
        let fate = BranchFate {
            name: "worktree-api".to_owned(),
            goes: true,
            ..BranchFate::default()
        };
        let silent = volee_git::GitError::TimedOut {
            command: "git worktree list".to_owned(),
            timeout: std::time::Duration::from_secs(30),
        };
        let left = stays(fate, silent);
        assert!(!left.goes);
        assert_eq!(left.name, "worktree-api");
        assert!(left.why.contains("did not finish"), "{}", left.why);
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        git(dir.path(), &["init", "-q", "-b", "main"]);
        git(dir.path(), &["commit", "-q", "--allow-empty", "-m", "root"]);
        dir
    }

    fn facts() -> Facts {
        Facts {
            repos: BTreeMap::default(),
            live: Vec::default(),
            merged: BTreeSet::default(),
            made: Vec::default(),
            missions: Vec::new(),
            bases: crate::trees::Bases::default(),
        }
    }

    /// By what was launched, not by where its agent is now: a worker in another
    /// repository than its coordinator, with a branch of its own or not.
    #[test]
    fn the_worktree_of_a_worker_is_of_its_mission_in_every_repository() {
        use volee_proto::records::LaunchRecord;
        use volee_proto::ui::Place;
        let launch = |kind, name: &str, cwd: &str, mission: Option<&str>| LaunchRecord {
            kind,
            name: name.to_owned(),
            cwd: cwd.into(),
            mission: mission.map(str::to_owned),
            ..LaunchRecord::default()
        };
        let mut coordinator = launch(Place::Mission, "refunds", "/w", Some("refunds"));
        coordinator.trees = Some(vec![volee_proto::records::MissionTree {
            repo: "/w/api".into(),
            ..Default::default()
        }]);
        let mut left = launch(Place::Worker, "old", "/w/api", Some("refunds"));
        left.left_by = Some("refunds".to_owned());
        let mut facts = facts();
        facts.missions = MissionWorker::all(vec![
            coordinator,
            launch(Place::Worker, "api-one", "/w/api", Some("refunds")),
            launch(Place::Worker, "web-one", "/w/web/src", Some("refunds")),
            launch(Place::Worker, "alone", "/w/web", None),
            left,
        ]);
        let of = |repo: &str, name: &str| {
            let repo = Path::new(repo);
            mission_of(&facts, repo, &repo.join(".claude/worktrees").join(name))
        };
        for (repo, name) in [
            ("/w/api", "refunds"),
            ("/w/api", "api-one"),
            ("/w/web", "web-one"),
        ] {
            assert_eq!(of(repo, name).as_deref(), Some("refunds"), "{name}");
        }
        for (repo, name) in [
            ("/w/web", "alone"),
            ("/w/api", "old"),
            ("/w/web", "api-one"),
        ] {
            assert_eq!(of(repo, name), None, "{name}");
        }
    }

    #[test]
    fn an_empty_branch_is_part_of_its_base() {
        let dir = repo();
        git(dir.path(), &["branch", "work"]);
        let tip = git(dir.path(), &["rev-parse", "work"]);
        let proof = delivery_proof(dir.path(), Some("main"), &tip, None);
        assert_eq!(proof.as_deref(), Some("merged into main"));
    }

    #[test]
    fn a_fast_forward_merge_counts() {
        let dir = repo();
        git(dir.path(), &["switch", "-q", "-c", "work"]);
        git(dir.path(), &["commit", "-q", "--allow-empty", "-m", "work"]);
        let tip = git(dir.path(), &["rev-parse", "work"]);
        git(dir.path(), &["switch", "-q", "main"]);
        git(dir.path(), &["merge", "-q", "--ff-only", "work"]);
        let proof = delivery_proof(dir.path(), Some("main"), &tip, None);
        assert!(proof.is_some());
    }

    #[test]
    fn a_squash_merged_branch_counts_and_a_branch_with_more_does_not() {
        let dir = repo();
        git(dir.path(), &["switch", "-q", "-c", "work"]);
        std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        git(dir.path(), &["add", "a.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "one"]);
        std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
        git(dir.path(), &["commit", "-q", "-am", "two"]);
        let tip = git(dir.path(), &["rev-parse", "work"]);
        git(dir.path(), &["switch", "-q", "main"]);
        // Not merged yet.
        assert!(delivery_proof(dir.path(), Some("main"), &tip, None).is_none());
        git(dir.path(), &["merge", "--squash", "work"]);
        git(dir.path(), &["commit", "-q", "-m", "work, squashed"]);
        // The squash has no link to the branch, only the same changes.
        let proof = delivery_proof(dir.path(), Some("main"), &tip, None);
        assert_eq!(proof.as_deref(), Some("its changes are already in main"));
        // The branch then gets one more commit: that one is not in main.
        git(dir.path(), &["switch", "-q", "work"]);
        std::fs::write(dir.path().join("b.txt"), "more\n").unwrap();
        git(dir.path(), &["add", "b.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "more"]);
        let tip = git(dir.path(), &["rev-parse", "work"]);
        git(dir.path(), &["switch", "-q", "main"]);
        assert!(delivery_proof(dir.path(), Some("main"), &tip, None).is_none());
    }

    /// A forge that knows these merged pull requests, or fails.
    struct Merges(Option<Vec<MergedPullRequest>>);

    impl volee_git::Forge for Merges {
        fn status(&self) -> volee_git::ForgeStatus {
            unreachable!("not asked")
        }
        fn pull_request(
            &self,
            _: &Path,
            _: &volee_git::BranchHead<'_>,
        ) -> Result<Option<PullRequest>, volee_git::GitError> {
            Ok(None)
        }
        fn merged(&self, _: &Path) -> Result<Vec<MergedPullRequest>, volee_git::GitError> {
            self.0.clone().ok_or(volee_git::GitError::Failed {
                command: "gh pr list".to_owned(),
                code: Some(1),
                stderr: "boom".to_owned(),
            })
        }
        fn merge(
            &self,
            _: &Path,
            _: &PullRequest,
            _: Option<volee_git::MergeMethod>,
        ) -> Result<volee_git::MergeMethod, volee_git::GitError> {
            unreachable!("nothing merges here")
        }
    }

    /// A worker's branch went into an integration branch, which changed the
    /// same lines again and was squashed on the forge: git alone sees nothing.
    /// A worker's commits were cherry-picked onto a release branch, which was
    /// squashed on the forge: seen on volee 0.20.1.
    #[test]
    fn commits_replayed_in_a_merged_pull_request_prove_it_and_any_difference_does_not() {
        let dir = repo();
        let root = dir.path().canonicalize().unwrap();
        let commit = |file: &str, text: &str| {
            std::fs::write(root.join(file), text).unwrap();
            git(&root, &["add", "."]);
            git(&root, &["commit", "-q", "-m", file]);
            git(&root, &["rev-parse", "HEAD"])
        };
        commit("code.py", "if a:\n    b()\n");
        git(&root, &["switch", "-q", "-c", "work"]);
        commit("one", "one\n");
        let tip = commit("code.py", "if a:\n    b()\n    c()\n");
        git(&root, &["switch", "-q", "-c", "release", "main"]);
        commit("version", "2\n");
        git(&root, &["cherry-pick", "work~1", "work"]);
        let head = commit("notes", "said\n");
        git(&root, &["switch", "-q", "main"]);
        commit("other", "x\n");
        git(&root, &["merge", "-q", "--squash", "release"]);
        let landed = commit("changelog", "2\n");
        git(&root, &["update-ref", "refs/remotes/origin/main", "main"]);
        let judged = |tip: &str, head: &str| {
            let pull = MergedPullRequest {
                number: 13,
                state: PrState::Merged,
                head: head.to_owned(),
                base: "main".to_owned(),
                merge_commit: landed.clone(),
            };
            held_by_merged(&root, Some("main"), tip, &Ok(vec![pull]))
        };
        assert_eq!(
            judged(&tip, &head).unwrap(),
            "its commits are in pull request #13, merged into main"
        );
        // A search that stops before it proves nothing.
        let within = |replays| {
            let pull = MergedPullRequest {
                number: 13,
                state: PrState::Merged,
                head: head.clone(),
                base: "main".to_owned(),
                merge_commit: landed.clone(),
            };
            held_by_merged_within(&root, ("main", &landed), &tip, &Ok(vec![pull]), replays).is_ok()
        };
        assert!(within(1));
        assert!(!within(0));
        // Without the pull request's own commit here, nothing can be compared.
        assert!(judged(&tip, &"a".repeat(40)).is_err());
        // One of them is not there.
        assert!(judged(&tip, "release~2").is_err());
        // The same change but for the indentation, which git's own patch id
        // (`git cherry`) takes for the same.
        git(&root, &["switch", "-q", "-c", "indented", "work~1"]);
        let indented = commit("code.py", "if a:\n    b()\nc()\n");
        assert!(git(&root, &["cherry", "release", "indented"]).starts_with('-'));
        assert!(judged(&indented, &head).is_err());
        // A commit more, an empty one, a merge: each may say something the
        // pull request does not.
        git(&root, &["switch", "-q", "-c", "more", "work"]);
        let more = commit("two", "two\n");
        assert!(judged(&more, &head).is_err());
        git(&root, &["switch", "-q", "-c", "empty", "work"]);
        git(
            &root,
            &["commit", "-q", "--allow-empty", "-m", "a decision"],
        );
        assert!(judged("empty", &head).is_err());
        git(&root, &["switch", "-q", "-c", "merged", "work"]);
        git(&root, &["merge", "-q", "--no-ff", "-m", "merge", "main~1"]);
        assert!(judged("merged", &head).is_err());
    }

    #[test]
    fn the_commits_that_have_another_are_told_at_once_as_one_by_one() {
        let dir = repo();
        let root = dir.path().canonicalize().unwrap();
        let commit = |message: &str| {
            git(&root, &["commit", "-q", "--allow-empty", "-m", message]);
            git(&root, &["rev-parse", "HEAD"])
        };
        let before = git(&root, &["rev-parse", "HEAD"]);
        git(&root, &["switch", "-q", "-c", "work"]);
        let tip = commit("work");
        let after = commit("more");
        git(&root, &["switch", "-q", "-c", "other", "main"]);
        let other = commit("other");
        git(&root, &["merge", "-q", "--no-ff", "-m", "merge", "work"]);
        let merged = git(&root, &["rev-parse", "HEAD"]);
        let missing = "a".repeat(40);
        let heads = [&before, &tip, &after, &other, &merged, &missing].map(String::as_str);
        let have = that_have(&root, &heads, &tip);
        assert_eq!(
            have,
            HashSet::from([&tip, &after, &merged].map(Clone::clone))
        );
        for head in heads {
            assert_eq!(have.contains(head), part_of_base(&root, head, &tip));
        }
        // Git refuses a name that is no commit: each is asked about alone.
        let odd = ["no-such-commit", &merged];
        assert_eq!(
            that_have(&root, &odd, &tip),
            HashSet::from([merged.clone()])
        );
    }

    /// A branch of two commits, replayed on `release`, on which `then` goes
    /// on. What a merged pull request of it proves.
    fn replayed(own: [&str; 2], picked: &[&str], then: impl Fn(&Path)) -> Result<String, String> {
        let dir = repo();
        let root = dir.path().canonicalize().unwrap();
        let commit = |text: &str| {
            std::fs::write(root.join("code"), text).unwrap();
            git(&root, &["add", "."]);
            git(&root, &["commit", "-q", "-m", "a commit"]);
        };
        commit(&"a\nb\nc\nd\ne\nf\ng\nh\n".repeat(3));
        git(&root, &["switch", "-q", "-c", "work"]);
        for text in own {
            commit(text);
        }
        git(&root, &["switch", "-q", "-c", "release", "main"]);
        // Else a commit picked there is the very same one.
        git(&root, &["commit", "-q", "--allow-empty", "-m", "ahead"]);
        for one in picked {
            git(&root, &["cherry-pick", one]);
        }
        then(&root);
        git(&root, &["switch", "-q", "main"]);
        git(&root, &["merge", "-q", "--squash", "release"]);
        git(&root, &["commit", "-q", "--allow-empty", "-m", "landed"]);
        git(&root, &["update-ref", "refs/remotes/origin/main", "main"]);
        let pull = MergedPullRequest {
            number: 13,
            state: PrState::Merged,
            head: git(&root, &["rev-parse", "release"]),
            base: "main".to_owned(),
            merge_commit: git(&root, &["rev-parse", "main"]),
        };
        let tip = git(&root, &["rev-parse", "work"]);
        held_by_merged(&root, Some("main"), &tip, &Ok(vec![pull]))
    }

    #[test]
    fn two_like_commits_need_two_and_what_was_taken_back_is_not_there() {
        // The same line, added to the first then to the second like block.
        let block = "a\nb\nc\nd\ne\nf\ng\nh\n";
        let more = "a\nb\nc\nd\nNEW\ne\nf\ng\nh\n";
        let one = format!("{more}{block}{block}");
        let two = format!("{more}{more}{block}");
        let own = [one.as_str(), two.as_str()];
        let nothing = |_: &Path| {};
        assert!(replayed(own, &["work~1", "work"], nothing).is_ok());
        assert!(replayed(own, &["work~1"], nothing).is_err());
        assert!(
            replayed(own, &["work~1"], |root| {
                // Replayed twice at one place, never at the other.
                git(root, &["revert", "--no-edit", "HEAD"]);
                git(root, &["cherry-pick", "work~1"]);
            })
            .is_err()
        );
        // Taken back: whole, then in part with something else.
        assert!(
            replayed(own, &["work~1", "work"], |root| {
                git(root, &["revert", "--no-edit", "HEAD"]);
            })
            .is_err()
        );
        assert!(
            replayed(own, &["work~1", "work"], |root| {
                std::fs::write(root.join("code"), &one).unwrap();
                std::fs::write(root.join("version"), "2\n").unwrap();
                git(root, &["add", "."]);
                git(root, &["commit", "-q", "-m", "release"]);
            })
            .is_err()
        );
    }

    #[test]
    fn a_pull_request_that_took_the_work_back_does_not_hold_it() {
        let own = ["line one\n", "line one\nline two\n"];
        let merge = |root: &Path| {
            git(root, &["merge", "-q", "--no-ff", "-m", "merge", "work"]);
        };
        let judged = |then: &dyn Fn(&Path)| replayed(own, &[], then);
        assert_eq!(
            judged(&merge).unwrap(),
            "held by pull request #13, merged into main"
        );
        // Changed again there, at the same place: the work was taken further,
        // or undone first. What is left of its lines tells.
        let changed = |text: &'static str| {
            judged(&move |root| {
                merge(root);
                std::fs::write(root.join("code"), text).unwrap();
                git(root, &["commit", "-q", "-a", "-m", "better"]);
            })
        };
        changed("line one\nline two\nline three\n").unwrap();
        let why = changed("line one\nanother\n").unwrap_err();
        assert!(
            why.contains("but code was changed again there since"),
            "{why}"
        );
        assert!(why.contains("set the work aside"), "{why}");
        // Taken back whole.
        let why = judged(&|root| {
            merge(root);
            git(root, &["revert", "--no-edit", "-m", "1", "HEAD"]);
        })
        .unwrap_err();
        assert!(why.contains("was put back, moved"), "{why}");
        // One file of two.
        judged(&|root| {
            git(root, &["switch", "-q", "work"]);
            std::fs::write(root.join("two"), "2\n").unwrap();
            git(root, &["add", "."]);
            git(root, &["commit", "-q", "-m", "two"]);
            git(root, &["switch", "-q", "release"]);
            merge(root);
            git(root, &["rm", "-q", "two"]);
            git(root, &["commit", "-q", "-m", "not yet"]);
        })
        .unwrap_err();
    }

    #[test]
    #[allow(clippy::too_many_lines)] // One history, then one doubt at a time.
    fn a_branch_a_merged_pull_request_held_goes_and_any_doubt_keeps_it() {
        let dir = repo();
        let root = dir.path().canonicalize().unwrap();
        let commit = |at: &Path, text: &str| {
            std::fs::write(at.join("a.txt"), text).unwrap();
            git(at, &["add", "a.txt"]);
            git(at, &["commit", "-q", "-m", text]);
            git(at, &["rev-parse", "HEAD"])
        };
        let tree = root.join(".claude/worktrees/api");
        let path = tree.to_str().unwrap();
        git(
            &root,
            &["worktree", "add", "-q", "-b", "worktree-api", path, "main"],
        );
        let tip = commit(&tree, "line one\n");
        git(&root, &["switch", "-q", "-c", "release", "worktree-api"]);
        let head = commit(&root, "line one\nline two\n");
        git(&root, &["switch", "-q", "main"]);
        let landed = commit(&root, "line one\nline two\n");
        git(&root, &["update-ref", "refs/remotes/origin/main", "main"]);

        let mut facts = facts();
        facts.repos.insert(root.clone(), Some("main".to_owned()));
        facts.made.push(Made {
            cwd: root.clone(),
            worker: "api".to_owned(),
            session: "s-api".to_owned(),
            asked_by: None,
            branch: "worktree-api".to_owned(),
            within: 0..=i64::MAX,
        });
        let pull = MergedPullRequest {
            number: 12,
            state: PrState::Merged,
            head,
            base: "main".to_owned(),
            merge_commit: landed,
        };
        let cli = volee_git::GitCli::new();
        let row = |forge: Option<&dyn volee_git::Forge>, facts: &Facts| {
            let list = worktree_rows(&cli, forge, facts, None);
            list.rows.into_iter().find(|row| !row.main).unwrap()
        };
        let with = |pull: &MergedPullRequest| row(Some(&Merges(Some(vec![pull.clone()]))), &facts);

        let gone = with(&pull);
        assert_eq!(gone.kept_because, None);
        let fate = &gone.branches[0];
        assert!(fate.goes);
        assert_eq!(fate.tip, tip);
        assert_eq!(fate.why, "held by pull request #12, merged into main");

        let kept = |row: WorktreeRow, why: &str| {
            assert!(row.branches.is_empty(), "{row:?}");
            assert_eq!(
                row.kept_because.unwrap(),
                format!("no proof that its work landed: {why}")
            );
        };
        // Closed without a merge, whatever else it says.
        let mut other = pull.clone();
        other.state = PrState::Closed;
        kept(with(&other), "no merged pull request holds it");
        // Stacked on it, the pull request wrote its only line again.
        git(&root, &["switch", "-q", "-c", "rewritten", "worktree-api"]);
        let mut other = pull.clone();
        other.head = commit(&root, "another line\n");
        git(&root, &["switch", "-q", "main"]);
        let written_over = with(&other);
        assert!(written_over.branches.is_empty(), "{written_over:?}");
        let why = written_over.kept_because.unwrap();
        assert!(why.contains("a.txt was changed again there since"), "{why}");
        // Merged into another base.
        let mut other = pull.clone();
        other.base = "next".to_owned();
        kept(
            with(&other),
            "pull request #12 holds it, but went into next, not main",
        );
        // Its merge is not in origin's copy of the base.
        let mut other = pull.clone();
        other.merge_commit.clone_from(&pull.head);
        kept(
            with(&other),
            "pull request #12 holds it, but origin/main does not have its merge here yet",
        );
        // No gh, or one that fails.
        kept(
            row(None, &facts),
            "no gh to look for a merged pull request that holds it",
        );
        let failed = row(Some(&Merges(None)), &facts);
        assert!(failed.kept_because.unwrap().contains("could not be read"));
        // The agent moved to a branch of its own: the worktree goes, that
        // branch stays, and the one its launch made is judged alone.
        let window = |within| Facts {
            repos: facts.repos.clone(),
            made: vec![Made {
                cwd: root.clone(),
                worker: "api".to_owned(),
                session: "s-api".to_owned(),
                asked_by: None,
                branch: "worktree-api".to_owned(),
                within,
            }],
            ..self::facts()
        };
        git(&tree, &["switch", "-q", "-c", "feat-api"]);
        let moved = with(&pull);
        assert_eq!(moved.kept_because, None);
        let said: Vec<_> = moved
            .branches
            .iter()
            .map(|b| (b.name.as_str(), b.goes, b.why.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                ("feat-api", false, "volee did not create it"),
                (
                    "worktree-api",
                    true,
                    "held by pull request #12, merged into main"
                ),
            ]
        );
        // Somebody made the worktree again by hand, after the launch.
        let forge = Merges(Some(vec![pull.clone()]));
        kept(
            row(Some(&forge), &window(0..=1)),
            "it is not the worktree volee created",
        );
        // Its log is gone: nothing says who made it.
        let log = root.join(".git/worktrees/api/logs/HEAD");
        let text = std::fs::read_to_string(&log).unwrap();
        std::fs::remove_file(&log).unwrap();
        kept(with(&pull), "nothing says when its worktree was created");
        std::fs::write(&log, text).unwrap();
        // HEAD is on no branch: its commits may be nowhere else.
        git(&tree, &["switch", "-q", "--detach"]);
        assert_eq!(
            with(&pull).kept_because.as_deref(),
            Some("no branch: nothing would keep its commits")
        );
        // HEAD as listed is not the tip of the branch any more.
        git(&tree, &["switch", "-q", "feat-api"]);
        let listed = with(&pull);
        assert!(worktree_is_ours(&cli, &listed, Some(&tip), &facts).is_ok());
        assert_eq!(
            worktree_is_ours(&cli, &listed, Some(&pull.head), &facts),
            Err(Some("its worktree is not at the tip of its branch"))
        );
        git(&tree, &["switch", "-q", "worktree-api"]);
        // A worktree volee has no record of is not judged by this rule.
        let mut unknown = self::facts();
        unknown.repos.clone_from(&facts.repos);
        let row_of = row(Some(&Merges(Some(vec![pull.clone()]))), &unknown);
        assert_eq!(
            row_of.kept_because.as_deref(),
            Some("no proof that its work landed")
        );
        // One commit more than what was merged.
        commit(&tree, "three\n");
        kept(with(&pull), "no merged pull request holds it");
    }

    #[test]
    fn work_that_landed_on_the_remote_base_counts_before_the_local_one_moves() {
        let dir = repo();
        git(dir.path(), &["switch", "-q", "-c", "work"]);
        std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        git(dir.path(), &["add", "a.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "one"]);
        let tip = git(dir.path(), &["rev-parse", "work"]);
        // Squashed on the forge and fetched: only origin/main moved.
        git(dir.path(), &["switch", "-q", "--detach", "main"]);
        git(dir.path(), &["merge", "--squash", "work"]);
        git(dir.path(), &["commit", "-q", "-m", "one, squashed"]);
        git(
            dir.path(),
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        );
        let proof = delivery_proof(dir.path(), Some("main"), &tip, None);
        assert_eq!(
            proof.as_deref(),
            Some("its changes are already in origin/main")
        );
        git(
            dir.path(),
            &["update-ref", "refs/remotes/origin/main", &tip],
        );
        let proof = delivery_proof(dir.path(), Some("main"), &tip, None);
        assert_eq!(proof.as_deref(), Some("merged into origin/main"));
    }

    #[test]
    fn a_pull_request_merged_into_another_base_delivers_nothing_here() {
        let dir = repo();
        git(dir.path(), &["switch", "-q", "-c", "work"]);
        git(dir.path(), &["commit", "-q", "--allow-empty", "-m", "work"]);
        let tip = git(dir.path(), &["rev-parse", "work"]);
        let pr = |base: Option<&str>| PullRequest {
            number: 7,
            url: "u".to_owned(),
            state: PrState::Merged,
            checks: volee_core::delivery::ChecksState::Passing,
            head: Some(tip.clone()),
            base: base.map(str::to_owned),
        };
        let proof =
            |into: Option<&str>, base| delivery_proof(dir.path(), base, &tip, Some(&pr(into)));
        assert_eq!(
            proof(Some("main"), Some("main")).as_deref(),
            Some("pull request #7 is merged")
        );
        assert_eq!(proof(Some("develop"), Some("main")), None);
        assert_eq!(proof(None, Some("main")), None);
        // A guessed base proves nothing, even when the names match.
        assert_eq!(proof(Some("main"), None), None);
    }

    #[test]
    fn a_merge_volee_made_and_somebody_undid_delivers_nothing() {
        let dir = repo();
        let root = dir.path().canonicalize().unwrap();
        let tree = root.join(".claude/worktrees/api");
        git(
            &root,
            &["worktree", "add", "-q", "-b", "api", tree.to_str().unwrap()],
        );
        std::fs::write(tree.join("a.txt"), "one\n").unwrap();
        git(&tree, &["add", "a.txt"]);
        git(&tree, &["commit", "-q", "-m", "one"]);
        let tip = git(&tree, &["rev-parse", "HEAD"]);
        git(&root, &["merge", "-q", "--no-ff", "--no-edit", "api"]);
        // The base is only a guess here: that volee merged it there on the
        // person's word says which base it is, and git that it holds it.
        let mut facts = facts();
        facts.repos.insert(root.clone(), None);
        facts.merged.insert(tip);
        let row = |facts: &Facts| {
            let list = worktree_rows(&volee_git::GitCli::new(), None, facts, None);
            list.rows.into_iter().find(|row| !row.main).unwrap()
        };
        assert_eq!(row(&facts).delivered.as_deref(), Some("merged into main"));
        git(&root, &["reset", "-q", "--keep", "HEAD~1"]);
        assert_eq!(row(&facts).delivered, None);
    }

    #[test]
    fn a_branch_with_its_own_commit_is_not_delivered() {
        let dir = repo();
        git(dir.path(), &["switch", "-q", "-c", "work"]);
        git(dir.path(), &["commit", "-q", "--allow-empty", "-m", "work"]);
        let tip = git(dir.path(), &["rev-parse", "work"]);
        git(dir.path(), &["switch", "-q", "main"]);
        assert!(delivery_proof(dir.path(), Some("main"), &tip, None).is_none());
        // A guessed base proves nothing.
        assert!(delivery_proof(dir.path(), None, &tip, None).is_none());
    }
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::{Doubt, UiAgent};

    use super::{Known, known};

    /// Every order in which an end, and the doubt about it, can come to a fix request.
    #[test]
    fn nothing_is_sent_to_an_agent_that_may_go_on_elsewhere() {
        let ended = UiAgent {
            session_id: "cart".to_owned(),
            name: Some("cart".to_owned()),
            ..UiAgent::default()
        };
        let runs = UiAgent {
            alive: true,
            ..ended.clone()
        };
        let doubted = UiAgent {
            doubt: Some(Doubt {
                session: Some("copy".to_owned()),
                pid: None,
            }),
            ..ended.clone()
        };
        let later = |seen, listed| match known(seen, listed) {
            Known::NotYet(why) => why,
            other => panic!("{other:?}"),
        };
        let never = |seen, listed| match known(seen, listed) {
            Known::Refused(why) => why,
            other => panic!("{other:?}"),
        };
        // The screen does not have it, yet or any more.
        for listed in [true, false] {
            assert!(later(None, Some(listed)).contains("on its screen"));
        }
        assert!(never(None, None).contains("no agent with this session"));
        // It ended, and nobody looked for a doubt yet.
        for listed in [Some(false), None] {
            assert!(later(Some(&runs), listed).contains("ended a moment ago"));
        }
        // The doubt, whether its session still has a card or not.
        for listed in [Some(false), None] {
            let why = never(Some(&doubted), listed);
            assert!(why.contains("may go on in the session copy"), "{why}");
        }
        // No doubt, and no session to send it to.
        assert!(never(Some(&ended), None).contains("resume cart"));
        // It runs, or it ended and nothing says that it goes on elsewhere.
        assert_eq!(known(Some(&runs), Some(true)), Known::Enough);
        assert_eq!(known(Some(&ended), Some(false)), Known::Enough);
        assert_eq!(known(Some(&ended), Some(true)), Known::Enough);
    }
}
