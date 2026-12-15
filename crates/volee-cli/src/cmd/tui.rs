//! `volee` with no subcommand: the terminal interface.

use std::io::IsTerminal;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};

use crate::connect::{connect_or_start, paths};

pub(crate) fn run() -> ExitCode {
    crate::report(open(false))
}

/// The interface with the setup open: `volee setup` without AI.
pub(crate) fn setup() -> Result<()> {
    open(true)
}

/// `volee demo`: no daemon is started, nothing is read.
pub(crate) fn demo() -> ExitCode {
    crate::report(needs_a_terminal().and_then(|()| {
        let paths = paths()?;
        let (settings, theme) = (super::theme::file(&paths), super::theme::configured(&paths));
        Ok(volee_tui::demo(&super::name(), settings, theme)?)
    }))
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

fn open(setup: bool) -> Result<()> {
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
    volee_tui::run(&volee_tui::Options {
        socket: paths.socket.clone(),
        launching: super::launch::setup(&paths)?,
        settings: super::theme::file(&paths),
        theme: super::theme::configured(&paths),
        host: Some(std::sync::Arc::new(super::setup_host::Host::new(
            paths,
            command.clone(),
        ))),
        command,
        setup,
    })?;
    Ok(())
}
