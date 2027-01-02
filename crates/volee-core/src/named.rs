//! What words name: the paths of files and folders a task writes, and the
//! actions of a mission it speaks of. Only what is written: nothing is guessed
//! from a subject, a module or a name (ADR 0079, 5.6 and 5.11).

use std::path::Path;

/// Whether two written paths are the same file or folder, or one holds the
/// other: whole names only, never a part of one.
pub fn same(one: &str, other: &str) -> bool {
    let (one, other) = (Path::new(one), Path::new(other));
    // A bare file name is the same as the end of a longer path.
    one == other
        || one.starts_with(other)
        || other.starts_with(one)
        || one.ends_with(other)
        || other.ends_with(one)
}

/// Products whose name reads as a file name. It grows by one case at a time;
/// one written with its folder (`src/next.js`) is a file.
const PRODUCTS: &[&str] = &[
    "alpine.js",
    "chart.js",
    "d3.js",
    "discord.js",
    "ember.js",
    "express.js",
    "nest.js",
    "next.js",
    "node.js",
    "nuxt.js",
    "react.js",
    "socket.io",
    "three.js",
    "vue.js",
];

/// The paths `words` write: names joined by `/`, a folder that ends with one,
/// or a file name with an extension. What is not written is not there.
pub fn paths_in(words: &str) -> Vec<String> {
    let trim: &[char] = &[
        '`', '"', '\'', '(', ')', '[', ']', '<', '>', ',', ';', ':', '.', '!', '?',
    ];
    let mut paths: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        let word = word.trim_matches(trim).trim_start_matches("./");
        if word.contains("://") || word.starts_with('-') || word.starts_with('~') {
            continue;
        }
        let name = |part: &str| {
            let mut letters = part.chars();
            part.len() > 1
                && letters.all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
                && part.chars().any(char::is_alphabetic)
        };
        let parts: Vec<&str> = word.trim_matches('/').split('/').collect();
        let named = parts.iter().all(|part| name(part));
        let extension = |part: &str| {
            part.rsplit_once('.').is_some_and(|(stem, extension)| {
                // `e.g`, `i.e`: a stem of one letter is no file.
                stem.len() > 1
                    && (1..=5).contains(&extension.len())
                    && extension.chars().all(|c| c.is_ascii_lowercase())
            })
        };
        let last = parts.last().copied().unwrap_or_default();
        // `and/or` is two words: a path has three names, a file at its end,
        // or the `/` that ends a folder.
        let path =
            named && parts.len() > 1 && (parts.len() > 2 || extension(last) || word.ends_with('/'));
        let folder = named && parts.len() == 1 && word.ends_with('/');
        let product = PRODUCTS.contains(&last.to_lowercase().as_str());
        let file = named && parts.len() == 1 && extension(last) && !product;
        if (path || folder || file) && !paths.iter().any(|known| known == word) {
            paths.push(word.trim_matches('/').to_owned());
        }
    }
    paths
}

/// The numbers of the actions `words` name: `action 3`, `actions 3`, or
/// `<mission>/3`. A bare number names nothing.
pub fn actions_in(words: &str, mission: &str) -> Vec<u32> {
    let trim: &[char] = &[
        '`', '"', '\'', '(', ')', '[', ']', '<', '>', ',', ';', ':', '.', '!', '?', '#',
    ];
    let mut found: Vec<u32> = Vec::new();
    let mut after_the_word = false;
    for word in words.split_whitespace() {
        let word = word.trim_matches(trim);
        let number = if after_the_word {
            word.parse::<u32>().ok()
        } else {
            word.rsplit_once('/')
                .filter(|(name, _)| !mission.is_empty() && *name == mission)
                .and_then(|(_, number)| number.parse::<u32>().ok())
        };
        if let Some(number) = number
            && !found.contains(&number)
        {
            found.push(number);
        }
        after_the_word = matches!(word.to_lowercase().as_str(), "action" | "actions");
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_written_paths_are_paths() {
        let words = "Fix `crates/api/src/cart.rs`, then README.md and (src/lib.rs). See \
                     https://example.org/a/b.rs, e.g. the cart, version 0.32.0, and/or the docs.";
        assert_eq!(
            paths_in(words),
            ["crates/api/src/cart.rs", "README.md", "src/lib.rs"]
        );
        assert_eq!(
            paths_in("Make the cart faster and tidy the refunds"),
            [""; 0]
        );
    }

    #[test]
    fn the_name_of_a_product_is_no_file() {
        let words = "Move the shop to Next.js (and node.js), not app.js nor src/next.js.";
        assert_eq!(paths_in(words), ["app.js", "src/next.js"]);
    }

    #[test]
    fn a_folder_holds_its_files_and_a_part_of_a_name_is_no_name() {
        assert!(same("src", "src/cart.rs"));
        assert!(same("cart.rs", "src/cart.rs"));
        assert!(!same("art.rs", "src/cart.rs"));
    }

    #[test]
    fn an_action_is_named_by_the_word_or_by_its_mission() {
        assert_eq!(
            actions_in("Go on after action 3, then (action #4).", "x"),
            [3, 4]
        );
        assert_eq!(
            actions_in("What refunds/2 left, and refunds/2 again", "refunds"),
            [2]
        );
        // A bare number, a version, or the action of another mission: nothing.
        assert_eq!(
            actions_in("3 files, 0.32.0, other/2, an action", "refunds"),
            [0; 0]
        );
    }
}
