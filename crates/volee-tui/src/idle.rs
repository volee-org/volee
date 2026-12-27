//! The birds that come by themselves when nobody has touched volee for a
//! while, as a screen saver does, and how they go.
//!
//! Only the rules, on facts given to them: what is on screen, when, and what
//! the person just did. They read no clock and draw nothing. The birds opened
//! by a key are another matter, and keep their keys.

use serde_json::Value;

use crate::guard::BURST_MS;

/// The rest of what brought the screen back may be slower than a burst: a key
/// held down repeats only after a while, and `␣ a` is typed as two keys.
const REST_MS: i64 = 800;

/// How long that slower rest is waited for: who goes on without looking up is
/// not deaf to volee for ever.
const RESTS_MS: i64 = 3_000;

const MINUTE: i64 = 60_000;

/// How long without a gesture before the birds come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// They never come by themselves.
    Never,
    /// That many minutes.
    Minutes(u16),
}

impl Default for After {
    fn default() -> Self {
        Self::Minutes(5)
    }
}

impl After {
    /// What the person chooses among.
    pub const CHOICES: [Self; 5] = [
        Self::Minutes(1),
        Self::Minutes(5),
        Self::Minutes(10),
        Self::Minutes(30),
        Self::Never,
    ];

    /// As a file says it; nothing for what is no choice.
    pub fn read(value: &Value) -> Option<Self> {
        Self::CHOICES
            .into_iter()
            .find(|choice| choice.written() == *value)
    }

    /// As a file keeps it: minutes, or `never`.
    pub fn written(self) -> Value {
        match self {
            Self::Never => Value::from("never"),
            Self::Minutes(minutes) => Value::from(minutes),
        }
    }

    /// The same in milliseconds.
    pub fn millis(self) -> Option<i64> {
        match self {
            Self::Never => None,
            Self::Minutes(minutes) => Some(i64::from(minutes) * MINUTE),
        }
    }
}

/// What the person has in front of them, the birds of this module aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// A view and nothing over it.
    Free,
    /// A window, the menu or the guided start.
    Window,
    /// A text being typed, or a draft kept: a filter, a message, a reason.
    Text,
    /// A question or a permission, shown whole.
    Question,
    /// The live view of an agent, or a tool in its popup.
    Agent,
    /// The birds, opened by the person.
    Birds,
}

/// What the person did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// A key, whatever it is.
    Key,
    /// The key that opens what waits (`f2`).
    Requests,
    Paste,
    /// A button of the mouse went down.
    Press,
    /// The mouse moved with a button down.
    Drag,
    /// A button of the mouse went up.
    Release,
    Wheel,
    /// The mouse moved.
    Move,
}

/// What becomes of the screen as time passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    Nothing,
    /// The birds come.
    Show,
    /// The screen of before comes back, as it was.
    Return,
    /// The birds are there and nobody looks: few pictures, or none.
    Slow,
}

/// What becomes of a gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It does what it always does.
    Passes,
    /// The screen of before comes back, and the gesture does nothing else.
    Returns,
    /// It does nothing.
    Dropped,
    /// The screen of before comes back, with what waits open over it.
    Opens,
}

/// Since when nobody touched volee, and whether the birds came for that.
#[allow(clippy::struct_excessive_bools)] // Four facts, each true or not by itself.
#[derive(Clone, Debug)]
pub struct Idle {
    last: i64,
    shown: bool,
    /// The last thing dropped: what follows without a pause goes with it.
    burst: Option<i64>,
    /// When the screen came back.
    back: i64,
    /// It was not followed by a drawing yet.
    undrawn: bool,
    /// The button that brought the screen back is still down.
    pressed: bool,
    /// The terminal said that it lost the focus.
    away: bool,
}

impl Idle {
    /// Counts from `now`.
    pub fn new(now: i64) -> Self {
        Self {
            last: now,
            shown: false,
            burst: None,
            back: now,
            undrawn: false,
            pressed: false,
            away: false,
        }
    }

