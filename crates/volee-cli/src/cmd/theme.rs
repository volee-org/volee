//! `volee theme`: the themes of the terminal interface, without opening it.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use volee_proto::paths::Paths;
use volee_tui::theme::{self, Theme, settings};

use crate::connect::paths;

/// `tui.json`, beside `config.lua`.
pub(crate) fn file(paths: &Paths) -> PathBuf {
    paths.config_dir.join(settings::FILE)
}

/// The `theme` of `config.lua`, which wins over the one chosen.
pub(crate) fn configured(paths: &Paths) -> Option<String> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    volee_config::Config::load(&paths.config_file(), &home)
        .unwrap_or_default()
        .theme
}

fn themes() -> Vec<Theme> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    theme::all(&theme::rex::installed(&home))
}

pub(crate) fn list() -> Result<()> {
    let paths = paths()?;
    let config = configured(&paths);
    let used = config
        .clone()
        .or_else(|| settings::load(&file(&paths)).theme)
        .unwrap_or_else(|| theme::AUTO.to_owned());
    let themes = themes();
    for row in theme::rows(&themes) {
        let Some(theme) = row.index.and_then(|index| themes.get(index)) else {
            println!("  {}", row.text);
            continue;
        };
        let mark = if theme.id == used { "*" } else { " " };
        let why = theme
            .unavailable
            .map_or_else(String::new, |why| format!(" (unavailable: {why})"));
        println!("{mark} {:<22} {}{why}", theme.id, theme.name);
    }
    if let Some(set) = config {
        println!("config.lua sets theme = \"{set}\": it wins over `theme set`.");
    }
    Ok(())
}

pub(crate) fn set(name: &str) -> Result<()> {
    let themes = themes();
    let Some(theme) = themes.iter().find(|theme| theme.id == name) else {
        let known: Vec<&str> = themes.iter().map(|theme| theme.id.as_str()).collect();
        bail!("no theme \"{name}\"; the themes are {}", known.join(", "));
    };
    if let Some(why) = theme.unavailable {
        bail!("theme \"{name}\" is unavailable: {why}");
    }
    let paths = paths()?;
    if let Some(set) = configured(&paths) {
        bail!("config.lua sets theme = \"{set}\", which wins: change it there");
    }
    let file = file(&paths);
    let mut chosen = settings::load(&file);
    chosen.theme = Some(name.to_owned());
    settings::save(&file, &chosen).with_context(|| format!("cannot write {}", file.display()))?;
    println!("theme \"{name}\" kept in {}", file.display());
    Ok(())
}
