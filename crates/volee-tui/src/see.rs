//! `see`: go to an agent's terminal, or say where it is.
//!
//! The client does this, with its own environment: it knows which
//! multiplexer it sits in and can move the person's view. Nothing is typed
//! into the agent and no screen is read: that is the live view, in `live`.

use std::process::Command;
use std::time::Duration;

use volee_mux::{How, Multiplexer, Pane, Run, Shown, Vars, Whereabouts};
use volee_proto::ui::PaneInfo;

use crate::app::Report;

/// Shows the pane of the agent called `name`, or says where it is. `env` is
/// the client's own and `terminal` names the terminal device of a process.
pub fn see(
    name: &str,
    session: &str,
    info: &PaneInfo,
    adapters: &[Box<dyn Multiplexer>],
    env: &Vars,
    terminal: &dyn Fn(u32) -> Option<String>,
) -> Report {
    let whereabouts = Whereabouts {
        pid: info.pid,
        parent_pid: info.parent_pid,
        cwd: info.cwd.clone(),
        env: info.env.clone(),
    };
    let title = format!("see {name}");
    let (found, failures) = volee_mux::locate(adapters, &whereabouts);
    if let Some((adapter, found)) = found {
        let multiplexer = match adapter.name() {
            "rex" => "Rex",
            other => other,
        };
        let session = &found.pane.session_label;
        let guessed = if found.how == How::Directory {
            "  (a guess: the only pane in its directory)"
        } else {
            ""
        };
        let lines = match adapter.show(&found.pane) {
            Ok(Shown::OnScreen) => vec![
                format!("✓ {name} is on screen"),
                format!("{multiplexer} · session {session} › its pane{guessed}"),
            ],
            Ok(Shown::PaneOnly(why)) if adapter.name() != "rex" => vec![
                format!("Pane focused in {multiplexer}{guessed}."),
                format!("({why})"),
            ],
            Ok(Shown::PaneOnly(why)) => vec![
                format!("Pane focused, but {multiplexer} did not switch sessions{guessed}."),
                format!("({why})"),
                format!("Open the session \"{session}\" to see it."),
            ],
            Ok(Shown::AttachWith(command)) => {
                // In another multiplexer that can float: attached beside.
                match beside(adapters, env, adapter, &found.pane) {
                    Some(here) => vec![
                        format!("{name} is in {multiplexer}, which no terminal was showing."),
                        format!("Opened here, in a floating {here} pane."),
                    ],
                    None => vec![format!(
                        "No {multiplexer} client shows {name}'s session: attach with {command}"
                    )],
                }
            }
            Err(error) => vec![
                format!("volee found its pane in the {multiplexer} session \"{session}\""),
                format!("but could not show it: {error}"),
            ],
        };
        return Report { title, lines };
    }
    let mut lines = whereabouts_in_words(session, info, terminal);
    lines.extend(failures.into_iter().map(|why| format!("({why})")));
    Report { title, lines }
}

/// Runs the command that attaches to `pane`'s session in a floating pane of
/// the multiplexer volee runs in, when that is another one.
fn beside(
    adapters: &[Box<dyn Multiplexer>],
    env: &Vars,
    owner: &dyn Multiplexer,
    pane: &Pane,
) -> Option<&'static str> {
    let here = volee_mux::current(adapters, env)?;
    if here.name() == owner.name() {
        return None;
    }
    let argv = owner.attach_argv(pane)?;
    let cwd = std::env::current_dir().ok()?;
    let own = Whereabouts {
        pid: Some(std::process::id()),
        parent_pid: None,
        cwd: cwd.clone(),
        env: env.clone(),
    };
    let found = here.locate(&own).ok()??;
    if found.how == How::Directory {
        return None;
    }
    here.float(&found.pane, &cwd, &argv, Run::Now).ok()?;
    Some(if here.name() == "rex" {
        "Rex"
    } else {
        here.name()
    })
}

/// How a session opened by hand in a terminal comes into volee.
pub(crate) const MOVE_TO_BACKGROUND: [&str; 2] = [
    "To open it in volee: press ← at its empty prompt, in its terminal.",
    "Claude Code moves it to the background, and ↵ here opens it in volee.",
];

