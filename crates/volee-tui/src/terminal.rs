//! The terminal volee gives a session that has none (ADR 0024): one of its
//! own, held only while the view is open.
//!
//! What is started from the interface opens there, also when volee runs in a
//! multiplexer (ADR 0037): `p` then takes it to a tab.

use std::path::Path;

use volee_live::Program;

use crate::launch::about_a_session;

/// A session to open in volee's own terminal, and what to call it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attach {
    /// What runs on the terminal.
    pub program: Program,
    /// The agent's name, for the view's header.
    pub name: String,
    /// The agent's session id, when volee knows it.
    pub session: Option<String>,
}

/// Opens a session of Claude Code's background: `claude attach` is a client
/// of a session that lives in Claude Code, so closing the view ends the
/// client and leaves the session running.
///
/// Another AI plugs in the same way: its harness gives the command that
/// reopens one of its sessions (`opencode --session <id>`), and the backend
/// stays this one.
pub fn attach_background(
    claude: &str,
    id: &str,
    cwd: &Path,
    name: &str,
    session: Option<String>,
) -> Attach {
    Attach {
        program: Program {
            argv: vec![claude.to_owned(), "attach".to_owned(), id.to_owned()],
            cwd: cwd.to_owned(),
            env: Vec::new(),
            // What belongs to the session volee itself runs in is not this one's.
            unset: client_session_variables(),
            at_once: false,
            // Told when it opens.
            colours: volee_live::Colours::default(),
        },
        name: name.to_owned(),
        session,
    }
}

/// `claude` in `folder`, in a terminal of volee's own that ends with it: it asks there
/// what it has to ask, then `/exit` ends it, before it says anything to a model.
#[must_use]
pub fn claude_there(claude: &str, folder: &Path) -> Attach {
    let mut attach = attach_background(claude, "", folder, "Claude Code", None);
    attach.program.argv = vec![claude.to_owned(), "/exit".to_owned()];
    attach
}

/// The variables of the process that are about a Claude Code session of its
/// own (volee started from inside one).
pub(crate) fn client_session_variables() -> Vec<String> {
    std::env::vars()
        .map(|(name, _)| name)
        .filter(|name| about_a_session(name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_session_is_attached_to_not_started() {
        let attach = attach_background(
            "/bin/claude",
            "1a2b3c4d",
            Path::new("/code/api"),
            "api",
            Some("1a2b3c4d-0000".to_owned()),
        );
        assert_eq!(attach.program.argv, ["/bin/claude", "attach", "1a2b3c4d"]);
        assert_eq!(attach.program.cwd, Path::new("/code/api"));
        assert_eq!(attach.name, "api");
    }
}
