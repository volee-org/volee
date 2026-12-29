//! The sound window (`space u n`): which sound plays when an agent needs you,
//! how loud, and a way to hear it. `↵` keeps what was chosen in `sound.json`;
//! it wins over what `config.lua` sets, which is marked as such.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use volee_config::Sound;
use volee_sound::{Kind, Settings};

use crate::app::{App, Effect, Overlay};
use crate::draw::{put, windows, windows::wrap};
use crate::theme::{self, bold, fg};

const WIDTH: u16 = 64;

/// What the interface knows of the sound, filled when it starts.
#[derive(Clone, Debug, Default)]
pub struct Setup {
    /// What `config.lua` says, without what was chosen over it.
    pub config: Sound,
    /// What `sound.json` says.
    pub chosen: Sound,
    /// The system sounds there are.
    pub names: Vec<String>,
}

/// A line of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Enabled,
    Volume,
    Kind(Kind),
}

const ROWS: [Row; 6] = [
    Row::Enabled,
    Row::Volume,
    Row::Kind(Kind::Question),
    Row::Kind(Kind::Permission),
    Row::Kind(Kind::Opinion),
    Row::Kind(Kind::Finished),
];

/// The cursor, what was chosen when it opened, and what is chosen so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    at: usize,
    before: Sound,
    working: Sound,
    /// What `config.lua` says, without what is changed here.
    config: Sound,
}

/// What the window changed, to write only that: a command may have changed the
/// rest of `sound.json` since it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// What was chosen when it opened.
    pub before: Sound,
    /// What is chosen now.
    pub after: Sound,
}

fn kind_of(sound: &Sound, kind: Kind) -> &volee_config::SoundKind {
    match kind {
        Kind::Question => &sound.question,
        Kind::Permission => &sound.permission,
        Kind::Opinion => &sound.opinion,
        Kind::Finished => &sound.finished,
    }
}

pub(crate) fn kind_mut(sound: &mut Sound, kind: Kind) -> &mut volee_config::SoundKind {
    match kind {
        Kind::Question => &mut sound.question,
        Kind::Permission => &mut sound.permission,
        Kind::Opinion => &mut sound.opinion,
        Kind::Finished => &mut sound.finished,
    }
}

impl Window {
    fn settings(&self) -> Settings {
        Settings::merge(&self.config, &self.working)
    }
}

/// Whether `config.lua` sets what this row changes.
fn locked(config: &Sound, row: Row, field: &str) -> bool {
    match row {
        Row::Enabled => config.enabled.is_some(),
        Row::Volume => config.volume.is_some(),
        Row::Kind(kind) => {
            let one = kind_of(config, kind);
            if field == "name" {
                one.name.is_some()
            } else {
                one.enabled.is_some()
            }
        }
    }
}

impl App {
    /// Opens the window on what is chosen.
    pub fn choose_sound(&mut self) {
        self.overlay = Some(Overlay::Sound(Box::new(Window {
            at: 0,
            before: self.sound.chosen.clone(),
            working: self.sound.chosen.clone(),
            config: self.sound.config.clone(),
        })));
    }

