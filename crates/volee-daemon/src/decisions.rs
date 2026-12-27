//! Held decisions: the permission requests and the
//! questions Claude Code asks through `http` hooks, kept open until the
//! person decides.
//!
//! A hook request that asks for a decision is **held**: the handler waits on
//! a channel, a card appears in the inbox, and the request is answered with
//! whatever the person chose. Claude Code shows its own dialog at the same
//! time for a permission (the hook is a concurrent decider), so a held
//! request can become pointless at any moment. It is dropped, and the card
//! with it, when:
//!
//! - the person decides (the answer is sent),
//! - the hold runs out (nothing is answered: Claude Code asks in its
//!   terminal, which is also what it does when its own hook timeout is hit),
//! - Claude Code closes the connection (the handler future is dropped),
//! - a later hook event of the same session shows the terminal was answered
//!   first (`PostToolUse`, `PermissionDenied`, the next `PreToolUse`, `Stop`...).
//!
//! Claude Code gives a permission request no id, so the match is made on the
//! session, the tool name and the tool input.
//!
//! When the daemon stops while holding, the connection drops: Claude Code
//! treats it like a failed hook and asks in the terminal. Nothing is lost,
//! nothing is decided.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;
use volee_proto::act::{QUESTION_EXTENSION_SECS, QUESTION_STEP_SECS};

/// How long each kind of request is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldSettings {
    /// A permission request.
    pub permission_timeout: Duration,
    /// A question: the hook's own timeout is the same value. One written with
    /// a shorter one ends earlier, and the question is then kept as lapsed.
    pub question_timeout: Duration,
}

impl Default for HoldSettings {
    fn default() -> Self {
        Self {
            permission_timeout: Duration::from_secs(volee_config::DEFAULT_PERMISSION_TIMEOUT),
            question_timeout: Duration::from_secs(volee_config::DEFAULT_QUESTION_TIMEOUT),
        }
    }
}

pub(crate) use volee_proto::act::Decision;
pub(crate) use volee_proto::ui::{DecisionCard, DecisionKind, Settled, Suggestion};

/// How a request ends whose session is gone.
const UNHEARD: &str = "left without an answer: its session ended";
/// How many ended requests are remembered.
const SETTLED: usize = 30;

/// The hook a held request comes from, which says how it is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A `PermissionRequest`: Claude Code shows its own dialog at the same
    /// time, so the hold is concurrent and as long as a permission's.
    PermissionRequest,
    /// The `PreToolUse` of a question (a connection written before 0.20.0):
    /// the terminal shows nothing while it is held, so the hold is short.
    PreToolUse,
}

/// What a hook handler asks to hold.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub(crate) origin: Origin,
    pub(crate) kind: DecisionKind,
    pub(crate) session_id: String,
    /// The subagent of the session that asks, by its `agent_id`.
    pub(crate) agent_id: Option<String>,
    pub(crate) tool_name: String,
    pub(crate) tool_input: Value,
    /// The `permission_suggestions` of the request, verbatim.
    pub(crate) suggestions: Vec<Value>,
    /// How long a question is held, from the rules of the agent's repository
    /// (`held_question_timeout`); the rules' default when they cannot say.
    pub(crate) delay: Option<Duration>,
}

/// Why a decision was not applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DecideError {
    /// Decided elsewhere, expired or gone.
    Gone,
    /// The decision does not fit the kind of card, or names something the
    /// card does not have.
    Invalid(String),
}

/// What the held request is answered with.
enum Outcome {
    /// A JSON body for Claude Code.
    Answer(Value),
    /// Nothing: Claude Code asks in the terminal.
    HandBack,
}

struct Pending {
    card: DecisionCard,
    origin: Origin,
    agent_id: Option<String>,
    /// When the hold ends, and the latest it can be extended to.
    until: Instant,
    latest: Instant,
    raw_suggestions: Vec<Value>,
    reply: oneshot::Sender<Outcome>,
}

/// The held requests, and who wants to know when they change.
pub(crate) struct Decisions {
    pending: Mutex<Vec<Pending>>,
    /// How the last ones ended, for whoever answers second.
    settled: Mutex<VecDeque<Settled>>,
    changes: watch::Sender<u64>,
    settings: HoldSettings,
}

impl std::fmt::Debug for Decisions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Decisions").finish_non_exhaustive()
    }
}

/// Removes a held request when its handler is dropped, whatever the reason.
struct Guard {
    decisions: Arc<Decisions>,
    id: String,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.decisions.remove(&self.id);
    }
}

