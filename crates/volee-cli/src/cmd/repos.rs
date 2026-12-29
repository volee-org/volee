//! `volee repos ls | add | rm`: the repositories of `config.lua`, which volee
//! never rewrites, and of `repos.json` beside it, which these commands write.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use volee_config::{
    CONFIG_FILE, Config, REPOS_FILE, is_check, read_added, repo_name, repos_file, write_added,
    write_check,
};
use volee_git::{Git, GitCli};

use super::config::repository_lines;
use crate::connect::paths;
use crate::text::printable;

pub(crate) fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// The main checkout of the repository the directory `given` is in, `given`
/// being relative to `cwd` or starting with `~`.
pub(crate) fn main_checkout(cwd: &Path, given: &Path, home: &Path) -> Result<PathBuf> {
    let directory = match given.strip_prefix("~") {
        Ok(rest) => home.join(rest),
        Err(_) => cwd.join(given),
    };
    if !directory.is_dir() {
        bail!("{} is not a directory", directory.display());
    }
    let info = GitCli::new()
        .repo_info(&directory)
        .with_context(|| format!("cannot read {}", directory.display()))?;
    let Some(info) = info.filter(|info| info.main_checkout.join(".git").exists()) else {
        bail!("{} is not in a git repository", directory.display());
    };
    let main = info
        .main_checkout
        .canonicalize()
        .with_context(|| format!("cannot resolve {}", info.main_checkout.display()))?;
    Ok(as_typed(&directory, &main))
}

/// The main checkout `main` (resolved) in the spelling of `directory` as the
/// person typed it, when `directory` is that checkout or inside it through a
/// symbolic link; the resolved path otherwise (a linked worktree, say).
fn as_typed(directory: &Path, main: &Path) -> PathBuf {
    let Ok(resolved) = directory.canonicalize() else {
        return main.to_owned();
    };
    let Ok(rest) = resolved.strip_prefix(main) else {
        return main.to_owned();
    };
    // `directory` ends with the part below the checkout: drop it.
    let mut typed = directory.to_owned();
    for _ in rest.components() {
        if !typed.pop() {
            return main.to_owned();
        }
    }
    if typed.canonicalize().is_ok_and(|top| top == main) {
        typed
    } else {
        main.to_owned()
    }
}

/// The configuration with both lists.
fn load() -> Result<(PathBuf, Config)> {
    let file = paths()?.config_file();
    let config = Config::load(&file, &home())?;
    Ok((file, config))
}

pub(crate) fn list() -> Result<()> {
    let (file, config) = load()?;
    if let Some(warning) = &config.repos_warning {
        println!("warning: {}", printable(warning));
    }
    if config.repos.is_empty() {
        println!(
            "No repository listed. Add one with `{} repos add <path>`.",
            super::name()
        );
    }
    for line in repository_lines(&config, Path::is_dir) {
        println!("{line}");
    }
    if let Some(dir) = file.parent() {
        println!("{CONFIG_FILE} and {REPOS_FILE} are in {}", dir.display());
    }
    Ok(())
}

pub(crate) fn add(given: &Path) -> Result<()> {
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let said = add_at(
        &paths()?.config_file(),
        &home(),
        &cwd,
        given,
        &super::name(),
    )?;
    println!("{said}");
    Ok(())
}

pub(crate) fn remove(name: &str) -> Result<()> {
    let said = remove_at(&paths()?.config_file(), &home(), name, &super::name())?;
    println!("{said}");
    Ok(())
}

pub(crate) fn check(name: &str, command: Option<&str>, none: bool) -> Result<()> {
    let said = check_at(&paths()?.config_file(), &home(), name, command, none)?;
    println!("{said}");
    Ok(())
}

/// Declares the check command of the repository `name`, takes it back, or
/// with neither says the one declared; returns what to tell the person.
pub(crate) fn check_at(
    config_file: &Path,
    home: &Path,
    name: &str,
    command: Option<&str>,
    none: bool,
) -> Result<String> {
    let config = Config::load(config_file, home)?;
    let Some(repo) = config.repos.get(name) else {
        bail!("no repository is listed as `{}`", printable(name));
    };
    let file = repos_file(config_file);
    let never = "volee never runs it: it sees an agent run it from the root of its worktree.";
    if let Some(command) = command {
        if !is_check(command) {
            bail!("the check must be one command, on one line");
        }
        write_check(&file, name, Some(command))?;
        return Ok(format!(
            "The check of {name} is `{}` ({}).\n{never}",
            printable(command.trim()),
            file.display()
        ));
    }
    if none {
        write_check(&file, name, None)?;
        let still = match &repo.check {
            Some(check) => format!(" {CONFIG_FILE} still declares `{}`.", printable(check)),
            None => String::new(),
        };
        return Ok(format!(
            "{name} has no check declared in {REPOS_FILE}.{still}"
        ));
    }
    Ok(
        match config.check_of(&repo.path).and_then(|(_, check)| check) {
            Some(check) => format!("The check of {name} is `{}`.\n{never}", printable(&check)),
            None => format!(
                "{name} declares no check: before a merge, volee cannot say whether the work was \
             tested.\nDeclare one with `repos check {name} \"<command>\"`."
            ),
        },
    )
}

