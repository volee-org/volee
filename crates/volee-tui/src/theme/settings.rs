//! `tui.json`, the file volee keeps beside `config.lua` for what is chosen in
//! the interface. `config.lua` is written by a person and never rewritten;
//! this one is volee's.

use std::io;
use std::path::Path;

use serde_json::{Map, Value};

/// The name of the file inside volee's config directory.
pub const FILE: &str = "tui.json";

/// Whose background is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Background {
    /// The terminal's own, unless the theme cannot be read on it.
    #[default]
    Terminal,
    /// The theme's.
    Theme,
}

impl Background {
    fn word(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::Theme => "theme",
        }
    }
}

/// What the file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// The theme chosen, if one was.
    pub theme: Option<String>,
    /// Whose background is shown.
    pub background: Background,
}

fn read(path: &Path) -> io::Result<Map<String, Value>> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(io::Error::from),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(error),
    }
}

/// What the file says; the defaults when it is missing or cannot be read.
pub fn load(path: &Path) -> Settings {
    let map = read(path).unwrap_or_else(|error| {
        tracing::warn!("{}: {error}", path.display());
        Map::new()
    });
    let text = |key: &str| map.get(key).and_then(Value::as_str);
    Settings {
        theme: text("theme").map(str::to_owned),
        background: match text("background") {
            Some("theme") => Background::Theme,
            _ => Background::Terminal,
        },
    }
}

/// The diff opened last (`volee` or `lazygit`), when the file says one.
pub fn load_diff(path: &Path) -> Option<String> {
    let map = read(path).ok()?;
    map.get("diff").and_then(Value::as_str).map(str::to_owned)
}

/// Remembers the diff opened last, keeping the other keys of the file.
pub fn save_diff(path: &Path, shown: &str) -> io::Result<()> {
    let mut map = read(path)?;
    map.insert("diff".to_owned(), Value::from(shown));
    write(path, &map)
}

/// How the birds were drawn last.
pub fn load_birds(path: &Path) -> crate::aviary::Taste {
    use crate::aviary::{Pixels, Taste};
    let map = read(path).unwrap_or_default();
    let text = |key: &str| map.get("birds")?.get(key)?.as_str();
    Taste {
        plumage: text("feathers")
            .and_then(crate::birds::Plumage::called)
            .unwrap_or_default(),
        pixels: text("pixels").and_then(Pixels::called).unwrap_or_default(),
    }
}

/// Remembers how the birds are drawn, keeping the other keys of the file.
pub fn save_birds(path: &Path, taste: crate::aviary::Taste) -> io::Result<()> {
    let mut map = read(path)?;
    let birds = serde_json::json!({
        "feathers": taste.plumage.name(),
        "pixels": taste.pixels.name(),
    });
    map.insert("birds".to_owned(), birds);
    write(path, &map)
}

/// Writes `settings`, keeping the other keys of the file. A file that cannot
/// be read is left as it is.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    let mut map = read(path)?;
    if let Some(theme) = &settings.theme {
        map.insert("theme".to_owned(), Value::from(theme.as_str()));
    }
    map.insert(
        "background".to_owned(),
        Value::from(settings.background.word()),
    );
    write(path, &map)
}

fn write(path: &Path, map: &Map<String, Value>) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(map)?;
    text.push('\n');
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Whole or not at all.
    let half = path.with_extension("json.tmp");
    std::fs::write(&half, text)?;
    std::fs::rename(&half, path)
}
