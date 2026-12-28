//! `volee config path | init | check`.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use volee_config::{Config, EXAMPLE, repo_name, starting_config};

use super::repos::{home, main_checkout};
use crate::connect::paths;
use crate::text::printable;

/// Prints where the configuration file lives.
pub(crate) fn path() -> Result<()> {
    println!("{}", paths()?.config_file().display());
    Ok(())
}

/// Writes the configuration file, unless it exists: the commented example,
/// or, when repositories or the review are given, a file that says just that.
pub(crate) fn init(repos: &[PathBuf], auto_review: bool) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let path = paths()?.config_file();
    let said = init_at(&path, &home(), &cwd, repos, auto_review, &super::name())?;
    println!("{said}");
    Ok(())
}

fn init_at(
    path: &Path,
    home: &Path,
    cwd: &Path,
    repos: &[PathBuf],
    auto_review: bool,
    command: &str,
) -> Result<String> {
    let asked = !repos.is_empty() || !auto_review;
    let text = if asked {
        let mut listed: Vec<(String, PathBuf)> = Vec::new();
        for given in repos {
            let found = main_checkout(cwd, given, home)?;
            if listed.iter().all(|(_, known)| *known != found) {
                let name = repo_name(&found, |taken| listed.iter().any(|(n, _)| n == taken));
                listed.push((name, found));
            }
        }
        starting_config(&listed, home, auto_review, command)
    } else {
        example(command)
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut file) => {
            file.write_all(text.as_bytes())
                .with_context(|| format!("cannot write {}", path.display()))?;
            Ok(if asked {
                format!("Wrote {}:\n\n{}", path.display(), printable(&text))
            } else {
                format!(
                    "Wrote {}. Edit it to add your repositories.",
                    path.display()
                )
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            if asked {
                bail!(
                    "{} already exists and volee never rewrites it: nothing changed. Add a \
                     repository with `{command} repos add <path>`",
                    path.display()
                );
            }
            Ok(format!(
                "{} already exists; nothing changed.",
                path.display()
            ))
        }
        Err(error) => Err(error).with_context(|| format!("cannot create {}", path.display())),
    }
}

/// The commented example, with the commands it mentions spelled as the
/// person types them.
fn example(command: &str) -> String {
    EXAMPLE.replace("`volee ", &format!("`{command} "))
}

/// Loads the configuration and summarizes it, or explains what is wrong.
pub(crate) fn check() -> Result<()> {
    let paths = paths()?;
    let file = paths.config_file();
    let home = home();
    if let Some(legacy) = volee_config::legacy_file(&paths.config_dir) {
        println!(
            "warning: {}",
            volee_config::legacy_warning(&legacy, &super::name())
        );
    }
    let config = Config::load(&file, &home)?;
    if file.exists() {
        println!("{} is valid.", file.display());
    } else {
        println!(
            "No configuration file at {}: using the defaults.",
            file.display()
        );
    }
    if let Some(warning) = &config.repos_warning {
        println!("warning: {}", printable(warning));
    }
    println!("  lead              {}", lead_line(&config));
    println!(
        "  settings          those chosen in volee come after this file: `{} config ls`",
        super::name()
    );
    if config.repos.is_empty() {
        println!(
            "  repositories      none (add one with `{} repos add <path>`)",
            super::name()
        );
    }
    for line in repository_lines(&config, Path::is_dir) {
        println!("{line}");
    }
    Ok(())
}

/// Whether the lead answers for the person, in words.
fn lead_line(config: &Config) -> &'static str {
    if config.lead.answers {
        "answers the questions of its agents for you (lead.answers = true)"
    } else if config.written.get_key("lead.answers").is_some() {
        "answers nothing for you (lead.answers = false)"
    } else {
        "answers nothing for you (lead.answers = false), unless you chose it in volee"
    }
}

/// One line per repository, its path aligned after the longest name, then the
/// file it comes from. `exists` tells whether a path is a folder on this
/// machine.
pub(crate) fn repository_lines(config: &Config, exists: impl Fn(&Path) -> bool) -> Vec<String> {
    let width = config
        .repos
        .keys()
        .map(|name| name.chars().count())
        .max()
        .unwrap_or(0)
        .max(12);
    let paths: Vec<String> = config
        .repos
        .values()
        .map(|repo| printable(&repo.path.display().to_string()).into_owned())
        .collect();
    let longest = paths.iter().map(|p| p.chars().count()).max().unwrap_or(0);
    config
        .repos
        .iter()
        .zip(paths)
        .map(|((name, repo), path)| {
            let from = if config.added.contains(name) {
                volee_config::REPOS_FILE
            } else {
                volee_config::CONFIG_FILE
            };
            let missing = if exists(&repo.path) {
                ""
            } else {
                "  (missing)"
            };
            format!("  repo {name:<width$} {path:<longest$}  {from}{missing}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::cmd::repos::tests::repository;

    #[test]
    fn init_writes_the_repositories_once_and_never_again() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let file = home.join("config/config.lua");
        let api = repository(&home, "api");
        let web = repository(&home, "web");
        let repos = [api.clone(), api.join("src"), web];
        let init = |auto_review| init_at(&file, &home, &home, &repos, auto_review, "volee-dev");

        let said = init(false).unwrap();
        assert!(said.contains("path = \"~/code/api\""), "{said}");
        let config = Config::load(&file, &home).unwrap();
        assert_eq!(config.repos.keys().collect::<Vec<_>>(), ["api", "web"]);
        assert!(!config.review.auto);

        let before = fs::read_to_string(&file).unwrap();
        let refused = init(true).unwrap_err().to_string();
        assert!(
            refused.contains("`volee-dev repos add <path>`"),
            "{refused}"
        );
        let plain = init_at(&file, &home, &home, &[], true, "volee-dev").unwrap();
        assert!(plain.contains("already exists"), "{plain}");
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
    }

    #[test]
    fn init_writes_nothing_when_a_directory_is_no_repository() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().to_owned();
        let file = home.join("config.lua");
        assert!(init_at(&file, &home, &home, &[PathBuf::from(".")], true, "volee").is_err());
        assert!(!file.exists());
    }

    #[test]
    fn the_example_is_written_with_the_typed_command() {
        let written = example("volee-dev");
        assert!(written.contains("`volee-dev doctor`"), "{written}");
        assert!(!written.contains("`volee "), "{written}");
    }

    #[test]
    fn repositories_align_on_the_longest_name() {
        let config = Config::parse(
            "return { repos = {\
             shop = { path = '/srv/shop' },\
             ['simulateur-freelance'] = { path = '/srv/sim' } } }",
            Path::new("config.lua"),
            Path::new("/home/ada"),
        )
        .unwrap();
        let mut config = config;
        config.added.insert("shop".to_owned());
        let lines = repository_lines(&config, |path| path != Path::new("/srv/sim"));
        assert_eq!(
            lines,
            [
                "  repo shop                 /srv/shop  repos.json",
                "  repo simulateur-freelance /srv/sim   config.lua  (missing)",
            ]
        );
    }
}
