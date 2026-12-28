//! `/`, then `n` and `N`.

use super::{Place, Visual};
use crate::select::map::Joint;

/// Where a search went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// Which one it is, from 1, and how many there are.
    pub(crate) index: usize,
    pub(crate) count: usize,
    /// It went past the end and started again from the other one.
    pub(crate) round: bool,
}

impl Visual {
    /// The word searched, once there is one.
    pub(crate) fn word(&self) -> Option<&str> {
        self.word.as_deref()
    }

    /// Searches `word`, capitals or not, and goes to the first one after the
    /// cursor. `None` when it is nowhere: nothing moved.
    pub(crate) fn find(&mut self, word: &str) -> Option<Found> {
        self.word = (!word.is_empty()).then(|| word.to_owned());
        self.again(true)
    }

    /// `n` (`forward`) and `N`: the next one, or the one before. It comes
    /// round at the end.
    pub(crate) fn again(&mut self, forward: bool) -> Option<Found> {
        let all = self.all(self.word.as_deref()?);
        let last = all.len().checked_sub(1)?;
        let here = self.cursor.place;
        let index = if forward {
            Some(all.partition_point(|place| *place <= here)).filter(|index| *index <= last)
        } else {
            all.partition_point(|place| *place < here).checked_sub(1)
        };
        let round = index.is_none();
        let index = index.unwrap_or(if forward { 0 } else { last });
        self.put(all[index]);
        Some(Found {
            index: index + 1,
            count: all.len(),
            round,
        })
    }

    /// Every place where `word` starts. A line cut to fit is read in one piece.
    fn all(&self, word: &str) -> Vec<Place> {
        let word = word.to_lowercase();
        let mut found = Vec::new();
        let mut line = String::new();
        // Where each character starts in `line`; no place for the blank where
        // it was cut.
        let mut starts: Vec<(usize, Option<Place>)> = Vec::new();
        for row in self.first..=self.last {
            for (at, character) in self.text.line(row).characters.iter().enumerate() {
                starts.push((line.len(), Some(Place { row, at })));
                line.push_str(&character.text.to_lowercase());
            }
            let joint = self.text.joint(row).filter(|_| row < self.last);
            if joint == Some(Joint::Space) {
                starts.push((line.len(), None));
                line.push(' ');
            }
            if joint.is_some() {
                continue;
            }
            let start = |byte: usize| starts.binary_search_by_key(&byte, |(at, _)| *at);
            let mut from = 0;
            while let Some(next) = line[from..].find(&word) {
                let (first, end) = (from + next, from + next + word.len());
                // Never half of a character: an `e` is not an `é`.
                let whole = end == line.len() || start(end).is_ok();
                if let (Ok(index), true) = (start(first), whole) {
                    found.extend(starts[index].1);
                }
                from = first + line[first..].chars().next().map_or(1, char::len_utf8);
            }
            line.clear();
            starts.clear();
        }
        found
    }
}
