//! Tells the daemon whether this terminal has the focus, so that a system
//! notification calls the person while volee is open behind another window
//! (ADR 0065). A terminal that never speaks of its focus is not told of: the
//! daemon then takes it for looked at.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use ratatui::crossterm::event::{Event, KeyEventKind};
use volee_proto::blocking;
use volee_proto::waits::{Focus as Said, UiFocus};

use crate::run::Message;

#[derive(Debug)]
pub(crate) struct Focus {
    /// What the terminal said last.
    now: Option<bool>,
    /// The daemon went away: it knows nothing any more.
    lost: bool,
    tell: Sender<bool>,
}

impl Focus {
    /// Calls the daemon off the loop, one word after the other.
    pub(crate) fn new(socket: PathBuf) -> Self {
        let (tell, told) = mpsc::channel::<bool>();
        thread::spawn(move || {
            while let Ok(first) = told.recv() {
                let focused = told.try_iter().last().unwrap_or(first);
                let pid = std::process::id();
                let said = Said { pid, focused };
                let _ = blocking::call::<UiFocus>(&socket, said, Duration::from_secs(5));
            }
        });
        Self::with(tell)
    }

    fn with(tell: Sender<bool>) -> Self {
        Self {
            now: None,
            lost: false,
            tell,
        }
    }

    pub(crate) fn heard(&mut self, message: &Message) {
        let focused = match message {
            Message::Input(Event::FocusGained) => true,
            Message::Input(Event::FocusLost) => false,
            // A terminal that says when it loses the focus, and not that it has
            // it back.
            Message::Input(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                if self.now != Some(false) {
                    return;
                }
                true
            }
            Message::Lost => {
                self.lost = true;
                return;
            }
            Message::Snapshot(_) if self.lost => {
                self.lost = false;
                if let Some(now) = self.now {
                    let _ = self.tell.send(now);
                }
                return;
            }
            _ => return,
        };
        self.now = Some(focused);
        let _ = self.tell.send(focused);
    }
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyCode, KeyEvent};
    use volee_proto::ui::Snapshot;

    use super::*;

    #[test]
    fn the_daemon_hears_each_change_and_again_when_it_comes_back() {
        let (tell, told) = mpsc::channel();
        let mut focus = Focus::with(tell);
        let mut said = |message: Message| {
            focus.heard(&message);
            told.try_iter().collect::<Vec<bool>>()
        };
        let key = || Message::Input(Event::Key(KeyEvent::from(KeyCode::Enter)));
        let snapshot = || Message::Snapshot(Box::new(Snapshot::default()));
        // A terminal that says nothing is not spoken of.
        assert!(said(key()).is_empty());
        assert!(said(Message::Lost).is_empty());
        assert!(said(snapshot()).is_empty());
        assert_eq!(said(Message::Input(Event::FocusLost)), [false]);
        assert!(said(snapshot()).is_empty());
        assert!(said(Message::Lost).is_empty());
        assert_eq!(said(snapshot()), [false]);
        assert_eq!(said(key()), [true]);
        assert!(said(key()).is_empty());
    }
}