/// A hook event, as far as the held requests care.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Observed<'a> {
    pub(crate) event: &'a str,
    pub(crate) session_id: Option<&'a str>,
    /// The subagent it comes from, by its `agent_id`: one in the background
    /// works on while the session itself waits on a dialog.
    pub(crate) agent_id: Option<&'a str>,
    pub(crate) tool_name: Option<&'a str>,
    pub(crate) tool_input: Option<&'a Value>,
}

impl Decisions {
    pub(crate) fn new(settings: HoldSettings) -> Arc<Self> {
        Arc::new(Self {
            pending: Mutex::new(Vec::new()),
            settled: Mutex::new(VecDeque::new()),
            changes: watch::channel(0).0,
            settings,
        })
    }

    /// A receiver that wakes each time a card appears or goes.
    pub(crate) fn subscribe(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// The cards, oldest first.
    pub(crate) fn cards(&self) -> Vec<DecisionCard> {
        let pending = self.lock();
        pending.iter().map(|p| p.card.clone()).collect()
    }

    /// Holds a request until the person decides, the hold runs out, or the
    /// caller is dropped. `Some(body)` is what to answer; `None` is "nothing
    /// to say", an empty `200`.
    pub(crate) async fn hold(self: &Arc<Self>, held: Held) -> Option<Value> {
        let limit = match (held.origin, held.kind) {
            (_, DecisionKind::Permission) => self.settings.permission_timeout,
            (Origin::PermissionRequest, DecisionKind::Question) => self.settings.question_timeout,
            (Origin::PreToolUse, DecisionKind::Question) => held
                .delay
                .unwrap_or_else(|| volee_rules::Settings::default().held_question_timeout()),
        };
        let now = now_millis();
        let id = ulid::Ulid::generate().to_string();
        let (reply, answer) = oneshot::channel();
        let card = DecisionCard {
            id: id.clone(),
            kind: held.kind,
            session_id: held.session_id,
            summary: summarize(&held.tool_name, &held.tool_input),
            suggestions: held
                .suggestions
                .iter()
                .enumerate()
                .map(|(index, entry)| Suggestion {
                    index,
                    label: suggestion_label(entry),
                })
                .collect(),
            questions: match held.kind {
                DecisionKind::Question => held
                    .tool_input
                    .get("questions")
                    .cloned()
                    .unwrap_or(Value::Null),
                DecisionKind::Permission => Value::Null,
            },
            tool_name: held.tool_name,
            tool_input: held.tool_input,
            created_at: now,
            expires_at: now.saturating_add(i64::try_from(limit.as_millis()).unwrap_or(i64::MAX)),
            asked_by: None,
        };
        let until = Instant::now() + limit;
        let latest = match (held.origin, held.kind) {
            (Origin::PermissionRequest, _) | (_, DecisionKind::Permission) => until,
            (Origin::PreToolUse, DecisionKind::Question) => {
                until + Duration::from_secs(QUESTION_EXTENSION_SECS)
            }
        };
        self.lock().push(Pending {
            card,
            origin: held.origin,
            agent_id: held.agent_id,
            until,
            latest,
            raw_suggestions: held.suggestions,
            reply,
        });
        self.changed();
        let guard = Guard {
            decisions: Arc::clone(self),
            id,
        };
        let mut answer = answer;
        loop {
            // Gone from the list: decided or settled, the outcome is on its way.
            let until = self.until(&guard.id);
            let outcome = match until {
                Some(until) => match tokio::time::timeout_at(until, &mut answer).await {
                    Ok(outcome) => outcome,
                    // Extended while waiting: wait again.
                    Err(_) if self.until(&guard.id).is_some_and(|new| new > until) => continue,
                    Err(_) => return None,
                },
                None => (&mut answer).await,
            };
            return match outcome {
                Ok(Outcome::Answer(body)) => Some(body),
                _ => None,
            };
        }
    }

    fn until(&self, id: &str) -> Option<Instant> {
        self.lock()
            .iter()
            .find(|p| p.card.id == id)
            .map(|p| p.until)
    }

    /// Keeps a held question waiting while the person types; the new end, in
    /// milliseconds since the Unix epoch. `None` when the card is gone or is
    /// a permission.
    pub(crate) fn extend(&self, id: &str) -> Option<i64> {
        let expires_at = {
            let mut pending = self.lock();
            let held = pending
                .iter_mut()
                .find(|p| p.card.id == id && p.card.kind == DecisionKind::Question)?;
            let now = Instant::now();
            let wanted = (now + Duration::from_secs(QUESTION_STEP_SECS)).min(held.latest);
            if wanted <= held.until {
                return Some(held.card.expires_at);
            }
            let added = i64::try_from((wanted - held.until).as_millis()).unwrap_or(0);
            held.until = wanted;
            held.card.expires_at = held.card.expires_at.saturating_add(added);
            held.card.expires_at
        };
        self.changed();
        Some(expires_at)
    }

    /// Applies the person's decision to the card `id`.
    pub(crate) fn decide(&self, id: &str, decision: Decision) -> Result<(), DecideError> {
        self.decide_as(id, decision, None).map(|_| ())
    }

    /// How the last requests ended, the oldest first.
    pub(crate) fn settled(&self) -> Vec<Settled> {
        let settled = self.settled.lock().unwrap_or_else(PoisonError::into_inner);
        settled.iter().cloned().collect()
    }

    /// Remembers how `card` ended. Called while the pending list is locked,
    /// so that whoever comes second finds it.
    fn remember(&self, card: &DecisionCard, how: &str) {
        let mut settled = self.settled.lock().unwrap_or_else(PoisonError::into_inner);
        if settled.len() >= SETTLED {
            settled.pop_front();
        }
        settled.push_back(Settled {
            id: card.id.clone(),
            session_id: card.session_id.clone(),
            kind: card.kind,
            how: how.to_owned(),
        });
    }

    /// Applies a decision to the card `id`, of the person or of the `lead` that
    /// answers for them, and says who made it. The first one wins.
    pub(crate) fn decide_as(
        &self,
        id: &str,
        decision: Decision,
        lead: Option<&str>,
    ) -> Result<String, DecideError> {
        let how = match (lead, &decision) {
            (_, Decision::Terminal) => "left to its terminal, which asks now".to_owned(),
            (None, _) => "answered by the person in volee".to_owned(),
            (Some(name), _) => format!("answered by the lead {name}"),
        };
        let mut pending = self.lock();
        let position = pending
            .iter()
            .position(|p| p.card.id == id)
            .ok_or(DecideError::Gone)?;
        // Checked before the card leaves: a wrong decision keeps it open.
        let outcome = outcome_of(&pending[position], decision, lead)?;
        let taken = pending.remove(position);
        // Given only once the hook has it.
        let given = taken.reply.send(outcome).is_ok();
        self.remember(&taken.card, if given { &how } else { UNHEARD });
        drop(pending);
        self.changed();
        if given {
            Ok(how)
        } else {
            Err(DecideError::Gone)
        }
    }

    /// Drops what is held for the sessions that are `gone`: the hook of a
    /// session that was killed goes on, and would take an answer for nobody.
    pub(crate) fn let_go(&self, gone: impl Fn(&DecisionCard) -> bool) {
        let mut left = Vec::new();
        {
            let mut pending = self.lock();
            let mut index = 0;
            while index < pending.len() {
                if gone(&pending[index].card) {
                    let taken = pending.remove(index);
                    self.remember(&taken.card, UNHEARD);
                    left.push(taken);
                } else {
                    index += 1;
                }
            }
        }
        if left.is_empty() {
            return;
        }
        self.changed();
        for taken in left {
            let _ = taken.reply.send(Outcome::HandBack);
        }
    }

    /// Drops the held requests a hook event shows to be pointless: the
    /// terminal was answered first, or the turn moved on.
    pub(crate) fn observe(&self, seen: &Observed<'_>) {
        let Some(session) = seen.session_id else {
            return;
        };
        let mut gone = Vec::new();
        {
            let mut pending = self.lock();
            let mut index = 0;
            while index < pending.len() {
                if pending[index].card.session_id == session && settles(&pending[index], seen) {
                    let taken = pending.remove(index);
                    self.remember(&taken.card, "answered in its terminal, or its turn went on");
                    gone.push(taken);
                } else {
                    index += 1;
                }
            }
        }
        if gone.is_empty() {
            return;
        }
        self.changed();
        for taken in gone {
            // The terminal decided: answer nothing.
            let _ = taken.reply.send(Outcome::HandBack);
        }
    }

    fn remove(&self, id: &str) {
        let removed = {
            let mut pending = self.lock();
            let found = pending.iter().position(|p| p.card.id == id);
            if let Some(at) = found {
                let gone = pending.remove(at);
                self.remember(
                    &gone.card,
                    "answered in its terminal, or its hold ran out and its terminal asks now",
                );
            }
            found.is_some()
        };
        if removed {
            self.changed();
        }
    }

    fn changed(&self) {
        self.changes
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Pending>> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether `seen` makes the held request moot.
fn settles(pending: &Pending, seen: &Observed<'_>) -> bool {
    let card = &pending.card;
    // The `PostToolUse` of a question carries the answers in its input, so a
    // question is the same call when its questions are the same.
    let same_input = match card.kind {
        DecisionKind::Permission => seen.tool_input == Some(&card.tool_input),
        DecisionKind::Question => {
            seen.tool_input.and_then(|input| input.get("questions")) == Some(&card.questions)
        }
    };
    let same_call = seen.tool_name == Some(card.tool_name.as_str()) && same_input;
    // The one that asked, or one that works beside it.
    let same_agent = seen.agent_id == pending.agent_id.as_deref();
    match seen.event {
        // The tool ran, failed or was refused: someone answered the dialog.
        "PostToolUse" | "PostToolUseFailure" | "PermissionDenied" => same_call,
        // The turn ended or the person typed in the terminal.
        "Stop" | "StopFailure" | "SessionEnd" | "UserPromptSubmit" => seen.agent_id.is_none(),
        // Another tool is about to run: the dialog is behind us. A question
        // held by its own `PreToolUse` cannot see one; only a request that
        // Claude Code shows a dialog for ends here.
        "PreToolUse" => {
            same_agent
                && (card.kind == DecisionKind::Permission
                    || pending.origin == Origin::PermissionRequest)
                && !same_call
        }
        _ => false,
    }
}

/// An answer as the agent that asked reads it: one of its `lead` says so. What
/// it is worth is in the instructions of that agent (ADR 0031).
fn signed(answer: String, lead: Option<&str>) -> String {
    match lead {
        Some(name) => format!(
            "{answer}\n(Answered by the lead \"{name}\", not by the person, who lets it \
             answer for them.)"
        ),
        None => answer,
    }
}

/// What a decision of the person, or of the `lead` that answers for them,
/// answers, or why it does not fit the card.
fn outcome_of(
    pending: &Pending,
    decision: Decision,
    lead: Option<&str>,
) -> Result<Outcome, DecideError> {
    let card = &pending.card;
    let invalid = |text: &str| Err(DecideError::Invalid(text.to_owned()));
    match (card.kind, decision) {
        (_, Decision::Terminal) => Ok(Outcome::HandBack),
        (DecisionKind::Permission, Decision::Allow { suggestion }) => {
            let mut decision = json!({ "behavior": "allow" });
            if let Some(index) = suggestion {
                let Some(entry) = pending.raw_suggestions.get(index) else {
                    return invalid("this request has no such suggestion");
                };
                decision["updatedPermissions"] = json!([entry]);
            }
            Ok(Outcome::Answer(json!({
                "hookSpecificOutput": {
                    "hookEventName": "PermissionRequest",
                    "decision": decision,
                }
            })))
        }
        (DecisionKind::Permission, Decision::Deny { message }) => Ok(Outcome::Answer(json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {
                    "behavior": "deny",
                    "message": message
                        .filter(|text| !text.trim().is_empty())
                        .unwrap_or_else(|| "Denied by the user in volee.".to_owned()),
                },
            }
        }))),
        (DecisionKind::Question, Decision::Deny { message }) => {
            let reason = message
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| {
                    "The user declined to answer this question in volee.".to_owned()
                });
            Ok(Outcome::Answer(match pending.origin {
                Origin::PermissionRequest => json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PermissionRequest",
                        "decision": { "behavior": "deny", "message": reason },
                    }
                }),
                Origin::PreToolUse => json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "permissionDecision": "deny",
                        "permissionDecisionReason": reason,
                    }
                }),
            }))
        }
        (DecisionKind::Question, Decision::Answer { answers }) => {
            whole(&card.questions, &answers).map_err(DecideError::Invalid)?;
            let answers: std::collections::BTreeMap<_, _> = answers
                .into_iter()
                .map(|(question, answer)| (question, signed(answer, lead)))
                .collect();
            let updated = json!({ "questions": card.questions, "answers": answers });
            Ok(Outcome::Answer(match pending.origin {
                Origin::PermissionRequest => json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PermissionRequest",
                        "decision": { "behavior": "allow", "updatedInput": updated },
                    }
                }),
                Origin::PreToolUse => json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "permissionDecision": "allow",
                        "updatedInput": updated,
                    }
                }),
            }))
        }
        (DecisionKind::Question, Decision::Allow { .. }) => {
            invalid("a question is answered, not allowed")
        }
        (DecisionKind::Permission, Decision::Answer { .. }) => {
            invalid("a permission is allowed or denied, not answered")
        }
    }
}

