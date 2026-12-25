//! What the terminal can draw, from the variables it sets. Nothing is asked of
//! it: an octant it cannot draw would show as an empty box.

use std::collections::BTreeMap;

/// What the birds are drawn with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pixels {
    /// Octants on a terminal known to draw them, else half blocks; words
    /// without true color.
    #[default]
    Auto,
    /// Eight pixels in a character.
    Octants,
    /// Two pixels in a character: any font has them.
    Half,
    /// No drawing.
    Text,
}

impl Pixels {
    const ALL: [Self; 4] = [Self::Auto, Self::Octants, Self::Half, Self::Text];

    /// The next one, for the key of the screen.
    #[must_use]
    pub fn next(self) -> Self {
        let at = Self::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()]
    }

    /// Its name in the settings.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Octants => "octants",
            Self::Half => "half",
            Self::Text => "text",
        }
    }

    /// The one called `name`.
    pub fn called(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    pub(crate) const fn words(self) -> &'static str {
        match self {
            Self::Auto => "what this terminal is known for",
            Self::Octants => "octants, the finest (empty boxes? press x again)",
            Self::Half => "half blocks, for any font",
            Self::Text => "words only",
        }
    }
}

/// What a terminal is known to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Terminal {
    /// Any color, not the closest of 256.
    pub colors: bool,
    /// Octants (Unicode 16), whatever the font.
    pub octants: bool,
}

/// The terminals that draw octants themselves, and since which version.
const OCTANTS: [(&str, [u32; 2]); 1] = [("ghostty", [1, 2])];

impl Terminal {
    /// Reads what the terminal says of itself in `env`.
    pub fn of(env: &BTreeMap<String, String>) -> Self {
        let get = |name: &str| env.get(name).map_or("", String::as_str);
        let term = get("TERM");
        let colors = matches!(get("COLORTERM"), "truecolor" | "24bit")
            || term.ends_with("-direct")
            || matches!(term, "xterm-ghostty" | "xterm-kitty");
        let mut version = get("TERM_PROGRAM_VERSION")
            .split(|c: char| !c.is_ascii_digit())
            .map(|part| part.parse().unwrap_or(0));
        let version = [version.next().unwrap_or(0), version.next().unwrap_or(0)];
        // A multiplexer draws nothing itself, but may count such a character
        // wrong: under one, only the setting asks for octants.
        let inside = [
            "TMUX",
            "ZELLIJ",
            "TUIOS_PANE_ID",
            "HERDR_PANE_ID",
            "REX_BLOCK",
        ];
        let octants = OCTANTS
            .iter()
            .any(|(name, since)| get("TERM_PROGRAM") == *name && version >= *since)
            && !inside.iter().any(|name| env.contains_key(*name));
        Self { colors, octants }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(vars: &[(&str, &str)]) -> Terminal {
        let owned = |(a, b): &(&str, &str)| ((*a).to_owned(), (*b).to_owned());
        Terminal::of(&vars.iter().map(owned).collect())
    }

    #[test]
    fn only_a_known_terminal_gets_octants() {
        let ghostty = |version| {
            [
                ("TERM_PROGRAM", "ghostty"),
                ("TERM_PROGRAM_VERSION", version),
            ]
        };
        assert!(of(&ghostty("1.4.0")).octants && of(&ghostty("1.2.0-main+abc")).octants);
        assert!(!of(&ghostty("1.1.3")).octants && !of(&ghostty("")).octants);
        let [a, b] = ghostty("1.4.0");
        assert!(!of(&[a, b, ("TMUX", "/tmp/x,1,0")]).octants);
        assert!(
            !of(&[
                ("TERM_PROGRAM", "Apple_Terminal"),
                ("TERM_PROGRAM_VERSION", "470")
            ])
            .octants
        );
    }

    #[test]
    fn true_color_is_said_by_the_terminal() {
        assert!(of(&[("COLORTERM", "truecolor")]).colors);
        assert!(of(&[("TERM", "xterm-kitty")]).colors);
        assert!(!of(&[("TERM", "xterm-256color")]).colors);
    }

    #[test]
    fn the_key_goes_through_every_choice_and_each_is_read_back() {
        let mut seen = Pixels::Auto;
        for _ in 0..4 {
            assert_eq!(Pixels::called(seen.name()), Some(seen));
            seen = seen.next();
        }
        assert_eq!(seen, Pixels::Auto);
    }
}
