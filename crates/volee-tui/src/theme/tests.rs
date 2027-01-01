//! The themes on the screen of the screen tests, with their colors.

use std::fmt::Write as _;
use std::path::PathBuf;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Color;

use super::settings::{Background, Settings};
use super::{
    Appearance, Look, Palette, RED, Theme, activate, all, from_colorfgbg, hue, palettes, rex,
    settings,
};
use crate::app::{App, Effect, Overlay};
use crate::draw::draw;
use crate::fixture::{NOW, snapshot};
use volee_proto::plumage::Hue;

fn app() -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.inside = Some("tmux");
    app.take(snapshot());
    app
}

/// The demo screen in `theme`, its own background painted.
fn themed(theme: &Theme) -> App {
    let mut app = app();
    app.look.rex = vec![theme.clone()];
    app.look.theme.clone_from(&theme.id);
    app.look.terminal = theme.dark.appearance;
    app.look.background = Background::Theme;
    app
}

fn cells(app: &mut App, width: u16, height: u16) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    draw(app, &mut buffer);
    buffer
}

fn text(buffer: &Buffer) -> String {
    let area = buffer.area;
    (0..area.height)
        .map(|y| {
            let line: String = (0..area.width).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn hex(color: Color) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("{r:02x}{g:02x}{b:02x}"),
        other => format!("{other:?}"),
    }
}

/// Each row as runs of one color: `{foreground/background}text`.
fn colored(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::new();
    for y in 0..area.height {
        let mut last = None;
        for x in 0..area.width {
            let cell = &buffer[(x, y)];
            // A space shows its background only.
            let seen = if cell.symbol() == " " {
                last.map_or((cell.fg, cell.bg), |(fg, _)| (fg, cell.bg))
            } else {
                (cell.fg, cell.bg)
            };
            if last != Some(seen) {
                let _ = write!(out, "{{{}/{}}}", hex(seen.0), hex(seen.1));
                last = Some(seen);
            }
            out.push_str(cell.symbol());
        }
        out.push('\n');
    }
    out
}

fn colors(p: &Palette) -> [Color; 11] {
    [
        p.text, p.dim, p.faint, p.lavender, p.mauve, p.red, p.green, p.blue, p.peach, p.yellow,
        p.base,
    ]
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

#[test]
fn the_main_screen_in_each_theme() {
    for theme in all(&[]).into_iter().skip(1) {
        let buffer = cells(&mut themed(&theme), 100, 30);
        insta::assert_snapshot!(format!("main_{}", theme.id), colored(&buffer));
    }
}

/// Whether `color` is `from` on its way to `base`.
fn toward(from: Color, base: Color, color: Color) -> bool {
    let near = |one: Color, other: Color| match (one, other) {
        (Color::Rgb(red, green, blue), Color::Rgb(r, g, b)) => {
            red.abs_diff(r).max(green.abs_diff(g)).max(blue.abs_diff(b)) <= 1
        }
        _ => one == other,
    };
    (0..=100u8).any(|step| near(super::mix(from, base, f32::from(step) / 100.0), color))
}

#[test]
fn no_cell_has_a_color_of_its_own() {
    // The tree, every other view, the windows.
    let keys = [
        KeyCode::Char('0'),
        KeyCode::Char('v'),
        KeyCode::Char('M'),
        KeyCode::Char('J'),
        KeyCode::Char('W'),
        KeyCode::Char('o'),
        KeyCode::Char('?'),
        KeyCode::Char(' '),
        KeyCode::Char('a'),
        KeyCode::Char('w'),
        KeyCode::Char('/'),
        KeyCode::Char(' '),
        KeyCode::Char('u'),
        KeyCode::Char('t'),
    ];
    for theme in all(&[]).into_iter().skip(1) {
        let palette = theme.dark;
        for key in keys {
            let mut app = themed(&theme);
            cells(&mut app, 190, 50);
            press(&mut app, key);
            // The picker moves the theme: it opens on the one in use.
            let buffer = cells(&mut app, 190, 50);
            for cell in buffer.content() {
                for color in [cell.fg, cell.bg] {
                    // The cards and Messages wear the colors of the agents. Each
                    // tone is between the ground and a color, and behind a
                    // window it fades toward the ground.
                    let worn = Hue::ALL.map(hue);
                    // What a work added is the green of the theme, and what it
                    // removed its red on the way to the secondary text; both
                    // moved toward white or black until they read on their
                    // ground (ADR 0088, points 8 and 11).
                    let end = match palette.appearance {
                        Appearance::Light => Color::Rgb(0, 0, 0),
                        Appearance::Dark => Color::Rgb(255, 255, 255),
                    };
                    let quiet = super::mix(palette.red, palette.dim, 0.45);
                    let moved = [palette.green, quiet].into_iter().flat_map(|color| {
                        (0..=16u8).map(move |step| super::mix(color, end, f32::from(step) / 16.0))
                    });
                    let mut all = colors(&palette).into_iter().chain(worn).chain(moved);
                    let known = all.any(|c| toward(c, palette.base, color));
                    assert!(
                        known,
                        "{} after {key:?}: {color:?} under {:?}",
                        theme.id,
                        cell.symbol()
                    );
                }
            }
        }
    }
}

#[test]
fn the_default_follows_the_terminal_and_paints_nothing() {
    let mut app = app();
    for (terminal, palette) in [
        (Appearance::Dark, palettes::CLASSIC),
        (Appearance::Light, palettes::LATTE),
    ] {
        app.look.terminal = terminal;
        assert_eq!(app.look.palette(), palette);
        assert!(!app.look.painted());
        let buffer = cells(&mut app, 100, 30);
        assert_eq!(buffer[(99, 1)].bg, Color::Reset);
    }
}

#[test]
fn a_theme_the_terminal_would_hide_brings_its_background() {
    let mut app = app();
    app.look.theme = "catppuccin-latte".to_owned();
    assert!(app.look.painted());
    let buffer = cells(&mut app, 100, 30);
    assert_eq!(buffer[(99, 1)].bg, palettes::LATTE.base);
    app.look.theme = "nord".to_owned();
    assert!(!app.look.painted());
}

#[test]
fn an_unknown_theme_follows_the_terminal() {
    let look = Look {
        theme: "nothing".to_owned(),
        ..Look::default()
    };
    assert_eq!(look.palette(), palettes::CLASSIC);
}

#[test]
fn the_picker_shows_each_theme_as_it_moves_and_esc_goes_back() {
    let mut app = app();
    cells(&mut app, 100, 30);
    for key in [' ', 'u', 't'] {
        press(&mut app, KeyCode::Char(key));
    }
    insta::assert_snapshot!("picker_100x30", text(&cells(&mut app, 100, 30)));
    insta::assert_snapshot!("picker_80x24", text(&cells(&mut app, 80, 24)));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.look.theme, "catppuccin-latte");
    // The screen behind is already latte's.
    let buffer = cells(&mut app, 100, 30);
    assert_eq!(buffer[(0, 1)].bg, palettes::LATTE.base);
    press(&mut app, KeyCode::Char('b'));
    assert_eq!(press(&mut app, KeyCode::Esc), None);
    assert_eq!(app.look.theme, "auto");
    assert_eq!(app.look.background, Background::Terminal);
    assert_eq!(app.overlay, None);
}

#[test]
fn enter_keeps_the_theme() {
    let mut app = app();
    for key in [' ', 'u', 't'] {
        press(&mut app, KeyCode::Char(key));
    }
    press(&mut app, KeyCode::Char('G'));
    assert_eq!(
        press(&mut app, KeyCode::Enter),
        Some(Effect::KeepLook(Settings {
            theme: Some("dracula".to_owned()),
            background: Background::Terminal,
        }))
    );
    assert_eq!(app.look.theme, "dracula");
    assert_eq!(app.overlay, None);
}

#[test]
fn a_theme_is_picked_over_the_one_of_config_lua_and_the_picker_says_so() {
    let mut app = app();
    let saved = Settings {
        theme: Some("dracula".to_owned()),
        background: Background::Terminal,
    };
    app.look = Look::new(
        Some("nord".to_owned()),
        &saved,
        Vec::new(),
        Appearance::Dark,
    );
    assert_eq!(app.look.theme, "nord");
    for key in [' ', 'u', 't'] {
        press(&mut app, KeyCode::Char(key));
    }
    assert!(matches!(app.overlay, Some(Overlay::Themes(_))));
    insta::assert_snapshot!("picker_config_100x30", text(&cells(&mut app, 100, 30)));
    // Left as it is, it is no choice.
    let look = |theme: Option<&str>| {
        Some(Effect::KeepLook(Settings {
            theme: theme.map(str::to_owned),
            background: Background::Terminal,
        }))
    };
    assert_eq!(press(&mut app, KeyCode::Enter), look(None));
    assert_eq!(app.look.config.as_deref(), Some("nord"));
    for key in [' ', 'u', 't'] {
        press(&mut app, KeyCode::Char(key));
    }
    press(&mut app, KeyCode::Down);
    let next = app.look.theme.clone();
    assert_ne!(next, "nord");
    assert_eq!(press(&mut app, KeyCode::Enter), look(Some(&next)));
    assert_eq!((&app.look.theme, &app.look.config), (&next, &None));
}

#[test]
fn the_choice_is_written_beside_the_other_keys() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config").join(settings::FILE);
    assert_eq!(settings::load(&file), Settings::default());
    let chosen = Settings {
        theme: Some("nord".to_owned()),
        background: Background::Theme,
    };
    settings::save(&file, &chosen, |_| false).unwrap();
    assert_eq!(settings::load(&file), chosen);
    std::fs::write(&file, r#"{"other": 1, "theme": "nord"}"#).unwrap();
    // No theme to keep: the one written stays.
    settings::save(&file, &Settings::default(), |_| true).unwrap();
    assert!(!settings::is_over(&file, "theme"));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("\"other\": 1") && text.contains("\"nord\""),
        "{text}"
    );
    // Chosen over the line of config.lua, it says so.
    settings::save(&file, &chosen, |_| true).unwrap();
    assert!(settings::is_over(&file, "theme"));
    // A file that cannot be read is not replaced.
    std::fs::write(&file, "not json").unwrap();
    assert_eq!(settings::load(&file), Settings::default());
    assert!(settings::save(&file, &chosen, |_| false).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "not json");
}

