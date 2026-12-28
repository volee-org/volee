//! The live view of an agent's pane (ADR 0017): read the pane's screen and
//! relay keys to it, **only while the view is open**, and only in a pane
//! found for sure.
//!
//! The pane stays where it is: nothing is stopped or moved. A Rex pane is
//! made as big as the view while the view is open, and gets its size back
//! when it closes (ADR 0026); a tmux pane is not resized; tuios and herdr
//! show a pane with a command of their own, which volee runs on a terminal of
//! its own and which sizes the pane by itself (ADR 0037). A view
//! is one thread ([`run`]) that holds a connection to the multiplexer, reads
//! the screen when the multiplexer says it changed, and passes keys on while
//! the agent is the program in front of the pane's terminal.

mod encode;
mod place;
mod presence;
mod pty;
mod rex;
mod screen;
mod tmux;
mod worker;

use std::sync::mpsc::{self, Receiver, Sender};

use volee_mux::{Endpoint, Pane};

pub use pty::{Colours, Program, Size};
pub use screen::{Cell, Color, Frame, History, Style};

/// The pane to view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// How to reach the multiplexer.
    pub endpoint: Endpoint,
    /// The agent's pane, found by variable or process, never guessed.
    pub pane: Pane,
    /// The agent's process: keys are relayed only while it is in front.
    pub agent_pid: u32,
    /// What a viewer on a terminal of volee's own is told of its colours.
    pub colours: Colours,
}

/// A key, without its release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// A character, as the keyboard layout produced it.
    Char(char),
    /// Enter.
    Enter,
    /// Escape.
    Esc,
    /// Backspace.
    Backspace,
    /// Tab.
    Tab,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Delete.
    Delete,
    /// Insert.
    Insert,
    /// A function key, 1 to 12.
    F(u8),
}

/// A key and its modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    /// The key.
    pub code: Code,
    /// Shift, meaningful for keys that are not characters.
    pub shift: bool,
    /// Control.
    pub ctrl: bool,
    /// Alt, or Option.
    pub alt: bool,
}

/// What goes to the pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key press.
    Key(Key),
    /// A pasted text, sent as one paste.
    Paste(String),
    /// A turn of the wheel at a cell of the pane, from 0. Dropped when the
    /// program in the pane does not read the mouse.
    Wheel {
        /// Away from the person.
        up: bool,
        /// The column.
        column: u16,
        /// The row.
        row: u16,
    },
    /// A move in the history (see [`History`]). [`History::Program`]: turns of
    /// the wheel. [`History::Kept`]: the view moves in the lines the terminal
    /// kept, and the pane hears nothing. [`History::None`]: nothing. It never
    /// types a key.
    Scroll {
        /// Towards the older lines.
        up: bool,
        /// How many lines.
        lines: u16,
    },
    /// Back to the end of the conversation, which the view follows again. Sent
    /// when the person starts to type.
    Follow,
}

/// What a view says while it runs. After anything but a frame, it has ended
/// and relays nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    /// The screen, when it differs from the last one said.
    Frame(Box<Frame>),
    /// The agent is no longer the program in front of the pane; why.
    Left(String),
    /// The pane is no longer there; what the multiplexer said.
    Gone(String),
    /// The multiplexer does not answer; what happened.
    Unreachable(String),
}

/// The sending end of a view: keys, and the view's life. Dropping it closes
/// the view.
#[derive(Debug)]
pub struct Handle(Sender<worker::Message>);

impl Handle {
    /// Queues an input. Before the pane is reached it waits; after the view
    /// ended it goes nowhere.
    pub fn send(&self, input: Input) {
        let _ = self.0.send(worker::Message::Input(input));
    }
}

impl Handle {
    /// Tells a terminal of volee's own (see [`run_program`]) that its view is
    /// now `size`. A view of a Rex pane asks Rex for that size and gives the
    /// pane back as it was when it ends; a view of a tmux pane ignores it.
    pub fn resize(&self, size: Size) {
        let _ = self.0.send(worker::Message::Resize(size));
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = self.0.send(worker::Message::Stop);
    }
}

/// The receiving end of a view, for [`run`].
#[derive(Debug)]
pub struct Inbox {
    sender: Sender<worker::Message>,
    receiver: Receiver<worker::Message>,
}

/// The two ends of a new view. Keys sent before [`run`] starts are kept.
pub fn channel() -> (Handle, Inbox) {
    let (sender, receiver) = mpsc::channel();
    (Handle(sender.clone()), Inbox { sender, receiver })
}

/// Views `target` until the handle is dropped or the pane is lost, in a view of
/// `size`. Blocks: give it a thread.
pub fn run(inbox: Inbox, target: &Target, size: Size, emit: &mut dyn FnMut(Update)) {
    let Inbox { sender, receiver } = inbox;
    let presence = presence::Ps::new(target.agent_pid);
    let connected = match &target.endpoint {
        Endpoint::Rex { socket } => rex::connect(socket, &target.pane, sender),
        Endpoint::Tmux { program, socket } => tmux::connect(program, socket, &target.pane, sender),
        Endpoint::Viewer {
            argv,
            env,
            unset,
            process,
        } => {
            // Held, or the end of the interface's handle would not be heard.
            drop(sender);
            let Some(tty) = presence::Processes::tty_of(&presence, *process) else {
                emit(Update::Left(
                    "volee cannot tell which terminal this pane is.".to_owned(),
                ));
                return;
            };
            let program = Program {
                argv: argv.clone(),
                cwd: std::env::temp_dir(),
                env: env.clone(),
                unset: unset.clone(),
                at_once: false,
                colours: target.colours,
            };
            let watch = presence::Watch::new(&presence, tty);
            pty::serve(&program, size, Some(watch), &receiver, emit);
            return;
        }
    };
    match connected {
        Ok(mut backend) => {
            worker::serve(backend.as_mut(), &presence, &receiver, emit);
        }
        Err(fault) => emit(fault.into()),
    }
}

/// Runs `program` on a terminal of volee's own, `size` big, and views it until
/// the handle is dropped or the program ends (ADR 0024). Blocks: give it a
/// thread. Dropping the handle closes the terminal, and the program gets a
/// hangup.
pub fn run_program(inbox: Inbox, program: &Program, size: Size, emit: &mut dyn FnMut(Update)) {
    let Inbox { receiver, .. } = inbox;
    pty::serve(program, size, None, &receiver, emit);
}
