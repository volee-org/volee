//! How a terminal is opened (ADR 0036), in one place.
//!
//! A session volee starts, or one that lives in Claude Code's background,
//! needs a terminal to be seen and typed in. There are two ways to give it
//! one: a tab of the multiplexer volee runs in, or a terminal inside volee
//! itself, held only while the view is open. [`Way`] is where the choice is
//! made, so that a setting can be plugged in later.

use std::path::Path;

use volee_live::Program;

use crate::launch::{Where, about_a_session};

/// How to open a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// A new tab of the multiplexer volee runs in.
    Tab(&'static str),
    /// Inside volee: a terminal of its own, while the view is open.
    InVolee,
}

impl Way {
    /// How a session volee starts gets its terminal: a tab where a
    /// multiplexer runs volee, volee's own terminal everywhere else.
    ///
    /// A future setting ("open terminals in volee" or "in a tab") answers here.
    pub fn for_new(inside: Option<&'static str>) -> Self {
        inside.map_or(Self::InVolee, Self::Tab)
    }

    /// Where the launch puts the session: a tab, or Claude Code's background
    /// (which volee then opens in its own terminal).
    pub fn place(self) -> Where {
        match self {
            Self::Tab(name) => Where::Tab(name),
            Self::InVolee => Where::Background,
        }
    }
}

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
        },
        name: name.to_owned(),
        session,
    }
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
    fn a_multiplexer_gives_a_tab_and_nothing_gives_volee_s_own_terminal() {
        assert_eq!(Way::for_new(Some("tmux")), Way::Tab("tmux"));
        assert_eq!(Way::for_new(None), Way::InVolee);
        assert_eq!(Way::for_new(Some("rex")).place(), Where::Tab("rex"));
        assert_eq!(Way::InVolee.place(), Where::Background);
    }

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
