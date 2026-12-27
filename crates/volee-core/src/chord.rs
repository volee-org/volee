//! A key the person may bind, written as `ctrl+q`.

use std::fmt;
use std::str::FromStr;

/// A key with its modifiers. It always has `ctrl` or `alt`: a plain key would
/// be taken from what the person types. A function key is still read, for the
/// configurations that have one, and offered nowhere: many keyboards keep them
/// for the screen and the sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    /// Control.
    pub ctrl: bool,
    /// Alt, or Option.
    pub alt: bool,
    /// The key itself.
    pub key: ChordKey,
}

/// The key of a [`Chord`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordKey {
    /// A character, lower case; a space is written `space`.
    Char(char),
    /// F1 to F12, in an old configuration.
    F(u8),
}

impl Default for Chord {
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: false,
            key: ChordKey::Char('q'),
        }
    }
}

/// Why a text is not a chord.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "{0:?} is not a key volee can bind: write ctrl+<key> or alt+<key>, such as ctrl+q"
)]
pub struct NotAChord(String);

impl FromStr for Chord {
    type Err = NotAChord;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let refused = || NotAChord(text.to_owned());
        let lower = text.trim().to_ascii_lowercase();
        let mut words: Vec<&str> = lower.split('+').map(str::trim).collect();
        let last = words.pop().ok_or_else(refused)?;
        let (mut ctrl, mut alt) = (false, false);
        for word in words {
            match word {
                "ctrl" => ctrl = true,
                "alt" => alt = true,
                _ => return Err(refused()),
            }
        }
        let mut characters = last.chars();
        let key = match (last, characters.next(), characters.next()) {
            ("space", ..) => ChordKey::Char(' '),
            (_, Some(c), None) if c.is_ascii_graphic() => ChordKey::Char(c),
            _ => match last.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
                Some(n @ 1..=12) => ChordKey::F(n),
                _ => return Err(refused()),
            },
        };
        if matches!(key, ChordKey::Char(_)) && !ctrl && !alt {
            return Err(refused());
        }
        Ok(Self { ctrl, alt, key })
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("ctrl+")?;
        }
        if self.alt {
            f.write_str("alt+")?;
        }
        match self.key {
            ChordKey::Char(' ') => f.write_str("space"),
            ChordKey::Char(c) => write!(f, "{c}"),
            ChordKey::F(n) => write!(f, "f{n}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_reads_back_as_written_and_a_plain_key_is_refused() {
        for text in ["ctrl+space", "ctrl+q", "alt+x", "ctrl+alt+]", "f12"] {
            assert_eq!(
                text.parse::<Chord>().map(|c| c.to_string()),
                Ok(text.to_owned())
            );
        }
        assert_eq!("Ctrl+Q".parse(), Ok(Chord::default()));
        assert_eq!(Chord::default().to_string(), "ctrl+q");
        for text in ["q", "space", "shift+a", "f13", "ctrl+", "ctrl+enter", ""] {
            assert!(text.parse::<Chord>().is_err(), "{text}");
        }
    }
}
