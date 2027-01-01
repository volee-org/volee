//! What a finished work is, in three parts (ADR 0090), for To review: what
//! was asked, what the agent says it did, and what volee checked itself. Each
//! part says whose word it is: an agent's report is its word, not a proof.
//!
//! The daemon writes the parts (`change.summary`); they are read for the work
//! under the cursor, and again when that work changes.

use volee_proto::change::{Told, WorkSummary};
use volee_proto::ui::Place;

use super::items::{Item, Kind};
use super::spans::{Line, Span, lines, soft, span};
use crate::act::Call;
use crate::act::draw::honest;
use crate::app::{App, Effect};
use crate::draw::age;
use crate::drawer::Drawer;
use crate::theme::{self, bold, fg};

/// The three parts of one work, as they were read.
#[derive(Clone, Debug)]
pub(crate) struct Known {
    /// The session they are of.
    pub(crate) session: String,
    /// What its work was then ([`App::work_mark`]): another mark, and they are
    /// read again.
    pub(crate) mark: String,
    /// The parts, or why the daemon could not give them.
    pub(crate) read: Result<Box<WorkSummary>, String>,
}

/// What ↵ does, said under the three parts.
pub(super) const ONE_PLACE: &str = "One place to read: ↵ opens the review window, as d does. The \
                                    review is ended there, with d.";

impl App {
    /// Whether `session` has a finished work with a change: what the three
    /// parts are about. A result of a mission has none.
    pub(crate) fn has_parts(&self, session: &str) -> bool {
        self.agent(session)
            .is_some_and(|agent| agent.finished && agent.place != Place::Mission)
    }

    /// The finished work under the cursor of To review whose parts are not
    /// the ones held.
    pub(crate) fn summary_wanted(&self) -> Option<String> {
        if !self.drawn(Drawer::ToReview) {
            return None;
        }
        let session = self.selected.as_deref()?;
        let agent = self.agent(session).filter(|_| self.has_parts(session))?;
        let mark = Self::work_mark(agent);
        let held = (self.act.summary.as_ref())
            .is_some_and(|held| held.session == session && held.mark == mark);
        (!held).then(|| session.to_owned())
    }

    /// Asks for them, when they are wanted.
    pub(crate) fn read_summary(&mut self) -> Option<Effect> {
        let session = self.summary_wanted()?;
        Some(Effect::Call(Call::Summary(session)))
    }

    /// The daemon answered. What comes late, for a work the cursor left, is
    /// dropped.
    pub(crate) fn summary_read(&mut self, session: String, read: Result<Box<WorkSummary>, String>) {
        if self.selected.as_deref() != Some(session.as_str()) {
            return;
        }
        let Some(mark) = self.agent(&session).map(Self::work_mark) else {
            return;
        };
        self.act.summary = Some(Box::new(Known {
            session,
            mark,
            read,
        }));
    }

    /// The parts held for `session`.
    pub(crate) fn summary_of(&self, session: &str) -> Option<&Known> {
        (self.act.summary.as_deref()).filter(|held| held.session == session)
    }

    /// The whole request of the work of `session`, when it is known.
    pub(crate) fn request_of(&self, session: &str) -> Option<&Told> {
        let read = self.summary_of(session)?.read.as_ref().ok()?;
        read.asked.as_ref()
    }
}

/// The name of a part, then who stands behind it, on as many lines as it
/// takes in `width` columns.
fn title(out: &mut Vec<Line>, name: &str, says: &str, width: usize) {
    const NAME: usize = 10;
    let said = lines(says, width.saturating_sub(NAME).max(12));
    for (at, line) in said.into_iter().enumerate() {
        let head = if at == 0 { name } else { "" };
        out.push(Line::of(vec![
            span(format!("{head:<NAME$}"), bold(theme::TEXT)),
            span(line, fg(theme::DIM)),
        ]));
    }
}

fn body(out: &mut Vec<Line>, words: &str, width: usize, style: ratatui::style::Style) {
    for line in lines(&honest(words), width.saturating_sub(2)) {
        out.push(Line::of(vec![span("  ", soft()), span(line, style)]));
    }
}

/// Whose request it is, and when: the one rule of `Told::whose`.
fn by(app: &App, told: &Told) -> String {
    let ago = told.at.map(|at| format!("{} ago", age(app.now - at)));
    honest(&told.whose().says(ago.as_deref()))
}

