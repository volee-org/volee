//! What an adapter opened itself. "Close only what you opened": nothing else
//! is ever closed, and not even that once its id names another program.

use std::sync::{Mutex, PoisonError};

use crate::{MuxError, Pane};

#[derive(Debug, Default)]
pub(crate) struct Owned(Mutex<Vec<(Pane, Option<u32>)>>);

impl Owned {
    /// Remembers a pane this adapter opened, and the process that was in it.
    pub(crate) fn add(&self, pane: &Pane, shell: Option<u32>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((pane.clone(), shell));
    }

    /// Allows closing `pane`, whose process is now `shell`.
    pub(crate) fn check(&self, pane: &Pane, shell: Option<u32>) -> Result<(), MuxError> {
        let owned = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((_, then)) = owned
            .iter()
            .find(|(p, _)| p.id == pane.id && p.server == pane.server)
        else {
            return Err(MuxError::Program(
                "volee did not open this pane: it stays".to_owned(),
            ));
        };
        if then.is_some() && *then != shell {
            return Err(MuxError::Program(
                "this pane now holds another program: it stays".to_owned(),
            ));
        }
        Ok(())
    }
}
