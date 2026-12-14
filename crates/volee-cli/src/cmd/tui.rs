//! `volee` with no subcommand: the terminal interface.

use std::io::IsTerminal;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};

use crate::connect::{connect_or_start, paths};

pub(crate) fn run() -> ExitCode {
    crate::report(open())
}

fn open() -> Result<()> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        bail!("the interface needs a terminal; see `volee --help` for the commands");
    }
    let paths = paths()?;
    // Starts the daemon when none runs and checks that it speaks this
    // version's protocol, with the same words as every other command.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")?;
    drop(runtime.block_on(connect_or_start())?);
    drop(runtime);
    // The `volee2` wrapper says its own name, so that the commands the
    // interface suggests are the right ones.
    let command = std::env::var("VOLEE_COMMAND").unwrap_or_else(|_| "volee".to_owned());
    volee_tui::run(&volee_tui::Options {
        socket: paths.socket.clone(),
        command,
        launching: super::launch::setup(&paths)?,
    })?;
    Ok(())
}