/// ASKED: one sentence, and how to read all of it.
fn asked(app: &App, told: Option<&Told>, width: usize, out: &mut Vec<Line>) {
    let Some(told) = told else {
        title(out, "ASKED", "volee has no request for this agent", width);
        return;
    };
    title(out, "ASKED", &by(app, told), width);
    // In the quotation marks of the language the person chose.
    let language = app
        .snapshot
        .language
        .as_ref()
        .map(|language| language.value.as_str());
    let said = volee_proto::said::Said::for_language(language);
    let quoted = said.quoted(told.shown());
    body(out, &quoted, width, fg(theme::TEXT));
    let all = told.whole.lines().filter(|line| !line.trim().is_empty());
    let count = all.count();
    let more = match &told.line {
        Some(line) if !told.own_words() => format!(
            "said again in {} by {} · v the whole request, as it was written",
            honest(&line.language),
            honest(&line.by)
        ),
        _ if told.whole.trim() == told.sentence.trim() => "all of it, as it was written".to_owned(),
        _ if count < 2 => "its first sentence · v the whole request, as it was written".to_owned(),
        _ => {
            format!("the first sentence of {count} lines · v the whole request, as it was written")
        }
    };
    body(out, &more, width, fg(theme::DIM));
    if let Some(back) = told.line.as_ref().and_then(|line| line.came_back.as_ref()) {
        body(out, &back.says(), width, fg(theme::DIM));
    }
}

/// DONE: what the agent said, which is its word.
fn done(name: &str, told: &[Told], width: usize, out: &mut Vec<Line>) {
    if told.is_empty() {
        title(out, "DONE", "it said nothing volee can read", width);
        return;
    }
    let says = format!("what {name} said in its last report · its word, not a proof");
    title(out, "DONE", &says, width);
    for told in told {
        // The marks of its code are taken off, as in the review window: the
        // names stay, and its conversation has them as they were written.
        body(out, &told.shown().replace('`', ""), width, fg(theme::TEXT));
    }
    let short = told
        .iter()
        .any(|told| told.whole.trim() != told.shown().trim());
    if short {
        let how = "the start of what it said · o its conversation";
        body(out, how, width, fg(theme::DIM));
    }
}

/// One fact of TO KNOW under its name. What does not fit in `width` goes on
/// under it, word by word, each in its colour: nothing of it is cut.
fn fact(out: &mut Vec<Line>, name: &str, spans: Vec<Span>, width: usize) {
    const NAME: usize = 16;
    let room = width.saturating_sub(NAME).max(8);
    let head = |first: bool| {
        let name = if first { name } else { "" };
        span(format!("  {name:<14}"), fg(theme::DIM))
    };
    let mut line = vec![head(true)];
    let mut used = 0;
    for (text, style) in spans {
        for word in text.split_inclusive(' ') {
            let mut word = word;
            // A name longer than the line is cut where the line ends.
            loop {
                let wide = word.trim_end().chars().count();
                if used + wide <= room {
                    break;
                }
                if used > 0 {
                    out.push(Line::of(std::mem::replace(&mut line, vec![head(false)])));
                    used = 0;
                    word = word.trim_start();
                    continue;
                }
                let at = word
                    .char_indices()
                    .nth(room)
                    .map_or(word.len(), |(at, _)| at);
                line.push(span(&word[..at], style));
                out.push(Line::of(std::mem::replace(&mut line, vec![head(false)])));
                word = &word[at..];
            }
            if !word.is_empty() {
                used += word.chars().count();
                line.push(span(word, style));
            }
        }
    }
    out.push(Line::of(line));
}

