//! The loop of a view, the same for every multiplexer: read when told that
//! the screen changed, at most thirty times a second, and relay keys while
//! the agent is there.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::presence::{self, Processes, Watch};
use crate::screen::{Frame, History};
use crate::{Input, Update};

/// The shortest time between two reads: thirty a second.
const GAP: Duration = Duration::from_millis(33);
/// A read that costs much (a long scrollback) is spaced further: the pause
/// is this many times its duration.
const BUSY: u32 = 4;
/// A presence check this recent is trusted for a key.
pub(crate) const FRESH_FOR_A_KEY: Duration = Duration::from_millis(100);
/// And this recent for a frame. An older one is renewed, and a frame shown on
/// a trusted check is confirmed once this time has passed.
pub(crate) const FRESH_FOR_A_FRAME: Duration = Duration::from_millis(300);
/// How long a pane may take to close after its agent's process ended. A pane
/// that was the agent's own command closes a moment after it ends: until then
/// the view cannot tell a pane that closes (GONE) from one that stays (LEFT).
#[cfg(not(test))]
pub(crate) const CLOSING: Duration = Duration::from_millis(1500);
#[cfg(test)]
pub(crate) const CLOSING: Duration = Duration::from_millis(300);
/// How often the pane is asked meanwhile.
const CLOSING_GAP: Duration = Duration::from_millis(50);
/// How long a pane that did not close in time is still looked at, and how often.
const LATE: Duration = Duration::from_secs(30);
const LATE_GAP: Duration = Duration::from_millis(500);
/// How often a silent view answers what its server asks (pings).
const IDLE: Duration = Duration::from_secs(1);

pub(crate) enum Message {
    Input(Input),
    /// The terminal of volee's own is another size.
    Resize(crate::Size),
    /// The multiplexer says the screen changed.
    Changed,
    /// The multiplexer's stream ended.
    Lost(Fault),
    Stop,
}

/// Why a view ends.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Fault {
    #[error("{0}")]
    Gone(String),
    #[error("{0}")]
    Unreachable(String),
}

impl From<Fault> for Update {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Gone(why) => Self::Gone(why),
            Fault::Unreachable(why) => Self::Unreachable(why),
        }
    }
}

/// A connection to the pane.
pub(crate) trait Backend {
    /// The terminal device of the pane, or `None` when it cannot be told.
    fn tty(&mut self, processes: &dyn Processes) -> Result<Option<String>, Fault>;
    fn read(&mut self) -> Result<Frame, Fault>;
    fn send(&mut self, input: &Input) -> Result<(), Fault>;
    /// Called now and then while nothing happens.
    fn idle(&mut self) -> Result<(), Fault> {
        Ok(())
    }
    /// Asks the pane to be `size` for as long as the view is open (ADR 0026).
    /// The pane's own size is given back when the backend is dropped, on every
    /// way out of the view. A backend that cannot resize a pane ignores it.
    fn resize(&mut self, _size: crate::Size) -> Result<(), Fault> {
        Ok(())
    }
}

pub(crate) fn serve(
    backend: &mut dyn Backend,
    processes: &dyn Processes,
    receiver: &Receiver<Message>,
    emit: &mut dyn FnMut(Update),
) {
    if let Err(end) = view(backend, processes, receiver, emit) {
        let end = settled(end, backend, processes);
        let ended = agent_ended(&end);
        emit(end);
        if ended && let Some(gone) = closed_late(backend, processes, receiver) {
            emit(gone);
        }
    }
}

fn agent_ended(end: &Update) -> bool {
    matches!(end, Update::Left(why) if why == presence::ENDED)
}

/// On a busy machine a pane closes later than [`CLOSING`]: the view said LEFT,
/// and is told when the pane goes, for as long as it is open and at most
/// [`LATE`]. Nothing is typed meanwhile.
fn closed_late(
    backend: &mut dyn Backend,
    processes: &dyn Processes,
    receiver: &Receiver<Message>,
) -> Option<Update> {
    let until = Instant::now() + LATE;
    let mut next = Instant::now() + LATE_GAP;
    while Instant::now() < until {
        match receiver.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return None,
            Ok(Message::Lost(fault @ Fault::Gone(_))) => return Some(fault.into()),
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {
                match backend.tty(processes) {
                    Err(fault @ Fault::Gone(_)) => return Some(fault.into()),
                    Err(Fault::Unreachable(_)) => return None,
                    Ok(_) => {}
                }
                next = Instant::now() + LATE_GAP;
            }
        }
    }
    None
}

