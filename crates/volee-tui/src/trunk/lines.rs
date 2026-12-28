//! What a card says in the rows of its slot.
//!
//! The card and what the agent runs share the same rows: the frame takes two, and
//! one ranking gives the others, the most useful first. The state is not in it:
//! it is always on the frame, right of the name, where the eye finds it.

/// Rows of the frame of a card.
const FRAME: usize = 2;
/// The tallest slot in which no row is kept free under what the agent runs.
const SHORT: usize = 6;
/// Lines of a question at most.
const QUESTION: usize = 2;
/// Lines of what it does at most.
const DOING: usize = 2;
/// Programs shown under a card at most; the others are counted.
const PROGRAMS: usize = 3;

/// What is known about an agent. The caller counts the lines a text takes at the
/// width of the card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // One for each thing that may be known.
pub(crate) struct Known {
    /// It coordinates a mission: what it is for comes before what it does.
    pub(crate) mission: bool,
    /// Lines of the question that waits for the person; 0 without one.
    pub(crate) question: usize,
    /// It asked the person for an opinion and goes on working (ADR 0072).
    pub(crate) feedback: bool,
    /// Lines of what it does, or did last; 0 when nobody knows.
    pub(crate) doing: usize,
    /// Lines of what it works for, or of the goal of the mission.
    pub(crate) purpose: usize,
    /// The count of the agents of a mission, or of a lead.
    pub(crate) counts: bool,
    pub(crate) diff: bool,
    /// How much of its context is used.
    pub(crate) percent: bool,
    /// Its branch, when it is not the one of the mission.
    pub(crate) branch: bool,
    pub(crate) model: bool,
    /// Its activity.
    pub(crate) curve: bool,
    /// What it runs, and the failures still worth a look, the most useful first.
    pub(crate) programs: usize,
}

/// A thing said inside the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    Question,
    /// The opinion it asked for: unlike a question, what it does is still said.
    Feedback,
    /// The goal of a mission.
    Goal,
    Doing,
    /// The diff, with the percentage of the context on its right.
    Diff,
    /// How many agents, with the percentage on its right when there is no diff.
    Counts,
    Purpose,
    Branch,
    /// The gauge of the context and its percentage, then said nowhere else.
    Gauge,
    Model,
    Curve,
}

/// What a card says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Said {
    /// Inside the frame, from the top, with the lines each one has. The most useful
    /// is first, so a short card is a tall one cut from below.
    pub(crate) inside: Vec<(What, usize)>,
    /// How many programs are listed under the frame, a line each.
    pub(crate) under: usize,
    /// How many are only counted, on the frame before the state.
    pub(crate) counted: usize,
}

impl Said {
    /// The height of the card, frame included and programs left out: never a row
    /// more than it has to say, so it may be shorter than its slot.
    pub(crate) fn height(&self) -> usize {
        FRAME + self.inside.iter().map(|(_, lines)| lines).sum::<usize>()
    }

    pub(crate) fn has(&self, what: What) -> bool {
        self.inside.iter().any(|(w, _)| *w == what)
    }

    /// The line with the percentage of the context on its right. It never takes a
    /// row from what the agent does: its own line is the one of the gauge.
    pub(crate) fn beside_percent(&self) -> Option<What> {
        let mut lines = [What::Diff, What::Counts].into_iter();
        lines.find(|what| self.has(*what) && !self.has(What::Gauge))
    }
}

/// A line of the ranking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Inside(What),
    Program,
}

/// Every line there is to say, the most useful first.
fn ranking(known: &Known) -> Vec<Line> {
    let asks = known.question > 0;
    let goal = !asks && known.mission && known.purpose > 0;
    // A question says what the agent does; a coordinator still leads its mission.
    let doing = if asks && !known.mission {
        0
    } else {
        known.doing.min(DOING)
    };
    let (soon, later) = if asks || goal { (0, doing) } else { (doing, 0) };
    let shown = known.programs.min(PROGRAMS);
    let times = |line, n: usize| std::iter::repeat_n(line, n);
    let one = |what, there| times(Line::Inside(what), usize::from(there));
    let question = known.question.min(QUESTION);
    // An opinion asked for is worth more than the rest of a question: both are there
    // as soon as there are two lines.
    one(What::Question, asks)
        .chain(one(What::Feedback, known.feedback))
        .chain(times(
            Line::Inside(What::Question),
            question.saturating_sub(1),
        ))
        .chain(one(What::Goal, goal))
        .chain(one(What::Doing, soon > 0))
        .chain(times(Line::Program, shown.min(1)))
        .chain(one(What::Diff, known.diff))
        .chain(one(What::Doing, later > 0))
        .chain(one(What::Counts, known.counts))
        .chain(one(What::Doing, doing > 1))
        .chain(times(Line::Program, shown.saturating_sub(1)))
        .chain(one(What::Purpose, known.purpose > 0 && !goal))
        .chain(one(What::Branch, known.branch))
        .chain(one(What::Gauge, known.percent))
        .chain(one(What::Model, known.model))
        .chain(one(What::Curve, known.curve))
        .chain(one(
            if goal { What::Goal } else { What::Purpose },
            known.purpose > 1,
        ))
        .collect()
}

/// What a card says in a slot of `rows`: the first lines of the ranking that
/// have a row, the second line of a text under its first one. The slot of another
/// agent may start right under it: what runs is told apart from that card by a free
/// row, which the least useful line gives up. A program never does: it is worth more.
pub(crate) fn said(known: &Known, rows: usize) -> Said {
    let room = rows.saturating_sub(FRAME);
    let mut inside: Vec<(What, usize)> = Vec::new();
    let mut under = 0;
    let mut lines: Vec<Line> = ranking(known).into_iter().take(room).collect();
    let runs = lines.contains(&Line::Program);
    if rows > SHORT && runs && lines.len() == room && lines.last() != Some(&Line::Program) {
        // A question and an opinion come before every program: never one of them.
        lines.pop();
    }
    for line in lines {
        match line {
            Line::Program => under += 1,
            Line::Inside(what) => match inside.iter_mut().find(|(w, _)| *w == what) {
                Some((_, lines)) => *lines += 1,
                None => inside.push((what, 1)),
            },
        }
    }
    Said {
        inside,
        under,
        counted: known.programs - under,
    }
}
