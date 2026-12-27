//! `volee sound`: the sound played when an agent needs you, without opening
//! the interface.

use anyhow::{Context, Result, bail};
use volee_config::Sound;
use volee_sound::{BELL, FILE, Kind, Settings};

use super::repos::home;
use crate::connect::paths;

/// What the settings say, kind by kind.
pub(crate) fn status() -> Result<()> {
    let paths = paths()?;
    let home = home();
    let settings = Settings::load(&paths.config_file(), &home);
    for line in volee_sound::report(&settings, &home) {
        println!("{line}");
    }
    println!(
        "  chosen   {} (config.lua wins, key by key)",
        paths.config_dir.join(FILE).display()
    );
    Ok(())
}

/// The system sounds there are.
pub(crate) fn list() {
    let names = volee_sound::available(&home());
    if names.is_empty() {
        println!(
            "no system sound found; name a file with `{} sound set name <path>`",
            super::name()
        );
    }
    for name in names {
        println!("{name}");
    }
}

/// Plays a kind's sound once, whatever it is switched on or off.
pub(crate) fn test(kind: Option<&str>) -> Result<()> {
    let paths = paths()?;
    let home = home();
    let settings = Settings::load(&paths.config_file(), &home);
    let kind = match kind {
        Some(word) => Kind::parse(word)
            .with_context(|| format!("no kind \"{word}\": question, permission or finished"))?,
        None => Kind::Question,
    };
    let sound = settings.kind(kind);
    match volee_sound::play(
        settings.player.as_deref(),
        &sound.name,
        settings.volume,
        &home,
    ) {
        Ok(()) => println!(
            "playing \"{}\" for a {} at volume {}",
            sound.name,
            kind.word(),
            settings.volume
        ),
        Err(volee_sound::PlayError::NoPlayer) => {
            // A terminal program may ring its terminal; the daemon cannot.
            print!("{BELL}");
            println!(
                "no sound player: rang the terminal bell. The daemon plays nothing without one."
            );
        }
        Err(error) => bail!("{error}"),
    }
    Ok(())
}

/// Chooses a setting, as `config.lua` would, kept in `sound.json`.
pub(crate) fn set(key: &str, value: &str) -> Result<()> {
    let paths = paths()?;
    let home = home();
    let config = volee_config::Config::load(&paths.config_file(), &home)
        .unwrap_or_default()
        .sound;
    if config_sets(&config, key) {
        bail!("config.lua sets sound.{key}, which wins: change it there");
    }
    let file = paths.config_dir.join(FILE);
    let mut chosen = volee_sound::load_chosen(&file);
    apply(&mut chosen, key, value)?;
    // The general name is no line of the settings: it stays a matter of this
    // command.
    if key != "name" {
        let full = format!("sound.{key}");
        let spec = volee_config::settings::find(&full).context("no such setting")?;
        let value = spec.read(value).map_err(anyhow::Error::msg)?;
        return super::settings::choose(&full, Some(value));
    }
    volee_sound::save_chosen(&file, &chosen)
        .with_context(|| format!("cannot write {}", file.display()))?;
    println!("sound.{key} = {value} kept in {}", file.display());
    println!("The daemon reads it at the next sound: no restart.");
    Ok(())
}

fn switch(value: &str) -> Result<bool> {
    match value {
        "on" | "true" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        other => bail!("\"{other}\" is not on or off"),
    }
}

fn kind_key(key: &str) -> Option<(Kind, &str)> {
    let (word, field) = key.split_once('.')?;
    Some((Kind::parse(word)?, field))
}

/// Whether `config.lua` already says the key.
fn config_sets(config: &Sound, key: &str) -> bool {
    match key {
        "enabled" => config.enabled.is_some(),
        "volume" => config.volume.is_some(),
        "name" => config.name.is_some(),
        _ => kind_key(key).is_some_and(|(kind, field)| {
            let one = match kind {
                Kind::Question => &config.question,
                Kind::Permission => &config.permission,
                Kind::Finished => &config.finished,
            };
            match field {
                "enabled" => one.enabled.is_some(),
                "name" => one.name.is_some(),
                _ => false,
            }
        }),
    }
}

/// Puts `value` at `key` of what is chosen.
fn apply(chosen: &mut Sound, key: &str, value: &str) -> Result<()> {
    let known =
        "the keys are enabled, volume, name, and <question|permission|finished>.<enabled|name>";
    match key {
        "enabled" => chosen.enabled = Some(switch(value)?),
        "volume" => {
            let volume: u8 = value
                .parse()
                .ok()
                .filter(|volume| *volume <= 100)
                .with_context(|| format!("\"{value}\" is not a volume from 0 to 100"))?;
            chosen.volume = Some(volume);
        }
        "name" => chosen.name = Some(value.to_owned()),
        _ => {
            let Some((kind, field)) = kind_key(key) else {
                bail!("no key \"{key}\": {known}");
            };
            let one = match kind {
                Kind::Question => &mut chosen.question,
                Kind::Permission => &mut chosen.permission,
                Kind::Finished => &mut chosen.finished,
            };
            match field {
                "enabled" => one.enabled = Some(switch(value)?),
                "name" => one.name = Some(value.to_owned()),
                _ => bail!("no key \"{key}\": {known}"),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_set_in_what_is_chosen() {
        let mut chosen = Sound::default();
        apply(&mut chosen, "volume", "35").expect("a volume");
        apply(&mut chosen, "permission.enabled", "on").expect("a switch");
        apply(&mut chosen, "finished.name", "Hero").expect("a name");
        assert_eq!(chosen.volume, Some(35));
        assert_eq!(chosen.permission.enabled, Some(true));
        assert_eq!(chosen.finished.name.as_deref(), Some("Hero"));
    }

    #[test]
    fn nonsense_is_refused() {
        let mut chosen = Sound::default();
        assert!(apply(&mut chosen, "volume", "101").is_err());
        assert!(apply(&mut chosen, "volume", "loud").is_err());
        assert!(apply(&mut chosen, "enabled", "maybe").is_err());
        assert!(apply(&mut chosen, "colour", "red").is_err());
        assert!(apply(&mut chosen, "question.colour", "red").is_err());
        assert_eq!(chosen, Sound::default());
    }

    #[test]
    fn config_lua_is_known_to_win() {
        let config = Sound {
            volume: Some(10),
            ..Sound::default()
        };
        assert!(config_sets(&config, "volume"));
        assert!(!config_sets(&config, "name"));
        assert!(!config_sets(&config, "question.name"));
    }
}
