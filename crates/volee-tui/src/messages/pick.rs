//! What the person chose for a request, and did not send yet.
//!
//! Choosing is not sending (ADR 0071): a digit or an arrow changes only what is
//! here, and it stays here while the person looks at another request, writes to
//! an agent, or takes the answer back.

use std::collections::BTreeSet;

/// The answer to one question, as far as it is chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Part {
    /// The choice under the cursor. None is until the person moves: `Enter`
    /// then sends nothing.
    pub(crate) at: Option<usize>,
    /// Those that are ticked, where several can be.
    pub(crate) ticked: BTreeSet<usize>,
    /// The words of the person, kept while they look at the choices again.
    pub(crate) words: String,
    /// The words are the answer, not a choice.
    pub(crate) own: bool,
    /// `Enter` kept this answer, among several questions.
    pub(crate) kept: bool,
}

impl Part {
    /// What the person wrote, when it is part of their answer: beside ticks it
    /// always is, as one more of them; else it is once chosen.
    pub(crate) fn said(&self, several: bool) -> Option<&str> {
        let words = self.words.trim();
        ((self.own || several) && !words.is_empty()).then_some(words)
    }

    /// A digit or a click on the choice at `at`: chooses it, and where several
    /// can be, ticks it or not.
    pub(crate) fn choose(&mut self, at: usize, several: bool) {
        self.at = Some(at);
        self.own = false;
        if several && !self.ticked.remove(&at) {
            self.ticked.insert(at);
        }
    }

    /// An arrow among `many` choices: the first one, or the last, when none was
    /// chosen. The words written before are under the last one.
    pub(crate) fn step(&mut self, down: bool, many: usize) {
        let Some(last) = many.checked_sub(1) else {
            return;
        };
        if self.own {
            if !down {
                self.own = false;
                self.at = Some(last);
            }
            return;
        }
        match (self.at, down) {
            (Some(at), true) if at >= last && !self.words.trim().is_empty() => self.own = true,
            (Some(at), true) => self.at = Some((at + 1).min(last)),
            (Some(at), false) => self.at = Some(at.saturating_sub(1)),
            (None, true) => self.at = Some(0),
            (None, false) => self.at = Some(last),
        }
    }
}

/// What is chosen for one request, question by question.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pick {
    /// The question on screen; past the last one, all the answers are read again
    /// before they leave together.
    pub(crate) step: usize,
    parts: Vec<Part>,
    /// When the hold of the request was last extended, while the person writes.
    pub(crate) extended_at: i64,
}

impl Pick {
    pub(crate) fn part(&self, step: usize) -> Option<&Part> {
        self.parts.get(step)
    }

    pub(crate) fn part_mut(&mut self, step: usize) -> &mut Part {
        if self.parts.len() <= step {
            self.parts.resize_with(step + 1, Part::default);
        }
        &mut self.parts[step]
    }

    /// The part on screen.
    pub(crate) fn here(&mut self) -> &mut Part {
        self.part_mut(self.step)
    }

    /// Keeps the answer on screen, and goes to the first of the `many` questions
    /// that has none, else to the last look.
    pub(crate) fn keep(&mut self, many: usize) {
        self.here().kept = true;
        self.step = (0..many).find(|step| !self.kept(*step)).unwrap_or(many);
    }

    pub(crate) fn kept(&self, step: usize) -> bool {
        self.part(step).is_some_and(|part| part.kept)
    }

    /// Goes to the question beside this one, among `many`; to the last look only
    /// once all are answered.
    pub(crate) fn turn(&mut self, forward: bool, many: usize) {
        let all = (0..many).all(|step| self.kept(step));
        let last = if all { many } else { many.saturating_sub(1) };
        self.step = if forward {
            (self.step + 1).min(last)
        } else {
            self.step.saturating_sub(1)
        };
    }

    /// Everything the person wrote, to give it back when it can go nowhere.
    pub(crate) fn written(&self) -> Option<String> {
        // As it was typed: the person may still be writing it.
        let words = self.parts.iter().map(|part| part.words.as_str());
        let words: Vec<&str> = words.filter(|words| !words.trim().is_empty()).collect();
        (!words.is_empty()).then(|| words.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_chosen_until_the_person_moves() {
        let mut part = Part::default();
        assert_eq!(part.at, None);
        part.step(true, 3);
        assert_eq!(part.at, Some(0));
        let mut part = Part::default();
        part.step(false, 3);
        assert_eq!(part.at, Some(2));
        let mut part = Part::default();
        part.step(true, 0);
        assert_eq!(part.at, None, "there is nothing to choose");
    }

    #[test]
    fn the_words_are_under_the_last_choice_and_are_never_lost() {
        let mut part = Part {
            words: "as a tree".to_owned(),
            own: true,
            ..Part::default()
        };
        assert!(part.said(false).is_some());
        part.choose(1, false);
        assert!(part.said(false).is_none());
        assert_eq!(part.words, "as a tree");
        part.step(true, 2);
        assert!(part.said(false).is_some(), "one more line down");
        part.step(true, 2);
        assert!(part.said(false).is_some());
        part.step(false, 2);
        assert_eq!((part.at, part.said(false).is_some()), (Some(1), false));
    }

    #[test]
    fn several_are_ticked_and_moving_ticks_none() {
        let mut part = Part::default();
        part.choose(0, true);
        part.choose(2, true);
        part.step(false, 3);
        assert_eq!(part.ticked, BTreeSet::from([0, 2]));
        part.choose(0, true);
        assert_eq!(part.ticked, BTreeSet::from([2]));
    }

    #[test]
    fn the_questions_are_read_again_once_all_are_answered() {
        let mut pick = Pick::default();
        pick.turn(true, 3);
        pick.turn(true, 3);
        pick.turn(true, 3);
        assert_eq!(pick.step, 2, "not all of them are answered");
        pick.keep(3);
        assert_eq!(pick.step, 0, "the first one that is not");
        pick.keep(3);
        assert_eq!(pick.step, 1);
        pick.keep(3);
        assert_eq!(pick.step, 3, "all of them, to read again");
        pick.turn(false, 3);
        assert_eq!(pick.step, 2);
        pick.turn(true, 3);
        assert_eq!(pick.step, 3);
    }
}
