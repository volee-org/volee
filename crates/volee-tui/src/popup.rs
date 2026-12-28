//! A window over volee that holds something of its own, with volee visible
//! around it (ADR 0039): today a tool, such as the diff.
//!
//! A tool runs on a terminal volee holds while the popup is open, as in ADR
//! 0024. Every key goes to it, and quitting it closes the popup: the way back
//! is the tool's own. The key that leaves the live view closes it too, for a
//! tool that hangs, but only when pressed twice in a row.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyEvent, MouseEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use volee_live::{Input, Update};

use crate::app::{App, Effect, Report};
use crate::draw::{put, windows};
use crate::live::draw::exact;
use crate::live::{Placed, Said, is, relayed, wheel};
use crate::theme::{self, bold, fg};

/// Under this size the popup takes the whole screen.
const SMALL: (u16, u16) = (100, 30);
/// How long after a tool ended by itself the keys still meant for it are
/// dropped: a second `q` must not leave volee.
const LATE_MS: i64 = 300;
/// A tool that ends by itself this soon was not read: what it wrote is told.
/// Later, it was on screen and just closes, like one the person quit.
const UNREAD_MS: i64 = 2_000;

/// The room of a popup on `screen`: about nine tenths of it, or all of it when
/// it is small.
pub(crate) fn place(screen: Rect) -> Rect {
    if screen.width < SMALL.0 || screen.height < SMALL.1 {
        return screen;
    }
    let (width, height) = (screen.width * 9 / 10, screen.height * 9 / 10);
    Rect::new(
        screen.x + (screen.width - width) / 2,
        screen.y + (screen.height - height) / 2,
        width,
        height,
    )
}

/// The inside of a popup placed at `at`.
fn inside(at: Rect) -> Rect {
    Rect::new(
        at.x + 1,
        at.y + 1,
        at.width.saturating_sub(2),
        at.height.saturating_sub(2),
    )
}

/// Opens the window of a popup, `foot` written on its bottom border: all of its
/// inside is the tool's.
fn frame(
    buffer: &mut Buffer,
    at: Rect,
    title: windows::Title<'_>,
    foot: &str,
    style: Style,
) -> Rect {
    let inside = windows::open_at(buffer, at, title);
    if !foot.is_empty() && at.width > 6 {
        put(
            buffer,
            at.x + 2,
            at.bottom() - 1,
            at.width - 4,
            &format!(" {foot} "),
            style,
        );
    }
    inside
}

/// A tool to open in a popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    /// What runs.
    pub(crate) program: volee_live::Program,
    /// The popup's title.
    pub(crate) title: String,
    /// How the tool is called.
    pub(crate) name: String,
    /// How the person quits it.
    pub(crate) quit: String,
    /// Whether every color of it is the theme's: its ground is then the theme's too.
    pub(crate) themed: bool,
    /// Why it is open and not what was asked for.
    pub(crate) why: Option<&'static str>,
}

#[cfg(test)]
impl Tool {
    pub(crate) fn for_tests() -> Self {
        Self {
            program: volee_live::Program {
                argv: vec!["true".to_owned()],
                ..volee_live::Program::default()
            },
            title: "diff".to_owned(),
            name: "delta".to_owned(),
            quit: "q quits".to_owned(),
            themed: false,
            why: None,
        }
    }
}

/// The popup that is open.
#[derive(Clone, Debug)]
pub(crate) struct Popup {
    title: String,
    name: String,
    quit: String,
    themed: bool,
    why: Option<&'static str>,
    /// The last screen of the tool.
    frame: Option<Box<volee_live::Frame>>,
    placed: Placed,
    /// The tool's cursor on this screen, set by the drawing.
    pub(crate) cursor: Option<(u16, u16)>,
    /// The size last told to the tool.
    pub(crate) sized: Option<volee_live::Size>,
    /// Whether anything was typed in it.
    typed: bool,
    /// The key that leaves was just pressed: again closes the popup.
    leaving: bool,
    opened: i64,
}

