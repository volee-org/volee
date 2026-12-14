//! "Open this agent's terminal", for the web interface: the multiplexer
//! adapters of `volee-mux`, with the sentences the page shows.
//!
//! The terminal interface runs the adapters itself; this goes with the web
//! page (ADR 0036).

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use volee_mux::{Multiplexer, Pane, Run, Shown, Whereabouts, rex::Rex};

/// Where an agent runs, as far as the daemon knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    /// The agent's process id, when Claude Code lists one.
    pub(crate) pid: Option<u32>,
    /// Its working directory.
    pub(crate) cwd: PathBuf,
}

/// A way to bring an agent's terminal to the person.
pub(crate) trait Terminal: Send + Sync + Debug {
    /// A short name, sent to the interface.
    fn name(&self) -> &'static str;
    /// Whether the adapter can work now (the program is there and running).
    fn available(&self) -> bool;
    /// Focuses the terminal of `target`. Blocking: call it off the async
    /// threads. The answer is a sentence for the person.
    fn open(&self, target: &Target) -> Result<String, String>;
    /// Runs `argv` (no shell) in `cwd` in a new floating pane next to the
    /// agent's terminal: how a terminal editor opens. Blocking. The default
    /// is for adapters that cannot.
    fn open_command(
        &self,
        _target: &Target,
        _cwd: &Path,
        _argv: &[String],
    ) -> Result<String, String> {
        Err(format!("{} cannot open a command in a pane", self.name()))
    }
}

fn locate(rex: &Rex, target: &Target) -> Result<Pane, String> {
    let whereabouts = Whereabouts {
        pid: target.pid,
        cwd: target.cwd.clone(),
        ..Whereabouts::default()
    };
    match rex.locate(&whereabouts) {
        Ok(Some(found)) => Ok(found.pane),
        Ok(None) => Err("this agent does not run in a Rex terminal".to_owned()),
        Err(error) => Err(error.to_string()),
    }
}

impl Terminal for Rex {
    fn name(&self) -> &'static str {
        Multiplexer::name(self)
    }

    fn available(&self) -> bool {
        Multiplexer::available(self)
    }

    fn open(&self, target: &Target) -> Result<String, String> {
        let pane = locate(self, target)?;
        match self.show(&pane).map_err(|error| error.to_string())? {
            Shown::OnScreen => Ok(format!(
                "Showing it in Rex (session {})",
                pane.session_label
            )),
            Shown::PaneOnly(why) => Ok(format!(
                "Focused its pane; open the Rex session \"{}\" to see it ({why})",
                pane.session_label
            )),
            Shown::AttachWith(command) => Ok(format!("Attach to it with: {command}")),
        }
    }

    fn open_command(&self, target: &Target, cwd: &Path, argv: &[String]) -> Result<String, String> {
        let pane = locate(self, target)?;
        self.float(&pane, cwd, argv, Run::Now)
            .map_err(|error| error.to_string())?;
        Ok(format!(
            "Opened {} in a floating pane of the Rex session \"{}\"",
            argv.first().map_or("", String::as_str),
            pane.session_label
        ))
    }
}
