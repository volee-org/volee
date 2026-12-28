//! What the birds say: one bubble at a time, large enough to be read, for as long as it takes.
//!
//! The others wait for their turn, half a minute at most: a message that late would be taken for
//! news. What was not said here is counted, and is in Messages.

use std::collections::VecDeque;

use unicode_width::{UnicodeWidthChar as _, UnicodeWidthStr as _};

/// How long words wait for their turn, in ticks.
pub(super) const LATE: i32 = 300;
/// How long a bubble stays at least, and at most, in ticks.
const SHORT: i32 = 60;
const LONG: i32 = 150;
/// The most, when others wait.
const HURRY: i32 = 100;
/// How long one question shows before the next, when several wait.
const TURN: i32 = 80;
/// The most characters kept of a text: more than any bubble holds.
pub(crate) const KEPT: usize = 600;

/// Something said, before or while it is on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Speech {
    /// The message, for who wants to read it whole.
    pub(super) id: Option<String>,
    pub(super) speaker: String,
    pub(super) reader: Option<String>,
    /// Who speaks to whom; written when it opens.
    pub(super) head: String,
    pub(super) text: String,
    /// The key of the mission these are the last words of, when its name is the head.
    pub(super) closes: Option<String>,
    /// It asks the person something.
    pub(super) call: bool,
}

impl Speech {
    pub(super) fn rename(&mut self, mission: &str, name: &str) {
        if self.closes.as_deref() == Some(mission) {
            name.clone_into(&mut self.head);
        }
    }
}

/// Whose turn it is.
#[derive(Debug, Clone, Default)]
pub(super) struct Talk {
    now: i32,
    waiting: VecDeque<(Speech, i32)>,
    open: Option<(Speech, i32)>,
    missed: usize,
    missed_at: i32,
}

/// How long `text` takes to read, in ticks.
pub(crate) fn reading(text: &str) -> i32 {
    let letters = i32::try_from(text.chars().count()).unwrap_or(i32::MAX);
    (20 + letters.min(KEPT as i32) / 2).clamp(SHORT, LONG)
}

impl Talk {
    pub(super) fn push(&mut self, speech: Speech) {
        self.waiting.push_back((speech, self.now));
    }

    /// One tick. `held` is the bird the person chose: what it says stays.
    pub(super) fn tick(&mut self, held: Option<&str>) {
        self.now += 1;
        let now = self.now;
        let hurry = if self.waiting.is_empty() { LONG } else { HURRY };
        self.open.take_if(|(s, since)| {
            let kept = held.is_some_and(|id| s.speaker == id || s.reader.as_deref() == Some(id));
            !kept && now - *since >= reading(&s.text).min(hurry)
        });
        let before = self.waiting.len();
        self.waiting.retain(|(_, since)| now - since <= LATE);
        if self.waiting.len() < before {
            self.missed += before - self.waiting.len();
            self.missed_at = now;
        } else if now - self.missed_at > LATE {
            self.missed = 0;
        }
        if self.open.is_none() {
            self.open = self.waiting.pop_front().map(|(s, _)| (s, now));
        }
    }

    /// The mission that was closed has another name: its last words are said under that one.
    pub(super) fn rename(&mut self, mission: &str, name: &str) {
        let said = self.waiting.iter_mut().chain(&mut self.open);
        for (speech, _) in said {
            speech.rename(mission, name);
        }
    }

    pub(super) fn open(&self) -> Option<&Speech> {
        self.open.as_ref().map(|(s, _)| s)
    }

    pub(super) fn open_mut(&mut self) -> Option<&mut Speech> {
        self.open.as_mut().map(|(s, _)| s)
    }

    /// Who speaks is not there: the next one.
    pub(super) fn skip(&mut self) {
        self.open = self.waiting.pop_front().map(|(s, _)| (s, self.now));
    }

    /// One of `team` speaks and they take off: its bubble would hide them. It closes as soon as its
    /// words had the time to be read, without the margin the others have.
    pub(super) fn take_off(&mut self, team: &[String]) {
        if let Some((speech, since)) = &mut self.open
            && team.contains(&speech.speaker)
        {
            let letters = i32::try_from(speech.text.chars().count()).unwrap_or(i32::MAX);
            *since -= (reading(&speech.text) - letters / 2).max(0);
        }
    }

    pub(super) fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// How many were never said here, for a while after the last one.
    pub(super) fn missed(&self) -> usize {
        self.missed
    }

    pub(super) fn is_quiet(&self) -> bool {
        self.open.is_none() && self.waiting.is_empty() && self.missed == 0
    }

