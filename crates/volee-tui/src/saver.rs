//! The birds that come by themselves, wired to the interface: what is in front
//! of the person, what they just did, and the window that says after how long
//! (`space u b`). The rules are in [`crate::idle`].

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEventKind, MouseEventKind};
use ratatui::layout::Rect;

use crate::act::Mode;
use crate::app::{App, Effect, Overlay};
use crate::draw::put;
use crate::draw::windows::{self, wrap};
use crate::idle::{After, Fate, Gesture, Idle, Say, Screen};
use crate::live::is;
use crate::theme::{self, bold, fg};

const WIDTH: u16 = 56;

/// How often they are drawn while nobody looks.
const UNSEEN_MS: u64 = 2_000;

/// What a journey sets, not to wait for minutes: the wait in milliseconds, or
/// `0` for never. "never" stays never.
pub(crate) const TRIAL: &str = "VOLEE_BIRDS_AFTER_MS";

/// How long before they come, and who said so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Waits {
    /// What `config.lua` says, unless one was chosen over it.
    pub(crate) config: Option<After>,
    /// What was chosen here.
    pub(crate) chosen: Option<After>,
    /// The length a trial gives to every wait, but never to "never".
    pub(crate) trial: Option<i64>,
}

impl Waits {
    pub(crate) fn after(self) -> After {
        self.config.or(self.chosen).unwrap_or_default()
    }

    fn millis(self) -> Option<i64> {
        let wait = self.after().millis()?;
        Some(self.trial.unwrap_or(wait)).filter(|wait| *wait > 0)
    }
}

/// The birds that come by themselves.
#[derive(Clone, Debug)]
pub(crate) struct Saver {
    idle: Idle,
    pub(crate) waits: Waits,
    /// They are there and the terminal is not looked at.
    unseen: bool,
    /// They stay behind the request opened over them, and go with it.
    behind: bool,
}

impl Default for Saver {
    fn default() -> Self {
        Self::new(Waits::default(), 0)
    }
}

impl Saver {
    pub(crate) fn new(waits: Waits, now: i64) -> Self {
        Self {
            idle: Idle::new(now),
            waits,
            unseen: false,
            behind: false,
        }
    }

    /// Whether they came by themselves.
    pub(crate) fn shown(&self) -> bool {
        self.idle.shown()
    }

    /// The wait starts again: the person was at something shown over this.
    pub(crate) fn elsewhere(&mut self, now: i64) {
        self.idle.gesture(now, Gesture::Move, false);
    }

    /// The screen was drawn.
    pub(crate) fn drawn(&mut self, now: i64) {
        self.idle.drawn(now);
    }

    /// The time between two pictures, longer while nobody looks.
    pub(crate) fn slowed(&self, frame: u64) -> u64 {
        if self.unseen {
            frame.max(UNSEEN_MS)
        } else {
            frame
        }
    }
}

/// The window that says after how long they come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    at: usize,
}

fn words(after: After) -> String {
    match after {
        After::Never => "never".to_owned(),
        After::Minutes(1) => "after 1 minute".to_owned(),
        After::Minutes(minutes) => format!("after {minutes} minutes"),
    }
}

impl App {
    /// What the person has in front of them, these birds aside.
    fn seen_now(&self) -> Screen {
        if self.live.is_some() || self.popup.is_some() {
            Screen::Agent
        } else if self.asks.is_some() || matches!(self.act.mode, Mode::Words(_)) {
            Screen::Question
        } else if self.writes() || self.filtering {
            Screen::Text
        } else if self.overlay.is_some() || self.setup.is_some() || self.act.mode != Mode::None {
            Screen::Window
        } else if self.aviary.on && !self.saver.shown() {
            Screen::Birds
        } else {
            Screen::Free
        }
    }

    /// The request opened over them was closed: they go, before anything typed
    /// next could reach them.
    fn leave_behind(&mut self) {
        if self.saver.behind && self.asks.is_none() {
            self.saver.behind = false;
            self.close_birds();
        }
    }

    /// Time passed: they come, or go because something opened by itself.
    pub(crate) fn idles(&mut self) -> Option<Effect> {
        self.leave_behind();
        let (front, wait) = (self.seen_now(), self.saver.waits.millis());
        let say = self.saver.idle.tick(self.now, front, wait);
        self.saver.unseen = say == Say::Slow;
        match say {
            Say::Show => {
                let effect = self.open_birds();
                self.played(effect)
            }
            Say::Return => {
                self.close_birds();
                None
            }
            Say::Nothing | Say::Slow => None,
        }
    }