/// What ends a view that saw the agent's process end. The pane may be about to
/// close, which says GONE and not LEFT: the pane is asked for a moment, and if
/// it is not there any more, that is what the view says.
fn settled(end: Update, backend: &mut dyn Backend, processes: &dyn Processes) -> Update {
    if !agent_ended(&end) {
        return end;
    }
    let until = Instant::now() + CLOSING;
    while Instant::now() < until {
        if let Err(fault) = backend.tty(processes) {
            return fault.into();
        }
        std::thread::sleep(CLOSING_GAP);
    }
    end
}

fn view(
    backend: &mut dyn Backend,
    processes: &dyn Processes,
    receiver: &Receiver<Message>,
    emit: &mut dyn FnMut(Update),
) -> Result<(), Update> {
    let tty = backend
        .tty(processes)?
        .ok_or_else(|| Update::Left("volee cannot tell which terminal this pane is.".to_owned()))?;
    let mut watch = Watch::new(processes, tty);
    let left = |why: &str| Update::Left(why.to_owned());
    // Nothing of a pane is read before the agent is seen in it.
    watch.check(FRESH_FOR_A_FRAME).map_err(left)?;
    let mut shown: Option<Frame> = None;
    let mut changed = true;
    let mut next_read = Instant::now();
    // When to make sure the agent is still there after a frame.
    let mut confirm: Option<Instant> = None;
    loop {
        let now = Instant::now();
        if confirm.is_some_and(|at| at <= now) {
            confirm = None;
            watch.check(Duration::ZERO).map_err(left)?;
        }
        if changed && next_read <= now {
            changed = false;
            let frame = backend.read()?;
            let took = now.elapsed();
            next_read = now + GAP.max(took * BUSY);
            if shown.as_ref() != Some(&frame) {
                if !watch.check(FRESH_FOR_A_FRAME).map_err(left)? {
                    confirm = Some(Instant::now() + FRESH_FOR_A_FRAME);
                }
                emit(Update::Frame(Box::new(frame.clone())));
                shown = Some(frame);
            }
        }
        let now = Instant::now();
        let wait = [
            changed.then(|| next_read.saturating_duration_since(now)),
            confirm.map(|at| at.saturating_duration_since(now)),
        ]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(IDLE);
        match receiver.recv_timeout(wait) {
            Ok(Message::Input(input)) => {
                watch.check(FRESH_FOR_A_KEY).map_err(left)?;
                backend.send(&input)?;
                // What is shown moves with the view, not only with the pane.
                changed |= matches!(input, Input::Scroll { .. } | Input::Follow)
                    || shown.as_ref().is_some_and(is_up);
            }
            Ok(Message::Changed) => changed = true,
            Ok(Message::Resize(size)) => {
                // A refusal leaves the pane as it is: the view still works,
                // at the pane's size.
                if backend.resize(size).is_ok() {
                    changed = true;
                }
            }
            Ok(Message::Lost(fault)) => return Err(fault.into()),
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => {
                // The pane is left as it was found: at the end of its program's
                // own history, when the view moved in it.
                if shown.is_some_and(|f| f.history == History::Program)
                    && watch.check(FRESH_FOR_A_KEY).is_ok()
                {
                    let _ = backend.send(&Input::Follow);
                }
                return Ok(());
            }
            Err(RecvTimeoutError::Timeout) => backend.idle()?,
        }
    }
}