/// Lists the repository `given` is in; returns what to tell the person.
/// `command` is how they call this program.
pub(crate) fn add_at(
    config_file: &Path,
    home: &Path,
    cwd: &Path,
    given: &Path,
    command: &str,
) -> Result<String> {
    let config = Config::load(config_file, home)?;
    let path = main_checkout(cwd, given, home)?;
    let shown = printable(&path.display().to_string()).into_owned();
    if let Some((name, _)) = config.repo_at(&path) {
        let from = if config.added.contains(name) {
            REPOS_FILE
        } else {
            CONFIG_FILE
        };
        return Ok(format!(
            "{shown} is already listed as {name} ({from}); nothing changed."
        ));
    }
    // A list that cannot be read is never overwritten.
    let file = repos_file(config_file);
    let mut added = read_added(&file, home)?;
    refuse_skipped(&added.skipped)?;
    let name = repo_name(&path, |name| {
        config.repos.contains_key(name) || added.repos.contains_key(name)
    });
    added.repos.insert(name.clone(), path);
    write_added(&file, &added.repos)?;
    Ok(format!(
        "Added {name} ({shown}) to {}\nNothing to write in it: Claude Code reports to volee from the account settings (`{command} agents status`).",
        file.display()
    ))
}

/// Forgets a repository of `repos.json`; returns what to tell the person.
pub(crate) fn remove_at(
    config_file: &Path,
    home: &Path,
    name: &str,
    command: &str,
) -> Result<String> {
    let config = Config::load(config_file, home)?;
    let file = repos_file(config_file);
    let mut added = read_added(&file, home)?;
    let in_config = config.repos.contains_key(name) && !config.added.contains(name);
    if added.repos.remove(name).is_none() {
        if in_config {
            bail!(
                "{name} is listed in {CONFIG_FILE}, which volee never rewrites: remove it there \
                 ({})",
                config_file.display()
            );
        }
        bail!(
            "no repository is listed as `{}`; see `{command} repos ls`",
            printable(name)
        );
    }
    refuse_skipped(&added.skipped)?;
    write_added(&file, &added.repos)?;
    let still = if in_config {
        format!("\n{CONFIG_FILE} still lists {name}.")
    } else {
        String::new()
    };
    Ok(format!(
        "Removed {name} from {}. The repository itself is not touched.{still}",
        file.display()
    ))
}

/// Writing the list back would drop the entries that could not be read.
fn refuse_skipped(skipped: &[String]) -> Result<()> {
    if skipped.is_empty() {
        return Ok(());
    }
    bail!(
        "{}; fix it by hand first, so that writing the list loses nothing",
        printable(&skipped.join("; "))
    )
}

#[cfg(test)]
pub(super) mod tests {
    use std::fs;

    use super::*;

    /// A home of its own with repositories in `code/`; git reads no
    /// configuration of the person.
    pub(crate) fn repository(home: &Path, name: &str) -> PathBuf {
        let path = home.join("code").join(name);
        fs::create_dir_all(path.join("src")).unwrap();
        let init = std::process::Command::new("git")
            .args(["init", "--quiet", "--initial-branch=main"])
            .current_dir(&path)
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .unwrap();
        assert!(init.success());
        path
    }

    #[test]
    fn repositories_are_added_once_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let config_file = home.join("config/config.lua");
        let web = repository(&home, "web");
        let load = || Config::load(&config_file, &home).unwrap();

        // From a directory inside it: the main checkout is what is listed.
        let said = add_at(&config_file, &home, &web, Path::new("src"), "volee-dev").unwrap();
        assert!(said.contains("Added web"), "{said}");
        assert!(said.contains("`volee-dev agents status`"), "{said}");
        assert_eq!(load().repos["web"].path, web);
        assert!(!config_file.exists(), "config.lua is not created");

        let again = add_at(
            &config_file,
            &home,
            &home,
            Path::new("~/code/web"),
            "volee-dev",
        )
        .unwrap();
        assert!(
            again.contains("already listed as web (repos.json)"),
            "{again}"
        );