    /// In how long they come, when nothing happens before.
    pub(crate) fn idle_ms(&self) -> Option<u64> {
        let due = self.saver.idle.due(self.saver.waits.millis())?;
        u64::try_from((due - self.now).max(1)).ok()
    }

    /// The person did something. Whether that is all it does: what brings the
    /// screen back does nothing on it.
    pub(crate) fn touched(&mut self, event: &Event) -> bool {
        self.leave_behind();
        let gesture = match event {
            Event::FocusGained | Event::FocusLost => {
                self.saver.idle.focus(*event == Event::FocusGained);
                return false;
            }
            Event::Resize(..) => return false,
            // The end of a key that was already taken.
            Event::Key(key) if key.kind == KeyEventKind::Release => return self.saver.shown(),
            Event::Key(key) if is(self.requests_key(), *key) => Gesture::Requests,
            // The badge of the birds says `n`: it is no letter for them.
            Event::Key(key)
                if self.saver.shown()
                    && key.code == KeyCode::Char('n')
                    && key.modifiers.is_empty() =>
            {
                Gesture::Requests
            }
            Event::Key(_) => Gesture::Key,
            Event::Paste(_) => Gesture::Paste,
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::Down(_) => Gesture::Press,
                MouseEventKind::Up(_) => Gesture::Release,
                MouseEventKind::Drag(_) => Gesture::Drag,
                MouseEventKind::Moved => Gesture::Move,
                _ => Gesture::Wheel,
            },
        };
        let waits = !self.asks_lines().is_empty();
        match self.saver.idle.gesture(self.now, gesture, waits) {
            Fate::Passes => false,
            Fate::Dropped => true,
            Fate::Returns => {
                self.close_birds();
                true
            }
            Fate::Opens => {
                self.open_asks();
                self.saver.behind = true;
                true
            }
        }
    }

    /// `␣ u b`: after how long they come.
    pub(crate) fn choose_wait(&mut self) {
        let after = self.saver.waits.after();
        let at = After::CHOICES.iter().position(|choice| *choice == after);
        self.overlay = Some(Overlay::Wait(Window {
            at: at.unwrap_or_default(),
        }));
    }

    pub(crate) fn wait_key(&mut self, window: Window, code: KeyCode) -> Option<Effect> {
        let last = After::CHOICES.len() - 1;
        let at = match code {
            KeyCode::Up | KeyCode::Char('k') => window.at.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => (window.at + 1).min(last),
            KeyCode::Char('b') => {
                self.overlay = None;
                return self.open_birds();
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                self.overlay = None;
                return None;
            }
            KeyCode::Enter => {
                self.overlay = None;
                let after = After::CHOICES[window.at];
                // Left as config.lua says: that is no choice.
                if self.saver.waits.config == Some(after) {
                    return None;
                }
                self.saver.waits.config = None;
                self.saver.waits.chosen = Some(after);
                self.setting_kept("birds_after", after.written());
                return Some(Effect::KeepWait(after));
            }
            _ => return None,
        };
        self.overlay = Some(Overlay::Wait(Window { at }));
        None
    }

    /// What `config.lua` says of the wait, when it does.
    fn waits_elsewhere(&self) -> Option<String> {
        let written = self.saver.waits.config?.written();
        Some(format!("config.lua sets birds_after = {written}"))
    }
}

