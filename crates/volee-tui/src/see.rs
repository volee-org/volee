//! `see`: go to an agent's terminal, or say where it is.
//!
//! The client does this, with its own environment: it knows which
//! multiplexer it sits in and can move the person's view. Nothing is typed
//! into the agent and no screen is read: that is the live view, in `live`.

use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use volee_mux::{Endpoint, How, Multiplexer, MuxError, Pane, Shown, Vars, Whereabouts};
use volee_proto::ui::PaneInfo;

use crate::app::Report;
use crate::live::{Sight, label};

/// Shows the pane of the agent called `name`, or says where it is. `terminal`
/// names the terminal device of a process.
pub fn see(
    name: &str,
    session: &str,
    info: &PaneInfo,
    adapters: &[Box<dyn Multiplexer>],
    terminal: &dyn Fn(u32) -> Option<String>,
) -> Report {
    let whereabouts = whereabouts(info);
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
            Ok(Shown::AttachWith(command)) => vec![format!(
                "No {multiplexer} client shows {name}'s session: attach with {command}"
            )],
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

/// The tabs volee opened for the agents that have no pane in the multiplexer it
/// runs in, by session, so that a second `p` goes back to the same one. With the
/// program each was opened on: the id alone may name another pane once the
/// multiplexer started again.
pub(crate) type Tabs = Arc<Mutex<HashMap<String, (Pane, u32)>>>;

/// What it takes to go to an agent in the multiplexer volee runs in.
pub(crate) struct Going<'a> {
    pub(crate) name: &'a str,
    pub(crate) session: &'a str,
    pub(crate) info: &'a PaneInfo,
    pub(crate) adapters: &'a [Box<dyn Multiplexer>],
    /// The client's own variables.
    pub(crate) env: &'a Vars,
    /// The `claude` program, to attach to a session of the background.
    pub(crate) claude: &'a str,
    pub(crate) tabs: &'a Tabs,
}

/// Where `p` leads.
enum Road<'a> {
    /// To the agent's own pane.
    Pane,
    /// To the tab volee opened for it earlier.
    Again(&'a dyn Multiplexer, Pane),
    /// To a new tab that runs these words.
    Tab(&'a dyn Multiplexer, Vec<String>),
}

impl Going<'_> {
    /// The way there, and what was found of its pane. No way: it has no pane
    /// in the multiplexer volee runs in and nothing can show it in a tab.
    fn road(&self) -> (Option<Road<'_>>, Sight) {
        let mut sight = Sight {
            background: self.info.background,
            ..Sight::default()
        };
        let here = volee_mux::current(self.adapters, self.env);
        let mut words = None;
        if self.info.background {
            // No adapter is asked: a pane found by directory is a guess, and
            // the session is not in it.
            let short = self.info.attach_id(self.session);
            words = Some(vec![self.claude.to_owned(), "attach".to_owned(), short]);
        } else {
            let whereabouts = whereabouts(self.info);
            let (found, failures) = volee_mux::locate(self.adapters, &whereabouts);
            sight.silent = failures
                .iter()
                .any(|why| matches!(why, MuxError::Program(_)));
            if let Some((adapter, found)) = found {
                let sure = found.how != How::Directory;
                sight.found = label(adapter.name()).map(|name| (name, sure));
                if volee_mux::reachable(self.adapters, self.env, adapter, &found) {
                    sight.there = label(adapter.name());
                    return (Some(Road::Pane), sight);
                }
                // One server of a multiplexer is not shown inside another.
                if sure && here.is_some_and(|here| here.name() != adapter.name()) {
                    words = client_of(adapter, &found.pane);
                }
            }
        }
        let road = here.zip(words).map(|(here, words)| {
            sight.there = label(here.name());
            let earlier = self
                .tabs
                .lock()
                .ok()
                .and_then(|tabs| tabs.get(self.session).cloned())
                .filter(|(pane, process)| here.process(pane) == Some(*process))
                .map(|(pane, _)| pane);
            match earlier {
                Some(pane) => Road::Again(here, pane),
                None => Road::Tab(here, words),
            }
        });
        (road, sight)
    }

    /// What `p` would find.
    pub(crate) fn look(&self) -> Sight {
        self.road().1
    }

    /// Goes there: to the agent's pane, else to a tab of its own.
    pub(crate) fn go(&self) -> Report {
        let title = format!("see {}", self.name);
        let failed = |why: String| Report {
            title: title.clone(),
            lines: vec![why, "↵ views it here.".to_owned()],
        };
        let (here, pane, made) = match self.road().0 {
            None | Some(Road::Pane) => {
                return see(
                    self.name,
                    self.session,
                    self.info,
                    self.adapters,
                    &terminal_of,
                );
            }
            Some(Road::Again(here, pane)) => (here, pane, false),
            Some(Road::Tab(here, words)) => {
                let argv = crate::launch::in_a_tab(self.env, &words);
                let pane = match here.open_tab("", self.name, &self.info.cwd, &argv) {
                    Ok(pane) => pane,
                    Err(error) => return failed(error.to_string()),
                };
                std::thread::sleep(crate::launch::SETTLE);
                if here.exists(&pane) == Ok(false) {
                    return failed(format!("The new tab closed at once: {}", words.join(" ")));
                }
                // A tab whose program is unknown is not gone back to.
                if let Some(process) = here.process(&pane)
                    && let Ok(mut tabs) = self.tabs.lock()
                {
                    tabs.insert(self.session.to_owned(), (pane.clone(), process));
                }
                (here, pane, true)
            }
        };
        let place = label(here.name()).unwrap_or_default();
        let mut lines = vec![if made {
            format!("✓ {} is in a new {place} tab", self.name)
        } else {
            format!("✓ {} is in its {place} tab", self.name)
        }];
        match here.show(&pane) {
            Ok(Shown::OnScreen) => {}
            Ok(Shown::PaneOnly(why)) => lines.push(format!("Go to that tab yourself: {why}")),
            Ok(Shown::AttachWith(command)) => lines.push(format!("To see it:  {command}")),
            Err(error) => lines.push(format!("Go to that tab yourself: {error}")),
        }
        Report { title, lines }
    }
}

