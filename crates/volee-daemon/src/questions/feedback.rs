//! What an agent shows, hoping for the person's opinion while it goes on (ADR
//! 0072): a question that does not block.
//!
//! The rules are pure functions, but for the file that must exist. Who calls is
//! read from its process, as everywhere: an agent asks for itself, and only the
//! person answers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use volee_proto::act::Acted;
use volee_proto::methods::Method;
use volee_proto::mission::display_name;
use volee_proto::questions::{
    AnswerFeedback, AskFeedback, Asker, FeedbackAnswer, FeedbackCard, FeedbackParams, FeedbackRef,
    MAX_ABOUT, MAX_FEEDBACK, MAX_FEEDBACK_ANSWER, MAX_LOOK, MAX_OPEN_FEEDBACK, MAX_OPTIONS,
    MIN_OPTIONS, NOT_A_PERMISSION, OpenFeedback, SetFeedbackAside, WithdrawFeedback,
    WithdrawParams,
};
use volee_proto::rpc::{self, RpcError};
use volee_proto::ui::Snapshot;
use volee_proto::waits::Lost;
use volee_store::{Asking, Ended, Feedback, NewFeedback, Store};

use super::{MAX_OPTION, Questions, stored};
use crate::actions::fix::typed_by_the_person;
use crate::acts::{caller_of, now_ms};
use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::handlers::{parse, respond};
use crate::letters::{self, cleaned};
use crate::missions::quoted;
use crate::server::Shared;
use crate::support::blocking;

/// Answers the methods about an opinion.
pub(crate) async fn dispatch(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    method: &str,
    params: Value,
) -> Result<Value, RpcError> {
    match method {
        AskFeedback::NAME => respond(ask(shared, peer, parse::<AskFeedback>(params)?).await),
        WithdrawFeedback::NAME => {
            respond(withdraw(shared, peer, parse::<WithdrawFeedback>(params)?).await)
        }
        SetFeedbackAside::NAME => {
            respond(set_aside(shared, peer, parse::<SetFeedbackAside>(params)?).await)
        }
        AnswerFeedback::NAME => {
            respond(answer(shared, peer, parse::<AnswerFeedback>(params)?).await)
        }
        OpenFeedback::NAME => {
            parse::<OpenFeedback>(params)?;
            respond(shared.questions.feedback())
        }
        other => Err(RpcError::new(
            rpc::METHOD_NOT_FOUND,
            format!("unknown method `{other}`"),
        )),
    }
}

// ---- the rules -----------------------------------------------------------------

/// The text of a demand.
fn asked(text: &str) -> Result<String, String> {
    let text = cleaned(text);
    let long = text.chars().count();
    match long {
        0 => Err("say what you would like an opinion on".to_owned()),
        _ if long > MAX_FEEDBACK => Err(format!(
            "the text has {long} characters, and {MAX_FEEDBACK} at most are shown: say it \
             shorter, and give the rest to look at"
        )),
        _ => Ok(text),
    }
}

/// The answers it offers: none, or enough to choose from.
fn offered(answers: &[String]) -> Result<Vec<String>, String> {
    let answers: Vec<String> = answers
        .iter()
        .map(|answer| one_line(answer))
        .filter(|answer| !answer.is_empty())
        .collect();
    if !answers.is_empty() && !(MIN_OPTIONS..=MAX_OPTIONS).contains(&answers.len()) {
        return Err(format!(
            "offer no answer, or from {MIN_OPTIONS} to {MAX_OPTIONS}: another one can always be \
             written"
        ));
    }
    if answers.iter().any(|a| a.chars().count() > MAX_OPTION) {
        return Err(format!(
            "an answer has at most {MAX_OPTION} characters: a few words are enough"
        ));
    }
    Ok(answers)
}

/// The subject, on one line. A blank one is none.
fn subject(about: Option<&str>) -> Result<Option<String>, String> {
    let about = about.map(one_line).filter(|about| !about.is_empty());
    match &about {
        Some(long) if long.chars().count() > MAX_ABOUT => Err(format!(
            "a subject has at most {MAX_ABOUT} characters: it is a name, not a sentence"
        )),
        _ => Ok(about),
    }
}