    /// Whether the birds are there by themselves.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// The terminal says whether it has the focus. One that never does is
    /// always looked at.
    pub fn focus(&mut self, has: bool) {
        self.away = !has;
    }

    /// Time passes. `after` is the wait in milliseconds, none for never.
    pub fn tick(&mut self, now: i64, screen: Screen, after: Option<i64>) -> Say {
        if screen != Screen::Free {
            // What opened by itself is never hidden, and once it is over the
            // wait starts again.
            self.last = now;
            return if std::mem::take(&mut self.shown) {
                Say::Return
            } else {
                Say::Nothing
            };
        }
        if self.shown {
            return if self.away { Say::Slow } else { Say::Nothing };
        }
        // The clock of the machine was set back.
        self.last = self.last.min(now);
        if after.is_some_and(|after| now - self.last >= after) {
            self.shown = true;
            return Say::Show;
        }
        Say::Nothing
    }

    /// When the birds come if nothing happens before.
    pub fn due(&self, after: Option<i64>) -> Option<i64> {
        after.filter(|_| !self.shown).map(|after| self.last + after)
    }

    /// The screen was drawn. What was typed meanwhile waited for it: a burst
    /// is counted from there, once for each gesture.
    pub fn drawn(&mut self, now: i64) {
        if let Some(burst) = &mut self.burst
            && std::mem::take(&mut self.undrawn)
        {
            *burst = now;
        }
    }