#[test]
fn colorfgbg_says_light_or_dark() {
    assert_eq!(from_colorfgbg(Some("0;15")), Appearance::Light);
    assert_eq!(from_colorfgbg(Some("15;default;0")), Appearance::Dark);
    assert_eq!(from_colorfgbg(None), Appearance::Dark);
}

/// An invented theme, in the shape of Rex's file.
fn invented(id: &str, appearance: &str, background: &str, foreground: &str) -> String {
    let ansi: Vec<String> = (0..16).map(|n| format!("\"#0000{n:02x}\"")).collect();
    format!(
        r#"{{"id": "{id}", "name": "Invented {appearance}", "appearance": "{appearance}",
            "source": {{"background": "{background}", "foreground": "{foreground}",
                        "ansi": [{}]}},
            "cssVariables": {{"--super-text-secondary": "1 2 3",
                              "--super-accent-solid": "rgb(4 5 6)"}}}}"#,
        ansi.join(",")
    )
}

#[test]
fn the_themes_of_rex_are_read_from_its_file() {
    let file = format!(
        "[{},{}]",
        invented("one", "dark", "#101010", "#f0f0f0"),
        invented("two", "light", "#fefefe", "#020202"),
    );
    let themes = rex::read(&file, "one", "two");
    let ids: Vec<&str> = themes.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["rex", "rex-dark", "rex-light"]);
    let dark = themes[1].dark;
    assert_eq!(themes[1].name, "Rex: Invented dark");
    assert_eq!(dark.base, Color::Rgb(0x10, 0x10, 0x10));
    assert_eq!(dark.dim, Color::Rgb(1, 2, 3));
    assert_eq!(dark.lavender, Color::Rgb(4, 5, 6));
    assert_eq!(dark.red, Color::Rgb(0, 0, 1));
    assert_eq!(
        themes[0].palette(Appearance::Light).appearance,
        Appearance::Light
    );
    // Only one side chosen: the others say why.
    let one = rex::read(&file, "one", "");
    assert_eq!(
        why(&one),
        [Some("none chosen in Rex"), None, Some("none chosen in Rex")]
    );
}