/// The words that show `pane` in any terminal: the multiplexer's own command
/// for one pane, else the one that attaches to its session.
fn client_of(owner: &dyn Multiplexer, pane: &Pane) -> Option<Vec<String>> {
    let Some(Endpoint::Viewer {
        argv, env, unset, ..
    }) = owner.endpoint(pane)
    else {
        return owner.attach_argv(pane);
    };
    let mut words = vec!["/usr/bin/env".to_owned()];
    words.extend(unset.into_iter().flat_map(|name| ["-u".to_owned(), name]));
    words.extend(
        env.into_iter()
            .map(|(name, value)| format!("{name}={value}")),
    );
    words.extend(argv);
    Some(words)
}

fn whereabouts(info: &PaneInfo) -> Whereabouts {
    Whereabouts {
        pid: info.pid,
        parent_pid: info.parent_pid,
        cwd: info.cwd.clone(),
        env: info.env.clone(),
    }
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
        let short = info.attach_id(session);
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
    use std::sync::atomic::{AtomicU32, Ordering};

    use volee_mux::{Found, MuxError, Pane, Run, Vars};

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
        // Cleared there, it keeps the name of its first session.
        let cleared = PaneInfo {
            handle: Some("1a2b3c4d".to_owned()),
            ..background
        };
        assert!(report(none(), &cleared).contains("claude attach 1a2b3c4d"));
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

    /// A multiplexer volee runs in or not, which finds a pane or not, and
    /// remembers the tabs it opened.
    #[derive(Debug, Default)]
    struct Tabbed {
        name: &'static str,
        here: bool,
        finds: bool,
        other_server: bool,
        opened: Mutex<Vec<Vec<String>>>,
        /// The program of the pane, 0 when it is not known.
        process: AtomicU32,
    }

    #[derive(Debug)]
    struct Shared(Arc<Tabbed>);

    impl Multiplexer for Shared {
        fn name(&self) -> &'static str {
            self.0.name
        }
        fn available(&self) -> bool {
            true
        }
        fn current(&self, _env: &Vars) -> bool {
            self.0.here
        }
        fn locate(&self, _whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError> {
            Ok(self.0.finds.then(|| Found {
                pane: Pane::default(),
                how: How::Process,
            }))
        }
        fn show(&self, _pane: &Pane) -> Result<Shown, MuxError> {
            Ok(Shown::OnScreen)
        }
        fn attach_argv(&self, _pane: &Pane) -> Option<Vec<String>> {
            Some(vec!["attach-there".to_owned()])
        }
        fn open_tab(
            &self,
            _group: &str,
            _name: &str,
            _cwd: &Path,
            argv: &[String],
        ) -> Result<Pane, MuxError> {
            self.0.opened.lock().unwrap().push(argv.to_vec());
            Ok(Pane::default())
        }
        fn exists(&self, _pane: &Pane) -> Result<bool, MuxError> {
            Ok(true)
        }
        fn process(&self, _pane: &Pane) -> Option<u32> {
            Some(self.0.process.load(Ordering::Relaxed)).filter(|pid| *pid != 0)
        }
        fn serves(&self, _pane: &Pane, _env: &Vars) -> bool {
            self.0.here && !self.0.other_server
        }
    }

    fn going(adapters: &[Arc<Tabbed>], background: bool, times: usize) -> (Sight, Vec<Report>) {
        going_after(adapters, background, times, &|| {})
    }

    /// `between` happens after each visit.
    fn going_after(
        adapters: &[Arc<Tabbed>],
        background: bool,
        times: usize,
        between: &dyn Fn(),
    ) -> (Sight, Vec<Report>) {
        let adapters: Vec<Box<dyn Multiplexer>> = adapters
            .iter()
            .map(|a| Box::new(Shared(Arc::clone(a))) as Box<dyn Multiplexer>)
            .collect();
        let info = PaneInfo {
            pid: Some(1),
            background,
            ..PaneInfo::default()
        };
        let (env, tabs) = (Vars::new(), Tabs::default());
        let going = Going {
            name: "api",
            session: "7c31e0b2-aaaa",
            info: &info,
            adapters: &adapters,
            env: &env,
            claude: "/bin/claude",
            tabs: &tabs,
        };
        let mut said = Vec::new();
        for _ in 0..times {
            said.push(going.go());
            between();
        }
        (going.look(), said)
    }

    #[test]
    fn a_background_agent_goes_to_one_tab_that_attaches_to_it() {
        let tmux = Arc::new(Tabbed {
            name: "tmux",
            here: true,
            process: AtomicU32::new(41),
            ..Tabbed::default()
        });
        let (sight, said) = going(&[Arc::clone(&tmux)], true, 2);
        assert_eq!(sight.there, Some("tmux"));
        assert_eq!(said[0].lines, ["✓ api is in a new tmux tab"]);
        assert_eq!(said[1].lines, ["✓ api is in its tmux tab"]);
        let opened = tmux.opened.lock().unwrap();
        assert_eq!(
            *opened,
            [["/usr/bin/env", "/bin/claude", "attach", "7c31e0b2"]]
        );
    }

    #[test]
    fn a_tab_whose_id_names_another_pane_now_is_not_the_agents() {
        // 41 then 42: the multiplexer started again and gave the id to another
        // pane. 0: nothing says what the pane holds.
        for (first, then) in [(41, 42), (41, 0), (0, 0)] {
            let tmux = Arc::new(Tabbed {
                name: "tmux",
                here: true,
                process: AtomicU32::new(first),
                ..Tabbed::default()
            });
            let restart = || tmux.process.store(then, Ordering::Relaxed);
            let (_, said) = going_after(&[Arc::clone(&tmux)], true, 2, &restart);
            assert_eq!(
                said[1].lines,
                ["✓ api is in a new tmux tab"],
                "{first} {then}"
            );
            assert_eq!(tmux.opened.lock().unwrap().len(), 2);
        }
    }

    #[test]
    fn an_agent_of_another_multiplexer_goes_to_a_tab_and_its_own_pane_wins() {
        let tuios = |here| {
            Arc::new(Tabbed {
                name: "tuios",
                here,
                finds: true,
                other_server: true,
                ..Tabbed::default()
            })
        };
        let tmux = Arc::new(Tabbed {
            name: "tmux",
            here: true,
            ..Tabbed::default()
        });
        let (sight, _) = going(&[Arc::clone(&tmux), tuios(false)], false, 1);
        assert_eq!(
            (sight.there, sight.found),
            (Some("tmux"), Some(("tuios", true)))
        );
        assert_eq!(tmux.opened.lock().unwrap()[0][1], "attach-there");
        // On another server of the same multiplexer: neither.
        let (sight, _) = going(&[tuios(true)], false, 0);
        assert_eq!(sight.there, None);
        // With no multiplexer around volee there is no tab to open.
        let (sight, _) = going(&[tuios(false)], true, 0);
        assert_eq!(sight.there, None);
    }
}