/// Whether the frame shows an earlier part of the history.
fn is_up(frame: &Frame) -> bool {
    matches!(frame.history, History::Kept { below, .. } if below > 0)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::mpsc;

    use super::*;
    use crate::presence::Process;
    use crate::{Code, Key};

    struct Pane {
        reads: u32,
        sent: Vec<Input>,
        resized: Vec<crate::Size>,
    }

    impl Backend for Pane {
        fn tty(&mut self, _: &dyn Processes) -> Result<Option<String>, Fault> {
            Ok(Some("ttys001".into()))
        }
        fn read(&mut self) -> Result<Frame, Fault> {
            self.reads += 1;
            Ok(Frame {
                columns: u16::try_from(self.reads).unwrap_or(0),
                ..Frame::default()
            })
        }
        fn send(&mut self, input: &Input) -> Result<(), Fault> {
            self.sent.push(input.clone());
            Ok(())
        }
        fn resize(&mut self, size: crate::Size) -> Result<(), Fault> {
            self.resized.push(size);
            Ok(())
        }
    }

    /// Answers each question from a list, then keeps the last answer.
    struct Agent(RefCell<Vec<bool>>);

    impl Processes for Agent {
        fn agent(&self) -> Option<Process> {
            let mut answers = self.0.borrow_mut();
            let there = if answers.len() > 1 {
                answers.remove(0)
            } else {
                answers[0]
            };
            there.then(|| Process {
                group: 1,
                foreground: 1,
                tty: "ttys001".into(),
            })
        }
        fn tty_of(&self, _: u32) -> Option<String> {
            None
        }
    }

    fn key(c: char) -> Input {
        Input::Key(Key {
            code: Code::Char(c),
            shift: false,
            ctrl: false,
            alt: false,
        })
    }

    fn drive(there: Vec<bool>, messages: Vec<Message>) -> (Pane, Vec<Update>) {
        let (sender, receiver) = mpsc::channel();
        for message in messages {
            sender.send(message).expect("open");
        }
        drop(sender);
        let mut pane = Pane {
            reads: 0,
            sent: Vec::new(),
            resized: Vec::new(),
        };
        let mut said = Vec::new();
        serve(
            &mut pane,
            &Agent(RefCell::new(there)),
            &receiver,
            &mut |u| {
                said.push(u);
            },
        );
        (pane, said)
    }

    #[test]
    fn keys_queued_before_the_pane_is_reached_go_in_order() {
        let (pane, said) = drive(
            vec![true],
            vec![Message::Input(key('a')), Message::Input(key('b'))],
        );
        assert_eq!(pane.sent, [key('a'), key('b')]);
        assert!(matches!(said[..], [Update::Frame(_)]));
    }

    #[test]
    fn nothing_is_read_or_typed_in_a_pane_the_agent_is_not_in() {
        let (pane, said) = drive(vec![false], vec![Message::Input(key('a'))]);
        assert_eq!((pane.reads, pane.sent.len()), (0, 0));
        assert!(matches!(said[..], [Update::Left(_)]));
    }

    /// There until the test says it left.
    struct Leaving(Cell<bool>);

    impl Processes for Leaving {
        fn agent(&self) -> Option<Process> {
            self.0.get().then(|| Process {
                group: 1,
                foreground: 1,
                tty: "ttys001".into(),
            })
        }
        fn tty_of(&self, _: u32) -> Option<String> {
            None
        }
    }

    #[test]
    fn a_key_after_the_agent_left_reaches_nobody() {
        let (sender, receiver) = mpsc::channel();
        let mut pane = Pane {
            reads: 0,
            sent: Vec::new(),
            resized: Vec::new(),
        };
        let mut said = Vec::new();
        // There when the view opens; gone once a frame is shown, and the key
        // is typed only when what was last checked is too old to be trusted.
        let agent = Leaving(Cell::new(true));
        serve(&mut pane, &agent, &receiver, &mut |u| {
            if matches!(u, Update::Frame(_)) {
                agent.0.set(false);
                std::thread::sleep(FRESH_FOR_A_KEY * 2);
                sender.send(Message::Input(key('a'))).expect("open");
            }
            said.push(u);
        });
        assert_eq!(pane.sent, []);
        assert!(matches!(said[..], [Update::Frame(_), Update::Left(_)]));
    }

    /// A pane that closes once the agent's process ended: it answers the first
    /// question (the view's opening) and then says it is gone.
    struct Closing(u32);

    impl Backend for Closing {
        fn tty(&mut self, _: &dyn Processes) -> Result<Option<String>, Fault> {
            self.0 += 1;
            if self.0 > 1 {
                return Err(Fault::Gone("tmux has no pane %1.".into()));
            }
            Ok(Some("ttys001".into()))
        }
        fn read(&mut self) -> Result<Frame, Fault> {
            Ok(Frame::default())
        }
        fn send(&mut self, _: &Input) -> Result<(), Fault> {
            Ok(())
        }
    }

    #[test]
    fn a_pane_that_closes_after_its_agent_ended_is_gone_not_left() {
        let (_sender, receiver) = mpsc::channel();
        let mut said = Vec::new();
        serve(
            &mut Closing(0),
            &Agent(RefCell::new(vec![false])),
            &receiver,
            &mut |u| said.push(u),
        );
        assert!(matches!(&said[..], [Update::Gone(why)] if why.contains("no pane")));
    }

    #[test]
    fn a_pane_slow_to_close_is_left_and_then_gone() {
        struct Slow(Instant);
        impl Backend for Slow {
            fn tty(&mut self, _: &dyn Processes) -> Result<Option<String>, Fault> {
                if self.0.elapsed() > CLOSING * 2 {
                    return Err(Fault::Gone("tmux has no pane %1.".into()));
                }
                Ok(Some("ttys001".into()))
            }
            fn read(&mut self) -> Result<Frame, Fault> {
                Ok(Frame::default())
            }
            fn send(&mut self, _: &Input) -> Result<(), Fault> {
                panic!("typed in a pane its agent left");
            }
        }
        let (sender, receiver) = mpsc::channel();
        sender.send(Message::Input(key('a'))).expect("open");
        let mut said = Vec::new();
        serve(
            &mut Slow(Instant::now()),
            &Agent(RefCell::new(vec![false])),
            &receiver,
            &mut |u| said.push(u),
        );
        assert!(
            matches!(&said[..], [Update::Left(_), Update::Gone(why)] if why.contains("no pane")),
            "{said:?}"
        );
    }

    #[test]
    fn a_pane_that_stays_after_its_agent_ended_is_left() {
        // The ordinary fake pane answers for ever: a shell stayed behind.
        let (_, said) = drive(vec![false], vec![]);
        assert!(matches!(&said[..], [Update::Left(why)] if why == presence::ENDED));
    }

    #[test]
    fn a_resize_reaches_the_pane() {
        let size = crate::Size {
            columns: 100,
            rows: 28,
        };
        let (pane, said) = drive(vec![true], vec![Message::Resize(size)]);
        assert_eq!(pane.resized, [size]);
        assert!(said.iter().all(|u| matches!(u, Update::Frame(_))));
    }

    #[test]
    fn a_move_goes_in_its_place_among_the_keys() {
        let up = Input::Scroll { up: true, lines: 3 };
        let inputs = [up, Input::Follow, key('a'), key('b')];
        let messages = inputs.iter().cloned().map(Message::Input).collect();
        let (pane, said) = drive(vec![true], messages);
        assert_eq!(pane.sent, inputs);
        assert!(said.iter().all(|u| matches!(u, Update::Frame(_))));
    }

    #[test]
    fn a_move_is_shown_though_the_pane_says_nothing() {
        let (sender, receiver) = mpsc::channel();
        let mut pane = Pane {
            reads: 0,
            sent: Vec::new(),
            resized: Vec::new(),
        };
        let mut frames = 0;
        serve(
            &mut pane,
            &Agent(RefCell::new(vec![true])),
            &receiver,
            &mut |u| {
                assert!(matches!(u, Update::Frame(_)));
                frames += 1;
                let next = if frames == 1 {
                    Message::Input(Input::Follow)
                } else {
                    Message::Stop
                };
                sender.send(next).expect("open");
            },
        );
        assert_eq!((frames, pane.reads), (2, 2));
    }

    #[test]
    fn a_program_moved_in_its_own_history_is_brought_back_when_the_view_closes() {
        struct Program(Vec<Input>);
        impl Backend for Program {
            fn tty(&mut self, _: &dyn Processes) -> Result<Option<String>, Fault> {
                Ok(Some("ttys001".into()))
            }
            fn read(&mut self) -> Result<Frame, Fault> {
                Ok(Frame {
                    history: History::Program,
                    ..Frame::default()
                })
            }
            fn send(&mut self, input: &Input) -> Result<(), Fault> {
                self.0.push(input.clone());
                Ok(())
            }
        }
        let (sender, receiver) = mpsc::channel();
        let up = Input::Scroll { up: true, lines: 3 };
        sender.send(Message::Input(up.clone())).expect("open");
        sender.send(Message::Stop).expect("open");
        let mut program = Program(Vec::new());
        let there = Agent(RefCell::new(vec![true]));
        serve(&mut program, &there, &receiver, &mut |_| {});
        assert_eq!(program.0, [up, Input::Follow]);
    }

    #[test]
    fn a_lost_stream_ends_the_view() {
        let lost = Message::Lost(Fault::Gone("block closed".into()));
        let (_, said) = drive(vec![true], vec![lost, Message::Input(key('a'))]);
        assert!(
            matches!(&said[..], [Update::Frame(_), Update::Gone(why)] if why == "block closed")
        );
    }
}
