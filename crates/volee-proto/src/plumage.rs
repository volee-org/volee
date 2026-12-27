//! How one agent looks, the same everywhere in the interface (ADR 0062).
//!
//! The daemon chooses it once, when it first knows the agent, and records it.
//! There is no red: red says that an agent waits for the person, and nobody
//! wears it.

use serde::{Deserialize, Deserializer, Serialize};

/// A colour an agent can wear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)] // The names say it all.
pub enum Hue {
    Blue,
    Green,
    Yellow,
    Mauve,
    Teal,
    Pink,
    Peach,
    Lavender,
    Sky,
}

impl Hue {
    /// Every colour, in the order that breaks a tie.
    pub const ALL: [Self; 9] = [
        Self::Blue,
        Self::Green,
        Self::Yellow,
        Self::Mauve,
        Self::Teal,
        Self::Pink,
        Self::Peach,
        Self::Lavender,
        Self::Sky,
    ];
}

/// What an agent wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Plumage {
    /// Its own colour. Mauve is for a lead.
    pub coat: Hue,
    /// The colour of its mission. The coordinator wears it; its workers carry
    /// it too, for what shows their mission behind them. `None` without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scarf: Option<Hue>,
    /// A pale cap: the coats that can be told apart in its mission were all
    /// taken, and it wears one of them again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cap: bool,
}

/// Reads a plumage of a daemon newer than this client: one it cannot draw is
/// none at all, and the interface falls back to its own rule. The rest of the
/// agent is read.
pub(crate) fn known<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Plumage>, D::Error> {
    let said = Option::<serde_json::Value>::deserialize(from)?;
    Ok(said.and_then(|value| serde_json::from_value(value).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::UiAgent;

    fn read(plumage: Option<&str>) -> Option<Plumage> {
        let mut agent = serde_json::to_value(UiAgent::default()).unwrap();
        assert!(agent.get("plumage").is_none(), "nothing said when unknown");
        if let Some(plumage) = plumage {
            agent["plumage"] = serde_json::from_str(plumage).unwrap();
        }
        serde_json::from_value::<UiAgent>(agent).unwrap().plumage
    }

    #[test]
    fn a_plumage_travels_in_lowercase() {
        let worn = Plumage {
            coat: Hue::Sky,
            scarf: Some(Hue::Peach),
            cap: false,
        };
        let said = serde_json::to_string(&worn).unwrap();
        assert_eq!(said, r#"{"coat":"sky","scarf":"peach"}"#);
        assert_eq!(read(Some(&said)), Some(worn));
    }

    #[test]
    fn an_older_daemon_and_a_newer_one_both_leave_the_agent_readable() {
        assert_eq!(read(None), None);
        assert_eq!(read(Some("null")), None);
        assert_eq!(read(Some(r#"{"coat":"ultraviolet"}"#)), None);
        assert_eq!(read(Some(r#"{"coat":"sky","scarf":"ultraviolet"}"#)), None);
        // A field it does not know changes nothing.
        let more = read(Some(r#"{"coat":"sky","cap":true,"boots":"red"}"#)).unwrap();
        assert!(more.cap && more.scarf.is_none());
    }
}
