//! The remarks of the person in the review window (ADR 0086, point 5).
//!
//! `c` writes one on the line under the cursor, or on the file when the
//! cursor is on no line, and `C` on the whole change. It is a draft: the
//! daemon keeps it (`change.remark`) and nothing leaves. `s` sends every
//! draft together as one fix request, and asks first: the daemon says what
//! would leave (`change.send` with no text), the window shows it word for
//! word, and only the person's yes sends it, by giving that same text back.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use volee_proto::change::{
    Anchor, Line, LineKind, Remark, RemarkParams, RemarkState, Remarks, RemarksParams, SendParams,
    Sending, Side,
};

use super::diff::Row;
use super::tree::Stop;
use super::{Got, Window};
use crate::act::Call;
use crate::app::{App, Effect, Overlay};
use crate::draw::put;
use crate::draw::windows::{foot, split_columns, window as small_window, wrap};
use crate::theme::{self, bold, fg};

/// What the box of a remark says under the text.
const A_DRAFT: &str = "It is kept as a draft. Nothing reaches the agent until you send every \
                       remark together, with s.";

/// What is asked of the daemon about the remarks of a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Every remark of the branch (`change.remarks`).
    Read(RemarksParams),
    /// A draft to keep, to change or to remove (`change.remark`).
    Write(RemarkParams),
    /// What the drafts would send, or, with the text the person agreed to,
    /// the send itself (`change.send`).
    Send(SendParams),
}

impl Asked {
    /// The agent whose work it is about.
    pub fn session(&self) -> &str {
        match self {
            Self::Read(asked) => &asked.session_id,
            Self::Write(asked) => &asked.session_id,
            Self::Send(asked) => &asked.session_id,
        }
    }
}

/// What the daemon answered, or why it did not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// To [`Asked::Read`] and to [`Asked::Write`].
    Remarks(Result<Remarks, String>),
    /// To [`Asked::Send`].
    Sending(Result<Sending, String>),
}

/// A remark being written, in its box.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Writing {
    /// The draft it changes; none, a new one.
    number: Option<u32>,
    anchor: Anchor,
    pub(crate) text: String,
    /// What it said when the box opened.
    was: String,
    /// The send is asked again once it is kept: it was written from there.
    then_send: bool,
}

/// Where the send of the drafts is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Send {
    /// The daemon is asked what would leave.
    Asked,
    /// What would leave is shown, and the person chooses.
    Shown {
        text: String,
        count: u32,
        choice: usize,
        top: usize,
    },
    /// The person said yes: the fix request is on its way.
    Leaving { count: u32 },
}

/// "1 remark", "3 remarks".
pub(super) fn counted(count: usize) -> String {
    if count == 1 {
        "1 remark".to_owned()
    } else {
        format!("{count} remarks")
    }
}

/// Where a remark is, in a few words.
pub(super) fn place(anchor: &Anchor) -> String {
    match anchor {
        Anchor::Change | Anchor::Unknown => "the whole change".to_owned(),
        Anchor::File { path } => format!("{path}, the whole file"),
        Anchor::Line {
            path,
            side,
            line,
            last,
            ..
        } => {
            let lines = match last {
                Some(last) if last > line => format!("{line}-{last}"),
                _ => line.to_string(),
            };
            let old = if matches!(side, Side::Old) {
                ", as it was"
            } else {
                ""
            };
            format!("{path}:{lines}{old}")
        }
    }
}

/// Whether two remarks would be on the same place.
fn same_place(one: &Anchor, other: &Anchor) -> bool {
    match (one, other) {
        (Anchor::Change, Anchor::Change) => true,
        (Anchor::File { path: one }, Anchor::File { path: other }) => one == other,
        (
            Anchor::Line {
                path: one,
                side: a,
                line: first,
                ..
            },
            Anchor::Line {
                path: other,
                side: b,
                line: second,
                ..
            },
        ) => one == other && a == b && first == second,
        _ => false,
    }
}

/// Whether `anchor` is on `line` of the file `path`.
fn on(anchor: &Anchor, path: &str, line: &Line) -> bool {
    let Anchor::Line {
        path: its,
        side,
        line: first,
        last,
        ..
    } = anchor
    else {
        return false;
    };
    let number = match side {
        Side::Old if line.kind == LineKind::Removed => line.old,
        Side::New if line.kind != LineKind::Removed => line.new,
        _ => None,
    };
    its == path && number.is_some_and(|number| (*first..=last.unwrap_or(*first)).contains(&number))
}

