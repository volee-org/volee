//! What the dialog says of the subject of a launch (ADR 0093): the daemon is asked
//! while the person types, off the loop, and its answer takes the place of what will
//! run. An answer to other words is thrown away, and none leaves the dialog as it is.

use ratatui::crossterm::event::KeyCode;
use unicode_width::UnicodeWidthStr;
use volee_proto::subject::{Candidate, JudgeParams, Judged, Said};

use super::Kind;
use super::form::{Field, Form};

use crate::messages::in_common;
use crate::messages::spans::cut;

/// How long nothing is typed before the daemon is asked.
const SETTLED_MS: i64 = 250;
/// The missions with an answer of their own: the others are only named.
const JOINS: usize = 3;
/// The most columns of the name of a mission.
const NAMED: usize = 24;

/// What was asked of the daemon, and what the person says of its answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Subject {
    /// What is typed, and since when.
    typed: Option<(JudgeParams, i64)>,
    /// The last question that left.
    asked: Option<JudgeParams>,
    /// The last answer, and its question.
    found: Option<(JudgeParams, Judged)>,
    /// The person says that the same subject is another one.
    apart: bool,
    /// Their answer to a doubt: a mission to join, or the last one.
    pub(super) chosen: Option<usize>,
    /// Enter was pressed before the answer came: it waits for it.
    pub(super) held: bool,
}

