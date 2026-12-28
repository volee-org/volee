//! What is still to be shown, in order: the tree changes one step at a time, and birds come and go
//! with it. What follows waits for its turn, faster when it waits, and is never lost.

use std::collections::VecDeque;

use super::oak::{Plan, Step};

/// How many updates may wait to be shown: with more, the oldest are taken as seen.
const LATE: u32 = 3;
/// The birds of a closed mission hop this long before they leave.
pub(super) const FAREWELL: i32 = 24;
/// The same when their eggs are still to open: one sees what they made.
pub(super) const HATCHING: i32 = 60;

/// Something that happens at one tick of a step.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cue {
    /// A bird comes from outside to its perch.
    Arrive(String),
    /// A bird leaves alone.
    Leave(String),
    /// The nests of these boughs come undone.
    Undo(Vec<String>),
    /// These birds are glad: their work is in the base.
    Cheer(Vec<String>),
    /// These teams leave, in a V each, their coordinator first.
    Vee(Vec<Vec<String>>),
}

/// One step of the show.
#[derive(Debug, Clone)]
pub(crate) struct Act {
    /// How the tree changes.
    tree: Option<Step>,
    cues: Vec<(i32, Cue)>,
    /// How long it lasts, in ticks.
    long: i32,
    /// The update it comes from.
    lot: u32,
}

impl Act {
    /// Birds only.
    pub(crate) fn new(long: i32, cues: Vec<(i32, Cue)>) -> Self {
        Self {
            tree: None,
            cues,
            long,
            lot: 0,
        }
    }

    /// The tree, and the birds that move with it.
    pub(crate) fn tree(step: Step, cues: Vec<(i32, Cue)>) -> Self {
        let last = cues.iter().map(|c| c.0 + 14).max().unwrap_or(0);
        Self {
            long: last.max(step.ticks() as i32),
            tree: Some(step),
            cues,
            lot: 0,
        }
    }
}

/// A change of the tree while it is drawn.
#[derive(Debug, Clone)]
pub(crate) struct Turn {
    /// Its number: each change has its own.
    pub(crate) n: u32,
    /// The tree before.
    pub(crate) from: Plan,
    pub(crate) step: Step,
    /// Ticks since it began.
    pub(crate) t: u32,
}

/// Everything that is still to be shown.
#[derive(Debug, Clone, Default)]
pub(crate) struct Show {
    acts: VecDeque<Act>,
    /// The tick of the first one; `None` until it begins.
    t: Option<i32>,
    turn: Option<Turn>,
    turns: u32,
    lot: u32,
}

impl Show {
    /// What an update changes, after what is already there.
    pub(crate) fn add(&mut self, acts: Vec<Act>) {
        self.lot += 1;
        let lot = self.lot;
        self.acts
            .extend(acts.into_iter().map(|act| Act { lot, ..act }));
    }

    /// A mission is closed: its birds leave together. Several that close at once leave at once. They
    /// leave before the whole tree is drawn again: their places are those of the tree on screen.
    pub(crate) fn party(&mut self, team: Vec<String>, farewell: i32) {
        if team.is_empty() {
            return;
        }
        let begun = usize::from(self.t.is_some());
        let again = |act: &Act| matches!(act.tree, Some(Step::Again { .. }));
        let next = self.acts.iter().skip(begun).position(again);
        let place = next.map_or(self.acts.len(), |n| n + begun);
        let waits = self.acts.range_mut(begun..place).next_back();
        let vee = waits.and_then(|act| {
            let (mut glad, mut vee) = (None, None);
            for (at, cue) in &mut act.cues {
                match cue {
                    Cue::Cheer(ids) => glad = Some(ids),
                    Cue::Vee(teams) => vee = Some((at, teams)),
                    _ => {}
                }
            }
            Some((vee?, glad, &mut act.long))
        });
        let last = |team: &[String]| 8 + 2 * team.len().div_ceil(2) as i32;
        if let Some(((at, teams), glad, long)) = vee {
            *at = farewell.max(*at);
            if let Some(ids) = glad {
                ids.extend(team.iter().cloned());
            }
            teams.push(team);
            let last = teams.iter().map(|team| last(team)).max().unwrap_or(0);
            *long = *at + last;
            return;
        }
        let long = farewell + last(&team);
        let cues = vec![
            (2, Cue::Cheer(team.clone())),
            (farewell, Cue::Vee(vec![team])),
        ];
        // The update that forgets them belongs to the same moment.
        let lot = self.lot + 1;
        let act = Act {
            lot,
            ..Act::new(long, cues)
        };
        self.acts.insert(place, act);
    }

    /// Nothing is left to show.
    pub(crate) fn is_over(&self) -> bool {
        self.acts.is_empty()
    }