/// Where a remark on `line` of the file `path` is kept: a removed line is
/// counted in the old file, every other one in the new.
fn anchor_of(path: &str, line: &Line) -> Option<Anchor> {
    let (side, number) = if line.kind == LineKind::Removed {
        (Side::Old, line.old?)
    } else {
        (Side::New, line.new?)
    };
    Some(Anchor::Line {
        path: path.to_owned(),
        side,
        line: number,
        last: None,
        quoted: line.text.clone(),
    })
}

impl Window {
    /// How many drafts there are: what `s` would send.
    pub(super) fn drafts(&self) -> usize {
        let drafts = self.remarks.iter();
        drafts
            .filter(|remark| remark.state == RemarkState::Draft)
            .count()
    }

    /// Whether a remark that is not closed is on the file `path`.
    pub(super) fn remarked(&self, path: &str) -> bool {
        self.remarks
            .iter()
            .any(|remark| remark.state != RemarkState::Closed && remark.anchor.path() == Some(path))
    }

    /// The remark on `line` of the file `path`, when there is one.
    pub(super) fn remark_on(&self, path: &str, line: &Line) -> Option<&Remark> {
        let mut remarks = self.remarks.iter();
        remarks.find(|remark| on(&remark.anchor, path, line))
    }

    /// The line of the diff the cursor is on, with the path of its file.
    fn line_here(&self) -> Option<(&str, &Line)> {
        let file = self.shown()?;
        if self.folded(file) {
            return None;
        }
        let Some(Got::Read(read)) = self.read.get(&file.path) else {
            return None;
        };
        let at = match read.rows(self.two).rows.get(self.line)? {
            Row::Line { at, .. } => *at,
            // The new line first: it is the one the agent can still change.
            Row::Pair { old, new, .. } => (*new).or(*old)?,
            _ => return None,
        };
        let line = read.diff.hunks.get(at.hunk)?.lines.get(at.line)?;
        Some((file.path.as_str(), line))
    }

    /// The remark under the cursor of the diff, when there is one.
    pub(super) fn remark_here(&self) -> Option<&Remark> {
        let (path, line) = self.line_here()?;
        self.remark_on(path, line)
    }

    /// Where `c` would write: the file under the cursor of the tree, else
    /// the line under the cursor of the diff, else the file shown.
    fn here(&self, on_the_tree: bool) -> Option<Anchor> {
        if on_the_tree {
            let Some(Stop::File(place)) = self.at else {
                return None;
            };
            let path = self.files().get(place)?.path.clone();
            return Some(Anchor::File { path });
        }
        if let Some((path, line)) = self.line_here()
            && let Some(anchor) = anchor_of(path, line)
        {
            return Some(anchor);
        }
        let path = self.shown()?.path.clone();
        Some(Anchor::File { path })
    }

    /// `c`, or `C` for the whole change: opens the box of a remark.
    pub(super) fn remark(&mut self, on_the_tree: bool, whole: bool) {
        if self.tree.is_none() {
            self.said = Some("The change is not read yet: there is nothing to remark on.".into());
            return;
        }
        let anchor = if whole {
            Some(Anchor::Change)
        } else {
            self.here(on_the_tree)
        };
        match anchor {
            Some(anchor) => self.write_at(anchor, false),
            None => {
                self.said =
                    Some("Choose a file: c writes a remark on it, C on the whole change.".into());
            }
        }
    }

    /// Opens the box at `anchor`, on the draft that is already there or on a
    /// new one.
    fn write_at(&mut self, anchor: Anchor, then_send: bool) {
        if self.keeping.is_some() {
            self.said = Some("A remark is being kept by the daemon: one moment.".to_owned());
            return;
        }
        let mut drafts = self.remarks.iter();
        let there = drafts.find(|remark| {
            remark.state == RemarkState::Draft && same_place(&remark.anchor, &anchor)
        });
        let (number, text) = there.map_or((None, String::new()), |remark| {
            (Some(remark.number), remark.text.clone())
        });
        self.writing = Some(Writing {
            number,
            anchor,
            was: text.clone(),
            text,
            then_send,
        });
    }