/// What the daemon found for what is typed now.
#[derive(Clone, Copy, Debug)]
pub(super) enum Found<'a> {
    Same(&'a Candidate),
    Unsure(&'a [Candidate]),
}

impl Form {
    /// What the daemon is asked: nothing of a launch that opens no mission.
    fn question(&self) -> Option<JudgeParams> {
        let request = self.request();
        let asks = request.kind != Kind::Lead
            && request.mission.is_none()
            && !request.name.is_empty()
            && !request.task.trim().is_empty()
            && !request.repos.is_empty();
        asks.then(|| JudgeParams {
            name: request.name,
            task: request.task,
            repos: request.repos.into_iter().map(|repo| repo.path).collect(),
        })
    }

    /// The question to ask now, once what is typed has settled.
    pub(crate) fn next_question(&mut self, now: i64) -> Option<JudgeParams> {
        let Some(question) = self.question() else {
            self.subject.typed = None;
            return None;
        };
        let since = match &self.subject.typed {
            Some((typed, since)) if *typed == question => *since,
            _ => {
                self.subject.typed = Some((question.clone(), now));
                now
            }
        };
        let settled = self.subject.held || now - since >= SETTLED_MS;
        if !settled || self.subject.asked.as_ref() == Some(&question) {
            return None;
        }
        self.subject.asked = Some(question.clone());
        Some(question)
    }

    /// Whether a question is still to leave.
    pub(crate) fn question_waits(&self) -> bool {
        let typed = self.subject.typed.as_ref();
        typed.is_some_and(|(typed, _)| self.subject.asked.as_ref() != Some(typed))
    }

    /// Whether what is typed is asked, and its answer did not come. The daemon always
    /// gives one, or the call ends.
    pub(super) fn awaits(&self) -> bool {
        let question = self.question();
        let of = |known: Option<&JudgeParams>| question.is_some() && known == question.as_ref();
        of(self.subject.typed.as_ref().map(|(typed, _)| typed))
            && !of(self.subject.found.as_ref().map(|(asked, _)| asked))
    }

    /// Takes the answer to `question`, unless something else is typed by now. Whether
    /// Enter was waiting for it, and nothing holds the launch.
    pub(crate) fn judged(&mut self, question: JudgeParams, judged: Judged) -> bool {
        if self.question().as_ref() != Some(&question) {
            return false;
        }
        self.subject.found = Some((question, judged));
        self.subject.chosen = None;
        self.subject.apart = false;
        let held = std::mem::take(&mut self.subject.held);
        let Some(found) = self.found() else {
            return held;
        };
        let doubt = matches!(found, Found::Unsure(_));
        self.whole = false;
        if held && doubt {
            self.ask_the_subject();
        }
        false
    }

    /// Puts the cursor on the answers to a doubt.
    pub(super) fn ask_the_subject(&mut self) {
        let fields = self.fields();
        let at = fields.iter().position(|field| *field == Field::Subject);
        self.field = at.unwrap_or(self.field);
    }

    pub(super) fn found(&self) -> Option<Found<'_>> {
        let (asked, judged) = self.subject.found.as_ref()?;
        if let Some(same) = &judged.same {
            return (self.question().as_ref() == Some(asked)).then_some(Found::Same(same));
        }
        let doubt = !judged.unsure.is_empty() && self.question().as_ref() == Some(asked);
        doubt.then_some(Found::Unsure(&judged.unsure))
    }

    /// Whether the daemon doubts, which adds a field with the answers.
    pub(super) fn doubts(&self) -> bool {
        matches!(self.found(), Some(Found::Unsure(_)))
    }

    /// The person opens another mission, or joins after all. Whether there is one to
    /// join.
    pub(crate) fn turn_apart(&mut self) -> bool {
        let same = matches!(self.found(), Some(Found::Same(_)));
        if same {
            self.subject.apart = !self.subject.apart;
        }
        same
    }

    /// Whether what will run is not shown: another thing is said in its place.
    pub(crate) fn hides_the_command(&self) -> bool {
        self.found().is_some() && !self.subject.apart
    }

    /// What the person says of the subject, for the daemon. One that joins without a
    /// word is joined by its fact.
    pub(crate) fn said_of_the_subject(&self) -> Option<Said> {
        match self.found()? {
            Found::Same(one) => (self.subject.apart).then(|| Said::Other(vec![one.launch.clone()])),
            Found::Unsure(several) => {
                let chosen = self.subject.chosen?;
                let join = several.iter().take(JOINS).nth(chosen);
                let others = || several.iter().map(|one| one.launch.clone()).collect();
                Some(join.map_or_else(
                    || Said::Other(others()),
                    |one| Said::Same(one.launch.clone()),
                ))
            }
        }
    }

    /// The answers to a doubt, each with what it does. To join comes first.
    fn answers(&self) -> Vec<(String, String)> {
        let Some(Found::Unsure(several)) = self.found() else {
            return Vec::new();
        };
        let alone = several.len() == 1;
        let join = |one: &Candidate| {
            let name = cut(&one.name, NAMED);
            if alone {
                let joins = format!("joins {name}, as one more action");
                ("The same".to_owned(), joins)
            } else {
                let label = format!("The same as {name}");
                (label, "one more action there".to_owned())
            }
        };
        let mut answers: Vec<_> = several.iter().take(JOINS).map(join).collect();
        let opens = if alone {
            format!("opens {} beside it", cut(&self.name, NAMED))
        } else {
            "its own mission, beside them".to_owned()
        };
        answers.push(("Another subject".to_owned(), opens));
        answers
    }

    /// A key on the answers to a doubt. Whether it is one of theirs.
    pub(super) fn answer_key(&mut self, key: KeyCode) -> bool {
        let count = self.answers().len();
        let chosen = self.subject.chosen;
        let to = match key {
            KeyCode::Down => chosen.map_or(0, |at| (at + 1).min(count - 1)),
            KeyCode::Up => chosen.map_or(count - 1, |at| at.saturating_sub(1)),
            KeyCode::Char(c @ '1'..='9') => {
                let at = usize::from(c as u8 - b'1');
                if at >= count {
                    return true;
                }
                at
            }
            _ => return false,
        };
        self.subject.chosen = Some(to);
        true
    }

    /// The lines of the subject, in `room` columns.
    pub(super) fn about_the_subject(&self, room: usize) -> Vec<(String, Tone)> {
        let line = |words: String, tone| (cut(&words, room), tone);
        // Under the words of the first line.
        let under = " ".repeat(14);
        let common = |one: &Candidate| format!("in common: {}", in_common(&one.fact));
        let spoken = |one: &Candidate| one.objective.clone();
        match self.found() {
            None => Vec::new(),
            Some(Found::Same(one)) if self.subject.apart => vec![line(
                format!(
                    "ANOTHER SUBJECT  it opens its own mission, beside {}",
                    named(one, room, 50)
                ),
                Tone::Same,
            )],
            Some(Found::Same(one)) => vec![
                line(
                    format!(
                        "SAME SUBJECT  it joins {}, as one more action",
                        named(one, room, 41)
                    ),
                    Tone::Same,
                ),
                line(format!("{under}{}", spoken(one)), Tone::Dim),
                line(format!("{under}{}", common(one)), Tone::Fact),
            ],
            Some(Found::Unsure(several)) => {
                let mut lines = Vec::new();
                if let [one] = several {
                    lines.push(line(
                        format!(
                            "NOT SURE      is it the subject of {}?",
                            named(one, room, 36)
                        ),
                        Tone::Doubt,
                    ));
                    lines.push(line(format!("{under}{}", spoken(one)), Tone::Dim));
                    lines.push(line(format!("{under}{}", common(one)), Tone::Fact));
                } else {
                    lines.push(line(
                        "NOT SURE      is it the subject of one of these?".to_owned(),
                        Tone::Doubt,
                    ));
                    let names = several.iter().take(JOINS).map(|one| cut(&one.name, NAMED));
                    let widest = names.clone().map(|name| name.width()).max().unwrap_or(0);
                    for (name, one) in names.zip(several) {
                        let gap = " ".repeat(widest + 2 - name.width());
                        lines.push(line(format!("  {name}{gap}{}", common(one)), Tone::Fact));
                    }
                    let more: Vec<&str> = several
                        .iter()
                        .skip(JOINS)
                        .map(|o| o.name.as_str())
                        .collect();
                    if !more.is_empty() {
                        lines.push(line(
                            format!("  and {} more: {}", more.len(), more.join(", ")),
                            Tone::Dim,
                        ));
                    }
                }
                let answers = self.answers();
                let widest = answers.iter().map(|(label, _)| label.width()).max();
                let column = widest.unwrap_or(0) + 4;
                for (at, (label, effect)) in answers.into_iter().enumerate() {
                    let chosen = self.subject.chosen == Some(at);
                    let pointer = if chosen { "›" } else { " " };
                    let gap = " ".repeat(column - label.width());
                    let start = format!("  {pointer} {} {label}{gap}", at + 1);
                    let left = room.saturating_sub(start.width());
                    // What follows the name is said in the first line too.
                    let short = effect.split(", ").next().unwrap_or_default();
                    let effect = if effect.width() <= left {
                        effect
                    } else {
                        cut(short, left)
                    };
                    lines.push((start, Tone::Answer { chosen, effect }));
                }
                lines
            }
        }
    }

    /// The keys, when the subject changes what Enter does.
    pub(super) fn keys_of_the_subject(&self, room: usize) -> Option<String> {
        let here = match self.current() {
            Field::Repositories | Field::Remember | Field::Questions => "space tick",
            Field::Task | Field::Name | Field::Path => "tab next field",
            _ => "←→ change",
        };
        Some(match self.found()? {
            Found::Same(one) => {
                let name = cut(&one.name, NAMED);
                if self.subject.apart {
                    format!("{here}   ↵ launch   ctrl+n join {name}   esc cancel")
                } else {
                    let keys = format!("↵ join {name}   ctrl+n open another mission   esc cancel");
                    if here.width() + 3 + keys.width() <= room {
                        format!("{here}   {keys}")
                    } else {
                        keys
                    }
                }
            }
            Found::Unsure(_) if self.current() == Field::Subject => format!(
                "↑↓ 1-{} choose, then ↵ launches   tab next field   esc cancel",
                self.answers().len()
            ),
            Found::Unsure(_) if self.subject.chosen.is_none() => {
                format!("{here}   ↵ choose below   esc cancel")
            }
            Found::Unsure(_) => format!("{here}   ↵ launch   esc cancel"),
        })
    }
}

/// The name of a mission in a line of `room` columns where `others` are said.
fn named(one: &Candidate, room: usize, others: usize) -> String {
    cut(&one.name, room.saturating_sub(others).max(NAMED))
}

/// What a line of the subject is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Same,
    Doubt,
    Dim,
    /// What it comes from.
    Fact,
    /// An answer, with what it does beside it.
    Answer {
        chosen: bool,
        effect: String,
    },
}