    /// Forget it all.
    pub(crate) fn clear(&mut self) {
        self.acts.clear();
        (self.t, self.turn) = (None, None);
    }

    /// Too much waits: what is first has no time to be seen.
    pub(crate) fn is_late(&self) -> bool {
        self.acts.front().is_some_and(|a| a.lot + LATE < self.lot)
    }

    /// How many steps of time in one tick: what follows does not wait long. Eggs open at their own
    /// pace, and nobody leaves before.
    pub(crate) fn pace(&self) -> i32 {
        let t = self.t.unwrap_or(-1);
        let eggs =
            |(at, cue): &(i32, Cue)| matches!(cue, Cue::Vee(_)) && *at >= HATCHING.max(t + 1);
        let hatch = |act: &Act| act.cues.iter().any(eggs);
        let ends = self.acts.front().zip(self.acts.back());
        if ends.is_some_and(|(a, b)| a.lot != b.lot && !hatch(a)) {
            2
        } else {
            1
        }
    }

    /// Whether the next tick begins a step; it is then the one of [`Show::tree`].
    pub(crate) fn begins(&self) -> bool {
        self.t.is_none() && !self.acts.is_empty()
    }

    /// How the step of now changes the tree.
    pub(crate) fn tree(&self) -> Option<&Step> {
        self.acts.front()?.tree.as_ref()
    }

    /// The tree changed, from this one.
    pub(crate) fn turned(&mut self, from: Plan) {
        self.turns += 1;
        self.turn = self.tree().cloned().map(|step| Turn {
            n: self.turns,
            from,
            step,
            t: 0,
        });
    }

    /// The change that is drawn now.
    pub(crate) fn turn(&self) -> Option<&Turn> {
        self.turn.as_ref()
    }

    /// Whether everything moves at once now.
    pub(crate) fn sweeps(&self) -> bool {
        let now = self.turn.as_ref().map(|t| &t.step);
        matches!(now, Some(Step::Again { .. })) || self.will_sweep()
    }

    /// Whether everything will move at once, later.
    pub(crate) fn will_sweep(&self) -> bool {
        let began = usize::from(self.t.is_some());
        let mut left = self.acts.iter().skip(began);
        left.any(|a| matches!(a.tree, Some(Step::Again { .. })))
    }

    /// One tick: what happens now.
    pub(crate) fn step(&mut self) -> Vec<Cue> {
        let Some(act) = self.acts.front_mut() else {
            return Vec::new();
        };
        let t = self.t.map_or(0, |t| t + 1);
        self.t = Some(t);
        if let Some(turn) = &mut self.turn {
            turn.t = t as u32;
        }
        let now = |(at, cue): &(i32, Cue)| (*at == t).then(|| cue.clone());
        let cues = act.cues.iter().filter_map(now).collect();
        if t >= act.long {
            self.acts.pop_front();
            (self.t, self.turn) = (None, None);
        }
        cues
    }

    /// When these birds all leave in the step of now, that moment is the next tick.
    pub(crate) fn lets_go(&mut self, ids: &[String]) -> bool {
        let t = self.t.unwrap_or(-1);
        let act = self.acts.front().filter(|act| act.tree.is_none());
        let cues = act.map_or(&[][..], |act| &act.cues);
        let when = |id: &String| {
            let takes = |(at, cue): &&(i32, Cue)| {
                let theirs = match cue {
                    Cue::Vee(teams) => teams.iter().flatten().any(|i| i == id),
                    Cue::Leave(i) => i == id,
                    _ => false,
                };
                theirs && *at > t
            };
            cues.iter().find(takes).map(|(at, _)| *at)
        };
        let all: Option<Vec<i32>> = ids.iter().map(when).collect();
        let Some(first) = all.and_then(|all| all.into_iter().min()) else {
            return false;
        };
        if first > 0 {
            self.t = Some(first - 1);
        }
        true
    }

    /// Everything before the last time everything moves is taken as seen: what is left of it. The
    /// next tick begins that one.
    pub(crate) fn hurry(&mut self) -> Vec<Cue> {
        let mut left = Vec::new();
        while self.will_sweep() {
            let begun = usize::from(self.t.is_some());
            let again = |a: &Act| matches!(a.tree, Some(Step::Again { .. }));
            if begun == 0 && !self.acts.iter().skip(1).any(again) {
                break;
            }
            left.extend(self.skip());
        }
        left
    }

    /// The step of now is taken as seen: what is left of it.
    pub(crate) fn skip(&mut self) -> Vec<Cue> {
        let Some(act) = self.acts.pop_front() else {
            return Vec::new();
        };
        let t = self.t.unwrap_or(-1);
        (self.t, self.turn) = (None, None);
        let left = act.cues.into_iter().filter(|(at, _)| *at > t);
        left.map(|(_, cue)| cue).collect()
    }
}
