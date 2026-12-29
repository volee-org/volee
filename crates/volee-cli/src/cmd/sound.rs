//! `volee sound`: the sound played when an agent needs you, without opening
//! the interface.

use anyhow::{Context, Result, bail};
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
        "  chosen   {} (config.lua holds the rest, key by key)",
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

/// Chooses a setting, over what `config.lua` says of it, kept in `sound.json`.
pub(crate) fn set(key: &str, value: &str) -> Result<()> {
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
}
