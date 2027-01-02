//! What volee does of good practice by itself, in the interface (ADR 0079): the
//! tab of the settings that lists each practice with the position that applies
//! here and where it comes from, and the question that is asked once.
//!
//! The rule is [`volee_core::practice`], asked with what the snapshot says: the
//! window decides nothing. It writes nothing either: the daemon does, and a
//! change is on screen when its snapshot is.

pub(crate) mod advice;
mod draw;
#[cfg(test)]
mod tests;
pub(crate) mod words;

use std::path::Path;
use std::time::Duration;

use ratatui::crossterm::event::KeyCode;
use volee_core::practice::{Part, Place, Position, Practice, Scope, Stance, Verdict, shown};
use volee_proto::act::Acted;
use volee_proto::blocking;
use volee_proto::methods::Empty;
use volee_proto::practice::{
    About, PracticeAsked, PracticeGiveBack, PracticeSet, SetParams, Silenced, View,
};

pub(crate) use draw::{TAB, draw, draw_question};

use crate::app::{App, Effect, Overlay};

/// What is asked of the daemon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// One position, or a choice taken away.
    Set(SetParams),
    /// The question was shown and left without an answer.
    Asked,
    /// An advice that was silenced is given back.
    GiveBack(About),
    /// The answer to the advice that is said.
    Answer(volee_proto::practice::AnswerParams),
    /// A yes whose act is a launch: this interface does it once the daemon
    /// took the answer, since the daemon starts no agent (ADR 0084).
    Does(volee_proto::practice::AnswerParams, volee_proto::grow::Does),
    /// The next action of a mission, held while the machine is shared, goes on.
    LetGo(volee_proto::share::LetGo),
}

/// Asks the daemon, off the loop.
pub(crate) fn ask(socket: &Path, ask: Ask) -> Acted {
    let quick = Duration::from_secs(10);
    let said = match ask {
        Ask::Set(params) => blocking::call::<PracticeSet>(socket, params, quick),
        Ask::Asked => blocking::call::<PracticeAsked>(socket, Empty {}, quick),
        Ask::GiveBack(about) => blocking::call::<PracticeGiveBack>(socket, about, quick),
        Ask::LetGo(which) => blocking::call::<volee_proto::share::ShareLetGo>(socket, which, quick),
        // "yes" does the act before the daemon answers: a merge asks for its checks.
        Ask::Answer(params) | Ask::Does(params, _) => blocking::call::<
            volee_proto::practice::PracticeAnswer,
        >(
            socket, params, Duration::from_secs(120)
        ),
    };
    said.unwrap_or_else(|error| Acted {
        ok: false,
        message: error.to_string(),
    })
}

/// Asks the daemon on a thread of its own, and carries what it said back.
pub(crate) fn send(asked: Ask, socket: &Path, sender: crate::leaving::Carrier) {
    let socket = socket.to_owned();
    std::thread::spawn(move || {
        let said = ask(&socket, asked);
        let reply = crate::act::Reply::Practice(said);
        let _ = sender.send(crate::run::Message::Reply(Box::new(reply)));
    });
}

/// The tab: the line the arrows are on, the scope that is being set, and what
/// was said last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub(super) at: usize,
    /// Which of the scopes of [`App::practice_scopes`] is being set.
    pub(super) scope: usize,
    /// What became of the last change, and whether it was kept.
    pub(super) said: Option<(bool, String)>,
}

/// The question, asked once of somebody who updated: the cursor is on
/// `propose`, since an update changes nobody's behaviour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question {
    pub(super) at: usize,
}

impl Default for Question {
    fn default() -> Self {
        Self { at: 1 }
    }
}

/// A line of the tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line<'a> {
    /// The position of the scope itself.
    Scope,
    /// One practice.
    Practice(&'static Practice),
    /// An advice that is no longer said.
    Silenced(&'a Silenced),
}

/// The lines of the tab, in their order.
pub(super) fn lines(view: &View) -> Vec<Line<'_>> {
    std::iter::once(Line::Scope)
        .chain(shown().map(Line::Practice))
        .chain(view.silenced.iter().map(Line::Silenced))
        .collect()
}

/// What volee does of `practice` in `place`: of what it does by itself when it
/// has such a side, else of its advice.
pub(super) fn stance(view: &View, practice: &Practice, place: &Place<'_>) -> Stance {
    view.said.stance(practice, Part::Act, place)
}