fn count(n: u32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// TO KNOW: what volee checked itself, from its values.
fn know(app: &App, item: &Item, summary: &WorkSummary, width: usize, out: &mut Vec<Line>) {
    title(out, "TO KNOW", "what volee checked itself", width);
    let facts = &summary.facts;
    let text = |words: String| vec![span(words, fg(theme::TEXT))];
    match super::request::proof(app, item) {
        Some((proof, _)) => {
            // Then what the daemon says of it: the command, when, at which
            // commit. How to declare a check is said where a work is open.
            let says = app
                .agent(&item.session)
                .and_then(|agent| agent.proof.as_ref());
            let rest = says
                .and_then(|proof| proof.says.split_once(':'))
                .map(|(_, rest)| {
                    rest.split(" (")
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_owned()
                })
                .filter(|rest| !rest.is_empty());
            let mut line = vec![proof];
            if let Some(rest) = rest {
                line.push(span(format!("   {}", honest(&rest)), fg(theme::DIM)));
            }
            fact(out, "check", line, width);
        }
        None => fact(
            out,
            "check",
            text("volee knows no check for this work".to_owned()),
            width,
        ),
    }
    let counts = crate::draw::Counts::new(facts.counts.added, facts.counts.removed);
    let mut size = super::request::counts_spans(counts);
    let mut rest = format!(
        " · {} · {}",
        count(facts.counts.files, "file"),
        count(facts.commits, "commit")
    );
    if let Some(parts) = facts.parts.filter(|parts| *parts > 1) {
        rest = format!("{rest} · {parts} parts");
    }
    if facts.counts.edited > 0 {
        rest = format!("{rest} · {} edited, not committed", facts.counts.edited);
    }
    size.push(span(rest, fg(theme::TEXT)));
    fact(out, "size", size, width);
    if facts.to_read > 0 {
        let read = format!(
            "{} of {} read",
            facts.counts.read,
            count(facts.to_read, "file")
        );
        fact(out, "your reading", text(read), width);
    }
    if let Some(start) = &facts.start {
        let group = facts.start_group.unwrap_or_default().title().to_lowercase();
        fact(
            out,
            "start with",
            text(format!("{} ({group})", honest(start))),
            width,
        );
    }
    if let Some(approved) = &facts.approved {
        fact(out, "approval", text(approved.says()), width);
    }
}

/// The three parts of the finished work of `item`, in `width` columns. None
/// for what has no change to read: a result of a mission keeps its choices.
pub(super) fn parts(app: &App, item: &Item, width: usize) -> Option<Vec<Line>> {
    if item.kind != Kind::ToRead || !app.has_parts(&item.session) {
        return None;
    }
    let mut out = Vec::new();
    // What the work is about, then why it is here when an approval says so.
    out.push(Line::of(vec![span(item.title.clone(), bold(theme::TEXT))]));
    if let Some(why) = state(app, &item.session) {
        out.push(Line::of(vec![why]));
    }
    out.push(Line::default());
    let summary = match app.summary_of(&item.session).map(|held| &held.read) {
        Some(Ok(summary)) => summary,
        Some(Err(why)) => {
            title(
                &mut out,
                "ASKED",
                "volee could not read what this work is",
                width,
            );
            body(&mut out, why, width, fg(theme::DIM));
            return Some(out);
        }
        None => {
            title(&mut out, "ASKED", "reading what this work is…", width);
            return Some(out);
        }
    };
    asked(app, summary.asked.as_ref(), width, &mut out);
    out.push(Line::default());
    done(&item.name, &summary.done, width, &mut out);
    out.push(Line::default());
    know(app, item, summary, width, &mut out);
    for note in &summary.notes {
        body(&mut out, note, width, fg(theme::DIM));
    }
    Some(out)
}

/// What an approval says of the work of `session`: approved, or back and why.
pub(super) fn state(app: &App, session: &str) -> Option<Span> {
    let review = app.agent(session)?.to_review.as_ref()?;
    let why = honest(review.why.as_deref()?);
    // "back: <why>", as the review window says it: this is To review.
    let back = why
        .strip_prefix("back in To review: ")
        .map(|why| format!("back: {why}"));
    Some(if review.waits {
        span(format!("↺ {}", back.unwrap_or(why)), fg(theme::PEACH))
    } else {
        span(format!("✓ {why}"), fg(theme::GREEN))
    })
}

/// The whole request of `item`, as it was written: what `v` shows.
pub(super) fn whole_request(app: &App, item: &Item, width: usize) -> Vec<Line> {
    let mut out = vec![Line::of(vec![span(item.title.clone(), bold(theme::TEXT))])];
    out.push(Line::default());
    let Some(told) = app.request_of(&item.session) else {
        title(
            &mut out,
            "ASKED",
            "volee has no request for this agent",
            width,
        );
        return out;
    };
    title(&mut out, "ASKED", &by(app, told), width);
    out.push(Line::default());
    for paragraph in told.whole.lines() {
        if paragraph.trim().is_empty() {
            out.push(Line::default());
        } else {
            body(&mut out, paragraph, width, fg(theme::TEXT));
        }
    }
    if told.cut {
        out.push(Line::default());
        body(
            &mut out,
            "volee keeps only this start of it",
            width,
            fg(theme::DIM),
        );
    }
    out.push(Line::default());
    body(
        &mut out,
        "v or esc: back to the three parts",
        width,
        fg(theme::DIM),
    );
    out
}
