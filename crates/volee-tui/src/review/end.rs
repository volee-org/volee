//! A review is ended where it is read (ADR 0089): `d` in the window opens
//! three choices. Nothing to report: the work leaves To review and volee keeps
//! that the person approved this commit. Nothing to report, and merge: the
//! same, then the merge of today is asked, with its own confirmation. Send my
//! remarks: what `s` does.
//!
//! Files that are not read are said, and hold nothing. Nothing opens by
//! itself: when every file is read, one line says that `d` ends the review.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use volee_proto::change::{ApproveParams, Approved, Approving};

use super::summary::Known;
use super::{Window, remarks};
use crate::act::Call;
use crate::app::{App, Effect};
use crate::draw::windows::{foot, window as small_window, wrap};
use crate::draw::{age, put};
use crate::theme::{self, bold, fg};

/// The widest the choices are opened.
const WIDE: u16 = 112;

/// One thing `d` offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    /// Approve the commit read: the work leaves To review.
    Nothing,
    /// The same, then the merge of today is asked.
    NothingAndMerge,
    /// The drafts, as one fix request, shown first.
    Send,
    /// The commit is already approved: the merge of today is asked.
    Merge,
    /// Take the approval back: the work is in To review again.
    TakeBack,
}

/// The choices, open over the window.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct End {
    /// The one the cursor is on.
    at: usize,
}

fn size(columns: usize) -> u16 {
    u16::try_from(columns).unwrap_or(u16::MAX)
}

fn files(count: u32) -> String {
    match count {
        1 => "1 file".to_owned(),
        n => format!("{n} files"),
    }
}

impl Window {
    /// What the person approved of this branch, as the daemon last said.
    pub(super) fn approved(&self) -> Option<&Approved> {
        match &self.summary {
            Known::Read(summary) => summary.facts.approved.as_ref(),
            _ => None,
        }
    }

    /// The files there are to read, and how many of them are.
    fn reading(&self) -> (u32, u32) {
        let Some(tree) = &self.tree else {
            return (0, 0);
        };
        let to_read = tree.counts.files.saturating_sub(tree.counts.folded);
        (tree.counts.read.min(to_read), to_read)
    }

    /// Every file that is to be read is.
    fn all_read(&self) -> bool {
        let (read, to_read) = self.reading();
        to_read > 0 && read >= to_read
    }

    /// The three things `d` offers now.
    fn choices(&self) -> [Choice; 3] {
        if self.approved().is_some_and(Approved::holds) {
            [Choice::Merge, Choice::TakeBack, Choice::Send]
        } else {
            [Choice::Nothing, Choice::NothingAndMerge, Choice::Send]
        }
    }

    /// `d`: the choices that end the review, once the change is read.
    pub(super) fn open_end(&mut self) {
        if self.tree.is_none() {
            self.said = Some("The change is not read yet: there is nothing to end.".to_owned());
            return;
        }
        if self.approving.is_some() {
            self.said = Some("The daemon is writing your approval: one moment.".to_owned());
            return;
        }
        // The remarks first when there are some to send, as the person wrote them.
        let at = if self.drafts() > 0 { 2 } else { 0 };
        self.end = Some(End { at });
    }

