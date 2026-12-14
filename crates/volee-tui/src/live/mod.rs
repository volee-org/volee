//! The live view of an agent: its screen inside volee, the keys going to it.
//!
//! This module keeps what the view shows and what a key does in it. The
//! reading and the typing are `volee-live`'s, started by [`io`].

pub(crate) mod draw;
pub(crate) mod io;

#[cfg(test)]
mod tests;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use volee_core::chord::{Chord, ChordKey};
use volee_live::{Code, Frame, Input, Key, Update};

use crate::app::{App, Connection, Effect, Overlay, Report};

/// Where a view is in its life.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The pane is being found and reached; keys wait.
    Opening,
    /// The screen follows the pane and keys go to it.
    Live,
    /// The agent is no longer in front of its pane; why.
    Left(String),
    /// The pane closed.
    Gone(String),
    /// The multiplexer does not answer.
    Unreachable(String),
}

/// How the last drawing placed the pane, for the wheel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    /// The screen cell of the first pane cell shown.
    pub(crate) at: (u16, u16),
    /// The first pane column shown.
    pub(crate) column: u16,
    /// The pane row of each line shown; a folded run has its first.
    pub(crate) rows: Vec<u16>,
    /// How many columns are shown.
    pub(crate) width: u16,
}

/// The view that is open.
#[derive(Clone, Debug)]
pub(crate) struct LiveView {
    pub(crate) session: String,
    pub(crate) name: String,
    /// `Rex` or `tmux`, once the pane is found.
    pub(crate) multiplexer: &'static str,
    pub(crate) phase: Phase,
    /// The last screen read.
    pub(crate) frame: Option<Box<Frame>>,
    pub(crate) placed: Placed,
    /// The pane's cursor on this screen, set by the drawing.
    pub(crate) cursor: Option<(u16, u16)>,
}

impl LiveView {
    fn opening(session: &str, name: &str) -> Self {
        Self {
            session: session.to_owned(),
            name: name.to_owned(),
            multiplexer: "",
            phase: Phase::Opening,
            frame: None,
            placed: Placed::default(),
            cursor: None,
        }
    }

    /// Whether keys go to the pane.
    pub(crate) fn typing(&self) -> bool {
        matches!(self.phase, Phase::Opening | Phase::Live)
    }
}

/// What the view's thread says.
#[derive(Debug)]
pub(crate) enum Said {
    /// The pane was found, in this multiplexer.
    Found(&'static str),
    Update(Update),
    /// There is no view of this agent: what to tell instead.
    Instead(Report),
}

/// Whether `key` is the chord `back`.
fn is(back: Chord, key: KeyEvent) -> bool {
    let held = (
        key.modifiers.contains(KeyModifiers::CONTROL),
        key.modifiers.contains(KeyModifiers::ALT),
    );
    // Some terminals send ctrl+space as a NUL.
    if key.code == KeyCode::Null {
        return back == Chord::default();
    }
    let same = match (back.key, key.code) {
        (ChordKey::Char(c), KeyCode::Char(pressed)) => c == pressed.to_ascii_lowercase(),
        (ChordKey::F(n), KeyCode::F(pressed)) => n == pressed,
        _ => false,
    };
    same && held == (back.ctrl, back.alt)
}

/// The key as the pane gets it.
fn relayed(key: KeyEvent) -> Option<Key> {
    let mut shift = key.modifiers.contains(KeyModifiers::SHIFT);
    let mut ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let code = match key.code {
        KeyCode::Char(c) => Code::Char(c),
        KeyCode::Null => {
            ctrl = true;
            Code::Char(' ')
        }
        KeyCode::Enter => Code::Enter,
        KeyCode::Esc => Code::Esc,
        KeyCode::Backspace => Code::Backspace,
        KeyCode::Tab => Code::Tab,
        KeyCode::BackTab => {
            shift = true;
            Code::Tab
        }
        KeyCode::Up => Code::Up,
        KeyCode::Down => Code::Down,
        KeyCode::Left => Code::Left,
        KeyCode::Right => Code::Right,
        KeyCode::Home => Code::Home,
        KeyCode::End => Code::End,
        KeyCode::PageUp => Code::PageUp,
        KeyCode::PageDown => Code::PageDown,
        KeyCode::Delete => Code::Delete,
        KeyCode::Insert => Code::Insert,
        KeyCode::F(n @ 1..=12) => Code::F(n),
        _ => return None,
    };
    Some(Key {
        code,
        shift,
        ctrl,
        alt: key.modifiers.contains(KeyModifiers::ALT),
    })
}

impl App {
    /// The key that leaves the view.
    pub(crate) fn back_key(&self) -> Chord {
        self.act.settings.back.parse().unwrap_or_default()
    }

