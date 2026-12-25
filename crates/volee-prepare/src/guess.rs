//! What prepares a project, guessed from its lock files.

use std::fs;
use std::path::Path;

/// One package manager per language: the first lock file wins.
const JAVASCRIPT: &[(&str, &str)] = &[
    ("bun.lock", "bun install --frozen-lockfile"),
    ("bun.lockb", "bun install --frozen-lockfile"),
    ("pnpm-lock.yaml", "pnpm install --frozen-lockfile"),
    ("yarn.lock", ""),
    ("package-lock.json", "npm ci"),
    ("npm-shrinkwrap.json", "npm ci"),
];

// Not the project itself, nor its members: building them runs their code.
const PYTHON: &[(&str, &str)] = &[("uv.lock", "uv sync --frozen --no-install-workspace")];

const OTHERS: &[(&str, &str)] = &[
    ("Cargo.lock", "cargo fetch --locked"),
    ("go.sum", "go mod download"),
];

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
    if first {
        "yarn install --frozen-lockfile"
    } else {
        "yarn install --immutable"
    }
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
            ("bun.lock", "", "bun install --frozen-lockfile"),
            ("pnpm-lock.yaml", "", "pnpm install --frozen-lockfile"),
            ("package-lock.json", "", "npm ci"),
            (
                "yarn.lock",
                "# yarn lockfile v1\n",
                "yarn install --frozen-lockfile",
            ),
            ("yarn.lock", "__metadata:\n", "yarn install --immutable"),
            ("uv.lock", "", "uv sync --frozen --no-install-workspace"),
            ("Cargo.lock", "", "cargo fetch --locked"),
        ] {
            let dir = project(&[(lock, text)]);
            assert_eq!(guess(dir.path()), [command], "{lock}");
        }
    }

    #[test]
    fn one_package_manager_per_language() {
        let dir = project(&[
            ("bun.lock", ""),
            ("package-lock.json", ""),
            ("Cargo.lock", ""),
        ]);
        assert_eq!(
            guess(dir.path()),
            ["bun install --frozen-lockfile", "cargo fetch --locked"]
        );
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
