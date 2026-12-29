//! `volee` with no subcommand: the terminal interface.

use std::io::IsTerminal;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};

use crate::connect::{connect_or_start, paths};

pub(crate) fn run() -> ExitCode {
    crate::report(open(false, false))
}

/// The interface with the setup open: `volee setup` without AI.
pub(crate) fn setup() -> Result<()> {
    open(true, false)
}

/// The interface after `volee setup` wrote the list: on the main screen, with
/// the setup's last screen over it, first start or not.
pub(crate) fn after_setup() -> Result<()> {
    open(false, true)
}

/// `volee demo`: no daemon is started, nothing is read.
pub(crate) fn demo() -> ExitCode {
    crate::report(needs_a_terminal().and_then(|()| {
        let paths = paths()?;
        let (settings, theme) = (super::theme::file(&paths), super::theme::configured(&paths));
        let config = volee_config::Config::load(&paths.config_file(), &super::repos::home())
            .unwrap_or_default();
        let after = wait(&config, &paths);
        let mouse = config.mouse;
        closed(volee_tui::demo(
            &super::name(),
            settings,
            theme,
            mouse,
            after,
        ))
    }))
}

/// Says what the person did and nobody confirmed, now that the terminal is
/// theirs again.
fn closed(closed: volee_tui::Closed) -> Result<()> {
    if let Some(words) = closed.words(&super::name()) {
        // It quotes names that agents wrote.
        eprintln!("{}", crate::text::printable(&words));
    }
    Ok(closed.result?)
}

fn needs_a_terminal() -> Result<()> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        bail!(
            "the interface needs a terminal; see `{} --help` for the commands",
            super::name()
        );
    }
    Ok(())
}

/// The wait of the birds in `config.lua`, unless one was chosen over it (ADR 0066).
fn wait(
    config: &volee_config::Config,
    paths: &volee_proto::paths::Paths,
) -> Option<volee_config::BirdsAfter> {
    let over = volee_tui::theme::settings::is_over(&super::theme::file(paths), "birds_after");
    config.birds_after.filter(|_| !over)
}

fn open(setup: bool, finish: bool) -> Result<()> {
    needs_a_terminal()?;
    let paths = paths()?;
    // Starts the daemon when none runs and checks that it speaks this
    // version's protocol, with the same words as every other command.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")?;
    drop(runtime.block_on(connect_or_start())?);
    drop(runtime);
    let command = super::name();
    let config =
        volee_config::Config::load(&paths.config_file(), &super::repos::home()).unwrap_or_default();
    closed(volee_tui::run(&volee_tui::Options {
        socket: paths.socket.clone(),
        launching: super::launch::setup(&paths)?,
        settings: super::theme::file(&paths),
        theme: super::theme::configured(&paths),
        sound_file: paths.config_dir.join(volee_sound::FILE),
        view_file: paths.state_dir.join(volee_tui::kept::FILE),
        birds_after: wait(&config, &paths),
        sound: volee_sound::under(&config.sound, &paths.config_dir.join(volee_sound::FILE)),
        mouse: config.mouse,
        host: Some(std::sync::Arc::new(super::setup_host::Host::new(
            paths,
            command.clone(),
        ))),
        command,
        setup,
        finish,
    }))
}