fn why(themes: &[Theme]) -> Vec<Option<&'static str>> {
    themes.iter().map(|t| t.unavailable).collect()
}

#[test]
fn a_rex_that_cannot_be_read_is_never_an_error() {
    let unreadable = [Some("theme file unreadable"); 3];
    for text in [
        "not json",
        "{}",
        "[]",
        r#"[{"id": "one"}, 3]"#,
        r#"[{"id": "one", "source": "elsewhere now"}]"#,
    ] {
        assert_eq!(why(&rex::read(text, "one", "one")), unreadable, "{text}");
    }
    let chosen = |_: &str| "one".to_owned();
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("Rex.app");
    let missing = rex::from_apps(std::slice::from_ref(&app), chosen);
    assert_eq!(why(&missing), [Some("Rex not found"); 3]);
    // There, without the file a future version may have moved.
    std::fs::create_dir(&app).unwrap();
    assert_eq!(why(&rex::from_apps(&[app], chosen)), unreadable);
}

#[test]
fn an_unavailable_theme_named_by_config_falls_back_and_cannot_be_picked() {
    let mut app = app();
    app.look = Look::new(
        Some("rex".to_owned()),
        &Settings::default(),
        rex::from_apps(&[], |_| String::new()),
        Appearance::Dark,
    );
    assert_eq!(app.look.palette(), palettes::CLASSIC);
    assert_eq!(
        app.look.refused().as_deref(),
        Some("theme \"rex\": Rex not found, following the terminal")
    );
    for key in [' ', 'u', 't'] {
        press(&mut app, KeyCode::Char(key));
    }
    insta::assert_snapshot!("picker_without_rex_100x30", text(&cells(&mut app, 100, 30)));
    // The last one that can be chosen, not the last of the list.
    press(&mut app, KeyCode::Char('G'));
    assert_eq!(app.look.theme, "dracula");
    press(&mut app, KeyCode::Down);
    assert_eq!(app.look.theme, "auto");
    press(&mut app, KeyCode::Up);
    assert_eq!(app.look.theme, "dracula");
}

