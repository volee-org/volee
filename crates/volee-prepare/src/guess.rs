//! What prepares a project, guessed from its lock files.

use std::fs;
use std::path::Path;

/// One package manager per language: the first lock file wins. Without the
/// scripts of the project nor of its packages: a commit could change them, or
/// what they call, in more ways than volee knows.
const JAVASCRIPT: &[(&str, &str)] = &[
    ("bun.lock", BUN),
    ("bun.lockb", BUN),
    ("pnpm-lock.yaml", PNPM),
    ("yarn.lock", ""),
    ("package-lock.json", NPM),
    ("npm-shrinkwrap.json", NPM),
];

const BUN: &str = "bun install --frozen-lockfile --ignore-scripts";
const PNPM: &str = "pnpm install --frozen-lockfile --ignore-scripts";
const NPM: &str = "npm ci --ignore-scripts";
const YARN_1: &str = "yarn install --frozen-lockfile --ignore-scripts";
const YARN: &str = "yarn install --immutable --mode=skip-build";

/// Each with the same one that also runs the install scripts.
const WITH_SCRIPTS: &[(&str, &str)] = &[
    (BUN, "bun install --frozen-lockfile"),
    (PNPM, "pnpm install --frozen-lockfile"),
    (NPM, "npm ci"),
    (YARN_1, "yarn install --frozen-lockfile"),
    (YARN, "yarn install --immutable"),
];

// Nothing that is in the project, itself included: building it runs its code.
const PYTHON: &[(&str, &str)] = &[("uv.lock", "uv sync --frozen --no-install-local")];

const OTHERS: &[(&str, &str)] = &[
    ("Cargo.lock", "cargo fetch --locked"),
    ("go.sum", "go mod download"),
];

/// Whether `command` is one volee guesses: it runs no script of the project.
pub(crate) fn runs_no_script(command: &str) -> bool {
    WITH_SCRIPTS.iter().any(|(without, _)| *without == command)
        || PYTHON
            .iter()
            .chain(OTHERS)
            .any(|(_, known)| *known == command)
}

/// Whether none of `commands` runs a script of the project.
#[must_use]
pub fn run_no_script(commands: &[String]) -> bool {
    commands.iter().all(|command| runs_no_script(command))
}

/// The same `commands` with the install scripts of the project and of its
/// packages; `None` when that changes nothing.
#[must_use]
pub fn with_scripts(commands: &[String]) -> Option<Vec<String>> {
    let with = |command: &String| {
        let found = WITH_SCRIPTS.iter().find(|(without, _)| without == command);
        found.map_or_else(|| command.clone(), |(_, with)| (*with).to_owned())
    };
    let all: Vec<String> = commands.iter().map(with).collect();
    (all != commands).then_some(all)
}

/// The commands that prepare the project in `dir`: none when no lock file
/// says so. They only bring what the lock file names. Bundler, Composer and
/// Poetry are not guessed: volee does not know all that makes them run
/// something else (ADR 0053). The person can write their commands.
#[must_use]
pub fn guess(dir: &Path) -> Vec<String> {
    let there = |name: &str| dir.join(name).is_file();
    let first =
        |of: &[(&'static str, &'static str)]| of.iter().find(|(lock, _)| there(lock)).copied();
    let mut commands = Vec::new();
    match first(JAVASCRIPT) {
        Some(("yarn.lock", _)) => commands.push(yarn(dir).to_owned()),
        Some((_, command)) => commands.push(command.to_owned()),
        None => {}
    }
    commands.extend(first(PYTHON).map(|(_, command)| command.to_owned()));
    commands.extend(
        OTHERS
            .iter()
            .filter(|(lock, _)| there(lock))
            .map(|(_, command)| (*command).to_owned()),
    );
    commands
}

/// Yarn 1 and the ones after it do not take the same words.
fn yarn(dir: &Path) -> &'static str {
    let first = fs::read_to_string(dir.join("yarn.lock")).is_ok_and(|text| {
        text.lines()
            .take(5)
            .any(|line| line.contains("yarn lockfile v1"))
    });
    if first { YARN_1 } else { YARN }
}

/// Whether what the package manager of `dir` puts in `folder` shares its
/// files with a store of the machine, by clones or links: removing it then
/// gives almost nothing back (the measures are in ADR 0053).
#[must_use]
pub fn shares_its_files(dir: &Path, folder: &str) -> bool {
    let locks: &[&str] = match folder {
        "node_modules" => &["bun.lock", "bun.lockb", "pnpm-lock.yaml"],
        ".venv" => &["uv.lock"],
        _ => return false,
    };
    locks.iter().any(|lock| dir.join(lock).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            fs::write(dir.path().join(name), text).unwrap();
        }
        dir
    }

    #[test]
    fn each_lock_file_says_its_command() {
        for (lock, text, command) in [
            ("bun.lock", "", BUN),
            ("pnpm-lock.yaml", "", PNPM),
            ("package-lock.json", "", NPM),
            ("yarn.lock", "# yarn lockfile v1\n", YARN_1),
            ("yarn.lock", "__metadata:\n", YARN),
            ("uv.lock", "", "uv sync --frozen --no-install-local"),
            ("Cargo.lock", "", "cargo fetch --locked"),
        ] {
            let dir = project(&[(lock, text)]);
            let guessed = guess(dir.path());
            assert_eq!(guessed, [command], "{lock}");
            assert!(runs_no_script(command), "{lock}");
            // The person can add the scripts: it is then their command.
            let javascript = !["uv.lock", "Cargo.lock"].contains(&lock);
            let full = with_scripts(&guessed);
            assert_eq!(full.is_some(), javascript, "{lock}");
            assert!(!full.is_some_and(|full| runs_no_script(&full[0])));
        }
    }

    #[test]
    fn one_package_manager_per_language() {
        let dir = project(&[
            ("bun.lock", ""),
            ("package-lock.json", ""),
            ("Cargo.lock", ""),
        ]);
        assert_eq!(guess(dir.path()), [BUN, "cargo fetch --locked"]);
        assert!(shares_its_files(dir.path(), "node_modules"));
        assert!(!shares_its_files(dir.path(), "target"));
    }

    #[test]
    fn what_volee_cannot_watch_is_not_guessed() {
        let locks = [
            ("Gemfile.lock", ""),
            ("composer.lock", ""),
            ("poetry.lock", ""),
        ];
        assert_eq!(guess(project(&locks).path()), [""; 0]);
    }

    #[test]
    fn nothing_is_guessed_without_a_lock_file() {
        assert_eq!(guess(project(&[("package.json", "{}")]).path()), [""; 0]);
    }
}
