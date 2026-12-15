//! The readable settings table of a rules file, and its defaults.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::editor::Editor;

/// A duration written as seconds (`600`) or text (`"30s"`, `"10m"`, `"2h"`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DurationSetting {
    /// Seconds.
    Seconds(f64),
    /// Text with a unit suffix: `s`, `m` or `h`.
    Text(String),
}

impl DurationSetting {
    /// The duration, or why the setting is not one.
    pub fn to_duration(&self) -> Result<Duration, String> {
        match self {
            Self::Seconds(s) if s.is_finite() && *s >= 0.0 => Ok(Duration::from_secs_f64(*s)),
            Self::Seconds(s) => Err(format!("{s} is not a valid number of seconds")),
            Self::Text(text) => {
                let text = text.trim();
                let (number, unit) = text.split_at(text.len().saturating_sub(1));
                let factor = match unit {
                    "s" => 1.0,
                    "m" => 60.0,
                    "h" => 3600.0,
                    _ => return Err(format!("{text:?} is not a duration (try \"30s\", \"10m\")")),
                };
                number
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .map(|n| Duration::from_secs_f64(n * factor))
                    .ok_or_else(|| format!("{text:?} is not a duration (try \"30s\", \"10m\")"))
            }
        }
    }
}

/// Size thresholds, in lines changed (added plus removed) and files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SizeSetting {
    /// At or above this many lines the risk is at least medium.
    pub medium_lines: u32,
    /// At or above this many lines the risk is high.
    pub high_lines: u32,
    /// At or above this many files the risk is at least medium.
    pub medium_files: u32,
    /// At or above this many files the risk is high.
    pub high_files: u32,
    /// A change with no test touched and at least this many lines is at
    /// least medium.
    pub untested_lines: u32,
}

impl Default for SizeSetting {
    fn default() -> Self {
        Self {
            medium_lines: 200,
            high_lines: 800,
            medium_files: 10,
            high_files: 30,
            untested_lines: 50,
        }
    }
}

/// The pre-review.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewSetting {
    /// The reviewer model.
    pub model: String,
    /// Reviewers for a low or medium risk change; 0 skips the review.
    pub reviewers: u8,
    /// Reviewers for a high risk change.
    pub high_reviewers: u8,
}

impl Default for ReviewSetting {
    fn default() -> Self {
        Self {
            model: "haiku".into(),
            reviewers: 1,
            high_reviewers: 2,
        }
    }
}

/// Everything a rules file can set without writing a function. Missing keys
/// take the defaults below.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Globs of paths that make a change high risk.
    pub sensitive_paths: Vec<String>,
    /// Globs of database migrations (high risk).
    pub migration_paths: Vec<String>,
    /// Globs of dependency files (at least medium).
    pub dependency_paths: Vec<String>,
    /// Size thresholds.
    pub size: SizeSetting,
    /// The pre-review.
    pub review: ReviewSetting,
    /// Whether a low risk change may merge without asking. Off by default.
    pub auto_merge: bool,
    /// How long a held question waits before it gives up.
    pub held_question_timeout: DurationSetting,
    /// The person's editors.
    pub editors: Vec<Editor>,
    /// Trust the rules file of every repository. Only the personal file can
    /// say it: without it a repository's file can raise a risk but never
    /// lower it, and never turn automatic merging on.
    pub trust_repo_rules: bool,
    /// Repository roots whose rules file is trusted (see `trust_repo_rules`).
    pub trusted_repos: Vec<String>,
    /// Repository roots where automatic merging may run at all. Only the
    /// personal file counts. Empty by default: whatever `auto_merge` says, no
    /// repository merges by itself until it is listed here.
    pub auto_merge_repos: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let strings = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect();
        Self {
            sensitive_paths: Vec::new(),
            migration_paths: strings(&["**/migrations/**", "**/migrate/**"]),
            dependency_paths: strings(&[
                "Cargo.toml",
                "Cargo.lock",
                "package.json",
                "package-lock.json",
                "pnpm-lock.yaml",
                "bun.lock",
                "yarn.lock",
                "go.mod",
                "go.sum",
                "pyproject.toml",
                "requirements.txt",
                "composer.json",
                "composer.lock",
                "Gemfile",
                "Gemfile.lock",
            ]),
            size: SizeSetting::default(),
            review: ReviewSetting::default(),
            auto_merge: false,
            held_question_timeout: DurationSetting::Seconds(600.0),
            editors: Vec::new(),
            trust_repo_rules: false,
            trusted_repos: Vec::new(),
            auto_merge_repos: Vec::new(),
        }
    }
}