fn svg(buffer: &Buffer, background: Color) -> String {
    const W: u32 = 9;
    const H: u32 = 19;
    let area = buffer.area;
    let (width, height) = (u32::from(area.width) * W, u32::from(area.height) * H);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         font-family=\"Menlo, monospace\" font-size=\"15\">\n\
         <rect width=\"100%\" height=\"100%\" fill=\"#{}\"/>\n",
        hex(background)
    );
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = &buffer[(x, y)];
            let (left, top) = (u32::from(x) * W, u32::from(y) * H);
            if cell.bg != Color::Reset && cell.bg != background {
                let _ = writeln!(
                    out,
                    "<rect x=\"{left}\" y=\"{top}\" width=\"{W}\" height=\"{H}\" fill=\"#{}\"/>",
                    hex(cell.bg)
                );
            }
            let symbol = match cell.symbol() {
                " " | "" => continue,
                "&" => "&amp;",
                "<" => "&lt;",
                ">" => "&gt;",
                other => other,
            };
            let _ = writeln!(
                out,
                "<text x=\"{left}\" y=\"{}\" fill=\"#{}\">{symbol}</text>",
                top + 14,
                hex(cell.fg)
            );
        }
    }
    out.push_str("</svg>\n");
    out
}

/// Writes one picture per theme into `VOLEE_THEME_CAPTURES`, those of an
/// installed Rex.app included. Run by hand:
/// `VOLEE_THEME_CAPTURES=<dir> cargo test -p volee-tui captures -- --ignored`.
#[test]
#[ignore = "writes pictures, reads the installed Rex.app"]
fn captures() {
    let dir = PathBuf::from(std::env::var_os("VOLEE_THEME_CAPTURES").expect("a directory"));
    std::fs::create_dir_all(&dir).unwrap();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let themes = all(&rex::installed(&home));
    let mut index = "<!doctype html><meta charset=\"utf-8\"><title>volee themes</title>\
                     <body style=\"font-family:sans-serif\">\n"
        .to_owned();
    for theme in themes
        .iter()
        .filter(|t| t.unavailable.is_none() && t.id != "auto" && t.id != "rex")
    {
        for (suffix, key) in [("", None), ("-picker", Some('T'))] {
            let mut app = themed(theme);
            if let Some(key) = key {
                app.look.rex = themes
                    .iter()
                    .filter(|t| t.id.starts_with("rex"))
                    .cloned()
                    .collect();
                cells(&mut app, 120, 34);
                press(&mut app, KeyCode::Char(key));
            }
            let background = app.look.palette().base;
            let name = format!("{}{suffix}.svg", theme.id);
            std::fs::write(dir.join(&name), svg(&cells(&mut app, 120, 34), background)).unwrap();
            if suffix.is_empty() {
                let _ = writeln!(index, "<h2>{}</h2><img src=\"{name}\">", theme.name);
            }
        }
    }
    std::fs::write(dir.join("index.html"), index).unwrap();
}

#[test]
fn without_rex_its_three_entries_are_one_line_that_cannot_be_chosen() {
    let missing = rex::from_apps(&[], |_| String::new());
    let all = all(&missing);
    let rows = super::rows(&all);
    let said: Vec<_> = rows.iter().filter(|r| r.index.is_none()).collect();
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].text, "Rex themes · Rex.app not found");
    assert!(!said[0].available);
    assert!(rows.iter().all(|r| !r.text.starts_with("Rex:")));
    assert_eq!(rows.len(), all.len() - 2);
}

#[test]
fn every_colour_of_an_agent_is_told_from_the_others_and_from_the_red() {
    for theme in all(&[]) {
        let palette = theme.palette(Appearance::Dark);
        activate(palette);
        let mut seen: Vec<Color> = vec![RED.into()];
        for worn in Hue::ALL {
            let color = hue(worn);
            assert!(!seen.contains(&color), "{}: {worn:?} twice", theme.id);
            seen.push(color);
        }
    }
    activate(Palette::default());
}