    /// The person did something. `waits` is whether a question or a permission
    /// waits for them.
    pub fn gesture(&mut self, now: i64, gesture: Gesture, waits: bool) -> Fate {
        self.last = now;
        if self.shown {
            // The mouse that is only pushed aside brings nothing back.
            if matches!(gesture, Gesture::Move | Gesture::Drag | Gesture::Release) {
                return Fate::Dropped;
            }
            self.shown = false;
            self.back = now;
            if gesture == Gesture::Requests && waits {
                return Fate::Opens;
            }
            self.pressed = gesture == Gesture::Press;
            self.burst = Some(now);
            self.undrawn = true;
            return Fate::Returns;
        }
        // The rest of the click that brought the screen back, however long.
        match gesture {
            Gesture::Drag if self.pressed => return Fate::Dropped,
            Gesture::Release if std::mem::take(&mut self.pressed) => return Fate::Dropped,
            // The end of the click was never told: this is another one.
            Gesture::Press => self.pressed = false,
            _ => {}
        }
        // A move is no part of a burst, and does not make it longer.
        if matches!(gesture, Gesture::Move | Gesture::Drag | Gesture::Release) {
            return Fate::Passes;
        }
        let rest = if now - self.back < RESTS_MS {
            REST_MS
        } else {
            BURST_MS
        };
        if self
            .burst
            .is_some_and(|last| (0..rest).contains(&(now - last)))
        {
            self.burst = Some(now);
            self.undrawn = true;
            self.pressed = gesture == Gesture::Press;
            return Fate::Dropped;
        }
        self.burst = None;
        Fate::Passes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIVE: Option<i64> = Some(5 * MINUTE);

    /// The birds came at `5 * MINUTE`.
    fn shown() -> Idle {
        let mut idle = Idle::new(0);
        assert_eq!(idle.tick(5 * MINUTE, Screen::Free, FIVE), Say::Show);
        assert!(idle.shown());
        idle
    }

    const AT: i64 = 6 * MINUTE;

    #[test]
    fn the_birds_come_after_the_wait_and_once() {
        let mut idle = Idle::new(0);
        assert_eq!(idle.due(FIVE), Some(5 * MINUTE));
        assert_eq!(idle.tick(5 * MINUTE - 1, Screen::Free, FIVE), Say::Nothing);
        assert_eq!(idle.tick(5 * MINUTE, Screen::Free, FIVE), Say::Show);
        assert_eq!(idle.tick(AT, Screen::Free, FIVE), Say::Nothing);
        assert_eq!(idle.due(FIVE), None);
    }

    #[test]
    fn five_minutes_unless_another_wait_is_chosen_and_never_is_never() {
        assert_eq!(After::default().millis(), FIVE);
        let mut idle = Idle::new(0);
        let never = After::Never.millis();
        assert_eq!(idle.due(never), None);
        assert_eq!(idle.tick(1_000 * MINUTE, Screen::Free, never), Say::Nothing);
        let one = After::Minutes(1).millis();
        assert_eq!(Idle::new(0).tick(MINUTE, Screen::Free, one), Say::Show);
    }

    #[test]
    fn a_wait_is_written_as_it_is_read_and_another_one_is_no_choice() {
        for choice in After::CHOICES {
            assert_eq!(After::read(&choice.written()), Some(choice));
        }
        for wrong in [
            Value::from(0),
            Value::from(7),
            Value::from("5"),
            Value::Null,
        ] {
            assert_eq!(After::read(&wrong), None, "{wrong}");
        }
    }

    #[test]
    fn every_gesture_starts_the_wait_again_and_does_what_it_does() {
        for gesture in [
            Gesture::Key,
            Gesture::Requests,
            Gesture::Paste,
            Gesture::Press,
            Gesture::Drag,
            Gesture::Release,
            Gesture::Wheel,
            Gesture::Move,
        ] {
            let mut idle = Idle::new(0);
            assert_eq!(idle.gesture(4 * MINUTE, gesture, true), Fate::Passes);
            assert_eq!(idle.tick(AT, Screen::Free, FIVE), Say::Nothing);
            assert_eq!(idle.tick(9 * MINUTE, Screen::Free, FIVE), Say::Show);
        }
    }

    #[test]
    fn they_never_cover_what_is_open_and_the_wait_starts_after_it() {
        for screen in [
            Screen::Window,
            Screen::Text,
            Screen::Question,
            Screen::Agent,
            Screen::Birds,
        ] {
            let mut idle = Idle::new(0);
            assert_eq!(idle.tick(60 * MINUTE, screen, FIVE), Say::Nothing);
            // It closed by itself.
            let free = 64 * MINUTE;
            assert_eq!(idle.tick(free, Screen::Free, FIVE), Say::Nothing);
            assert_eq!(idle.tick(65 * MINUTE, Screen::Free, FIVE), Say::Show);
        }
    }

    #[test]
    fn what_opens_by_itself_is_seen() {
        let mut idle = shown();
        assert_eq!(idle.tick(AT, Screen::Window, FIVE), Say::Return);
        assert!(!idle.shown());
        // Nobody typed: the next key is for that window.
        assert_eq!(idle.gesture(AT + 1, Gesture::Key, false), Fate::Passes);
    }

    #[test]
    fn a_key_a_paste_a_click_or_the_wheel_only_brings_the_screen_back() {
        for gesture in [Gesture::Key, Gesture::Paste, Gesture::Press, Gesture::Wheel] {
            for waits in [false, true] {
                let mut idle = shown();
                assert_eq!(idle.gesture(AT, gesture, waits), Fate::Returns);
                assert!(!idle.shown());
            }
        }
    }

    #[test]
    fn the_rest_of_the_burst_goes_with_the_first_key_however_long_it_is() {
        let mut idle = shown();
        assert_eq!(idle.gesture(AT, Gesture::Key, false), Fate::Returns);
        let mut now = AT;
        for gesture in [Gesture::Key, Gesture::Paste, Gesture::Requests].repeat(20) {
            now += BURST_MS - 1;
            assert_eq!(idle.gesture(now, gesture, true), Fate::Dropped);
        }
        now += BURST_MS;
        assert_eq!(idle.gesture(now, Gesture::Key, false), Fate::Passes);
        assert_eq!(idle.gesture(now + 1, Gesture::Key, false), Fate::Passes);
    }

    #[test]
    fn a_key_held_down_and_the_next_of_a_sequence_go_with_the_first() {
        // The first repeat comes late, the others close to each other.
        let mut idle = shown();
        idle.gesture(AT, Gesture::Key, false);
        let mut now = AT + 500;
        for _ in 0..200 {
            assert_eq!(idle.gesture(now, Gesture::Key, false), Fate::Dropped);
            now += 80;
        }
        // Two keys typed at the pace of a hand.
        let mut idle = shown();
        idle.gesture(AT, Gesture::Key, false);
        let then = AT + REST_MS - 1;
        assert_eq!(idle.gesture(then, Gesture::Key, false), Fate::Dropped);
        assert_eq!(
            idle.gesture(then + REST_MS, Gesture::Key, false),
            Fate::Passes
        );
        // Somebody who goes on pressing is heard in the end.
        let mut idle = shown();
        idle.gesture(AT, Gesture::Key, false);
        let heard = (1..20).find(|n| {
            let fate = idle.gesture(AT + n * 400, Gesture::Key, false);
            fate == Fate::Passes
        });
        assert_eq!(heard, Some(8));
    }

    #[test]
    fn the_rest_of_the_click_goes_with_it_and_not_the_next_click() {
        let mut idle = shown();
        assert_eq!(idle.gesture(AT, Gesture::Press, false), Fate::Returns);
        let later = AT + 2_000;
        assert_eq!(idle.gesture(later, Gesture::Drag, false), Fate::Dropped);
        assert_eq!(idle.gesture(later, Gesture::Release, false), Fate::Dropped);
        for gesture in [Gesture::Press, Gesture::Drag, Gesture::Release] {
            assert_eq!(idle.gesture(later + 500, gesture, false), Fate::Passes);
        }
        // A double click is one gesture, to its end.
        let mut idle = shown();
        idle.gesture(AT, Gesture::Press, false);
        for (after, gesture) in [
            (80, Gesture::Release),
            (160, Gesture::Press),
            (900, Gesture::Release),
        ] {
            assert_eq!(idle.gesture(AT + after, gesture, false), Fate::Dropped);
        }
        // An end of the click that never came holds nothing later.
        let mut idle = shown();
        idle.gesture(AT, Gesture::Press, false);
        assert_eq!(idle.gesture(later, Gesture::Press, false), Fate::Passes);
        assert_eq!(idle.gesture(later, Gesture::Release, false), Fate::Passes);
    }

    #[test]
    fn the_mouse_that_only_moves_brings_nothing_back() {
        let mut idle = shown();
        assert_eq!(idle.gesture(AT, Gesture::Move, false), Fate::Dropped);
        assert!(idle.shown());
    }

    #[test]
    fn the_key_of_the_requests_opens_only_what_waits() {
        let mut idle = shown();
        assert_eq!(idle.gesture(AT, Gesture::Requests, true), Fate::Opens);
        assert!(!idle.shown());
        let mut idle = shown();
        assert_eq!(idle.gesture(AT, Gesture::Requests, false), Fate::Returns);
    }

    #[test]
    fn without_the_focus_they_slow_down_and_a_silent_terminal_changes_nothing() {
        let mut idle = shown();
        assert_eq!(idle.tick(AT, Screen::Free, FIVE), Say::Nothing);
        idle.focus(false);
        assert_eq!(idle.tick(AT, Screen::Free, FIVE), Say::Slow);
        // To have it back is no gesture.
        idle.focus(true);
        assert_eq!(idle.tick(AT, Screen::Free, FIVE), Say::Nothing);
        assert!(idle.shown());
    }

    #[test]
    fn the_birds_opened_by_hand_keep_their_keys() {
        let mut idle = Idle::new(0);
        idle.tick(60 * MINUTE, Screen::Birds, FIVE);
        for gesture in [Gesture::Key, Gesture::Press, Gesture::Wheel] {
            assert_eq!(idle.gesture(61 * MINUTE, gesture, false), Fate::Passes);
        }
    }

    #[test]
    fn a_clock_set_back_does_not_stop_them() {
        let mut idle = Idle::new(100 * MINUTE);
        assert_eq!(idle.tick(0, Screen::Free, FIVE), Say::Nothing);
        assert_eq!(idle.tick(5 * MINUTE, Screen::Free, FIVE), Say::Show);
    }
}