impl Popup {
    /// What the last line calls it: the tool, or what volee shows with its own.
    pub(crate) fn mode(&self) -> String {
        match self.name.as_str() {
            "the diff" => "DIFF".to_owned(),
            name => name.chars().take(9).collect::<String>().to_uppercase(),
        }
    }

    /// Where the tool's screen is on ours: what a theme must not color, unless every
    /// color there is the theme's.
    pub(crate) fn pane(&self) -> Rect {
        if self.themed {
            return Rect::default();
        }
        let rows = u16::try_from(self.placed.rows.len()).unwrap_or(u16::MAX);
        Rect::new(self.placed.at.0, self.placed.at.1, self.placed.width, rows)
    }

    /// The last lines the tool wrote.
    fn last_words(&self) -> Vec<String> {
        let Some(frame) = &self.frame else {
            return Vec::new();
        };
        let lines: Vec<String> = (0..frame.rows)
            .map(|y| {
                let line: String = frame.row(y).iter().map(|c| c.text.as_str()).collect();
                line.trim_end().to_owned()
            })
            .filter(|line| !line.is_empty())
            .collect();
        lines[lines.len().saturating_sub(8)..].to_vec()
    }
}

/// The size of the terminal of a tool opened on a screen of this size.
pub(crate) fn size(columns: u16, rows: u16) -> volee_live::Size {
    let room = inside(place(Rect::new(0, 0, columns, rows)));
    volee_live::Size {
        columns: room.width.max(2),
        rows: room.height.max(1),
    }
}

impl App {
    /// Opens the popup of `tool`; what it returns starts it.
    pub(crate) fn open_tool(&mut self, tool: Tool) -> Effect {
        self.overlay = None;
        self.popup = Some(Popup {
            title: tool.title.clone(),
            name: tool.name.clone(),
            quit: tool.quit.clone(),
            themed: tool.themed,
            why: tool.why,
            frame: None,
            placed: Placed::default(),
            cursor: None,
            sized: None,
            typed: false,
            leaving: false,
            opened: self.now,
        });
        Effect::Tool(Box::new(tool))
    }

    fn close_popup(&mut self) {
        self.popup = None;
        self.catch_up();
    }

    /// Whether a key still belongs to the tool that just ended.
    pub(crate) fn late_for_the_popup(&self) -> bool {
        self.popup_ended
            .is_some_and(|ended| (0..LATE_MS).contains(&(self.now - ended)))
    }

    /// A key while the popup is open: the tool gets it.
    pub(crate) fn popup_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let back = self.back_key();
        let popup = self.popup.as_mut()?;
        if is(back, key) {
            if popup.leaving {
                self.close_popup();
            } else {
                popup.leaving = true;
            }
            return None;
        }
        popup.leaving = false;
        popup.typed = true;
        relayed(key).map(|key| Effect::ToTool(Input::Key(key)))
    }

    pub(crate) fn popup_paste(&mut self, text: &str) -> Option<Effect> {
        let popup = self.popup.as_mut()?;
        popup.typed = true;
        popup.leaving = false;
        Some(Effect::ToTool(crate::live::pasted(text)))
    }

    pub(crate) fn popup_mouse(&mut self, mouse: MouseEvent) -> Option<Effect> {
        wheel(&self.popup.as_ref()?.placed, mouse).map(Effect::ToTool)
    }

    /// What the tool's terminal said.
    pub(crate) fn popup_said(&mut self, said: Said) {
        let Some(popup) = &mut self.popup else {
            return;
        };
        match said {
            Said::Update(Update::Frame(frame)) => popup.frame = Some(frame),
            Said::Update(Update::Gone(why) | Update::Left(why) | Update::Unreachable(why)) => {
                // One that ended at once did not open, or wrote and left: what
                // it wrote is told.
                let unread = !popup.typed && self.now - popup.opened < UNREAD_MS;
                let failed = unread.then(|| {
                    let mut lines = popup.last_words();
                    if lines.is_empty() {
                        lines.push(why);
                    }
                    Report {
                        title: format!("{} ended by itself", popup.name),
                        lines,
                    }
                });
                self.popup_ended = Some(self.now);
                self.close_popup();
                if let Some(report) = failed {
                    self.hear(report);
                }
            }
            Said::Found(_) | Said::Own | Said::Instead(_) => {}
        }
    }
}