fn one_line(text: &str) -> String {
    let text = cleaned(text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a demand shows.
#[derive(Debug, PartialEq, Eq)]
enum Look {
    /// A web address, as it is.
    Address(String),
    /// A file, which may not exist, from the folder of who asks.
    File(PathBuf),
}

/// Reads what to look at. Nothing is opened: the person does it, and the address
/// is checked again then (ADR 0048).
fn look(shown: &str, folder: &Path) -> Result<Look, String> {
    let shown = shown.trim();
    if shown.chars().any(char::is_control) {
        return Err("what to look at has a character that cannot be shown".to_owned());
    }
    let scheme = shown.split_once("://").filter(|(scheme, _)| {
        !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if let Some((scheme, rest)) = scheme {
        address(scheme, rest)?;
        return Ok(Look::Address(shown.to_owned()));
    }
    let file = folder.join(shown);
    if !file.is_absolute() {
        return Err("volee does not know your folder: give the whole path of the file".to_owned());
    }
    Ok(Look::File(file))
}

/// Whether the address leads where it seems to, by the rules of the interface
/// that opens it.
fn address(scheme: &str, rest: &str) -> Result<(), String> {
    let web = ["http", "https"];
    if !web.iter().any(|known| scheme.eq_ignore_ascii_case(known)) {
        return Err(format!(
            "`{scheme}://` is not shown: give an http or https address, or the path of a file"
        ));
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    if host.contains('@') {
        return Err("this address has a name before its host: give it without".to_owned());
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._:[]".contains(c);
    if !host.chars().any(|c| c.is_ascii_alphanumeric()) || !host.chars().all(plain) {
        return Err("the host of this address is not plain letters".to_owned());
    }
    if !rest.chars().all(|c| c.is_ascii_graphic()) {
        return Err(
            "this address has a space or a letter that is not ASCII: percent-encode it".to_owned(),
        );
    }
    if scheme.len() + "://".len() + rest.len() > MAX_LOOK {
        return Err(format!("this address is longer than {MAX_LOOK} characters"));
    }
    Ok(())
}

/// The file to show, by its real path: a link changed later shows nothing else.
fn existing(file: &Path) -> Result<String, String> {
    let named = file.display();
    let real = file
        .canonicalize()
        .map_err(|error| format!("volee cannot find the file {named}: {error}"))?;
    if !real.is_file() {
        return Err(format!("{named} is not a file: name one file to look at"));
    }
    let real = real.to_str().filter(|p| !p.chars().any(char::is_control));
    real.map(str::to_owned)
        .ok_or_else(|| format!("the path of {named} has a character that cannot be shown"))
}

/// Which of the `open` demands of an agent it takes back.
fn taken_back(open: &[Feedback], about: Option<&str>) -> Result<i64, String> {
    let same = open.iter().find(|one| one.asked.about.as_deref() == about);
    match (same, open) {
        (Some(same), _) => Ok(same.id),
        (None, []) => Err("nothing to take back: you have no opinion asked for".to_owned()),
        // It named none, and there is no doubt.
        (None, [only]) if about.is_none() => Ok(only.id),
        (None, _) => Err(format!(
            "nothing was taken back: say which one, among {}",
            named(open.iter().map(|one| one.asked.about.as_deref()))
        )),
    }
}

/// Subjects, for a sentence.
fn named<'a>(subjects: impl Iterator<Item = Option<&'a str>>) -> String {
    subjects
        .map(|about| about.map_or("the one with no subject".to_owned(), |a| format!("`{a}`")))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Why what the person does with a demand comes too late.
fn too_late(ended: Option<Ended>) -> &'static str {
    match ended {
        Some(Ended::Answered) => "you already answered it",
        Some(Ended::Taken) => "your message to its agent was taken as the answer",
        Some(Ended::SetAside) => "you set it aside",
        Some(Ended::Withdrawn) => "its agent took it back",
        Some(Ended::Replaced) => {
            "its agent asked again on the same subject since: read the new one, nothing was sent"
        }
        Some(Ended::MissionClosed) => "its mission is closed",
        None => "volee does not know it",
    }
}

// ---- the methods -----------------------------------------------------------------

fn said(ok: bool, message: impl Into<String>) -> Acted {
    Acted {
        ok,
        message: message.into(),
    }
}

fn refused(why: &str) -> Acted {
    said(false, format!("refused: {why}"))
}

/// The session that calls, when it is one volee lists.
fn session_of(caller: Caller) -> Option<String> {
    match caller {
        Caller::Agent(session) => Some(session),
        Caller::Person | Caller::Unknown(_) => None,
    }
}

impl Questions {
    /// Stores a demand whose parts were read already.
    fn ask_feedback(&self, new: &NewFeedback) -> Result<Acted, DaemonError> {
        let asking = self.store().ask_feedback(new, MAX_OPEN_FEEDBACK)?;
        Ok(match asking {
            Asking::Stored { replaced, .. } => {
                self.changed.send_modify(|count| *count += 1);
                let again = if replaced.is_some() {
                    " It replaces what you had asked on this subject."
                } else {
                    ""
                };
                let answer = if new.session_id.is_some() {
                    "Their answer will reach you as a message."
                } else {
                    "Read their answer later with read_answers."
                };
                said(
                    true,
                    format!(
                        "The person sees it when they look.{again} Go on: nothing waits. {answer}"
                    ),
                )
            }
            Asking::TooMany(open) => refused(&format!(
                "you have {} open already: {}. Take one back, or ask again on one of them, which \
                 replaces it",
                open.len(),
                named(open.iter().map(Option::as_deref))
            )),
        })
    }

    /// The opinions asked for and still open.
    pub(crate) fn feedback(&self) -> Result<Vec<FeedbackCard>, DaemonError> {
        let store = self.store();
        let mut cards = Vec::new();
        for one in store.open_feedback()? {
            let mut card = card(one);
            let lost = store.opinion_lost(card.id)?;
            card.lost = lost.map(|(why, at)| Lost { why, at });
            cards.push(card);
        }
        Ok(cards)
    }

    /// The same for the interfaces, which show none rather than nothing at all.
    pub(crate) fn opinions(&self) -> Vec<FeedbackCard> {
        self.feedback().unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the opinions agents would like");
            Vec::new()
        })
    }

    /// Does `act` on the demand `id`, which works once: says `done`, or why it is
    /// too late.
    fn end(
        &self,
        id: i64,
        done: &str,
        act: impl FnOnce(&Store) -> Result<bool, volee_store::StoreError>,
    ) -> Result<Acted, DaemonError> {
        let store = self.store();
        if !act(&store)? {
            let ended = store.feedback(id)?.and_then(|one| one.ended);
            return Ok(said(false, too_late(ended.map(|(how, _)| how))));
        }
        drop(store);
        self.changed.send_modify(|count| *count += 1);
        Ok(said(true, done))
    }
}

fn card(one: Feedback) -> FeedbackCard {
    FeedbackCard {
        id: one.id,
        session_id: one.asked.session_id,
        asked_by: one.asked.asker.name,
        text: one.asked.text,
        look: one.asked.look,
        answers: one.asked.options,
        about: one.asked.about,
        since: one.asked.at,
        lost: None,
        typed: one.answer,
    }
}

/// `feedback.ask`.
async fn ask(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: FeedbackParams,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, None).await;
    let asker = match named_by(params.asker, &caller, &snapshot) {
        Ok(asker) => asker,
        Err(why) => return Ok(refused(&why)),
    };
    let params = FeedbackParams { asker, ..params };
    let read = move || read(params, session_of(caller));
    match blocking(read).await? {
        Ok(new) => shared.questions.ask_feedback(&NewFeedback {
            at: now_ms(),
            ..new
        }),
        Err(why) => Ok(refused(&why)),
    }
}

/// Who asks. A command gives no name: it is that of the agent that typed it, which
/// hears the answer in its session. One volee does not list could not hear it.
fn named_by(asker: Asker, caller: &Caller, snapshot: &Snapshot) -> Result<Asker, String> {
    if !asker.name.trim().is_empty() {
        return Ok(asker);
    }
    let doubt = match caller {
        Caller::Agent(session) => {
            let mut agents = snapshot.agents.iter();
            let agent = agents.find(|agent| agent.session_id == *session);
            let name = agent.map_or_else(|| session.chars().take(8).collect(), display_name);
            return Ok(Asker { name, ..asker });
        }
        Caller::Person => {
            return Err("an agent asks for an opinion, from its own session".to_owned());
        }
        Caller::Unknown(doubt) => doubt,
    };
    Err(format!(
        "volee cannot tell which agent asks: {doubt}. It lists the sessions of Claude Code: from \
         another AI, use `ask_feedback` of volee's MCP server"
    ))
}

/// The parts of a demand, each by its rule.
fn read(params: FeedbackParams, session_id: Option<String>) -> Result<NewFeedback, String> {
    let asker = stored(&params.asker);
    if asker.name.is_empty() {
        return Err("the asker needs a name".to_owned());
    }
    let shown = params.look.filter(|shown| !shown.trim().is_empty());
    let shown = shown.map(|shown| look(&shown, &params.asker.cwd));
    let look = match shown.transpose()? {
        Some(Look::Address(address)) => Some(address),
        Some(Look::File(file)) => Some(existing(&file)?),
        None => None,
    };
    Ok(NewFeedback {
        asker,
        session_id,
        text: asked(&params.text)?,
        look,
        options: offered(&params.answers)?,
        about: subject(params.about.as_deref())?,
        at: 0,
    })
}

/// `feedback.withdraw`: an agent, for what it asked itself.
async fn withdraw(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: WithdrawParams,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, None).await;
    let asker = match named_by(params.asker, &caller, &snapshot) {
        Ok(asker) => asker,
        Err(why) => return Ok(refused(&why)),
    };
    let session = session_of(caller);
    let about = match subject(params.about.as_deref()) {
        Ok(about) => about,
        Err(why) => return Ok(refused(&why)),
    };
    let questions = &shared.questions;
    let open = questions
        .store()
        .open_feedback_of(&stored(&asker), session.as_deref())?;
    let id = match taken_back(&open, about.as_deref()) {
        Ok(id) => id,
        Err(why) => return Ok(said(false, why)),
    };
    let at = now_ms();
    questions.end(
        id,
        "Taken back: the person no longer sees it.",
        move |store| store.end_feedback(id, Ended::Withdrawn, at),
    )
}

/// `feedback.set_aside`: the person, and nothing is sent.
async fn set_aside(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: FeedbackRef,
) -> Result<Acted, DaemonError> {
    let (caller, _) = caller_of(shared, peer, None).await;
    if let Err(why) = person_only(&caller, "sets aside what they were asked") {
        return Ok(said(false, why));
    }
    let at = now_ms();
    shared
        .questions
        .end(params.id, "Set aside: nothing was sent.", move |store| {
            store.end_feedback(params.id, Ended::SetAside, at)
        })
}

/// `feedback.answer`: the person, never a lead in their place.
async fn answer(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: FeedbackAnswer,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, None).await;
    if let Err(why) = person_only(&caller, "says what they think") {
        return Ok(said(false, why));
    }
    let words = cleaned(&params.answer);
    let long = words.chars().count();
    if long == 0 || long > MAX_FEEDBACK_ANSWER {
        return Ok(said(
            false,
            format!(
                "an answer has from 1 to {MAX_FEEDBACK_ANSWER} characters, and this has {long}"
            ),
        ));
    }
    let one = shared.questions.store().feedback(params.id)?;
    let open = one.filter(|one| one.ended.is_none());
    let to = open.and_then(|one| Some((one.asked.session_id.clone()?, one.asked)));
    let Some((session, asked)) = to else {
        // Its agent has no session in volee: it reads the answer with `read_answers`.
        let at = now_ms();
        return shared.questions.end(params.id, "Answered.", move |store| {
            store.answer_feedback(params.id, &words, at)
        });
    };
    let text = answer_text(&asked, &words);
    let letter = match letters::answer_to(shared, &snapshot, &session, text).await? {
        Ok(letter) => letter,
        Err(why) => return Ok(said(false, why)),
    };
    let answered = shared.questions.end(params.id, "Answered.", move |store| {
        let kept = store.answer_feedback_by(params.id, &words, &letter)?;
        Ok(kept.is_some())
    })?;
    if answered.ok {
        letters::knock(shared)?;
    }
    Ok(answered)
}