        // Another directory of the same name gets a name of its own.
        let other = repository(&home.join("old"), "web");
        add_at(&config_file, &home, &home, &other, "volee-dev").unwrap();
        assert_eq!(load().repos["web-2"].path, other);

        remove_at(&config_file, &home, "web", "volee-dev").unwrap();
        assert_eq!(load().repos.keys().collect::<Vec<_>>(), ["web-2"]);
        assert!(web.join(".git").is_dir());
        let unknown = remove_at(&config_file, &home, "web", "volee-dev").unwrap_err();
        assert!(unknown.to_string().contains("`volee-dev repos ls`"));
    }

    #[test]
    fn a_check_is_declared_said_and_taken_back_and_the_list_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let config_file = home.join(".config/volee").join(CONFIG_FILE);
        let api = repository(&home, "api");
        add_at(&config_file, &home, &home, &api, "volee").unwrap();
        let check = |command, none| check_at(&config_file, &home, "api", command, none);
        assert!(check(None, false).unwrap().contains("declares no check"));
        let said = check(Some(" cargo test --workspace "), false).unwrap();
        assert!(said.contains("`cargo test --workspace`"), "{said}");
        assert!(said.contains("never runs it"), "{said}");
        let config = Config::load(&config_file, &home).unwrap();
        let declared = config.check_of(&config.repos["api"].path).unwrap();
        assert_eq!(declared.0, "api");
        assert_eq!(declared.1.as_deref(), Some("cargo test --workspace"));
        // Another repository added: the check is still there.
        let web = repository(&home, "web");
        add_at(&config_file, &home, &home, &web, "volee").unwrap();
        assert!(check(None, false).unwrap().contains("cargo test"));
        assert!(check(Some("a\nb"), false).is_err());
        assert!(check_at(&config_file, &home, "none", Some("x"), false).is_err());
        assert!(check(None, true).unwrap().contains("no check declared"));
        assert!(check(None, false).unwrap().contains("declares no check"));
    }

    #[test]
    fn config_lua_is_never_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let config_file = home.join("config.lua");
        repository(&home, "api");
        let text = "return { repos = { billing = { path = '~/code/api' } } }";
        fs::write(&config_file, text).unwrap();
        let said = add_at(&config_file, &home, &home, Path::new("code/api"), "volee").unwrap();
        assert!(
            said.contains("already listed as billing (config.lua)"),
            "{said}"
        );
        let refused = remove_at(&config_file, &home, "billing", "volee").unwrap_err();
        assert!(refused.to_string().contains("remove it there"), "{refused}");
        assert_eq!(fs::read_to_string(&config_file).unwrap(), text);
        assert!(!repos_file(&config_file).exists());
    }

    #[test]
    fn what_cannot_be_read_or_is_no_repository_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let config_file = home.join("config.lua");
        let plain = home.join("notes");
        fs::create_dir(&plain).unwrap();
        for given in ["notes", "missing"] {
            assert!(add_at(&config_file, &home, &home, Path::new(given), "volee").is_err());
        }
        repository(&home, "api");
        for broken in ["{ nope", r#"{ "repos": { "a b": { "path": "/x" } } }"#] {
            fs::write(repos_file(&config_file), broken).unwrap();
            assert!(add_at(&config_file, &home, &home, Path::new("code/api"), "volee").is_err());
            assert_eq!(
                fs::read_to_string(repos_file(&config_file)).unwrap(),
                broken
            );
        }
    }
}

#[cfg(test)]
mod symlink_tests {
    use super::*;

    #[test]
    fn a_link_to_a_repository_is_one() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("elsewhere/alpha");
        std::fs::create_dir_all(&real).unwrap();
        assert!(
            std::process::Command::new("git")
                .arg("init")
                .arg("-q")
                .arg(&real)
                .status()
                .unwrap()
                .success()
        );
        std::fs::create_dir_all(dir.path().join("projects")).unwrap();
        std::os::unix::fs::symlink(&real, dir.path().join("projects/alpha")).unwrap();
        let found = main_checkout(dir.path(), Path::new("projects/alpha"), dir.path());
        // What was typed stays: the link, not the folder behind it.
        assert_eq!(found.unwrap(), dir.path().join("projects/alpha"));
        std::fs::create_dir_all(real.join("src")).unwrap();
        let inside = main_checkout(dir.path(), Path::new("projects/alpha/src"), dir.path());
        assert_eq!(inside.unwrap(), dir.path().join("projects/alpha"));
    }
}