    /// A key while a remark is written: every letter is one of its words.
    pub(super) fn remark_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let writing = self.writing.as_mut()?;
        match key.code {
            KeyCode::Char(typed) => writing.text.push(typed),
            KeyCode::Backspace => {
                writing.text.pop();
            }
            KeyCode::Enter | KeyCode::Esc => {
                let writing = self.writing.take()?;
                return self.keep_draft(writing, key.code == KeyCode::Enter);
            }
            _ => {}
        }
        None
    }

    /// Text pasted while a remark is written: its words, never a key.
    pub(super) fn pasted(&mut self, text: &str) -> bool {
        let Some(writing) = &mut self.writing else {
            return false;
        };
        let clean = text.chars().map(|typed| match typed {
            '\n' => '\n',
            typed if typed.is_control() => ' ',
            typed => typed,
        });
        writing.text.extend(clean);
        true
    }

    /// The box is closed: what was written is kept by the daemon, as a draft.
    /// `enter` on an emptied draft removes it; `esc` never removes one.
    fn keep_draft(&mut self, writing: Writing, enter: bool) -> Option<Effect> {
        let text = writing.text.trim();
        if text == writing.was.trim() {
            self.said = Some(match writing.number {
                Some(number) => format!("Remark {number} stays as it was."),
                None => "Nothing written: no remark.".to_owned(),
            });
            return if writing.then_send && enter {
                self.ask_send()
            } else {
                None
            };
        }
        if let (true, false, Some(number)) = (text.is_empty(), enter, writing.number) {
            self.said = Some(format!(
                "Remark {number} stays as it was: ↵ on an empty text removes it."
            ));
            return None;
        }
        let params = RemarkParams {
            session_id: self.session.clone(),
            number: writing.number,
            anchor: writing.anchor.clone(),
            text: text.to_owned(),
            commit: self.tree.as_ref().map(|tree| tree.to.clone()),
        };
        self.keeping = Some(writing);
        Some(Effect::Call(Call::Remarks(Box::new(Asked::Write(params)))))
    }

    /// `s`: asks the daemon what the drafts would send. Nothing leaves.
    pub(super) fn ask_send(&mut self) -> Option<Effect> {
        if self.keeping.is_some() {
            self.said = Some("A remark is being kept by the daemon: one moment.".to_owned());
            return None;
        }
        if self.remarks_read && self.drafts() == 0 {
            self.said = Some(
                "There is no remark to send: c writes one on this line, C on the whole change."
                    .to_owned(),
            );
            return None;
        }
        self.send = Some(Send::Asked);
        let params = SendParams {
            session_id: self.session.clone(),
            text: None,
        };
        Some(Effect::Call(Call::Remarks(Box::new(Asked::Send(params)))))
    }

    fn not_yet(&mut self) {
        self.send = None;
        let drafts = self.drafts();
        let stay = if drafts == 1 {
            "stays a draft"
        } else {
            "stay drafts"
        };
        self.said = Some(format!("Not sent: {} {stay}.", counted(drafts)));
    }

    /// A key while the send is asked: it chooses, and only `↵` on the first
    /// choice sends.
    pub(super) fn send_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let closes = matches!(key.code, KeyCode::Esc | KeyCode::Char('q'));
        let chosen = match &mut self.send {
            Some(Send::Shown { choice, top, .. }) => {
                match key.code {
                    KeyCode::Char('1') => *choice = 0,
                    KeyCode::Char('2') => *choice = 1,
                    KeyCode::Char('3') => *choice = 2,
                    KeyCode::Up | KeyCode::Char('k') => *choice = choice.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => *choice = (*choice + 1).min(2),
                    KeyCode::PageDown => *top += 5,
                    KeyCode::PageUp => *top = top.saturating_sub(5),
                    _ => {}
                }
                (key.code == KeyCode::Enter).then_some(*choice)
            }
            // What was asked of the daemon is dropped when it comes.
            Some(Send::Asked) if closes => {
                self.send = None;
                self.said = Some("Not sent.".to_owned());
                return None;
            }
            // It left with the person's yes: no key takes it back.
            Some(Send::Leaving { .. }) => {
                self.said = Some("The fix request is leaving: one moment.".to_owned());
                return None;
            }
            _ => return None,
        };
        match chosen {
            Some(0) => {
                let Some(Send::Shown { text, count, .. }) = self.send.take() else {
                    return None;
                };
                self.send = Some(Send::Leaving { count });
                let params = SendParams {
                    session_id: self.session.clone(),
                    text: Some(text),
                };
                return Some(Effect::Call(Call::Remarks(Box::new(Asked::Send(params)))));
            }
            Some(1) => {
                self.send = None;
                self.write_at(Anchor::Change, true);
            }
            Some(_) => self.not_yet(),
            None if closes => self.not_yet(),
            None => {}
        }
        None
    }

    /// The daemon answered to a draft that was written.
    fn kept(&mut self, wrote: &RemarkParams, kept: Result<Remarks, String>) -> bool {
        let writing = self.keeping.take();
        let why = match kept {
            Ok(kept) if kept.ok => {
                self.remarks_read = true;
                self.remarks = kept.remarks;
                let number = wrote.number.or_else(|| {
                    let drafts = self.remarks.iter();
                    drafts
                        .filter(|remark| remark.state == RemarkState::Draft)
                        .map(|remark| remark.number)
                        .max()
                });
                let number = number.map_or(String::new(), |number| format!(" {number}"));
                let said = if wrote.text.is_empty() {
                    format!("Remark{number} removed.")
                } else {
                    format!(
                        "Remark{number} kept as a draft. Nothing left: s sends every draft together."
                    )
                };
                self.said = Some(
                    kept.note
                        .map_or(said.clone(), |note| format!("{said} {note}")),
                );
                return writing.is_some_and(|writing| writing.then_send);
            }
            Ok(refused) => refused
                .note
                .unwrap_or_else(|| "the daemon refused it".to_owned()),
            Err(why) => why,
        };
        // Its words come back in their box: they are the person's.
        if self.writing.is_none() && self.send.is_none() {
            self.writing = writing;
        }
        self.said = Some(format!("NOT kept: {why}"));
        false
    }

    /// The daemon answered to `s`, or to the person's yes.
    fn sending(&mut self, agreed: bool, answer: Result<Sending, String>) {
        let asked = self.send == Some(Send::Asked);
        match (agreed, answer) {
            // What would leave: shown, unless the person gave up meanwhile.
            (false, Ok(would)) if would.ok => {
                self.remarks_read = true;
                self.remarks = would.remarks;
                if asked {
                    self.send = Some(Send::Shown {
                        text: would.text,
                        count: would.count,
                        choice: 0,
                        top: 0,
                    });
                }
            }
            (false, answer) => {
                if asked {
                    self.send = None;
                }
                self.said = Some(match answer {
                    Ok(would) => would
                        .message
                        .unwrap_or_else(|| "There is no remark to send.".to_owned()),
                    Err(why) => format!("The daemon did not say what would leave: {why}"),
                });
            }
            (true, Ok(done)) => {
                self.send = None;
                let message = done.message.unwrap_or_default();
                if done.sent {
                    self.remarks = done.remarks;
                    let count = usize::try_from(done.count).unwrap_or(usize::MAX);
                    self.said = Some(
                        format!("{} sent as one fix request. {message}", counted(count))
                            .trim_end()
                            .to_owned(),
                    );
                } else {
                    if !done.remarks.is_empty() {
                        self.remarks = done.remarks;
                    }
                    self.said = Some(if message.is_empty() {
                        "NOT sent. The remarks stay drafts.".to_owned()
                    } else {
                        message
                    });
                }
            }
            (true, Err(why)) => {
                self.send = None;
                self.said = Some(format!(
                    "volee does not know whether the remarks left: {why}. Look at the agent \
                     before you send them again."
                ));
            }
        }
    }
}