/// What an agent reads for an answer: the words of the person first, then what it
/// had asked and shown, since it went on with something else.
fn answer_text(asked: &NewFeedback, words: &str) -> String {
    let about = asked.about.as_ref();
    let about = about.map_or_else(String::new, |about| format!(" about `{about}`"));
    let shown = asked.look.as_ref();
    let shown = shown.map_or_else(String::new, |look| format!("\n\nYou showed: {look}"));
    format!(
        "Their answer to the opinion you asked for{about}:\n\n{words}\n\nYou had asked:\n{}{shown}\n\n\
         {NOT_A_PERMISSION}",
        quoted(&asked.text)
    )
}

// ---- a word of the person ----------------------------------------------------------

/// Whether the person typed `prompt` in the terminal of the agent, to tell it
/// something. What came through volee answers what volee knows, and a command says
/// nothing to the agent.
fn typed(prompt: &str) -> bool {
    let mut words = prompt.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    // `/clear`, and not the path of a file.
    let command = first
        .strip_prefix('/')
        .is_some_and(|rest| !rest.contains('/'));
    !command
        && !first.starts_with("<command-")
        && crate::waits::Opener::of(prompt, false).is_the_person()
        && typed_by_the_person(prompt).is_none()
}

/// What an agent reads with a word of the person that ended its demand `one`,
/// while `others` stay open.
pub(crate) fn taken_text(one: &Feedback, others: usize) -> String {
    let what = match &one.asked.about {
        Some(about) => format!("about `{about}`"),
        None => format!("\"{}\"", one.asked.text.lines().next().unwrap_or_default()),
    };
    let others = match others {
        0 => String::new(),
        1 => " The other one you asked for is still open.".to_owned(),
        many => format!(" The {many} others you asked for are still open."),
    };
    format!(
        "volee takes this message of the person as their answer to the opinion you asked for, \
         {what}: they no longer see it. If they speak of something else, ask again.{others}"
    )
}

/// The person may have just spoken to `session` in its terminal: what it asked
/// last ends with that, and these are the words that tell it. `None` when nothing
/// ends.
pub(crate) fn heard(store: &Store, session: &str, prompt: &str, at: i64) -> Option<String> {
    if !typed(prompt) {
        return None;
    }
    let taken = store.take_feedback(session, at).unwrap_or_else(|error| {
        tracing::warn!(%error, "cannot end an opinion the person answered in a terminal");
        None
    });
    taken.map(|(one, others)| taken_text(&one, others))
}

#[cfg(test)]
mod tests;
