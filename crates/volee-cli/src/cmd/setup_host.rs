//! What the setup screens of the interface read and write, through the same
//! code as `setup --detect`, `agents` and `repos`.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use volee_config::starting_config;
use volee_harness::SystemRunner;
use volee_proto::paths::Paths;
use volee_setup::{Detection, Input, Progress};
use volee_tui::SetupHost;
use volee_tui::launch::SETUP_NAME;
use volee_tui::AgentLink;
use volee_tui::launch::Repo;
use volee_tui::theme::settings;

use super::repos::{add_at, home, main_checkout, remove_at};
use super::launch;

/// The mark, in volee's state directory, that the setup was shown.
const SEEN: &str = "setup-seen";

/// This machine and this volee.
#[derive(Debug)]
pub(crate) struct Host {
    paths: Paths,
    command: String,
}

impl Host {
    pub(crate) fn new(paths: Paths, command: String) -> Self {
        Self { paths, command }
    }

    fn input(&self) -> Input {
        Input {
            env: volee_mux::process_env(),
            cwd: Self::here(),
            config_file: self.paths.config_file(),
            command: self.command.clone(),
            state_dir: Some(self.paths.state_dir.clone()),
        }
    }

    fn here() -> PathBuf {
        std::env::current_dir().unwrap_or_default()
    }
}

/// An error and its causes on one line.
fn said(error: &anyhow::Error) -> String {
    format!("{error:#}")
}

impl SetupHost for Host {
    fn first_run(&self) -> bool {
        !self.paths.config_file().exists() && !self.paths.state_dir.join(SEEN).exists()
    }

    fn mark_seen(&self) {
        // A mark that cannot be written only shows the setup once more.
        if let Err(error) = std::fs::create_dir_all(&self.paths.state_dir)
            .and_then(|()| std::fs::write(self.paths.state_dir.join(SEEN), ""))
        {
            tracing::warn!(%error, "cannot remember that the setup was shown");
        }
    }

    fn detect(&self) -> Detection {
        volee_setup::detect(&self.input(), &SystemRunner)
    }

    fn follow(&self) -> Progress {
        volee_setup::follow(&self.input(), SETUP_NAME, &SystemRunner)
    }

    fn home(&self) -> PathBuf {
        home()
    }

    fn open_claude(&self) -> Result<Vec<String>, String> {
        super::setup::open_in_tab().map_err(|e| said(&e))
    }

    fn command(&self) -> &str {
        &self.command
    }

    fn agents_status(&self) -> Result<Vec<AgentLink>, String> {
        // Wired to `volee agents status` once that command lands.
        Err("volee agents is not in this build yet".to_owned())
    }

    fn agents_setup(&self) -> Result<String, String> {
        Err("volee agents is not in this build yet".to_owned())
    }

    fn write_config(&self, auto_review: bool) -> Result<PathBuf, String> {
        let file = self.paths.config_file();
        // Only what the person chose: the projects are in `repos.json`.
        let text = starting_config(&[], &home(), auto_review, &self.command);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        // Never over a file that is there, even one written since the screen
        // was drawn.
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .and_then(|mut opened| opened.write_all(text.as_bytes()))
            .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        Ok(file)
    }

    fn write_theme(&self, chosen: &settings::Settings) -> Result<(), String> {
        let file = super::theme::file(&self.paths);
        settings::save(&file, chosen)
            .map_err(|error| format!("cannot write {}: {error}", file.display()))
    }

    fn add_repository(&self, path: &Path) -> Result<String, String> {
        add_at(
            &self.paths.config_file(),
            &home(),
            &Self::here(),
            path,
            &self.command,
        )
        .map_err(|e| said(&e))
    }

    fn forget_repository(&self, name: &str) -> Result<String, String> {
        remove_at(&self.paths.config_file(), &home(), name, &self.command).map_err(|e| said(&e))
    }

    fn repositories(&self) -> Vec<Repo> {
        launch::repositories(&self.paths, &home())
    }

    fn main_checkout(&self, path: &Path) -> Result<PathBuf, String> {
        main_checkout(&Self::here(), path, &home()).map_err(|e| said(&e))
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    fn host(root: &Path) -> Host {
        let paths = Paths {
            config_dir: root.join("config"),
            state_dir: root.join("state"),
            socket: root.join("volee.sock"),
        };
        Host::new(paths, "volee".to_owned())
    }

    #[test]
    fn the_setup_opens_once_and_never_writes_over_a_config() {
        let dir = tempfile::tempdir().unwrap();
        let host = host(dir.path());
        assert!(host.first_run());
        host.mark_seen();
        assert!(!host.first_run());
        let file = host.write_config(false).unwrap();
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(written.contains("auto = false"), "{written}");
        assert!(!written.contains("repos"), "{written}");
        assert!(host.write_config(true).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
    }

    #[test]
    fn a_project_goes_in_repos_json_and_the_config_keeps_none() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("api");
        std::fs::create_dir(&project).unwrap();
        let git = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&project)
            .status()
            .unwrap();
        assert!(git.success());
        let host = host(dir.path());
        host.write_config(false).unwrap();
        host.add_repository(&project).unwrap();
        let repos = std::fs::read_to_string(dir.path().join("config/repos.json")).unwrap();
        assert!(repos.contains("api"), "{repos}");
        let config = std::fs::read_to_string(dir.path().join("config/config.lua")).unwrap();
        assert!(!config.contains("path ="), "{config}");
    }
}