    /// A key while the choices are open.
    pub(super) fn end_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let end = self.end.as_mut()?;
        let chosen = match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                end.at = (end.at + 1).min(2);
                return None;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                end.at = end.at.saturating_sub(1);
                return None;
            }
            KeyCode::Char(digit @ '1'..='3') => usize::from(digit as u8 - b'1'),
            KeyCode::Enter => end.at,
            KeyCode::Esc | KeyCode::Char('q') => {
                self.end = None;
                return None;
            }
            // Any other key does nothing: a letter typed by habit ends nothing.
            _ => return None,
        };
        self.end = None;
        self.choose(self.choices()[chosen])
    }

    fn choose(&mut self, choice: Choice) -> Option<Effect> {
        match choice {
            Choice::Send => self.ask_send(),
            Choice::Merge => {
                self.leaves_to_merge = true;
                None
            }
            Choice::TakeBack => {
                self.approving = Some(choice);
                Some(Effect::Call(Call::ApproveBack(self.session.clone())))
            }
            Choice::Nothing | Choice::NothingAndMerge => {
                let tip = self.tree.as_ref()?.to.clone();
                self.approving = Some(choice);
                let params = ApproveParams {
                    session_id: self.session.clone(),
                    tip,
                };
                Some(Effect::Call(Call::Approve(Box::new(params))))
            }
        }
    }

    /// The daemon answered about an approval. A refusal is one line with its
    /// reason, and nothing else changes.
    pub(super) fn approval_answered(&mut self, answer: Result<Approving, String>) {
        let Some(choice) = self.approving.take() else {
            return;
        };
        let back = choice == Choice::TakeBack;
        let refused = if back {
            "Nothing was taken back"
        } else {
            "Not approved"
        };
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => {
                self.said = Some(format!("{refused}: {why}"));
                return;
            }
        };
        if !answer.ok {
            // The daemon's own words say why: the agent still at work, a tip
            // that moved since it was read.
            let why = answer
                .note
                .unwrap_or_else(|| "the daemon refused".to_owned());
            self.said = Some(if why.starts_with(refused) {
                why
            } else {
                format!("{refused}: {why}")
            });
            return;
        }
        // Said once: when the approval does not hold, the daemon's own note
        // says why, and the first line of the window keeps the rest.
        let said = match (&answer.approved, &answer.note) {
            (Some(approved), _) if approved.holds() => {
                format!("{}: the work left To review.", approved.says())
            }
            (Some(approved), None) => approved.says(),
            (Some(approved), Some(note)) => format!("approved at {}. {note}", approved.short()),
            (None, note) => {
                let back = "The approval is taken back: the work is in To review again.";
                note.as_ref()
                    .map_or_else(|| back.to_owned(), |note| format!("{back} {note}"))
            }
        };
        self.said = Some(said);
        if let Known::Read(summary) = &mut self.summary {
            summary.facts.approved = answer.approved;
        }
        self.leaves_to_merge = choice == Choice::NothingAndMerge;
    }

    /// The line that says where the work is, over the summary: approved, back
    /// after an approval, or every file read. `None` while there is nothing
    /// to say.
    pub(super) fn state_line(&self, now: i64, short: bool) -> Option<(String, Style)> {
        if let Some(approved) = self.approved() {
            if approved.holds() {
                let ago = age(now.saturating_sub(approved.approval.at.as_millis()));
                let words = if short {
                    format!(
                        "✓ {} by you, {ago} ago · not merged   d merge it, or take the approval back",
                        approved.says()
                    )
                } else {
                    format!(
                        "✓ {} by you, {ago} ago · not merged · the branch did not move since   d merge it, or take the approval back",
                        approved.says()
                    )
                };
                return Some((words, fg(theme::GREEN)));
            }
            let why = approved.waits_because().unwrap_or_default();
            let shown = match (&self.since, self.can_show_since()) {
                (Some(_), _) => "   shown: what changed since your approval · w the whole change",
                (None, true) => "   w shows only what changed since your approval",
                (None, false) => "",
            };
            return Some((format!("↺ back: {why}{shown}"), fg(theme::YELLOW)));
        }
        if !self.all_read() {
            return None;
        }
        let words = if short {
            "✓ Every file is read. d ends the review: nothing to report, merge, or remarks."
        } else {
            "✓ Every file is read. d ends the review: nothing to report, nothing to report and merge, or your remarks."
        };
        Some((words.to_owned(), fg(theme::GREEN)))
    }

    /// The approved commit is still in the branch, with commits after it:
    /// what changed since can be shown alone.
    pub(super) fn can_show_since(&self) -> bool {
        self.approved()
            .is_some_and(|approved| approved.since.is_some_and(|since| since > 0))
    }

    /// `w`: only what changed since the approval, or the whole change again.
    /// The tree is then read again.
    pub(super) fn turn_since(&mut self) {
        if self.since.take().is_some() {
            self.read_again();
            return;
        }
        if !self.can_show_since() {
            self.said = Some(
                "w shows what changed since an approval: nothing was approved before this."
                    .to_owned(),
            );
            return;
        }
        self.since = self
            .approved()
            .map(|approved| approved.approval.commit.clone());
        self.read_again();
    }

    /// Forgets the tree and the diffs that were read: the next ones are of
    /// another span of the branch.
    pub(super) fn read_again(&mut self) {
        self.tree = None;
        self.why = None;
        self.asked_tree = false;
        self.asked = None;
        self.rest = None;
        self.read.clear();
        self.kept.clear();
        self.file = None;
        self.at = None;
        self.line = 0;
        self.top = 0;
        self.tree_top = 0;
    }
}

