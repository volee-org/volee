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
        Some(word) => Kind::parse(word).with_context(|| {
            format!("no kind \"{word}\": question, permission, opinion or finished")
        })?,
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
    super::settings::choose(&format!("sound.{key}"), Some(read(key, value)?))
}

/// `value` as the setting `sound.<key>` keeps it.
fn read(key: &str, value: &str) -> Result<serde_json::Value> {
    let spec = volee_config::settings::find(&format!("sound.{key}")).with_context(|| {
        format!(
            "no key \"{key}\": the keys are enabled, volume, name, and \
             <question|permission|opinion|finished>.<enabled|name>"
        )
    })?;
    spec.read(value).map_err(anyhow::Error::msg)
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
                Kind::Opinion => &config.opinion,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_reads_its_value_and_refuses_nonsense() {
        assert_eq!(read("volume", "35").unwrap(), 35);
        assert_eq!(read("permission.enabled", "on").unwrap(), true);
        assert_eq!(read("finished.name", "Hero").unwrap(), "Hero");
        assert_eq!(read("name", "Hero").unwrap(), "Hero");
        for (key, value) in [
            ("volume", "101"),
            ("volume", "loud"),
            ("enabled", "maybe"),
            ("colour", "red"),
            ("question.colour", "red"),
            // A program volee runs: no command names it.
            ("player", "/tmp/anything"),
        ] {
            assert!(read(key, value).is_err(), "{key} {value}");
        }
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
