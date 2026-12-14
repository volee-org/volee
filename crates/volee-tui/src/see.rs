//! `see`: go to an agent's terminal, or say where it is.
//!
//! The client does this, with its own environment: it knows which
//! multiplexer it sits in and can move the person's view. Nothing is typed
//! into the agent and no screen is read.

use std::process::Command;
use std::time::Duration;

use volee_mux::{How, Multiplexer, Shown, Whereabouts};
use volee_proto::ui::PaneInfo;

use crate::app::Report;

/// Shows the pane of the agent called `name`, or says where it is. `terminal`
/// names the terminal device of a process.
pub fn see(
    name: &str,
    session: &str,
    info: &PaneInfo,
    adapters: &[Box<dyn Multiplexer>],
    terminal: &dyn Fn(u32) -> Option<String>,
) -> Report {
    let whereabouts = Whereabouts {
        pid: info.pid,
        parent_pid: info.parent_pid,
        cwd: info.cwd.clone(),
        env: info.env.clone(),
    };
    let title = format!("see {name}");
    let mut failures = Vec::new();
    for adapter in adapters.iter().filter(|a| a.available()) {
        let found = match adapter.locate(&whereabouts) {
            Ok(Some(found)) => found,
            Ok(None) => continue,
            Err(error) => {
                failures.push(error.to_string());
                continue;
            }
        };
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
            Ok(Shown::PaneOnly(why)) => vec![
                format!("Pane focused, but {multiplexer} did not switch sessions{guessed}."),
                format!("({why})"),
                format!("Open the session \"{session}\" to see it."),
            ],
            Ok(Shown::AttachWith(command)) => {
                vec!["Attach to it with:".to_owned(), format!("  {command}")]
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
            format!("It runs in tmux, pane {pane}. volee cannot switch tmux yet."),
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
            format!("It runs in herdr, pane {pane}. volee cannot switch herdr yet."),
            directory,
        ];
    }
    if info.background {
        let short: String = session.chars().take(8).collect();
        return vec![
            "It runs in Claude Code's background: it has no pane.".to_owned(),
            "To attach to it here:".to_owned(),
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
    lines.push("To move it to the background, press ← at its empty prompt: `claude".to_owned());
    lines.push("agents` then lists it and `claude attach` opens it.".to_owned());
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
            _run: volee_mux::Run,
        ) -> Result<Pane, MuxError> {
            Err(MuxError::Unsupported("rex"))
        }
    }

    fn report(fake: Fake, info: &PaneInfo) -> String {
        let adapters: Vec<Box<dyn Multiplexer>> = vec![Box::new(fake)];
        see("api", "7c31e0b2-aaaa", info, &adapters, &|_| {
            Some("ttys004".into())
        })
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