impl App {
    /// The daemon answered about the remarks. An answer for a window that
    /// was closed is dropped, but never in silence when words of the person
    /// were not kept, or when something left.
    pub(crate) fn remarks_answered(&mut self, asked: &Asked, answer: Answer) -> Option<Effect> {
        let open = self.overlay == Some(Overlay::Review) || self.review.away;
        if !open || self.review.session != asked.session() {
            let said = match (asked, answer) {
                (Asked::Write(wrote), Answer::Remarks(kept)) => match kept {
                    Ok(kept) if kept.ok => None,
                    Ok(refused) => Some((refused.note.unwrap_or_default(), &wrote.text)),
                    Err(why) => Some((why, &wrote.text)),
                }
                .map(|(why, text)| format!("Your remark was NOT kept ({why}): {text}")),
                (Asked::Send(sent), Answer::Sending(done)) if sent.text.is_some() => {
                    Some(match done {
                        Ok(done) if done.sent => {
                            format!("Your remarks left. {}", done.message.unwrap_or_default())
                        }
                        Ok(done) => done
                            .message
                            .unwrap_or_else(|| "Your remarks were NOT sent.".to_owned()),
                        Err(why) => format!(
                            "volee does not know whether your remarks left: {why}. Look at the \
                             agent before you send them again."
                        ),
                    })
                }
                _ => None,
            };
            if let Some(said) = said {
                self.say(said);
            }
            return None;
        }
        let window = &mut *self.review;
        let mut then_send = false;
        match (asked, answer) {
            (Asked::Read(_), Answer::Remarks(Ok(read))) => {
                window.remarks_read = true;
                window.remarks = read.remarks;
                window.said = read.note;
            }
            (Asked::Read(_), Answer::Remarks(Err(why))) => {
                window.said = Some(format!("Your remarks were not read: {why}"));
            }
            (Asked::Write(wrote), Answer::Remarks(kept)) => then_send = window.kept(wrote, kept),
            (Asked::Send(sent), Answer::Sending(answer)) => {
                window.sending(sent.text.is_some(), answer);
            }
            _ => {}
        }
        let effect = if then_send { window.ask_send() } else { None };
        self.review_says();
        effect.or_else(|| self.next_review())
    }

