//! What the screens propose from the words of a request: a name, a model, an
//! effort, and why. The table is `volee_core::choice`; this is how a window
//! offers and says it, for the launch and for the next action alike.

use volee_core::choice::{Choice, Models, Tier};

/// The efforts, the lightest first: `←` always costs less.
pub(crate) const EFFORTS: [&str; 5] = ["low", "medium", "high", "max", "default"];

/// The efforts of an action: volee always names one, so none is `default`.
pub(crate) const NAMED_EFFORTS: [&str; 4] = ["low", "medium", "high", "max"];

/// The models to choose among for a launch, the lightest first, with those the
/// settings name; `default` is what Claude Code would take.
pub(crate) fn models(tiers: &Models) -> Vec<String> {
    let mut models = named_models(tiers);
    models.push("default".to_owned());
    models
}

/// The same for an action, whose model volee always names.
pub(crate) fn named_models(tiers: &Models) -> Vec<String> {
    let mut models: Vec<String> = ["haiku", "sonnet", "opus"].map(str::to_owned).into();
    for light in [&tiers.reads, &tiers.light] {
        if !models.contains(light) {
            models.insert(0, light.clone());
        }
    }
    for strong in [&tiers.best, &tiers.hard] {
        if !models.contains(strong) {
            models.push(strong.clone());
        }
    }
    models
}

/// Why this model, in a few words.
pub(crate) fn why(choice: &Choice) -> String {
    let tier = match (choice.recognised, choice.tier) {
        (false, _) => "in doubt",
        (true, Tier::Hard) => "hard",
        (true, Tier::Best) => "best",
        (true, Tier::Reads | Tier::Light) => "light",
    };
    format!("{tier}: {}", choice.reason)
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
        assert_eq!(
            named_models(&Models::default()),
            ["haiku", "sonnet", "opus"]
        );
    }

    #[test]
    fn the_models_of_the_settings_are_offered_the_lightest_first() {
        let chosen = Models::default();
        assert_eq!(models(&chosen), ["haiku", "sonnet", "opus", "default"]);
        let chosen = Models {
            hard: "fable".to_owned(),
            best: "claude-opus-5-6".to_owned(),
            light: "mini".to_owned(),
            ..chosen
        };
        assert_eq!(
            models(&chosen),
            [
                "mini",
                "haiku",
                "sonnet",
                "opus",
                "claude-opus-5-6",
                "fable",
                "default"
            ]
        );
    }
}
