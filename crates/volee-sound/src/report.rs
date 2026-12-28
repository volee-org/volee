//! What `volee doctor` says of the sound.

use std::path::Path;

use crate::catalog::resolve_file;
use crate::player::Player;
use crate::settings::{Kind, Settings};

/// The lines of `volee doctor` about the sound, each starting with the status
/// word the other checks use (`ok`, `optional`, `MISSING`).
pub fn report(settings: &Settings, home: &Path) -> Vec<String> {
    let wrong = settings.unreadable.iter();
    let mut lines: Vec<String> = wrong.map(|line| format!("  MISSING  {line}")).collect();
    if !settings.enabled {
        if lines.is_empty() {
            lines.push("  optional sound: off (sound.enabled = false)".to_owned());
        }
        return lines;
    }
    let player = Player::choose(settings.player.as_deref());
    match &player {
        None if settings.player.is_some() => {
            lines.push("  optional sound player: none, no sound is played".to_owned());
        }
        None => lines.push(
            "  MISSING  sound player: none found, so no sound is played. Install one \
             (macOS has afplay; Linux: paplay, pw-play or canberra-gtk-play) or name yours with \
             sound.player in config.lua"
                .to_owned(),
        ),
        Some(player) => lines.push(format!(
            "  ok       sound player {}, volume {}",
            player.program(),
            settings.volume
        )),
    }
    for kind in Kind::ALL {
        let resolved = settings.kind(kind);
        let state = if !resolved.enabled {
            "off".to_owned()
        } else if resolve_file(&resolved.name, home).is_some() {
            format!("\"{}\"", resolved.name)
        } else {
            format!("\"{}\" (not found: no sound will play)", resolved.name)
        };
        let word = if resolved.enabled && resolve_file(&resolved.name, home).is_none() {
            "MISSING "
        } else {
            "ok      "
        };
        let a = if kind == Kind::Opinion { "an" } else { "a" };
        lines.push(format!("  {word} sound for {a} {}: {state}", kind.word()));
    }
    lines
}