/// Whether `answers` answers each of `questions`, and nothing else.
pub(crate) fn whole(
    questions: &Value,
    answers: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    let asked = question_texts(questions);
    for text in &asked {
        if answers.get(text).is_none_or(|a| a.trim().is_empty()) {
            return Err(format!("no answer to: {text}"));
        }
    }
    if answers.keys().any(|key| !asked.contains(key)) {
        return Err("an answer names a question that was not asked".to_owned());
    }
    Ok(())
}

/// The text of each question, as the agent wrote it.
pub(crate) fn question_texts(questions: &Value) -> Vec<String> {
    questions
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|q| q.get("question").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// One line that says what a tool call does.
pub(crate) fn summarize(tool: &str, input: &Value) -> String {
    let text = |key: &str| input.get(key).and_then(Value::as_str).map(str::to_owned);
    let line = match tool {
        "Bash" | "Monitor" => text("command"),
        "Read" | "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
            text("file_path").or_else(|| text("notebook_path"))
        }
        "Glob" | "Grep" => text("pattern"),
        "WebFetch" => text("url"),
        "WebSearch" => text("query"),
        "AskUserQuestion" => input
            .pointer("/questions/0/question")
            .and_then(Value::as_str)
            .map(str::to_owned),
        _ => None,
    };
    let line = line.unwrap_or_else(|| {
        input
            .as_object()
            .and_then(|object| object.values().find_map(Value::as_str))
            .map_or_else(|| input.to_string(), str::to_owned)
    });
    let first = line.lines().next().unwrap_or_default().trim();
    if first.chars().count() > 200 {
        let cut: String = first.chars().take(200).collect();
        format!("{cut}…")
    } else {
        first.to_owned()
    }
}