/// Whether the advice of `practice` is done without asking in `place`: the
/// practice was set to `look_after` by its name.
pub(super) fn always(view: &View, practice: &Practice, place: &Place<'_>) -> bool {
    practice.is_chosen()
        && practice.advises
        && view.said.stance(practice, Part::Advice, place).verdict == Verdict::Do
}

/// The place a scope stands for: what is asked there.
pub(super) fn place<'a>(scope: &'a Scope, project: Option<&'a str>) -> Place<'a> {
    match scope {
        Scope::All => Place::EVERYTHING,
        Scope::Project(name) => Place {
            project: volee_core::practice::Project::Named(name),
            mission: None,
        },
        // The settings only show what is chosen in a scope: with no project
        // beside a mission, what is said for everything is what shows there.
        Scope::Mission(name) => Place {
            project: volee_core::practice::Project::or_everything(project),
            mission: Some(name),
        },
    }
}

/// The position after `now` among nothing chosen and the three, or before.
fn beside(now: Option<Position>, forward: bool) -> Option<Position> {
    let all = [
        None,
        Some(Position::LookAfter),
        Some(Position::Propose),
        Some(Position::Never),
    ];
    let at = all.iter().position(|one| *one == now).unwrap_or_default();
    let count = all.len();
    all[if forward {
        (at + 1) % count
    } else {
        (at + count - 1) % count
    }]
}

impl App {
    /// The scopes that can be set from here: everything, then the project and
    /// the mission of the agent the person is on.
    pub(crate) fn practice_scopes(&self) -> Vec<Scope> {
        let agent = self.acted_on();
        let project = agent.and_then(|agent| agent.repo.clone());
        let mission = agent.and_then(|agent| agent.mission.clone());
        std::iter::once(Scope::All)
            .chain(project.map(Scope::Project))
            .chain(mission.map(Scope::Mission))
            .collect()
    }

    /// The project of the agent the person is on.
    pub(super) fn practice_project(&self) -> Option<String> {
        self.acted_on().and_then(|agent| agent.repo.clone())
    }

    /// Opens the tab, on its first line.
    pub(crate) fn open_practice(&mut self) {
        if !self.snapshot.practice.known {
            self.say("this daemon is older than the setting: restart it".to_owned());
            return;
        }
        self.overlay = Some(Overlay::Practice(Window::default()));
    }

    /// Whether the question is due: the daemon knows the setting, nobody
    /// answered it, it was never put, the files can be read, and this is a calm
    /// moment: nothing is open, nothing waits for the person, and the guided
    /// start is not on screen.
    pub(crate) fn practice_question_is_due(&self) -> bool {
        let view = &self.snapshot.practice;
        view.known
            && !view.said.answered()
            && !view.said.asked
            && view.said.unreadable.is_none()
            && self.overlay.is_none()
            && self.setup.is_none()
            && self.live.is_none()
            && self.snapshot.decisions.is_empty()
            && !self.snapshot.agents.is_empty()
    }

    /// Puts the question, when it is due.
    pub(crate) fn ask_practice_once(&mut self) {
        if self.practice_question_is_due() {
            self.overlay = Some(Overlay::PracticeQuestion(Question::default()));
        }
    }

    /// The keys of the question. Leaving it changes nothing and is remembered:
    /// it is not put twice, and the settings answer it later.
    pub(crate) fn practice_question_key(
        &mut self,
        mut question: Question,
        code: KeyCode,
    ) -> Option<Effect> {
        let count = Position::ALL.len();
        match code {
            KeyCode::Up | KeyCode::Char('k') => question.at = (question.at + count - 1) % count,
            KeyCode::Down | KeyCode::Char('j') => question.at = (question.at + 1) % count,
            KeyCode::Enter => {
                let position = Position::ALL[question.at.min(count - 1)];
                self.overlay = None;
                self.note = Some(format!(
                    "good practice: {}. The settings (,) change it",
                    position.says()
                ));
                return Some(Effect::Practice(Ask::Set(SetParams {
                    guided: false,
                    scope: Scope::All,
                    practice: None,
                    position: Some(position),
                })));
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                self.overlay = None;
                self.note = Some(
                    "good practice: nothing changes until you choose, in the settings (,)"
                        .to_owned(),
                );
                return Some(Effect::Practice(Ask::Asked));
            }
            _ => {}
        }
        self.overlay = Some(Overlay::PracticeQuestion(question));
        None
    }

