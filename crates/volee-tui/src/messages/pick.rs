//! What the person chose for a request, and did not send yet.
//!
//! Choosing is not sending (ADR 0071): a digit or an arrow changes only what is
//! here, and it stays here while the person looks at another request, writes to
//! an agent, or takes the answer back. It goes when they close the window: a
//! choice made minutes ago must not leave with an `Enter` typed for something
//! else.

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
    /// The words were left behind with the window: they are still there, and are
    /// no answer beside the ticks until `i` takes them up again.
    pub(crate) aside: bool,
    /// `Enter` kept this answer, among several questions, and nothing changed it
    /// since.
    pub(crate) kept: bool,
}

impl Part {
    /// What the person wrote, when it is part of their answer: beside ticks it
    /// always is, as one more of them; else it is once chosen.
    pub(crate) fn said(&self, several: bool) -> Option<&str> {
        let words = self.words.trim();
        let chosen = if several { !self.aside } else { self.own };
        (chosen && !words.is_empty()).then_some(words)
    }

    /// `i`: the answer is `words`, to go on with.
    pub(crate) fn write(&mut self, words: String) {
        self.words = words;
        self.own = true;
        self.aside = false;
        self.kept = false;
    }

    /// Forgets what is chosen, but for what `Enter` kept. The words stay.
    fn let_go(&mut self) {
        if !self.kept {
            self.at = None;
            self.ticked.clear();
            self.own = false;
            self.aside = true;
        }
    }

    /// A digit or a click on the choice at `at`: chooses it, and where several
    /// can be, ticks it or not.
    pub(crate) fn choose(&mut self, at: usize, several: bool) {
        self.at = Some(at);
        self.own = false;
        self.kept = false;
        if several && !self.ticked.remove(&at) {
            self.ticked.insert(at);
        }
    }

    /// An arrow among `many` choices: the first one, or the last, when none was
    /// chosen. The words written before are under the last one.
    pub(crate) fn step(&mut self, down: bool, many: usize, several: bool) {
        let Some(last) = many.checked_sub(1) else {
            return;
        };
        // Among ticks an arrow only moves.
        self.kept &= several;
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
    /// The person closed the window while this answer was on its way: if it is
    /// refused, it comes back with nothing chosen.
    pub(super) left: bool,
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

    /// The person closed the window: what is chosen and was not sent is
    /// forgotten. The question they were on, their words and the answers that
    /// `Enter` kept stay; from the last look it goes back to a question, so that
    /// one `Enter` alone never sends them.
    pub(super) fn let_go(&mut self) {
        self.left = false;
        for part in &mut self.parts {
            part.let_go();
        }
        if self.step >= self.parts.len() {
            self.step = self.parts.len().saturating_sub(1);
        }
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
        part.step(true, 3, false);
        assert_eq!(part.at, Some(0));
        let mut part = Part::default();
        part.step(false, 3, false);
        assert_eq!(part.at, Some(2));
        let mut part = Part::default();
        part.step(true, 0, false);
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
        part.step(true, 2, false);
        assert!(part.said(false).is_some(), "one more line down");
        part.step(true, 2, false);
        assert!(part.said(false).is_some());
        part.step(false, 2, false);
        assert_eq!((part.at, part.said(false).is_some()), (Some(1), false));
    }

    #[test]
    fn several_are_ticked_and_moving_ticks_none() {
        let mut part = Part::default();
        part.choose(0, true);
        part.choose(2, true);
        part.step(false, 3, true);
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
    #[test]
    fn what_was_not_kept_is_let_go_and_the_words_stay() {
        let mut pick = Pick::default();
        pick.here().choose(1, false);
        pick.keep(3);
        pick.here().write("as a tree".to_owned());
        pick.let_go();
        let kept = pick.part(0).unwrap();
        assert_eq!((kept.at, kept.kept), (Some(1), true));
        let part = pick.part(1).unwrap();
        assert_eq!((part.said(false), part.said(true)), (None, None));
        assert_eq!(part.words, "as a tree");
        assert_eq!(pick.step, 1, "the question they were on");

        // An answer that was changed since is no longer the one that was kept.
        pick.turn(false, 3);
        pick.here().step(false, 3, false);
        pick.let_go();
        assert_eq!(
            pick.part(0),
            Some(&Part {
                aside: true,
                ..Part::default()
            })
        );
    }

    #[test]
    fn the_last_look_is_left_for_a_question() {
        let mut pick = Pick::default();
        for _ in 0..2 {
            pick.here().choose(0, false);
            pick.keep(2);
        }
        assert_eq!(pick.step, 2);
        pick.let_go();
        assert_eq!(pick.step, 1);
        assert!(pick.kept(0) && pick.kept(1));
    }

    #[test]
    fn words_left_behind_are_no_answer_beside_a_tick() {
        let mut part = Part::default();
        part.write("and a pear".to_owned());
        part.let_go();
        part.choose(0, true);
        assert_eq!(part.said(true), None);
        part.write("and a pear".to_owned());
        assert_eq!(part.said(true), Some("and a pear"));
    }
}