/// A suggested permission update, in words: "Always allow Bash(npm test)".
fn suggestion_label(entry: &Value) -> String {
    let kind = entry
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("update");
    let place = match entry.get("destination").and_then(Value::as_str) {
        Some("session") => " for this session",
        Some("localSettings") => " in this project (local)",
        Some("projectSettings") => " in this project",
        Some("userSettings") => " everywhere",
        _ => "",
    };
    match kind {
        "addRules" | "replaceRules" => {
            let behavior = entry
                .get("behavior")
                .and_then(Value::as_str)
                .unwrap_or("allow");
            let rules: Vec<String> = entry
                .get("rules")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|rule| {
                    let tool = rule.get("toolName").and_then(Value::as_str).unwrap_or("?");
                    match rule.get("ruleContent").and_then(Value::as_str) {
                        Some(content) => format!("{tool}({content})"),
                        None => tool.to_owned(),
                    }
                })
                .collect();
            let verb = if behavior == "allow" {
                "Always allow"
            } else {
                "Always"
            };
            format!("{verb} {}{place}", rules.join(", "))
        }
        "setMode" => format!(
            "Switch to {} mode{place}",
            entry
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("another")
        ),
        "addDirectories" => {
            let directories: Vec<&str> = entry
                .get("directories")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if directories.is_empty() {
                format!("Allow its directories{place}")
            } else {
                format!("Allow access to {}{place}", directories.join(", "))
            }
        }
        other => format!("{other}{place}"),
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    // In tests, a failed unwrap is a failed test with a clear location.
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;

    use super::*;

    fn permission(session: &str, command: &str) -> Held {
        Held {
            origin: Origin::PermissionRequest,
            delay: None,
            kind: DecisionKind::Permission,
            session_id: session.to_owned(),
            agent_id: None,
            tool_name: "Bash".to_owned(),
            tool_input: json!({ "command": command }),
            suggestions: vec![json!({
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": command }],
                "behavior": "allow",
                "destination": "localSettings",
            })],
        }
    }

    /// A question held by the `PreToolUse` of a connection written before 0.20.0.
    fn question(session: &str) -> Held {
        Held {
            origin: Origin::PreToolUse,
            delay: None,
            kind: DecisionKind::Question,
            session_id: session.to_owned(),
            agent_id: None,
            tool_name: "AskUserQuestion".to_owned(),
            tool_input: json!({ "questions": [
                { "question": "Which color?", "options": [{ "label": "Red" }, { "label": "Blue" }] },
            ] }),
            suggestions: vec![],
        }
    }

    fn settings(permission_ms: u64) -> HoldSettings {
        HoldSettings {
            permission_timeout: Duration::from_millis(permission_ms),
            question_timeout: Duration::from_millis(permission_ms),
        }
    }

    /// Holds `held` in the background and waits until its card is there.
    async fn spawn_hold(
        decisions: &Arc<Decisions>,
        held: Held,
    ) -> tokio::task::JoinHandle<Option<Value>> {
        let before = decisions.cards().len();
        let task = tokio::spawn({
            let decisions = Arc::clone(decisions);
            async move { decisions.hold(held).await }
        });
        for _ in 0..12_000 {
            if decisions.cards().len() > before {
                return task;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("the card never appeared");
    }

    #[test]
    fn a_question_is_summed_up_by_what_it_asks() {
        let input = serde_json::json!({ "questions": [{ "question": "Which format?" }] });
        assert_eq!(summarize("AskUserQuestion", &input), "Which format?");
    }

    #[tokio::test]
    async fn allow_answers_the_held_request_and_clears_the_card() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, permission("s1", "npm test")).await;
        let card = decisions.cards().remove(0);
        assert_eq!(card.summary, "npm test");
        assert_eq!(
            card.suggestions[0].label,
            "Always allow Bash(npm test) in this project (local)"
        );
        decisions
            .decide(&card.id, Decision::Allow { suggestion: None })
            .unwrap();
        let body = task.await.unwrap().unwrap();
        assert_eq!(
            body["hookSpecificOutput"]["hookEventName"],
            "PermissionRequest"
        );
        assert_eq!(body["hookSpecificOutput"]["decision"]["behavior"], "allow");
        assert!(
            body["hookSpecificOutput"]["decision"]
                .get("updatedPermissions")
                .is_none()
        );
        assert_eq!(decisions.cards().len(), 0);
    }

    #[tokio::test]
    async fn allow_with_a_suggestion_echoes_that_suggestion() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, permission("s1", "ls")).await;
        let id = decisions.cards()[0].id.clone();
        assert!(matches!(
            decisions.decide(
                &id,
                Decision::Allow {
                    suggestion: Some(3)
                }
            ),
            Err(DecideError::Invalid(_))
        ));
        assert_eq!(
            decisions.cards().len(),
            1,
            "a wrong decision keeps the card"
        );
        decisions
            .decide(
                &id,
                Decision::Allow {
                    suggestion: Some(0),
                },
            )
            .unwrap();
        let body = task.await.unwrap().unwrap();
        let updated = &body["hookSpecificOutput"]["decision"]["updatedPermissions"];
        assert_eq!(updated[0]["rules"][0]["ruleContent"], "ls");
    }

    #[tokio::test]
    async fn deny_carries_the_message_the_model_sees() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, permission("s1", "rm -rf x")).await;
        let id = decisions.cards()[0].id.clone();
        decisions
            .decide(
                &id,
                Decision::Deny {
                    message: Some("too risky".into()),
                },
            )
            .unwrap();
        let body = task.await.unwrap().unwrap();
        assert_eq!(body["hookSpecificOutput"]["decision"]["behavior"], "deny");
        assert_eq!(
            body["hookSpecificOutput"]["decision"]["message"],
            "too risky"
        );
    }

    #[tokio::test]
    async fn a_decision_twice_or_after_the_hold_is_gone() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, permission("s1", "ls")).await;
        let id = decisions.cards()[0].id.clone();
        decisions.decide(&id, Decision::Terminal).unwrap();
        assert_eq!(
            task.await.unwrap(),
            None,
            "the terminal asks: nothing is answered"
        );
        assert_eq!(
            decisions.decide(&id, Decision::Terminal),
            Err(DecideError::Gone)
        );
    }

    #[tokio::test]
    async fn what_nobody_took_is_not_said_to_be_answered() {
        let decisions = Decisions::new(settings(600_000));
        let how = |decisions: &Decisions| decisions.settled().last().unwrap().how.clone();
        let _left = spawn_hold(&decisions, permission("s1", "ls")).await;
        let id = decisions.cards()[0].id.clone();
        decisions.decide(&id, Decision::Terminal).unwrap();
        assert!(!how(&decisions).starts_with("answered by the "));
        // Its session was killed.
        let waiting = spawn_hold(&decisions, question("s2")).await;
        decisions.let_go(|card| card.session_id == "other");
        assert_eq!(decisions.cards().len(), 1);
        decisions.let_go(|card| card.session_id == "s2");
        assert_eq!(decisions.cards(), []);
        assert_eq!(how(&decisions), UNHEARD);
        assert_eq!(waiting.await.unwrap(), None);
    }

    #[tokio::test]
    async fn the_hold_runs_out_and_the_card_goes() {
        let decisions = Decisions::new(settings(60));
        let task = spawn_hold(&decisions, permission("s1", "ls")).await;
        assert_eq!(task.await.unwrap(), None);
        assert_eq!(decisions.cards().len(), 0);
    }

    #[tokio::test]
    async fn a_dropped_handler_takes_its_card_with_it() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, permission("s1", "ls")).await;
        task.abort();
        let _ = task.await;
        assert_eq!(decisions.cards().len(), 0);
    }

    #[tokio::test]
    async fn the_terminal_answering_first_clears_the_card_and_answers_nothing() {
        let decisions = Decisions::new(settings(600_000));
        let ran = json!({ "command": "ls" });
        for (event, tool, input, goes) in [
            ("PostToolUse", "Bash", Some(&ran), true),
            ("PostToolUseFailure", "Bash", Some(&ran), true),
            ("PermissionDenied", "Bash", Some(&ran), true),
            (
                "PostToolUse",
                "Bash",
                Some(&json!({ "command": "other" })),
                false,
            ),
            ("PostToolUse", "Read", Some(&ran), false),
            (
                "PreToolUse",
                "Bash",
                Some(&json!({ "command": "next" })),
                true,
            ),
            ("PreToolUse", "Bash", Some(&ran), false),
            ("Stop", "", None, true),
            ("UserPromptSubmit", "", None, true),
            ("SessionEnd", "", None, true),
            ("Notification", "", None, false),
        ] {
            let task = spawn_hold(&decisions, permission("s1", "ls")).await;
            decisions.observe(&Observed {
                event,
                session_id: Some("s1"),
                agent_id: None,
                tool_name: Some(tool),
                tool_input: input,
            });
            assert_eq!(
                decisions.cards().is_empty(),
                goes,
                "{event} {tool} {input:?}"
            );
            if goes {
                assert_eq!(task.await.unwrap(), None);
            } else {
                let id = decisions.cards()[0].id.clone();
                decisions.decide(&id, Decision::Terminal).unwrap();
                task.await.unwrap();
            }
        }
    }

    #[tokio::test]
    async fn a_background_subagent_that_works_on_does_not_take_the_question_away() {
        let decisions = Decisions::new(settings(600_000));
        let asked = |held: Held| Held {
            origin: Origin::PermissionRequest,
            ..held
        };
        let other = json!({ "command": "cargo test" });
        let seen = |event, agent_id| Observed {
            event,
            session_id: Some("s1"),
            agent_id,
            tool_name: Some("Bash"),
            tool_input: Some(&other),
        };
        for held in [question("s1"), permission("s1", "ls")] {
            let task = spawn_hold(&decisions, asked(held)).await;
            for event in ["PreToolUse", "PostToolUse", "Stop"] {
                decisions.observe(&seen(event, Some("sub")));
            }
            assert_eq!(decisions.cards().len(), 1, "the dialog still waits");
            // The session's own next tool: the dialog is behind it.
            decisions.observe(&seen("PreToolUse", None));
            assert_eq!(decisions.cards(), Vec::new());
            assert_eq!(task.await.unwrap(), None);
        }
        // The request of a subagent ends when that one goes on, not another.
        let of_sub = Held {
            agent_id: Some("sub".to_owned()),
            ..asked(permission("s1", "ls"))
        };
        let task = spawn_hold(&decisions, of_sub).await;
        decisions.observe(&seen("PreToolUse", None));
        decisions.observe(&seen("PreToolUse", Some("another")));
        assert_eq!(decisions.cards().len(), 1);
        decisions.observe(&seen("PreToolUse", Some("sub")));
        assert_eq!(decisions.cards(), Vec::new());
        assert_eq!(task.await.unwrap(), None);
    }

    #[tokio::test]
    async fn another_session_is_left_alone() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, permission("s1", "ls")).await;
        decisions.observe(&Observed {
            event: "Stop",
            session_id: Some("s2"),
            agent_id: None,
            tool_name: None,
            tool_input: None,
        });
        assert_eq!(decisions.cards().len(), 1);
        let id = decisions.cards()[0].id.clone();
        decisions.decide(&id, Decision::Terminal).unwrap();
        task.await.unwrap();
    }

    #[tokio::test]
    async fn a_question_is_answered_with_the_original_questions_echoed_back() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, question("s1")).await;
        let id = decisions.cards()[0].id.clone();
        let answer = |text: &str| Decision::Answer {
            answers: BTreeMap::from([("Which color?".to_owned(), text.to_owned())]),
        };
        assert!(matches!(
            decisions.decide(
                &id,
                Decision::Answer {
                    answers: BTreeMap::new()
                }
            ),
            Err(DecideError::Invalid(_))
        ));
        assert!(matches!(
            decisions.decide(
                &id,
                Decision::Answer {
                    answers: BTreeMap::from([("Other?".to_owned(), "x".to_owned())])
                }
            ),
            Err(DecideError::Invalid(_))
        ));
        assert!(matches!(
            decisions.decide(&id, Decision::Allow { suggestion: None }),
            Err(DecideError::Invalid(_))
        ));
        decisions.decide(&id, answer("Blue")).unwrap();
        let body = task.await.unwrap().unwrap();
        let output = &body["hookSpecificOutput"];
        assert_eq!(output["hookEventName"], "PreToolUse");
        assert_eq!(output["permissionDecision"], "allow");
        assert_eq!(output["updatedInput"]["answers"]["Which color?"], "Blue");
        assert_eq!(
            output["updatedInput"]["questions"][0]["options"][1]["label"],
            "Blue"
        );
    }

    #[tokio::test]
    async fn a_question_can_be_denied_with_a_reason_and_its_own_pre_tool_use_does_not_clear_it() {
        let decisions = Decisions::new(settings(600_000));
        let task = spawn_hold(&decisions, question("s1")).await;
        decisions.observe(&Observed {
            event: "PreToolUse",
            session_id: Some("s1"),
            agent_id: None,
            tool_name: Some("AskUserQuestion"),
            tool_input: Some(&json!({})),
        });
        assert_eq!(decisions.cards().len(), 1);
        let id = decisions.cards()[0].id.clone();
        decisions
            .decide(
                &id,
                Decision::Deny {
                    message: Some("decide yourself".into()),
                },
            )
            .unwrap();
        let body = task.await.unwrap().unwrap();
        assert_eq!(body["hookSpecificOutput"]["permissionDecision"], "deny");
        assert_eq!(
            body["hookSpecificOutput"]["permissionDecisionReason"],
            "decide yourself"
        );
    }

    #[test]
    fn suggestions_are_worded_for_a_person() {
        assert_eq!(
            suggestion_label(
                &json!({ "type": "addDirectories", "directories": ["/a/b"], "destination": "session" })
            ),
            "Allow access to /a/b for this session"
        );
        assert_eq!(
            suggestion_label(
                &json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" })
            ),
            "Switch to acceptEdits mode for this session"
        );
    }

    #[test]
    fn a_tool_call_is_summarized_in_one_line() {
        assert_eq!(summarize("Bash", &json!({ "command": "a\nb" })), "a");
        assert_eq!(
            summarize("Write", &json!({ "file_path": "/x/y.rs", "content": "z" })),
            "/x/y.rs"
        );
        assert_eq!(
            summarize("Mystery", &json!({ "n": 1, "t": "text" })),
            "text"
        );
        assert_eq!(summarize("Mystery", &json!({ "n": 1 })), "{\"n\":1}");
        assert!(summarize("Bash", &json!({ "command": "x".repeat(500) })).ends_with('…'));
    }

    #[tokio::test(start_paused = true)]
    async fn an_extended_question_waits_longer_and_a_permission_is_never_extended() {
        let decisions = Decisions::new(settings(1_000));
        let mut held = question("s1");
        held.delay = Some(Duration::from_secs(60));
        let waiting = tokio::spawn({
            let decisions = Arc::clone(&decisions);
            async move { decisions.hold(held).await }
        });
        tokio::task::yield_now().await;
        let card = decisions.cards()[0].clone();
        tokio::time::advance(Duration::from_secs(50)).await;
        let later = decisions.extend(&card.id).unwrap();
        assert_eq!(later - card.expires_at, 110_000);
        tokio::time::advance(Duration::from_secs(100)).await;
        assert!(!waiting.is_finished(), "still held after the first delay");
        tokio::time::advance(Duration::from_secs(30)).await;
        assert_eq!(waiting.await.unwrap(), None, "then the terminal asks");
        assert_eq!(decisions.cards().len(), 0);
        assert_eq!(decisions.extend(&card.id), None, "gone");

        let allowed = tokio::spawn({
            let decisions = Arc::clone(&decisions);
            async move { decisions.hold(permission("s1", "ls")).await }
        });
        tokio::task::yield_now().await;
        let card = decisions.cards()[0].clone();
        assert_eq!(decisions.extend(&card.id), None);
        allowed.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn an_extension_stops_at_the_hooks_own_limit() {
        let decisions = Decisions::new(settings(1_000));
        let mut held = question("s1");
        held.delay = Some(Duration::from_secs(60));
        let waiting = tokio::spawn({
            let decisions = Arc::clone(&decisions);
            async move { decisions.hold(held).await }
        });
        tokio::task::yield_now().await;
        let card = decisions.cards()[0].clone();
        for _ in 0..20 {
            tokio::time::advance(Duration::from_secs(50)).await;
            decisions.extend(&card.id);
        }
        assert_eq!(waiting.await.unwrap(), None);
    }
}