    pub(super) fn is_done(&self) -> bool {
        self.open.is_none() && self.waiting.is_empty()
    }

    /// Which of `many` questions shows now.
    pub(super) fn turn(&self, many: usize) -> usize {
        usize::try_from(self.now / TURN).unwrap_or(0) % many.max(1)
    }
}

/// `text` in at most `lines` lines of `most` columns, cut between words, and whether something is
/// left out. Only a word longer than a line, a link, is cut inside.
pub(super) fn fold(text: &str, most: usize, lines: usize) -> (Vec<String>, bool) {
    let mut out: Vec<String> = vec![String::new()];
    let mut used = 0;
    for word in text.split_whitespace() {
        let wide = word.width();
        if used > 0 && used + 1 + wide > most && (wide <= most || used + 8 > most) {
            out.push(String::new());
            used = 0;
        }
        if used > 0 {
            out.last_mut().into_iter().for_each(|l| l.push(' '));
            used += 1;
        }
        for c in word.chars() {
            let n = c.width().unwrap_or(0);
            if used + n > most {
                out.push(String::new());
                used = 0;
            }
            out.last_mut().into_iter().for_each(|l| l.push(c));
            used += n;
        }
        if out.len() > lines {
            break;
        }
    }
    let more = out.len() > lines;
    out.truncate(lines);
    if let Some(last) = out.last_mut().filter(|_| more) {
        while last.width() + 2 > most {
            // A whole word leaves, or the end of one that fills the line.
            match last.rfind(' ') {
                Some(at) => last.truncate(at),
                None => {
                    last.pop();
                }
            }
        }
        last.push_str(" …");
    }
    (out, more)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(speaker: &str, text: &str) -> Speech {
        Speech {
            id: None,
            speaker: speaker.to_owned(),
            reader: None,
            head: String::new(),
            text: text.to_owned(),
            closes: None,
            call: false,
        }
    }

    fn ticks(talk: &mut Talk, n: i32, held: Option<&str>) {
        for _ in 0..n {
            talk.tick(held);
        }
    }

    #[test]
    fn a_short_message_stays_six_seconds_and_a_long_one_longer() {
        let mut talk = Talk::default();
        talk.push(speech("a", "Done."));
        ticks(&mut talk, 60, None);
        assert!(talk.open().is_some());
        ticks(&mut talk, 1, None);
        assert!(talk.is_quiet());
        assert_eq!(reading(&"word ".repeat(40)), 120);
        assert_eq!(reading(&"word ".repeat(400)), LONG);
    }

    #[test]
    fn one_speaks_at_a_time_and_nobody_minutes_late() {
        let mut talk = Talk::default();
        for n in 0..8 {
            talk.push(speech(&n.to_string(), "Done."));
        }
        let mut said = Vec::new();
        for _ in 0..500 {
            talk.tick(None);
            if let Some(s) = talk.open()
                && said.last() != Some(&s.speaker)
            {
                said.push(s.speaker.clone());
            }
        }
        // The first at once, then one every six seconds until half a minute.
        assert_eq!(said, ["0", "1", "2", "3", "4"]);
        assert_eq!(talk.missed(), 3);
        ticks(&mut talk, LATE, None);
        assert!(talk.is_quiet());
    }

    #[test]
    fn what_the_chosen_bird_says_stays_and_the_others_wait() {
        let mut talk = Talk::default();
        talk.push(speech("a", "Done."));
        talk.push(speech("b", "Me too."));
        ticks(&mut talk, 200, Some("a"));
        assert_eq!(talk.open().map(|s| &*s.speaker), Some("a"));
        assert_eq!(talk.waiting(), 1);
        ticks(&mut talk, 1, None);
        assert_eq!(talk.open().map(|s| &*s.speaker), Some("b"));
    }

    #[test]
    fn a_text_is_cut_between_words_and_a_link_inside() {
        let (lines, more) = fold("one two three", 7, 2);
        assert_eq!(
            (lines, more),
            (vec!["one two".into(), "three".into()], false)
        );
        let (lines, more) = fold("one two three four", 7, 2);
        assert_eq!(
            (lines, more),
            (vec!["one two".into(), "three …".into()], true)
        );
        let link = "https://example.org/a/very/long/path";
        let (lines, more) = fold(link, 20, 3);
        assert_eq!(lines.concat(), link);
        assert!(!more && lines.iter().all(|l| l.width() <= 20));
        let (lines, more) = fold("検索サービスの長い報告です", 10, 1);
        assert!(more && lines[0].width() <= 10, "{lines:?}");
        assert_eq!(fold("", 10, 2), (vec![String::new()], false));
    }
}