/// Where an agent is when no adapter can show it.
fn whereabouts_in_words(
    session: &str,
    info: &PaneInfo,
    terminal: &dyn Fn(u32) -> Option<String>,
) -> Vec<String> {
    let variable = |name: &str| info.env.get(name).map(String::as_str);
    let directory = format!("directory  {}", info.cwd.display());
    if let Some(pane) = variable("TMUX_PANE") {
        // `TMUX` is `<socket>,<server pid>,<session index>`.
        let socket = variable("TMUX")
            .and_then(|tmux| tmux.split(',').next())
            .unwrap_or_default();
        return vec![
            format!("It runs in tmux, pane {pane}. volee did not find that pane."),
            "To go there:".to_owned(),
            format!(
                "  tmux -S {socket} attach \\; select-window -t {pane} \\; select-pane -t {pane}"
            ),
            directory,
        ];
    }
    if let Some(zellij) = variable("ZELLIJ_SESSION_NAME") {
        return vec![
            format!("It runs in Zellij, session {zellij}. volee cannot switch Zellij yet."),
            "To go there:".to_owned(),
            format!("  zellij attach {zellij}"),
            directory,
        ];
    }
    if let Some(pane) = variable("HERDR_PANE_ID") {
        return vec![
            format!("It runs in herdr, pane {pane}. volee did not find that pane."),
            directory,
        ];
    }
    if info.background {
        let short: String = session.chars().take(8).collect();
        return vec![
            "It runs in Claude Code's background: it has no pane.".to_owned(),
            "↵ opens it here, in volee. In another terminal:".to_owned(),
            format!("  claude attach {short}"),
            directory,
        ];
    }
    let device = info.pid.and_then(terminal);
    let mut lines = vec![
        "volee cannot bring this terminal to you: it is in no multiplexer".to_owned(),
        "volee knows.".to_owned(),
        String::new(),
    ];
    lines.extend(device.map(|tty| format!("terminal   {tty}")));
    lines.push(directory);
    lines.extend(info.pid.map(|pid| format!("process    {pid}")));
    lines.push(String::new());
    lines.extend(MOVE_TO_BACKGROUND.map(str::to_owned));
    lines
}

/// The terminal device of a process, as `ps` names it.
pub(crate) fn terminal_of(pid: u32) -> Option<String> {
    let mut command = Command::new("ps");
    command.args(["-o", "tty=", "-p", &pid.to_string()]);
    let out = volee_mux::exec::run(command, "", Duration::from_secs(1)).ok()?;
    let tty = out.trim();
    (!tty.is_empty() && !tty.starts_with('?')).then(|| tty.to_owned())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use volee_mux::{Found, MuxError, Pane, Vars};

    use super::*;

    #[derive(Debug)]
    struct Fake(Result<Option<How>, MuxError>, Shown);

    impl Multiplexer for Fake {
        fn name(&self) -> &'static str {
            "rex"
        }
        fn available(&self) -> bool {
            true
        }
        fn current(&self, _env: &Vars) -> bool {
            false
        }
        fn locate(&self, _whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError> {
            self.0.clone().map(|how| {
                how.map(|how| Found {
                    pane: Pane {
                        session_label: "shop".into(),
                        ..Pane::default()
                    },
                    how,
                })
            })
        }
        fn show(&self, _pane: &Pane) -> Result<Shown, MuxError> {
            Ok(self.1.clone())
        }
        fn float(
            &self,
            _near: &Pane,
            _cwd: &Path,
            _argv: &[String],
            _run: Run,
        ) -> Result<Pane, MuxError> {
            Err(MuxError::Unsupported("rex"))
        }
    }

    fn report(fake: Fake, info: &PaneInfo) -> String {
        let adapters: Vec<Box<dyn Multiplexer>> = vec![Box::new(fake)];
        see(
            "api",
            "7c31e0b2-aaaa",
            info,
            &adapters,
            &Vars::new(),
            &|_| Some("ttys004".into()),
        )
        .lines
        .join("\n")
    }

    #[test]
    fn a_pane_that_is_found_is_shown_and_said() {
        let said = report(
            Fake(Ok(Some(How::Variable)), Shown::OnScreen),
            &PaneInfo::default(),
        );
        assert_eq!(said, "✓ api is on screen\nRex · session shop › its pane");
        let said = report(
            Fake(
                Ok(Some(How::Directory)),
                Shown::PaneOnly("Remote Control is off".into()),
            ),
            &PaneInfo::default(),
        );
        assert!(
            said.contains("a guess") && said.contains("\"shop\""),
            "{said}"
        );
    }

    #[test]
    fn a_pane_no_client_shows_is_one_line_with_the_command() {
        let said = report(
            Fake(
                Ok(Some(How::Variable)),
                Shown::AttachWith("tmux -S /tmp/t attach -t %6".into()),
            ),
            &PaneInfo::default(),
        );
        assert_eq!(said.lines().count(), 1, "{said}");
        assert!(
            said.contains("attach with tmux -S /tmp/t attach -t %6"),
            "{said}"
        );
    }

    #[test]
    fn an_agent_no_adapter_finds_is_told_where_it_is() {
        let none = || Fake(Ok(None), Shown::OnScreen);
        let background = PaneInfo {
            background: true,
            ..PaneInfo::default()
        };
        assert!(report(none(), &background).contains("claude attach 7c31e0b2"));
        let mut tmux = PaneInfo::default();
        tmux.env.insert("TMUX".into(), "/tmp/t,1,0".into());
        tmux.env.insert("TMUX_PANE".into(), "%12".into());
        assert!(report(none(), &tmux).contains("tmux -S /tmp/t attach"));
        let plain = PaneInfo {
            pid: Some(48213),
            cwd: "/work/api".into(),
            ..PaneInfo::default()
        };
        let said = report(none(), &plain);
        for part in ["ttys004", "/work/api", "48213", "press ←"] {
            assert!(said.contains(part), "{part}: {said}");
        }
        let failing = Fake(Err(MuxError::Ambiguous("Rex")), Shown::OnScreen);
        assert!(report(failing, &plain).contains("several Rex terminals"));
    }
}