/// The names of the files that are not read, in reading order: the path
/// when two files of the change have the same name.
fn unread(window: &Window) -> Vec<&str> {
    let name = |path: &'_ str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let files = window.files();
    let twice = |path: &str| {
        let same = files.iter().filter(|file| name(&file.path) == name(path));
        same.count() > 1
    };
    files
        .iter()
        .filter(|file| !file.read && !window.folded(file))
        .map(|file| {
            let path = file.path.as_str();
            if twice(path) {
                path
            } else {
                path.rsplit('/').next().unwrap_or(path)
            }
        })
        .collect()
}

/// What one choice is called, and what it does, in the words of the window.
fn words(window: &Window, choice: Choice) -> (String, String) {
    let drafts = window.drafts();
    let short = window
        .tree
        .as_ref()
        .map_or("", |tree| super::draw::short(&tree.to));
    let branch = window.branch.as_deref().unwrap_or("the branch");
    let base = window.tree.as_ref().map(|tree| tree.base.clone());
    let base = base.or_else(|| window.base.clone());
    let base = base.as_deref().unwrap_or("its base");
    match choice {
        Choice::Nothing => {
            let beside = window.tree.as_ref().map(|tree| &tree.not_committed);
            let edited = beside.map_or(0, volee_proto::change::NotCommitted::count);
            // It never promises what will not happen: a state volee cannot
            // keep is said before the choice.
            let leaves = match beside.and_then(|beside| beside.stays.as_deref()) {
                Some(why) => format!(
                    "The work stays in To review: {why} volee keeps that you approved {short}."
                ),
                None if edited > 0 => format!(
                    "The work leaves To review. volee keeps that you approved {short} and what is not committed as it is now, and brings the work back if the branch moves or if that changes."
                ),
                None => format!(
                    "The work leaves To review. volee keeps that you approved {short}, and brings the work back if the branch moves."
                ),
            };
            let kept = match drafts {
                0 => String::new(),
                1 => " Your draft is kept, not sent.".to_owned(),
                n => format!(" Your {n} drafts are kept, not sent."),
            };
            ("Nothing to report".to_owned(), format!("{leaves}{kept}"))
        }
        Choice::NothingAndMerge => (
            "Nothing to report, and merge".to_owned(),
            format!(
                "The same, then the merge of {branch} into {base} is asked once more, as m asks today."
            ),
        ),
        Choice::Merge => (
            "Merge it".to_owned(),
            format!("The merge of {branch} into {base} is asked once more, as m asks today."),
        ),
        Choice::TakeBack => (
            "Take the approval back".to_owned(),
            "The work is in To review again. Nothing else changes.".to_owned(),
        ),
        Choice::Send if drafts == 0 => (
            "Send my remarks".to_owned(),
            "You wrote none: c writes one on a line, C on the whole change.".to_owned(),
        ),
        Choice::Send => (
            format!("Send my {}", remarks::counted(drafts)),
            format!(
                "As one fix request, which you read word for word first. The work stays in To review until {} answers.",
                window.name
            ),
        ),
    }
}