    /// Opens the view of `session`.
    pub(crate) fn view_agent(&mut self, session: String) -> Option<Effect> {
        if matches!(self.connection, Connection::Offline(_)) {
            self.overlay = Some(Overlay::Told(Report {
                title: "view".to_owned(),
                lines: vec!["The daemon is unreachable: it says where agents are.".to_owned()],
            }));
            return None;
        }
        let name = self
            .agent(&session)
            .map_or_else(|| session.clone(), Self::name);
        self.overlay = None;
        self.live = Some(LiveView::opening(&session, &name));
        Some(Effect::View(session))
    }

    /// The multiplexer the selected agent can be gone to in, when it can.
    pub(crate) fn there(&self) -> Option<&'static str> {
        let (session, multiplexer) = self.there.as_ref()?;
        (self.selected.as_ref() == Some(session)).then_some(*multiplexer)
    }

    /// A key while the view is open: the back key leaves, anything else goes
    /// to the agent.
    pub(crate) fn live_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let back = self.back_key();
        let view = self.live.as_mut()?;
        if is(back, key) {
            self.live = None;
            return None;
        }
        if view.typing() {
            return relayed(key).map(|key| Effect::Relay(Input::Key(key)));
        }
        match key.code {
            KeyCode::Esc | KeyCode::Enter => self.live = None,
            KeyCode::Char('r') if matches!(view.phase, Phase::Unreachable(_)) => {
                let session = view.session.clone();
                return self.view_agent(session);
            }
            _ => {}
        }
        None
    }

    pub(crate) fn live_paste(&mut self, text: &str) -> Option<Effect> {
        let typing = self.live.as_ref().is_some_and(LiveView::typing);
        // Terminals end the lines of a paste with a carriage return.
        typing.then(|| Effect::Relay(Input::Paste(text.replace("\r\n", "\n").replace('\r', "\n"))))
    }

    pub(crate) fn live_mouse(&mut self, mouse: MouseEvent) -> Option<Effect> {
        let view = self.live.as_ref().filter(|v| v.typing())?;
        let up = match mouse.kind {
            MouseEventKind::ScrollUp => true,
            MouseEventKind::ScrollDown => false,
            _ => return None,
        };
        let Placed {
            at,
            column: first,
            rows,
            width,
        } = &view.placed;
        let column = mouse.column.checked_sub(at.0).filter(|c| c < width)?;
        let row = *rows.get(usize::from(mouse.row.checked_sub(at.1)?))?;
        Some(Effect::Relay(Input::Wheel {
            up,
            column: column + first,
            row,
        }))
    }

    /// Takes what the view's thread said.
    pub(crate) fn live_said(&mut self, said: Said) {
        let Some(view) = &mut self.live else {
            return;
        };
        match said {
            Said::Found(multiplexer) => view.multiplexer = multiplexer,
            Said::Update(Update::Frame(frame)) => {
                view.frame = Some(frame);
                view.phase = Phase::Live;
            }
            Said::Update(Update::Left(why)) => view.phase = Phase::Left(why),
            Said::Update(Update::Gone(why)) => view.phase = Phase::Gone(why),
            Said::Update(Update::Unreachable(why)) => view.phase = Phase::Unreachable(why),
            Said::Instead(report) => {
                self.live = None;
                self.overlay = Some(Overlay::Told(report));
            }
        }
    }
}