    /// The keys of the tab.
    pub(crate) fn practice_key(&mut self, mut window: Window, code: KeyCode) -> Option<Effect> {
        let view = self.snapshot.practice.clone();
        let scopes = self.practice_scopes();
        let lines = lines(&view);
        let count = lines.len();
        window.at = window.at.min(count - 1);
        window.scope = window.scope.min(scopes.len() - 1);
        window.said = None;
        let scope = scopes[window.scope].clone();
        let mut effect = None;
        match (code, &lines[window.at]) {
            (KeyCode::Esc | KeyCode::Char(',' | 'q'), _) => {
                self.overlay = None;
                return None;
            }
            (KeyCode::Tab, _) => {
                self.overlay = None;
                // Where 0.32 had the settings of the agent.
                let moved = self.settings_moved();
                self.open_settings_saying(moved);
                return None;
            }
            (KeyCode::Up | KeyCode::Char('k'), _) => window.at = (window.at + count - 1) % count,
            (KeyCode::Down | KeyCode::Char('j'), _) => window.at = (window.at + 1) % count,
            (KeyCode::Char('s'), _) => window.scope = (window.scope + 1) % scopes.len(),
            (KeyCode::Char('g'), Line::Silenced(silenced)) => {
                effect = Some(Ask::GiveBack(About {
                    practice: silenced.practice.clone(),
                    subject: silenced.subject.clone(),
                }));
            }
            (
                KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l' | ' ' | 'r'),
                Line::Scope | Line::Practice(_),
            ) => {
                let name = match &lines[window.at] {
                    Line::Practice(practice) => Some(practice.name),
                    _ => None,
                };
                let forced = match &lines[window.at] {
                    Line::Practice(practice) if !practice.is_chosen() => Some(*practice),
                    _ => None,
                };
                if let Some(practice) = forced {
                    window.said = Some((false, words::unchanged(practice).to_owned()));
                } else {
                    let chosen = (view.said.entries.iter())
                        .find(|entry| entry.scope == scope && entry.practice.as_deref() == name)
                        .map(|entry| entry.position);
                    let to = match code {
                        KeyCode::Char('r') => None,
                        KeyCode::Left | KeyCode::Char('h') => beside(chosen, false),
                        _ => beside(chosen, true),
                    };
                    if to != chosen {
                        effect = Some(Ask::Set(SetParams {
                            guided: false,
                            scope,
                            practice: name.map(str::to_owned),
                            position: to,
                        }));
                    }
                }
            }
            _ => {}
        }
        self.overlay = Some(Overlay::Practice(window));
        effect.map(Effect::Practice)
    }

    /// What the daemon said of a change: only a refusal is news, what was kept
    /// is on screen with its snapshot.
    pub(crate) fn practice_said(&mut self, said: &Acted) {
        if said.ok {
            return;
        }
        if let Some(Overlay::Practice(window)) = &mut self.overlay {
            window.said = Some((false, said.message.clone()));
        } else {
            self.note = Some(format!("good practice not kept: {}", said.message));
        }
    }
}

/// What the demo does of a change: on its own screen, and nowhere else.
pub(crate) fn pretend(view: &mut View, asked: Ask) {
    use volee_core::practice::{Entry, Source};
    match asked {
        Ask::Set(set) => {
            let entries = &mut view.said.entries;
            entries.retain(|entry| entry.scope != set.scope || entry.practice != set.practice);
            if let Some(position) = set.position {
                entries.push(Entry {
                    scope: set.scope,
                    practice: set.practice,
                    position,
                    source: Source::Chosen,
                    config: None,
                });
            }
        }
        Ask::Asked => view.said.asked = true,
        Ask::GiveBack(about) => view
            .silenced
            .retain(|one| one.practice != about.practice || one.subject != about.subject),
        Ask::Answer(_) | Ask::Does(..) => view.advice = None,
        // The demo holds nothing.
        Ask::LetGo(_) => {}
    }
}

/// A setting that somebody answered, for the demo and the tests.
pub(crate) fn invented() -> View {
    use volee_core::practice::{Entry, KNOWN, Said, Source};
    View {
        said: Said {
            entries: vec![Entry {
                scope: Scope::All,
                practice: None,
                position: Position::LookAfter,
                source: Source::Chosen,
                config: None,
            }],
            known: KNOWN,
            ..Said::default()
        },
        silenced: Vec::new(),
        known: true,
        advice: None,
        starts: Vec::new(),
    }
}