/// The lines of the window of the choices, `width` columns wide.
fn lines(window: &Window, end: End, width: usize) -> Vec<(String, Style)> {
    let (text, dim) = (fg(theme::TEXT), fg(theme::DIM));
    let mut lines: Vec<(String, Style)> = Vec::new();
    let (read, to_read) = window.reading();
    let not_read = unread(window);
    if not_read.is_empty() {
        lines.push((format!("You read every file: {read} of {to_read}."), text));
    } else {
        let left = size(not_read.len());
        let verb = if left == 1 { "is" } else { "are" };
        lines.push((
            format!(
                "You read {read} of {}. {left} {verb} not read, and that holds nothing:",
                files(to_read)
            ),
            text,
        ));
        let names = not_read.join(", ");
        lines.extend(wrap(&names, width).into_iter().map(|line| (line, dim)));
    }
    match window.drafts() {
        0 => {}
        1 => lines.push(("1 remark is a draft.".to_owned(), text)),
        n => lines.push((format!("{n} remarks are drafts."), text)),
    }
    if let Some(approved) = window.approved() {
        lines.push((format!("{}.", approved.says()), text));
    }
    // What is edited and not committed, by its names, before any choice.
    if let Some(beside) = window.tree.as_ref().map(|tree| &tree.not_committed)
        && beside.count() > 0
    {
        let (files, it) = match beside.count() {
            1 => ("1 file is".to_owned(), "It is"),
            n => (format!("{n} files are"), "They are"),
        };
        let said = format!(
            "{files} edited and not committed: {}. {it} not in what you approve.",
            beside.says()
        );
        lines.extend(
            wrap(&said, width)
                .into_iter()
                .map(|line| (line, fg(theme::YELLOW))),
        );
    }
    for (place, choice) in window.choices().into_iter().enumerate() {
        lines.push((String::new(), text));
        let (name, does) = words(window, choice);
        let here = place == end.at;
        let mark = if here { "▸" } else { " " };
        let style = if here {
            bold(theme::LAVENDER)
        } else {
            bold(theme::TEXT)
        };
        lines.push((format!("{mark} {} {name}", place + 1), style));
        let indent = "    ";
        let room = width.saturating_sub(indent.len());
        lines.extend(
            wrap(&does, room)
                .into_iter()
                .map(|line| (format!("{indent}{line}"), dim)),
        );
    }
    lines
}

/// The choices over the window, when `d` opened them.
pub(super) fn draw(window: &Window, buffer: &mut Buffer, area: Rect) {
    let Some(end) = window.end else {
        return;
    };
    let width = WIDE.min(area.width.saturating_sub(4));
    let inner = usize::from(width.saturating_sub(6));
    let lines = lines(window, end, inner);
    let rows = size(lines.len()).min(area.height.saturating_sub(6));
    let title = format!("End the review of {}", window.name);
    let room = small_window(buffer, area, width, rows + 2, &title);
    for (at, (line, style)) in lines.iter().take(usize::from(rows)).enumerate() {
        let y = room.y + size(at);
        put(
            buffer,
            room.x + 2,
            y,
            room.width.saturating_sub(4),
            line,
            *style,
        );
    }
    foot(
        buffer,
        room,
        "↵ does what is chosen   1-3 choose   esc not yet",
    );
}

impl App {
    /// The daemon answered about the approval of the work of `session`.
    pub(crate) fn change_approved(
        &mut self,
        session: &str,
        answer: Result<Approving, String>,
    ) -> Option<Effect> {
        if session != self.review.session {
            return None;
        }
        self.review.approval_answered(answer);
        self.review_says();
        self.leave_to_merge()
    }

    /// A key while the whole request, or the choices that end the review,
    /// are open over the window.
    pub(super) fn over_the_review(&mut self, key: KeyEvent) -> Option<Effect> {
        let window = &mut *self.review;
        if window.request.is_some() {
            return window.request_key(key);
        }
        if window.explain.is_some() {
            let effect = window.explain_key(key);
            return effect.or_else(|| self.next_review());
        }
        let effect = window.end_key(key);
        effect.or_else(|| self.leave_to_merge())
    }

    /// The merge of today, asked from the review window: the window closes,
    /// the work opens behind, and the confirmation of `m` is built from a
    /// read made now. There is no second way to merge.
    pub(super) fn leave_to_merge(&mut self) -> Option<Effect> {
        if !std::mem::take(&mut self.review.leaves_to_merge) {
            return None;
        }
        let session = self.review.session.clone();
        let said = self.note.take();
        self.close_review();
        let effect = self.merge_asked_from_the_review(session);
        // What the approval said stays readable under the confirmation.
        if said.is_some() {
            self.note = said;
        }
        Some(effect)
    }
}