    /// Text pasted over the window: the words of the remark being written.
    /// False when no remark is written, and the paste is for something else.
    pub(crate) fn review_paste(&mut self, pasted: &str) -> bool {
        self.overlay == Some(Overlay::Review) && self.review.pasted(pasted)
    }
}

fn rows(lines: usize) -> u16 {
    u16::try_from(lines).unwrap_or(u16::MAX)
}

/// `line` in lines of `width` columns, word for word: what goes on keeps the
/// indent of its first line.
fn hard(line: &str, width: usize) -> Vec<String> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let indent = indent.min(width / 2);
    let mut rest = &line[indent..];
    let mut lines = Vec::new();
    while !rest.is_empty() {
        let (mut head, mut tail) = split_columns(rest, width.saturating_sub(indent).max(1));
        // Between two words where there is a space to break at: every
        // character stays, the space at the end of its line.
        if !tail.is_empty()
            && !tail.starts_with(' ')
            && let Some(at) = head.rfind(' ')
            && at > 0
        {
            (head, tail) = rest.split_at(at + 1);
        }
        lines.push(format!("{}{head}", " ".repeat(indent)));
        rest = tail;
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Writes `lines` from the top of `inside`, as many as fit above its foot.
fn write(buffer: &mut Buffer, inside: Rect, lines: &[(String, Style)]) {
    let room = inside.width.saturating_sub(4);
    let end = inside.bottom().saturating_sub(1);
    for (y, (line, style)) in (inside.y..end).zip(lines) {
        put(buffer, inside.x + 2, y, room, line, *style);
    }
}

/// The box of the remark being written.
fn the_box(buffer: &mut Buffer, area: Rect, writing: &Writing) {
    let width = area.width.saturating_sub(4).min(100);
    let room = usize::from(width.saturating_sub(6)).max(8);
    let mut lines: Vec<(String, Style)> = Vec::new();
    if let Anchor::Line { quoted, .. } = &writing.anchor {
        let quoted = format!("> {}", quoted.trim_end());
        let (shown, _) = split_columns(&quoted, room);
        lines.push((shown.to_owned(), fg(theme::DIM)));
        lines.push((String::new(), Style::new()));
    }
    let typed = format!("{}▏", writing.text);
    let mut text: Vec<String> = typed
        .split('\n')
        .flat_map(|line| hard(line, room))
        .collect();
    // The end is what is being typed: it stays in sight.
    let most = usize::from(area.height.saturating_sub(12)).max(2);
    if text.len() > most {
        text.drain(..text.len() - most);
    }
    lines.extend(text.into_iter().map(|line| (line, fg(theme::TEXT))));
    lines.push((String::new(), Style::new()));
    lines.extend(
        wrap(A_DRAFT, room)
            .into_iter()
            .map(|line| (line, fg(theme::DIM))),
    );
    let name = match writing.number {
        Some(number) => format!("Remark {number}"),
        None => "New remark".to_owned(),
    };
    let title = format!("{name} · {}", place(&writing.anchor));
    let inside = small_window(buffer, area, width, rows(lines.len() + 2), title.as_str());
    write(buffer, inside, &lines);
    foot(
        buffer,
        inside,
        "↵ keep the draft   esc back, the draft stays",
    );
}

/// What the first choice of the send says.
fn send_words(count: u32) -> String {
    match count {
        1 => "Send it".to_owned(),
        2 => "Send both".to_owned(),
        count => format!("Send all {count}"),
    }
}

/// What would leave, word for word, and the choice.
fn the_send(buffer: &mut Buffer, area: Rect, name: &str, send: &mut Send) {
    let width = area.width.saturating_sub(4).min(108);
    let room = usize::from(width.saturating_sub(6)).max(8);
    let (text, count, choice, top) = match send {
        Send::Asked => {
            let inside = small_window(buffer, area, width.min(64), 3, "Send the remarks");
            let waits = "asking the daemon what would leave…".to_owned();
            write(buffer, inside, &[(waits, fg(theme::FAINT))]);
            foot(buffer, inside, "esc not yet");
            return;
        }
        Send::Leaving { count } => {
            let count = usize::try_from(*count).unwrap_or(usize::MAX);
            let title = format!("Sending {} to {name}", counted(count));
            let inside = small_window(buffer, area, width.min(64), 3, title.as_str());
            let waits = "the fix request is leaving: volee waits for the agent to take it…";
            write(buffer, inside, &[(waits.to_owned(), fg(theme::FAINT))]);
            return;
        }
        Send::Shown {
            text,
            count,
            choice,
            top,
        } => (text, *count, *choice, top),
    };
    let intro = format!(
        "Under the line by which volee says it comes from you, {name} reads, word for word:"
    );
    let after = "It leaves as one fix request, once. Nothing leaves before your yes.";
    let said: Vec<String> = text.lines().flat_map(|line| hard(line, room)).collect();
    let mut lines: Vec<(String, Style)> = wrap(&intro, room)
        .into_iter()
        .map(|line| (line, fg(theme::DIM)))
        .collect();
    lines.push((String::new(), Style::new()));
    let after: Vec<String> = wrap(after, room);
    // The intro, a blank, the text, a line that says there is more, what it
    // does, a blank, three choices, a blank and the foot.
    let fixed = lines.len() + 1 + after.len() + 1 + 3 + 2;
    let most = usize::from(area.height.saturating_sub(4));
    let height = said.len().min(most.saturating_sub(fixed).max(3));
    *top = (*top).min(said.len().saturating_sub(height));
    let shown = said.iter().skip(*top).take(height);
    lines.extend(shown.map(|line| (line.clone(), fg(theme::TEXT))));
    let more = if said.len() > *top + height {
        "… pgdn shows the rest".to_owned()
    } else {
        String::new()
    };
    lines.push((more, fg(theme::FAINT)));
    lines.extend(after.into_iter().map(|line| (line, fg(theme::DIM))));
    lines.push((String::new(), Style::new()));
    let choices = [
        send_words(count),
        "Add a word for the whole change first".to_owned(),
        "Not yet".to_owned(),
    ];
    for (place, words) in choices.iter().enumerate() {
        let (mark, style) = if place == choice {
            ("▸", bold(theme::TEXT))
        } else {
            (" ", fg(theme::TEXT))
        };
        lines.push((format!("{mark} {} {words}", place + 1), style));
    }
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    let title = format!("Send {} to {name} as one fix request", counted(count));
    let inside = small_window(buffer, area, width, rows(lines.len() + 2), title.as_str());
    write(buffer, inside, &lines);
    let enter = match choice {
        0 => send_words(u32::try_from(count).unwrap_or(u32::MAX)).to_lowercase(),
        1 => "write that word".to_owned(),
        _ => "not yet".to_owned(),
    };
    foot(
        buffer,
        inside,
        &format!("↵ {enter}   1-3 choose   esc not yet"),
    );
}

/// What is over the window: the box of a remark, or what would be sent.
pub(super) fn draw(window: &mut Window, buffer: &mut Buffer, area: Rect) {
    if let Some(writing) = &window.writing {
        the_box(buffer, area, writing);
    } else if let Some(send) = &mut window.send {
        the_send(buffer, area, &window.name, send);
    }
}

/// The keys of the bottom line while a box is over the window.
pub(super) fn keys(window: &Window) -> Option<String> {
    if window.writing.is_some() {
        return Some("↵ keep the draft   esc back, the draft stays".to_owned());
    }
    Some(
        match window.send.as_ref()? {
            Send::Asked => "esc not yet",
            Send::Shown { .. } => "↵ does what is chosen   1-3 choose   esc not yet",
            Send::Leaving { .. } => "the fix request is leaving…",
        }
        .to_owned(),
    )
}