impl Settings {
    /// How long a held question waits. Valid once [`Settings::validate`]
    /// passed (rules loading checks it); falls back to ten minutes.
    pub fn held_question_timeout(&self) -> Duration {
        self.held_question_timeout
            .to_duration()
            .unwrap_or(Duration::from_secs(600))
    }

    /// Whether the rules file of the repository at `root` is trusted: the
    /// person said so for every repository or for this one.
    pub fn trusts(&self, root: &std::path::Path) -> bool {
        self.trust_repo_rules || Self::lists(&self.trusted_repos, root)
    }

    /// Whether automatic merging may run in the repository at `root`: the
    /// person listed it in `auto_merge_repos`.
    pub fn auto_merges(&self, root: &std::path::Path) -> bool {
        Self::lists(&self.auto_merge_repos, root)
    }

    fn lists(listed: &[String], root: &std::path::Path) -> bool {
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        Self::lists_with_home(listed, root, home.as_deref())
    }

    /// [`Settings::lists`] with the home directory given: a leading `~` in a
    /// listed path means `home`, as in the other paths volee reads.
    fn lists_with_home(
        listed: &[String],
        root: &std::path::Path,
        home: Option<&std::path::Path>,
    ) -> bool {
        listed.iter().any(|listed| {
            let listed = match (std::path::Path::new(listed).strip_prefix("~"), home) {
                (Ok(rest), Some(home)) => home.join(rest),
                _ => std::path::PathBuf::from(listed),
            };
            listed == root
                || matches!(
                    (listed.canonicalize(), root.canonicalize()),
                    (Ok(a), Ok(b)) if a == b
                )
        })
    }

    /// Checks what a type cannot: durations and editor commands.
    pub fn validate(&self) -> Result<(), String> {
        self.held_question_timeout
            .to_duration()
            .map_err(|e| format!("held_question_timeout: {e}"))?;
        for editor in &self.editors {
            editor.validate().map_err(|e| format!("editors: {e}"))?;
        }
        Ok(())
    }
}

/// The top-level keys a rules file may hold.
pub(crate) const SETTING_KEYS: [&str; 11] = [
    "sensitive_paths",
    "migration_paths",
    "dependency_paths",
    "size",
    "review",
    "auto_merge",
    "held_question_timeout",
    "editors",
    "trust_repo_rules",
    "trusted_repos",
    "auto_merge_repos",
];

/// The rule functions a rules file may define.
pub(crate) const FUNCTION_KEYS: [&str; 4] = ["risk", "review", "auto_merge", "finished"];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Settings;

    #[test]
    fn a_listed_path_starting_with_a_tilde_means_the_home_directory() {
        let home = tempfile::tempdir().unwrap();
        let repo = home.path().join("code/app");
        std::fs::create_dir_all(&repo).unwrap();
        let listed = vec!["~/code/app".to_owned()];

        assert!(Settings::lists_with_home(&listed, &repo, Some(home.path())));
        assert!(!Settings::lists_with_home(&listed, &repo, None));
        assert!(!Settings::lists_with_home(
            &listed,
            &home.path().join("code/other"),
            Some(home.path())
        ));
        // The home itself, and a plain absolute path, still work.
        let home_only = vec!["~".to_owned()];
        assert!(Settings::lists_with_home(
            &home_only,
            home.path(),
            Some(home.path())
        ));
        let absolute = vec![repo.display().to_string()];
        assert!(Settings::lists_with_home(
            &absolute,
            &repo,
            Some(Path::new("/elsewhere"))
        ));
    }
}