/// What closes the popup, for its frame.
fn keys(app: &App, popup: &Popup) -> (String, Style) {
    if popup.leaving {
        let words = format!(
            "{} again ends {} without saving · any other key stays",
            app.back_key(),
            popup.name
        );
        (words, bold(theme::YELLOW))
    } else {
        (popup.quit.clone(), fg(theme::DIM))
    }
}

/// Where the person is while a popup is open, for the last line of the screen: none of
/// its keys is volee's, and its frame gives the one that closes it.
pub(crate) fn sentence(app: &App) -> Option<(String, Style)> {
    let popup = app.popup.as_ref()?;
    Some(if popup.leaving {
        let words = format!("ending {} loses what is not saved in it", popup.name);
        (words, bold(theme::YELLOW))
    } else if let Some(why) = popup.why {
        (why.to_owned(), fg(theme::YELLOW))
    } else {
        let words = format!("in {}: every key goes to it", popup.name);
        (words, fg(theme::TEXT))
    })
}

/// Draws the popup over what is on screen.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer) {
    let Some(popup) = &app.popup else {
        return;
    };
    let at = place(buffer.area);
    let (mut foot, mut style) = keys(app, popup);
    // The tool says itself how it is quit: only volee's own words start with a key.
    let mut starts_with_key = !popup.leaving && !foot.starts_with("quit ");
    if at.bottom() == buffer.area.bottom() {
        // It covers the bottom line: its frame says what that line would.
        match &app.note {
            Some(note) if app.now < app.note_until => {
                (foot, starts_with_key) = (note.clone(), false);
                style = fg(theme::YELLOW);
            }
            _ if popup.leaving => {}
            _ => {
                let goes = format!("every key goes to {}", popup.name);
                foot = format!("{foot}   {}", popup.why.unwrap_or(&goes));
            }
        }
    }
    let Some(popup) = &mut app.popup else {
        return;
    };
    // What was not saved in the tool is lost.
    let title = windows::Title::asks(&popup.title, popup.leaving);
    let room = frame(buffer, at, title, &foot, style);
    if starts_with_key && at.width > 6 {
        let key = foot.split(' ').next().unwrap_or_default();
        put(
            buffer,
            at.x + 3,
            at.bottom() - 1,
            at.width - 6,
            key,
            bold(theme::LAVENDER),
        );
    }
    popup.cursor = None;
    if let Some(screen) = &popup.frame {
        (popup.placed, popup.cursor) = exact(buffer, screen, room);
    } else {
        let words = format!("opening {}…", popup.name);
        let wide = room.width.saturating_sub(2);
        put(buffer, room.x + 1, room.y, wide, &words, fg(theme::DIM));
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ratatui::crossterm::event::{KeyCode, KeyModifiers};
    use volee_live::{Cell, Code, Key};

    use super::*;
    use crate::act::diff::{Compared, Installed, Shown, Uncommitted};
    use crate::app::Overlay;
    use crate::fixture::{NOW, snapshot};

    const ALL: Installed = Installed {
        lazygit: true,
        uncommitted: Uncommitted::Unknown,
        delta: true,
        own_colors: false,
        syntaxes: Vec::new(),
    };

    fn screen(app: &mut App, width: u16, height: u16) -> String {
        let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
        crate::draw::draw(app, &mut buffer);
        (0..height)
            .map(|y| {
                let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                line.trim_end().to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn app() -> App {
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(snapshot());
        app.act.settings.diff = "delta".to_owned();
        screen(&mut app, 100, 30);
        app.now += crate::act::GUARD_MS;
        app
    }

    fn compared() -> Compared {
        Compared {
            dir: PathBuf::from("/code/shop"),
            base: "main".to_owned(),
            branch: Some("feat/checkout".to_owned()),
            name: "web-checkout".to_owned(),
        }
    }

    fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
        app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn back(app: &mut App) -> Option<Effect> {
        app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL))
    }

    fn started(effect: Option<Effect>) -> Tool {
        match effect {
            Some(Effect::Tool(tool)) => {
                assert!(tool.program.at_once, "nothing would say that its keys wait");
                *tool
            }
            other => panic!("expected a tool, got {other:?}"),
        }
    }

    /// A screen of the tool's terminal, as big as the popup of this screen.
    fn printed(columns: u16, rows: u16, lines: &[&str]) -> Said {
        let size = size(columns, rows);
        let mut cells = Vec::new();
        for y in 0..size.rows {
            let mut line = lines.get(usize::from(y)).unwrap_or(&"").chars();
            for _ in 0..size.columns {
                cells.push(Cell {
                    text: line.next().unwrap_or(' ').to_string(),
                    ..Cell::default()
                });
            }
        }
        Said::Update(Update::Frame(Box::new(volee_live::Frame {
            columns: size.columns,
            rows: size.rows,
            cells,
            cursor: Some((3, 1)),
            ..volee_live::Frame::default()
        })))
    }

    #[test]
    fn lazygit_is_a_choice_that_says_what_each_shows_and_remembers_the_last() {
        let mut app = app();
        assert_eq!(app.diff_asked(compared(), ALL), None);
        for (width, height) in [(80, 24), (100, 30), (190, 50)] {
            insta::assert_snapshot!(
                format!("diff_choice_{width}x{height}"),
                screen(&mut app, width, height)
            );
        }
        // `d` then `↵` is enough: volee's own first.
        let tool = started(key(&mut app, KeyCode::Enter));
        assert!(
            tool.program
                .argv
                .contains(&"main...feat/checkout".to_owned())
        );
        assert_eq!(tool.program.cwd, PathBuf::from("/code/shop"));
        app.popup = None;
        app.diff_asked(compared(), ALL);
        key(&mut app, KeyCode::Down);
        let tool = started(key(&mut app, KeyCode::Enter));
        assert_eq!(tool.program.argv[0], "lazygit");
        // The next time it is lazygit that `↵` opens.
        assert_eq!(app.act.shown, Shown::Lazygit);
        app.popup = None;
        app.diff_asked(compared(), ALL);
        assert_eq!(started(key(&mut app, KeyCode::Enter)).name, "lazygit");
        // Left with esc, nothing is opened.
        app.popup = None;
        app.diff_asked(compared(), ALL);
        assert_eq!(key(&mut app, KeyCode::Esc), None);
        assert!(app.overlay.is_none() && app.popup.is_none());
    }

    #[test]
    fn volees_own_diff_is_on_the_ground_of_the_theme_and_another_tool_is_not() {
        let mut app = app();
        // A light theme on a dark terminal: volee paints its ground.
        app.look.theme = "catppuccin-latte".to_owned();
        assert!(app.look.painted());
        let light = (0xef, 0xf1, 0xf5);
        let own = started(app.diff_asked(compared(), Installed::default()));
        assert_eq!(own.program.colours.ground, light);
        assert_eq!(app.popup.as_ref().unwrap().pane(), Rect::default());
        // With colors of the person's, and for a tool of theirs, the terminal's.
        app.popup = None;
        let theirs = Installed {
            own_colors: true,
            ..Installed::default()
        };
        let own = started(app.diff_asked(compared(), theirs));
        assert_ne!(own.program.colours.ground, light);
        app.popup = None;
        app.act.settings.diff = "nvim".to_owned();
        app.act.settings.diff_set = true;
        let tool = started(app.diff_asked(compared(), ALL));
        assert!(!tool.themed);
        assert_ne!(tool.program.colours.ground, light);
    }

    #[test]
    fn lazygit_with_nothing_to_show_gives_way_to_volees_own_diff_and_says_so() {
        let clean = || Installed {
            uncommitted: Uncommitted::Nothing,
            ..ALL
        };
        let mut app = app();
        app.diff_asked(compared(), clean());
        key(&mut app, KeyCode::Down);
        let tool = started(key(&mut app, KeyCode::Enter));
        assert_eq!(tool.name, "the diff");
        assert!(
            tool.program
                .argv
                .contains(&"main...feat/checkout".to_owned())
        );
        // The person chose lazygit: it stays first the next time.
        assert_eq!(app.act.shown, Shown::Lazygit);
        for (width, height) in [(80, 24), (120, 40)] {
            app.popup_said(printed(width, height, &["src/cart.rs"]));
            insta::assert_snapshot!(
                format!("diff_for_lazygit_{width}x{height}"),
                screen(&mut app, width, height)
            );
        }
        // Set in `config.lua`, the same.
        app.popup = None;
        app.act.settings.diff = "lazygit".to_owned();
        app.act.settings.diff_set = true;
        assert_eq!(
            started(app.diff_asked(compared(), clean())).name,
            "the diff"
        );
        // With something to show, or when git did not say, it is lazygit.
        for uncommitted in [Uncommitted::Something, Uncommitted::Unknown] {
            app.popup = None;
            let installed = Installed { uncommitted, ..ALL };
            let tool = started(app.diff_asked(compared(), installed));
            assert_eq!((tool.name.as_str(), tool.why), ("lazygit", None));
        }
        // A command line of the person's runs as it is written.
        app.popup = None;
        app.act.settings.diff = "lazygit log".to_owned();
        assert_eq!(started(app.diff_asked(compared(), clean())).name, "lazygit");
    }

    #[test]
    fn without_lazygit_or_with_a_tool_set_nothing_is_asked() {
        let mut app = app();
        let none = Installed::default();
        let tool = started(app.diff_asked(compared(), none));
        assert!(tool.program.argv.contains(&"GIT_PAGER=less -R".to_owned()));
        app.popup = None;
        app.act.settings.diff = "nvim".to_owned();
        app.act.settings.diff_set = true;
        let tool = started(app.diff_asked(compared(), ALL));
        assert_eq!(tool.program.argv[0], "nvim");
        assert_eq!(tool.quit, ":qa closes it");
        // The default, written by hand, is a choice made too.
        app.popup = None;
        app.act.settings.diff = "delta".to_owned();
        assert_eq!(started(app.diff_asked(compared(), ALL)).name, "the diff");
        // A daemon older than `diff_set` still names the tool.
        app.popup = None;
        app.act.settings.diff_set = false;
        app.act.settings.diff = "tig {base}..{branch}".to_owned();
        let tool = started(app.diff_asked(compared(), ALL));
        assert_eq!(tool.program.argv, ["tig", "main..feat/checkout"]);
        assert_eq!(tool.quit, "quit tig to come back");
    }

    #[test]
    fn the_popup_leaves_volee_visible_around_it_unless_the_screen_is_small() {
        assert_eq!(place(Rect::new(0, 0, 80, 24)), Rect::new(0, 0, 80, 24));
        assert_eq!(place(Rect::new(0, 0, 190, 50)), Rect::new(9, 2, 171, 45));
        for (width, height) in [(80, 24), (100, 30), (190, 50)] {
            let mut app = app();
            screen(&mut app, width, height);
            started(app.diff_asked(compared(), Installed::default()));
            app.popup_said(printed(width, height, &["src/cart.rs", "+ let total = 3;"]));
            insta::assert_snapshot!(
                format!("diff_popup_{width}x{height}"),
                screen(&mut app, width, height)
            );
        }
    }

    #[test]
    fn the_frame_gives_the_keys_and_the_last_line_says_what_they_do_there() {
        let mut app = app();
        app.act.settings.diff = "nvim".to_owned();
        app.act.settings.diff_set = true;
        started(app.diff_asked(compared(), ALL));
        let shown = |app: &mut App| {
            let screen = screen(app, 100, 30);
            let frame = screen.lines().find(|line| line.contains("╚═"));
            let last = screen.lines().last();
            (frame.unwrap().to_owned(), last.unwrap().to_owned())
        };
        let (frame, last) = shown(&mut app);
        assert!(frame.contains("╚═ :qa closes it ═"), "{frame}");
        assert!(last.ends_with("in nvim: every key goes to it"), "{last}");
        assert_eq!(back(&mut app), None);
        let (frame, last) = shown(&mut app);
        assert!(
            frame.contains("again ends nvim without saving · any other"),
            "{frame}"
        );
        assert!(last.contains("ending nvim loses what is not"), "{last}");
        assert!(!last.contains("again ends"), "{last}");
    }

    #[test]
    fn every_key_goes_to_the_tool_and_quitting_it_gives_volee_back_as_it_was() {
        let mut app = app();
        key(&mut app, KeyCode::Char('v'));
        let before = screen(&mut app, 190, 50);
        started(app.diff_asked(compared(), Installed::default()));
        for code in [
            KeyCode::Char('q'),
            KeyCode::Esc,
            KeyCode::Enter,
            KeyCode::Char(' '),
            KeyCode::Char('d'),
        ] {
            assert!(matches!(key(&mut app, code), Some(Effect::ToTool(_))));
        }
        let interrupt = app.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        let c = Key {
            code: Code::Char('c'),
            shift: false,
            ctrl: true,
            alt: false,
        };
        assert_eq!(interrupt, Some(Effect::ToTool(Input::Key(c))));
        assert!(matches!(app.paste("a\rb"), Some(Effect::ToTool(Input::Paste(t))) if t == "a\nb"));
        app.popup_said(Said::Update(Update::Gone("the program ended".to_owned())));
        assert!(app.popup.is_none() && app.overlay.is_none());
        assert_eq!(screen(&mut app, 190, 50), before);
        // A second `q` that was on its way does not leave volee.
        assert_eq!(key(&mut app, KeyCode::Char('q')), None);
        app.now += LATE_MS;
        assert_eq!(key(&mut app, KeyCode::Char('q')), Some(Effect::Quit));
    }

    #[test]
    fn a_paste_between_two_back_keys_keeps_the_tool() {
        let mut app = app();
        started(app.diff_asked(compared(), Installed::default()));
        back(&mut app);
        assert!(app.paste("text").is_some());
        back(&mut app);
        assert!(app.popup.is_some());
    }

    #[test]
    fn a_tool_that_hangs_is_left_by_the_back_key_pressed_twice() {
        let mut app = app();
        started(app.diff_asked(compared(), Installed::default()));
        assert_eq!(back(&mut app), None);
        assert!(app.popup.is_some());
        assert!(screen(&mut app, 100, 30).contains("ctrl+q again ends the diff"));
        // Anything else stays, and is not lost.
        assert!(key(&mut app, KeyCode::Char('j')).is_some());
        back(&mut app);
        assert!(app.popup.is_some());
        back(&mut app);
        assert!(app.popup.is_none());
        // What the tool still says is not heard.
        app.popup_said(printed(100, 30, &["late"]));
        assert!(app.popup.is_none());
    }

    #[test]
    fn a_tool_that_ends_before_anything_was_typed_says_its_last_words() {
        let mut app = app();
        started(app.diff_asked(compared(), Installed::default()));
        app.popup_said(printed(100, 30, &["fatal: bad revision 'main'"]));
        app.popup_said(Said::Update(Update::Gone("closed".to_owned())));
        let Some(Overlay::Told(report)) = &app.overlay else {
            panic!("the failure is told");
        };
        assert_eq!(report.lines, ["fatal: bad revision 'main'"]);
    }

    #[test]
    fn a_tool_read_for_a_while_that_ends_by_itself_just_closes() {
        let mut app = app();
        started(app.diff_asked(compared(), Installed::default()));
        app.popup_said(printed(100, 30, &["+first"]));
        app.now += UNREAD_MS;
        app.popup_said(Said::Update(Update::Gone("closed".to_owned())));
        assert!(app.popup.is_none());
        assert!(app.overlay.is_none(), "volee is back as it was");
        app.now += LATE_MS;
        assert_eq!(key(&mut app, KeyCode::Char('q')), Some(Effect::Quit));
    }
}
