//! What the screens propose from the words of a request: a name, a model, an
//! effort, and why. The table is `volee_core::choice`; this is how a window
//! offers and says it, for the launch and for the next action alike.

use volee_core::choice::{Choice, Tier};

/// The efforts, the lightest first: `←` always costs less.
pub(crate) const EFFORTS: [&str; 5] = ["low", "medium", "high", "max", "default"];

/// The efforts of an action: volee always names one, so none is `default`.
pub(crate) const NAMED_EFFORTS: [&str; 4] = ["low", "medium", "high", "max"];

/// The models to choose among for a launch, the lightest first, with the two the
/// settings name; `default` is what Claude Code would take.
pub(crate) fn models(best: &str, light: &str) -> Vec<String> {
    let mut models = named_models(best, light);
    models.push("default".to_owned());
    models
}

/// The same for an action, whose model volee always names.
pub(crate) fn named_models(best: &str, light: &str) -> Vec<String> {
    let mut models: Vec<String> = ["haiku", "sonnet", "opus"].map(str::to_owned).into();
    if !light.is_empty() && !models.iter().any(|m| m == light) {
        models.insert(0, light.to_owned());
    }
    if !best.is_empty() && !models.iter().any(|m| m == best) {
        models.push(best.to_owned());
    }
    models
}

/// The name of the model of `choice`, between the two the settings give.
pub(crate) fn model<'a>(choice: &Choice, best: &'a str, light: &'a str) -> &'a str {
    let named = |name: &'a str, otherwise: &'a str| if name.is_empty() { otherwise } else { name };
    choice.model(named(best, "opus"), named(light, "haiku"))
}

/// Why this model, in a few words.
pub(crate) fn why(choice: &Choice) -> String {
    let tier = match (choice.recognised, choice.tier) {
        (false, _) => "in doubt",
        (true, Tier::Best) => "best",
        (true, Tier::Light) => "light",
    };
    format!("{tier}: {}", choice.reason)
}

/// Why this effort, when it costs much: the words that ask for depth.
pub(crate) fn asked_for_depth(words: &str) -> String {
    let words = words.to_lowercase();
    ["in depth", "en profondeur"]
        .iter()
        .find(|said| words.contains(*said))
        .map_or_else(
            || "you asked for depth".to_owned(),
            |said| format!("you wrote \"{said}\""),
        )
}

/// A name for a mission, from the first sentence that says something; empty
/// while there is none.
pub(crate) fn name_from(words: &str) -> String {
    let first = words
        .split(['?', '!', '\n', ';'])
        .flat_map(|part| part.split(". "))
        .find(|part| part.chars().any(char::is_alphanumeric));
    first.map(volee_proto::work::name_from).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_made_of_the_first_sentence() {
        for (words, name) in [
            (
                "The checkout is slow. Look at the cart queries",
                "checkout-slow",
            ),
            ("  ?! ", ""),
            ("", ""),
        ] {
            assert_eq!(name_from(words), name, "{words}");
        }
    }

    #[test]
    fn nothing_is_left_to_default_for_an_action() {
        assert_eq!(EFFORTS[..4], NAMED_EFFORTS);
        assert_eq!(named_models("", ""), ["haiku", "sonnet", "opus"]);
    }

    #[test]
    fn the_models_of_the_settings_are_offered_the_lightest_first() {
        assert_eq!(models("", ""), ["haiku", "sonnet", "opus", "default"]);
        assert_eq!(models("opus", "haiku").len(), 4);
        assert_eq!(
            models("claude-opus-5-6", "mini"),
            [
                "mini",
                "haiku",
                "sonnet",
                "opus",
                "claude-opus-5-6",
                "default"
            ]
        );
    }
}