    pub(crate) fn sound_key(&mut self, mut window: Box<Window>, code: KeyCode) -> Option<Effect> {
        let row = ROWS[window.at];
        match code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.overlay = None;
                return None;
            }
            KeyCode::Enter => {
                self.overlay = None;
                return Some(Effect::KeepSound(Box::new(Kept {
                    before: window.before,
                    after: window.working,
                })));
            }
            KeyCode::Up | KeyCode::Char('k') => window.at = window.at.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => window.at = (window.at + 1).min(ROWS.len() - 1),
            KeyCode::Char('p' | 't') => {
                let kind = match row {
                    Row::Kind(kind) => kind,
                    _ => Kind::Question,
                };
                let settings = window.settings();
                self.overlay = Some(Overlay::Sound(window));
                return Some(Effect::PlaySound {
                    name: settings.kind(kind).name.clone(),
                    volume: settings.volume.max(1),
                    player: settings.player,
                });
            }
            KeyCode::Left | KeyCode::Char('h') => self.adjust(&mut window, row, -1),
            KeyCode::Right | KeyCode::Char('l') => self.adjust(&mut window, row, 1),
            KeyCode::Char(' ') => self.adjust(&mut window, row, 0),
            _ => {}
        }
        self.overlay = Some(Overlay::Sound(window));
        None
    }

    /// `step` moves a volume or a sound; 0 switches.
    fn adjust(&self, window: &mut Window, row: Row, step: i16) {
        let now = window.settings();
        // What was chosen before under a line of `config.lua` had no effect: a choice
        // of the same value is one all the same.
        match row {
            Row::Enabled => {
                if window.config.enabled.take().is_some() {
                    window.before.enabled = None;
                }
                window.working.enabled = Some(!now.enabled);
            }
            Row::Volume => {
                if window.config.volume.take().is_some() {
                    window.before.volume = None;
                }
                let volume = i16::from(now.volume) + step * 5;
                window.working.volume = Some(u8::try_from(volume.clamp(0, 100)).unwrap_or(100));
            }
            Row::Kind(kind) if step == 0 => {
                if kind_mut(&mut window.config, kind).enabled.take().is_some() {
                    kind_mut(&mut window.before, kind).enabled = None;
                }
                kind_mut(&mut window.working, kind).enabled = Some(!now.kind(kind).enabled);
            }
            Row::Kind(kind) => {
                let current = now.kind(kind).name.clone();
                let mut names = self.sound.names.clone();
                if !names.contains(&current) {
                    names.insert(0, current.clone());
                }
                let at = names.iter().position(|n| *n == current).unwrap_or(0);
                let len = i16::try_from(names.len()).unwrap_or(1);
                let to = (i16::try_from(at).unwrap_or(0) + step).rem_euclid(len);
                if let Some(name) = names.get(usize::try_from(to).unwrap_or(0)) {
                    if kind_mut(&mut window.config, kind).name.take().is_some() {
                        kind_mut(&mut window.before, kind).name = None;
                    }
                    kind_mut(&mut window.working, kind).name = Some(name.clone());
                }
            }
        }
    }
}

