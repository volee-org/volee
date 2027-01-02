//! What the setup screens of the interface read and write, through the same
//! code as `setup --detect`, `agents` and `repos`.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use volee_config::starting_config;
use volee_harness::SystemRunner;
use volee_proto::paths::Paths;
use volee_setup::{Detection, Input, Progress, agents};
use volee_tui::SetupHost;
use volee_tui::launch::Repo;
use volee_tui::launch::SETUP_NAME;
use volee_tui::theme::settings;
use volee_tui::{AgentLink, Launched};

use super::agent_hooks;
use super::launch;
use super::repos::{add_at, home, main_checkout, remove_at};

/// The mark, in volee's state directory, that the setup was shown.
const SEEN: &str = "setup-seen";

/// The mark, in volee's state directory, that the person said no to updating
/// the connection to Claude Code. `volee agents status` still says it is
/// outdated.
const UPDATE_DECLINED: &str = "connection-update-declined";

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

    /// The home and the hook entries volee writes in an AI's own settings.
    fn wiring(&self) -> Result<(agents::Env, agents::Wiring), String> {
        let wiring = agent_hooks::wiring(&self.paths).map_err(|e| said(&e))?;
        Ok((agent_hooks::env(), wiring))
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

    fn open_claude(&self) -> Result<Launched, String> {
        super::setup::start().map_err(|e| said(&e))
    }

    fn ask_there(&self) -> Result<volee_tui::Attach, String> {
        super::setup::ask_there().map_err(|e| said(&e))
    }

    fn command(&self) -> &str {
        &self.command
    }

    fn agents_status(&self) -> Result<Vec<AgentLink>, String> {
        let (env, wiring) = self.wiring()?;
        Ok(agents::status(&env, &agents::Scope::Account, &wiring, None)
            .into_iter()
            .filter(|report| report.agent.supported() && report.found)
            .map(|report| AgentLink {
                id: report.agent.name().to_owned(),
                name: "Claude Code".to_owned(),
                connected: report.hooks == agents::Hooks::Current,
                file: report.file.clone(),
            })
            .collect())
    }

    fn connection_outdated(&self) -> Option<PathBuf> {
        if self.paths.state_dir.join(UPDATE_DECLINED).exists() {
            return None;
        }
        let (env, wiring) = self.wiring().ok()?;
        agents::status(&env, &agents::Scope::Account, &wiring, None)
            .into_iter()
            .find(|report| {
                report.agent.supported() && report.found && report.hooks == agents::Hooks::Outdated
            })
            .and_then(|report| report.file)
    }

    fn keep_connection(&self) {
        // A mark that cannot be written only asks again at the next start.
        if let Err(error) = std::fs::create_dir_all(&self.paths.state_dir)
            .and_then(|()| std::fs::write(self.paths.state_dir.join(UPDATE_DECLINED), ""))
        {
            tracing::warn!(%error, "cannot remember that the update was declined");
        }
    }

    fn agents_setup(&self) -> Result<String, String> {
        let (env, wiring) = self.wiring()?;
        let done = agents::setup(&env, &agents::Scope::Account, &wiring, None, false);
        agent_hooks::note_created(&self.paths, &done, false).map_err(|e| said(&e))?;
        let mut said = Vec::new();
        for outcome in done {
            match outcome.change {
                agents::Change::Wrote(count) => {
                    said.push(format!(
                        "Connected {} ({count} hook entries written)",
                        outcome.agent.name()
                    ));
                }
                agents::Change::Nothing => {
                    said.push(format!("{} was connected already", outcome.agent.name()));
                }
                agents::Change::Skipped(why) => {
                    return Err(format!("{}: {why}", outcome.agent.name()));
                }
                agents::Change::Unsupported
                | agents::Change::NotFound
                | agents::Change::Removed(_) => {}
            }
        }
        Ok(said.join("\n"))
    }

    fn write_config(&self) -> Result<PathBuf, String> {
        let file = self.paths.config_file();
        // The projects are in `repos.json`, and what is chosen in volee in its
        // own files: a line written here would be one the person never wrote.
        let text = starting_config(&[], &home(), true, &self.command);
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

    fn write_review(&self, on: bool) -> Result<(), String> {
        use volee_proto::settings::{SetParams, SettingsSet};
        let done = volee_proto::blocking::call::<SettingsSet>(
            &self.paths.socket,
            SetParams {
                key: "review.auto".to_owned(),
                value: Some(on.into()),
            },
            std::time::Duration::from_secs(10),
        )
        .map_err(|e| format!("the daemon did not answer: {e}"))?;
        if done.ok { Ok(()) } else { Err(done.message) }
    }

    fn write_language(&self, name: Option<&str>) -> Result<(), String> {
        use volee_proto::language::{KEY, LanguageSkip};
        use volee_proto::settings::{SetParams, SettingsSet};
        let wait = std::time::Duration::from_secs(10);
        let done = match name {
            Some(name) => volee_proto::blocking::call::<SettingsSet>(
                &self.paths.socket,
                SetParams {
                    key: KEY.to_owned(),
                    value: Some(name.into()),
                },
                wait,
            ),
            None => volee_proto::blocking::call::<LanguageSkip>(
                &self.paths.socket,
                volee_proto::methods::Empty {},
                wait,
            ),
        }
        .map_err(|e| format!("the daemon did not answer: {e}"))?;
        if done.ok { Ok(()) } else { Err(done.message) }
    }

    fn write_practice(&self, position: volee_core::practice::Position) -> Result<(), String> {
        use volee_proto::practice::{PracticeSet, Scope, SetParams};
        let done = volee_proto::blocking::call::<PracticeSet>(
            &self.paths.socket,
            SetParams {
                guided: true,
                scope: Scope::All,
                practice: None,
                position: Some(position),
            },
            std::time::Duration::from_secs(10),
        )
        .map_err(|e| format!("the daemon did not answer: {e}"))?;
        if done.ok { Ok(()) } else { Err(done.message) }
    }

    fn write_theme(&self, chosen: &settings::Settings) -> Result<(), String> {
        let file = super::theme::file(&self.paths);
        let written = volee_config::Config::load(&self.paths.config_file(), &home()).ok();
        let written = written.map(|config| config.written);
        let held = |spec: &_| volee_config::chosen::holds(written.as_ref(), spec);
        settings::save(&file, chosen, held)
            .map_err(|error| format!("cannot write {}: {error}", file.display()))
    }

    fn write_lazygit(&self) -> Result<(), String> {
        let file = super::theme::file(&self.paths);
        settings::save_diff(&file, "lazygit")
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

    fn ignore_project(&self, path: &Path, reason: &str) -> Result<String, String> {
        let done = volee_proto::blocking::call::<volee_proto::act::ProjectsIgnore>(
            &self.paths.socket,
            volee_proto::act::IgnoreProject {
                path: path.to_path_buf(),
                reason: Some(reason.to_owned()).filter(|reason| !reason.is_empty()),
            },
            std::time::Duration::from_secs(5),
        )
        .map_err(|e| format!("the daemon did not answer: {e}"))?;
        if done.ok {
            Ok(done.message)
        } else {
            Err(done.message)
        }
    }

    fn forget_repository(&self, name: &str) -> Result<String, String> {
        remove_at(&self.paths.config_file(), &home(), name, &self.command).map_err(|e| said(&e))
    }

    fn repositories(&self) -> Vec<Repo> {
        launch::repositories(&self.paths, &home())
    }

    fn write_roles(&self, roles: &[volee_tui::RoleChoice]) -> Result<String, String> {
        use volee_proto::roles::{LinkParams, Role as Wire, RoleSource, RolesLink};
        use volee_setup::roles::{Role, Source};
        let mut said = Vec::new();
        for choice in roles {
            let role = match choice.role {
                Role::Lead => Wire::Lead,
                Role::Coordinator => Wire::Coordinator {
                    mission: choice.under.clone().ok_or_else(|| {
                        format!("{}: a coordinator needs a mission", choice.session)
                    })?,
                    objective: None,
                    lead: None,
                },
                Role::Worker => Wire::Worker {
                    mission: choice.under.clone(),
                    lead: None,
                },
                Role::Alone => Wire::Alone,
            };
            let source = match (choice.source, choice.changed) {
                (Source::Registry, _) => RoleSource::Registry,
                // Kept as the person made it: never written again from here.
                (Source::Linked, _) => continue,
                (Source::Ai, false) => RoleSource::Proposed,
                (Source::Ai, true) => RoleSource::Linked,
            };
            let done = volee_proto::blocking::call::<RolesLink>(
                &self.paths.socket,
                LinkParams {
                    session: choice.id.clone().unwrap_or_else(|| choice.session.clone()),
                    role,
                    source,
                    by: None,
                },
                std::time::Duration::from_secs(5),
            )
            .map_err(|e| format!("{}: {e}", choice.session))?;
            said.push(format!(
                "{} is now {}",
                done.name.as_deref().unwrap_or(&done.session_id),
                done.said
            ));
        }
        Ok(said.join("\n"))
    }

    fn start_lead(&self, name: &str, dir: &Path, model: Option<&str>) -> Result<Launched, String> {
        launch::start_lead(name, dir, model).map_err(|e| said(&e))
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
    fn a_no_to_the_update_is_remembered_and_nothing_is_read_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let host = host(dir.path());
        assert!(!dir.path().join("state").join(UPDATE_DECLINED).exists());
        host.keep_connection();
        assert!(dir.path().join("state").join(UPDATE_DECLINED).exists());
        // Said no: asked no more, whatever the settings of Claude Code hold.
        assert_eq!(host.connection_outdated(), None);
    }

    #[test]
    fn the_setup_opens_once_and_never_writes_over_a_config() {
        let dir = tempfile::tempdir().unwrap();
        let host = host(dir.path());
        assert!(host.first_run());
        host.mark_seen();
        assert!(!host.first_run());
        let file = host.write_config().unwrap();
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(!written.contains("review"), "{written}");
        assert!(!written.contains("repos = {"), "{written}");
        assert!(host.write_config().is_err());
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
        host.write_config().unwrap();
        host.add_repository(&project).unwrap();
        let repos = std::fs::read_to_string(dir.path().join("config/repos.json")).unwrap();
        assert!(repos.contains("api"), "{repos}");
        let config = std::fs::read_to_string(dir.path().join("config/config.lua")).unwrap();
        assert!(!config.contains("path ="), "{config}");
    }
}
