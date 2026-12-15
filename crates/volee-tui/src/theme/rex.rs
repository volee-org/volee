//! The two themes chosen in an installed Rex.app (dark and light), read at
//! run time. Rex is a commercial application and its theme file carries no
//! licence, so volee ships none of its colors or theme names.

use std::path::{Path, PathBuf};
use std::process::Command;

use ratatui::style::Color;
use serde_json::Value;

use super::{Appearance, Palette, Theme, mix};

const THEMES: &str =
    "Contents/Resources/SuperUI_SuperDesignTokens.bundle/Contents/Resources/themes.json";
const DOMAIN: &str = "com.superlogical.rex";

pub(crate) const NOT_FOUND: &str = "Rex not found";
const UNREADABLE: &str = "theme file unreadable";
const NOT_CHOSEN: &str = "none chosen in Rex";

/// `rex` (follows the terminal), `rex-dark` and `rex-light`, from the Rex.app
/// under `home` or in `/Applications`. Always the three: what cannot be had
/// says why.
pub fn installed(home: &Path) -> Vec<Theme> {
    let apps = [
        home.join("Applications/Rex.app"),
        PathBuf::from("/Applications/Rex.app"),
    ];
    let apps = if cfg!(target_os = "macos") {
        &apps[..]
    } else {
        &[]
    };
    from_apps(apps, chosen)
}

/// From the first of `apps` that exists; `chosen` reads Rex's preferences.
pub(crate) fn from_apps(apps: &[PathBuf], chosen: impl Fn(&str) -> String) -> Vec<Theme> {
    let Some(app) = apps.iter().find(|app| app.is_dir()) else {
        return none(NOT_FOUND);
    };
    match std::fs::read_to_string(app.join(THEMES)) {
        Ok(text) => read(&text, &chosen("darkThemeID"), &chosen("lightThemeID")),
        Err(error) => {
            tracing::warn!("{}: {error}", app.display());
            none(UNREADABLE)
        }
    }
}

const ENTRIES: [(&str, &str); 3] = [
    ("rex", "Rex: follow the terminal"),
    ("rex-dark", "Rex: dark"),
    ("rex-light", "Rex: light"),
];

fn none(why: &'static str) -> Vec<Theme> {
    ENTRIES
        .iter()
        .map(|(id, name)| Theme::missing(id, name, why))
        .collect()
}

/// The id Rex's preferences hold under `Workspace.<key>`, empty without one.
fn chosen(key: &str) -> String {
    Command::new("/usr/bin/defaults")
        .args(["read", DOMAIN, &format!("Workspace.{key}")])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// The three entries from the text of `themes.json`.
pub(crate) fn read(themes: &str, dark: &str, light: &str) -> Vec<Theme> {
    let Ok(Value::Array(themes)) = serde_json::from_str::<Value>(themes) else {
        return none(UNREADABLE);
    };
    let find = |id: &str| {
        if id.is_empty() {
            return Err(NOT_CHOSEN);
        }
        let theme = themes
            .iter()
            .find(|t| t["id"].as_str() == Some(id))
            .ok_or(UNREADABLE)?;
        let name = theme["name"].as_str().unwrap_or(id);
        Ok((name.to_owned(), palette(theme).ok_or(UNREADABLE)?))
    };
    let [follow, dark_entry, light_entry] = ENTRIES;
    let (dark, light) = (find(dark), find(light));
    let both = match (&dark, &light) {
        (Ok((_, dark)), Ok((_, light))) => Theme::pair(follow.0, follow.1, *dark, *light),
        (Err(why), _) | (_, Err(why)) => Theme::missing(follow.0, follow.1, why),
    };
    let one = |entry: (&str, &str), found: Result<(String, Palette), &'static str>| match found {
        Ok((name, palette)) => Theme::one(entry.0, &format!("Rex: {name}"), palette),
        Err(why) => Theme::missing(entry.0, entry.1, why),
    };
    vec![both, one(dark_entry, dark), one(light_entry, light)]
}

fn palette(theme: &Value) -> Option<Palette> {
    let source = &theme["source"];
    let base = hex(source["background"].as_str()?)?;
    let text = hex(source["foreground"].as_str()?)?;
    let ansi = |at: usize| hex(source["ansi"][at].as_str()?);
    let css = |name: &str| triple(theme["cssVariables"][name].as_str()?);
    let (red, yellow, blue) = (ansi(1)?, ansi(3)?, ansi(4)?);
    Some(Palette {
        appearance: if theme["appearance"].as_str() == Some("light") {
            Appearance::Light
        } else {
            Appearance::Dark
        },
        text,
        dim: css("--super-text-secondary").unwrap_or_else(|| mix(text, base, 0.35)),
        faint: css("--super-border-strong").unwrap_or_else(|| mix(text, base, 0.7)),
        lavender: css("--super-accent-solid").unwrap_or(blue),
        mauve: ansi(5)?,
        red,
        green: ansi(2)?,
        blue,
        peach: mix(red, yellow, 0.5),
        yellow,
        base,
    })
}

/// `#rrggbb`.
fn hex(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6)?;
    let n = u32::from_str_radix(digits, 16).ok()?;
    let [_, r, g, b] = n.to_be_bytes();
    Some(Color::Rgb(r, g, b))
}

/// `r g b` or `rgb(r g b)`, the way its style sheet writes a color.
fn triple(text: &str) -> Option<Color> {
    let inside = text
        .strip_prefix("rgb(")
        .and_then(|t| t.strip_suffix(')'))
        .unwrap_or(text);
    let mut parts = inside.split_whitespace().map(str::parse);
    match (parts.next()?, parts.next()?, parts.next()?, parts.next()) {
        (Ok(r), Ok(g), Ok(b), None) => Some(Color::Rgb(r, g, b)),
        _ => None,
    }
}