/// The window, in the middle.
pub(crate) fn draw(window: &Window, buffer: &mut Buffer, area: Rect) {
    let settings = window.settings();
    let width = WIDTH.min(area.width);
    let inner = usize::from(width.saturating_sub(6));
    let mut foot = vec!["The daemon plays it, whether or not this window is open.".to_owned()];
    foot = foot
        .into_iter()
        .flat_map(|line| wrap(&line, inner))
        .collect();
    // A blank line under the list and one above the two lines of keys.
    let rows = u16::try_from(ROWS.len() + foot.len() + 4).unwrap_or(u16::MAX);
    let inside = windows::window(buffer, area, width, rows, "sound");
    for (y, (index, row)) in (inside.y..).zip(ROWS.iter().enumerate()) {
        let here = index == window.at;
        let (label, value, lock) = match *row {
            Row::Enabled => (
                "sound".to_owned(),
                on(settings.enabled).to_owned(),
                locked(&window.config, *row, "enabled"),
            ),
            Row::Volume => (
                "volume".to_owned(),
                format!("{}%  {}", settings.volume, bar(settings.volume)),
                locked(&window.config, *row, "volume"),
            ),
            Row::Kind(kind) => {
                let one = settings.kind(kind);
                let state = if one.enabled { "on " } else { "off" };
                (
                    kind.word().to_owned(),
                    format!("{state}  {}", one.name),
                    locked(&window.config, *row, "enabled") || locked(&window.config, *row, "name"),
                )
            }
        };
        if here {
            put(buffer, inside.x + 2, y, 1, "▸", bold(theme::LAVENDER));
        }
        let style = if here {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        put(buffer, inside.x + 4, y, 12, &label, style);
        let shown = if lock {
            format!("{value}  (config.lua)")
        } else {
            value
        };
        put(
            buffer,
            inside.x + 16,
            y,
            inside.width.saturating_sub(18),
            &shown,
            style,
        );
    }
    let below = inside.y + 1 + u16::try_from(ROWS.len()).unwrap_or(0);
    for (y, line) in (below..inside.bottom()).zip(&foot) {
        put(
            buffer,
            inside.x + 2,
            y,
            inside.width.saturating_sub(4),
            line,
            fg(theme::DIM),
        );
    }
    let width = inside.width.saturating_sub(4);
    let change = "↑↓ line   ←→ change   ␣ on/off   p hear it";
    if inside.height > 1 {
        windows::keys(buffer, inside.x + 2, inside.bottom() - 2, width, change);
    }
    windows::foot(buffer, inside, "↵ keep   esc back");
}

fn on(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

/// Ten cells, filled in proportion.
fn bar(volume: u8) -> String {
    let full = usize::from(volume).div_ceil(10).min(10);
    format!("{}{}", "▮".repeat(full), "▯".repeat(10 - full))
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
    use volee_config::SoundKind;

    use super::*;
    use crate::draw::draw as draw_app;
    use crate::fixture::{NOW, snapshot};

    fn app() -> App {
        let mut app = App::new("volee");
        app.now = NOW;
        app.inside = Some("tmux");
        app.take(snapshot());
        // Named, so that the screens do not depend on the platform's defaults.
        let named = |name: &str| SoundKind {
            enabled: None,
            name: Some(name.to_owned()),
        };
        app.sound = Setup {
            chosen: Sound {
                question: named("Glass"),
                permission: named("Ping"),
                opinion: named("Purr"),
                finished: named("Hero"),
                ..Sound::default()
            },
            names: vec!["Glass".to_owned(), "Hero".to_owned(), "Ping".to_owned()],
            ..Setup::default()
        };
        app
    }

    fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
        app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn open(app: &mut App) {
        for key in [' ', 'u', 'n'] {
            press(app, KeyCode::Char(key));
        }
        assert!(matches!(app.overlay, Some(Overlay::Sound(_))));
    }

    fn screen(app: &mut App) -> String {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 100, 30));
        draw_app(app, &mut buffer);
        (0..30)
            .map(|y| {
                let line: String = (0..100).map(|x| buffer[(x, y)].symbol()).collect();
                line.trim_end().to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_window_is_under_space_u_n_and_keeps_what_was_changed() {
        let mut app = app();
        open(&mut app);
        insta::assert_snapshot!("sound_100x30", screen(&mut app));
        // Down to the volume, up twice by 5.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        // Down to the permission line: switched on, another sound.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Right);
        let kept = press(&mut app, KeyCode::Enter);
        let Some(Effect::KeepSound(kept)) = kept else {
            panic!("nothing kept: {kept:?}");
        };
        assert_eq!(kept.before, app.sound.chosen);
        let chosen = kept.after;
        assert_eq!(chosen.volume, Some(80));
        assert_eq!(chosen.permission.enabled, Some(true));
        assert!(chosen.permission.name.is_some());
        assert!(app.overlay.is_none());
    }

    #[test]
    fn escape_keeps_nothing() {
        let mut app = app();
        open(&mut app);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        assert_eq!(press(&mut app, KeyCode::Esc), None);
        assert!(app.overlay.is_none());
    }

    #[test]
    fn p_plays_the_sound_of_the_line_at_the_volume_shown() {
        let mut app = app();
        open(&mut app);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        let played = press(&mut app, KeyCode::Char('p'));
        let Some(Effect::PlaySound { name, volume, .. }) = played else {
            panic!("nothing played: {played:?}");
        };
        assert_eq!(name, "Glass");
        assert_eq!(volume, volee_sound::DEFAULT_VOLUME);
        // The window stays open for the next try.
        assert!(matches!(app.overlay, Some(Overlay::Sound(_))));
    }

    #[test]
    fn what_config_lua_sets_is_changed_here_too() {
        let mut app = app();
        app.sound.config = Sound {
            volume: Some(30),
            question: SoundKind {
                enabled: None,
                name: Some("Ping".to_owned()),
            },
            ..Sound::default()
        };
        open(&mut app);
        insta::assert_snapshot!("sound_config_100x30", screen(&mut app));
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        let shown = screen(&mut app);
        assert!(shown.contains("35%") && !shown.contains("35%  ▮▮▮▮▯▯▯▯▯▯  (config"));
        let kept = press(&mut app, KeyCode::Enter);
        // Only what was changed is kept: the sound of a question stays theirs.
        let Some(Effect::KeepSound(kept)) = kept else {
            panic!("nothing kept: {kept:?}");
        };
        assert_eq!((kept.before.volume, kept.after.volume), (None, Some(35)));
        assert_eq!(kept.before.question, kept.after.question);
    }

    /// Kept before under a line of config.lua, it had no effect: chosen again, it is
    /// written, so that it wins.
    #[test]
    fn the_value_an_older_volee_kept_is_a_choice_once_chosen_again() {
        let mut app = app();
        app.sound.config.volume = Some(30);
        app.sound.chosen.volume = Some(35);
        open(&mut app);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        let Some(Effect::KeepSound(kept)) = press(&mut app, KeyCode::Enter) else {
            panic!("nothing kept");
        };
        assert_eq!((kept.before.volume, kept.after.volume), (None, Some(35)));
    }
}