/// The window, in the middle.
pub(crate) fn draw(app: &App, window: Window, buffer: &mut Buffer, area: Rect) {
    let width = WIDTH.min(area.width);
    let inner = usize::from(width.saturating_sub(6));
    let mut foot = wrap(
        "With no key and no mouse for that long, the birds come. Anything you do brings back \
         what was there, and does nothing else.",
        inner,
    );
    if let Some(said) = app.waits_elsewhere() {
        foot.extend(wrap(
            &format!("{said}: what you keep here wins over it."),
            inner,
        ));
    }
    let choices = After::CHOICES;
    let rows = u16::try_from(choices.len() + foot.len() + 4).unwrap_or(u16::MAX);
    let inside = windows::window(buffer, area, width, rows, "birds by themselves");
    let kept = app.saver.waits.after();
    for (y, (at, choice)) in (inside.y..inside.bottom()).zip(choices.iter().enumerate()) {
        let style = if at == window.at {
            put(buffer, inside.x + 2, y, 1, "▸", bold(theme::LAVENDER));
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        let mark = if *choice == kept { " ✓" } else { "" };
        let line = format!("{}{mark}", words(*choice));
        let room = inside.width.saturating_sub(6);
        put(buffer, inside.x + 4, y, room, &line, style);
    }
    let width = inside.width.saturating_sub(4);
    let below = inside.y + 1 + u16::try_from(choices.len()).unwrap_or(0);
    for (y, line) in (below..inside.bottom()).zip(&foot) {
        put(buffer, inside.x + 2, y, width, line, fg(theme::DIM));
    }
    if inside.height > 1 {
        let keys = "↑↓ choose   b show them now";
        windows::keys(buffer, inside.x + 2, inside.bottom() - 2, width, keys);
    }
    windows::foot(buffer, inside, "↵ keep   esc back");
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyEvent, KeyModifiers, MouseButton, MouseEvent};

    use super::*;
    use crate::fixture::{NOW, snapshot};
    use crate::screen_tests::screen;

    const FIVE: i64 = 5 * 60_000;

    fn app() -> App {
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(snapshot());
        app.saver = Saver::new(Waits::default(), NOW);
        app
    }

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn mouse(kind: MouseEventKind) -> Event {
        Event::Mouse(MouseEvent {
            kind,
            column: 40,
            row: 8,
            modifiers: KeyModifiers::NONE,
        })
    }

    /// As the loop does: what brings the screen back goes no further.
    fn does(app: &mut App, event: &Event) -> Option<Effect> {
        if app.touched(event) {
            return None;
        }
        match event {
            Event::Key(key) => app.key(*key),
            Event::Mouse(mouse) => app.mouse(*mouse),
            _ => None,
        }
    }

    fn left_alone() -> App {
        let mut app = app();
        assert_eq!(app.idle_ms(), u64::try_from(FIVE).ok());
        app.now += FIVE;
        app.idles();
        assert!(app.birds_shown());
        assert_eq!(app.idle_ms(), None, "nothing else is waited for");
        app
    }

    #[test]
    fn they_come_after_five_minutes_and_what_was_there_comes_back() {
        for event in [
            key(KeyCode::Char('q')),
            key(KeyCode::Enter),
            Event::Paste("x".to_owned()),
            mouse(MouseEventKind::Down(MouseButton::Left)),
            mouse(MouseEventKind::ScrollDown),
        ] {
            let mut app = app();
            let before = screen(&mut app, 100, 30);
            let selected = app.selected.clone();
            app = {
                app.now += FIVE - 1;
                assert_eq!(app.idles(), None);
                assert!(!app.birds_shown());
                app.now += 1;
                app.idles();
                app
            };
            let shown = screen(&mut app, 100, 30);
            assert!(shown.contains("any key brings volee back"), "{shown}");
            assert_eq!(does(&mut app, &event), None, "{event:?}");
            assert!(!app.birds_shown(), "{event:?}");
            assert_eq!(app.selected, selected);
            app.now = NOW;
            assert_eq!(screen(&mut app, 100, 30), before, "{event:?}");
        }
    }

    #[test]
    fn the_mouse_that_moves_the_focus_and_the_end_of_a_key_bring_nothing_back() {
        let mut app = left_alone();
        let up = KeyEvent::new_with_kind(
            KeyCode::Char('a'),
            KeyModifiers::NONE,
            KeyEventKind::Release,
        );
        for event in [
            mouse(MouseEventKind::Moved),
            Event::FocusLost,
            Event::Key(up),
            Event::FocusGained,
        ] {
            does(&mut app, &event);
            assert!(app.birds_shown(), "{event:?}");
        }
        does(&mut app, &Event::FocusLost);
        app.idles();
        assert_eq!(app.saver.slowed(200), UNSEEN_MS);
        does(&mut app, &Event::FocusGained);
        app.idles();
        assert_eq!(app.saver.slowed(200), 200);
    }

    #[test]
    fn a_request_leaves_them_there_and_its_key_opens_it() {
        let mut app = left_alone();
        assert!(!app.asks_waiting().is_empty(), "one waits in the fixture");
        app.idles();
        assert!(app.birds_shown(), "the bird calls, the screen stays");
        does(&mut app, &key(KeyCode::Char('n')));
        app.idles();
        let shown = screen(&mut app, 100, 30);
        assert!(shown.contains("1 Allow"), "{shown}");
        // Nothing comes over it, and the birds go with it.
        app.now += 10 * FIVE;
        app.idles();
        assert!(app.asks.is_some());
        does(&mut app, &key(KeyCode::Esc));
        assert!(app.asks.is_none());
        // Typed before the next drawing: not for the birds.
        let kept = does(&mut app, &key(KeyCode::Char('x')));
        assert!(!matches!(kept, Some(Effect::KeepBirds(_))), "{kept:?}");
        app.idles();
        assert!(!app.birds_shown());
    }

    #[test]
    fn a_slow_drawing_does_not_cut_what_was_typed_in_one_go() {
        let mut app = left_alone();
        does(&mut app, &key(KeyCode::Char('q')));
        for _ in 0..3 {
            app.now += 400;
            app.saver.drawn(app.now);
            app.now += 5;
            assert_eq!(does(&mut app, &key(KeyCode::Char('q'))), None);
        }
        app.now += 400;
        app.saver.drawn(app.now);
        app.now += 800;
        assert_eq!(does(&mut app, &key(KeyCode::Char('q'))), Some(Effect::Quit));
    }

    #[test]
    fn they_never_come_over_a_text_a_window_nor_birds_opened_by_hand() {
        type Opens = fn(&mut App);
        let opens: [Opens; 3] = [
            |app| app.filtering = true,
            |app| app.overlay = Some(Overlay::Help),
            |app| {
                app.open_birds();
            },
        ];
        for open in opens {
            let mut app = app();
            open(&mut app);
            app.now += 10 * FIVE;
            app.idles();
            assert!(!app.saver.shown());
        }
        // Those keep their keys.
        let mut app = app();
        does(&mut app, &key(KeyCode::Char('b')));
        app.now += 10 * FIVE;
        app.idles();
        does(&mut app, &key(KeyCode::Down));
        assert!(app.birds_shown());
    }

    #[test]
    fn a_window_that_opens_by_itself_is_seen() {
        let mut app = left_alone();
        app.told("resume", "One agent did not start.");
        app.idles();
        assert!(!app.birds_shown());
        assert!(screen(&mut app, 100, 30).contains("One agent did not start."));
    }

    #[test]
    fn the_wait_is_chosen_from_the_menu_over_config_lua_too() {
        let mut app = app();
        for c in [' ', 'u', 'b'] {
            does(&mut app, &key(KeyCode::Char(c)));
        }
        for (width, height) in [(80, 24), (100, 30), (190, 50)] {
            let shown = screen(&mut app, width, height);
            insta::assert_snapshot!(format!("wait_{width}x{height}"), shown);
        }
        does(&mut app, &key(KeyCode::Down));
        let kept = does(&mut app, &key(KeyCode::Enter));
        assert_eq!(kept, Some(Effect::KeepWait(After::Minutes(10))));
        assert_eq!(app.idle_ms(), u64::try_from(2 * FIVE).ok());

        app.saver.waits.config = Some(After::Never);
        assert_eq!(app.idle_ms(), None);
        app.choose_wait();
        let shown = screen(&mut app, 100, 30);
        assert!(
            shown.contains(r#"config.lua sets birds_after = "never""#),
            "{shown}"
        );
        // Left as it is, it is no choice.
        assert_eq!(does(&mut app, &key(KeyCode::Enter)), None);
        assert_eq!(app.idle_ms(), None);
        app.choose_wait();
        does(&mut app, &key(KeyCode::Up));
        let kept = does(&mut app, &key(KeyCode::Enter));
        assert_eq!(kept, Some(Effect::KeepWait(After::Minutes(30))));
        assert!(app.idle_ms().is_some());
        // `b` shows them at once, as a key does.
        app.overlay = None;
        app.choose_wait();
        does(&mut app, &key(KeyCode::Char('b')));
        assert!(app.birds_shown() && !app.saver.shown());
    }

    #[test]
    fn a_trial_waits_for_less_or_for_ever() {
        let mut app = app();
        app.saver.waits.trial = Some(3_000);
        assert_eq!(app.idle_ms(), Some(3_000));
        app.saver.waits.trial = Some(0);
        assert_eq!(app.idle_ms(), None);
    }
}
