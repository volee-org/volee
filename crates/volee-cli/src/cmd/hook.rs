//! `volee hook`: hidden. Five kinds of caller.
//!
//! - `volee hook <Event>` and `volee hook decide <Tool>` are the hooks that
//!   `volee agents setup` writes into an agent's settings. The command reads
//!   the hook's JSON on its standard input, finds the daemon of its own home
//!   by itself (the port the daemon listens on and the token, both in volee's
//!   state directory: nothing of them is in the agent's files), relays the
//!   event and prints the daemon's answer when there is one to give (a
//!   decision). It never starts a daemon, never waits for one that is not
//!   there and always exits 0, so a hook never blocks a session (ADR 0022).
//! - `volee hook came <launch>` is in the settings of one launch: it says to the
//!   daemon, on its socket, that the agent of that launch came (ADR 0059). The
//!   socket tells the daemon which program calls; the hook server cannot. With a
//!   prompt, it prints what the daemon has to say to an agent that came too late
//!   (ADR 0061).
//! - `volee hook reads <home> <volee...>` is in the settings of the session of
//!   the guided start, and only there: it judges each tool call of that session
//!   by itself and exits 2 to block one (ADR 0081).
//! - `volee hook share` is the status line of the agents volee starts, and only theirs
//!   ([`super::status_line`]).
//! - Anything else (`hook stop --agent x`) is a hook of an earlier volee that
//!   a session still calls: the payload is read and the command succeeds in
//!   silence, because an unknown command would exit 2, which Claude Code
//!   reads as "block this".

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::ExitCode;
use std::time::Duration;

use volee_proto::blocking;
use volee_proto::paths::Paths;
use volee_proto::records::{CameParams, FirstWords, LaunchCame};

/// How long to wait for the daemon to accept the connection. It is on the
/// loopback interface: a daemon that is there answers at once.
const CONNECT: Duration = Duration::from_millis(300);

/// The longest a hook waits for the daemon to read which program runs it: once for a
/// program, the first time it says it. Later the daemon answers at once. When that is
/// too short, the next hook says it again.
const CAME: Duration = Duration::from_millis(1500);

/// How often a hook that waits for an answer looks whether its agent is there.
const PARENT: Duration = Duration::from_secs(1);

/// The largest payload relayed; the daemon refuses more.
const MAX_PAYLOAD: u64 = 8 * 1024 * 1024;

/// The file of the state directory where the daemon says the port its hook
/// server listens on.
pub(crate) const LISTENING_FILE: &str = "hook-listening";

/// Where a relayed request goes, and whether its answer is printed.
#[derive(Debug, PartialEq, Eq)]
struct Target {
    path: String,
    /// Only a decision, and the hooks whose answer may carry the notice of a
    /// role (ADR 0025), have an answer for the agent. The output of the
    /// other events would reach the model for nothing.
    prints: bool,
}

/// What `volee hook <args>` asks for: `None` for a hook of an earlier volee.
fn target(args: &[String]) -> Option<Target> {
    let word = |text: &str| {
        !text.is_empty() && text.len() <= 64 && text.chars().all(|c| c.is_ascii_alphanumeric())
    };
    match args {
        [decide, tool] if decide == "decide" && word(tool) => Some(Target {
            path: format!("/decide/{tool}"),
            prints: true,
        }),
        [event] if word(event) && event.starts_with(|c: char| c.is_ascii_uppercase()) => {
            Some(Target {
                path: format!("/hooks/{event}"),
                // A permission is answered; the four hooks whose answer may carry
                // the notice of a role print what the daemon says, which is
                // nothing unless a notice waits.
                prints: matches!(
                    event.as_str(),
                    "PermissionRequest"
                        | "UserPromptSubmit"
                        | "PreToolUse"
                        | "PostToolUse"
                        | "SessionStart"
                ),
            })
        }
        _ => None,
    }
}

pub(crate) fn run(args: &[String]) -> ExitCode {
    // Read first: the agent may be killed at any time after.
    let parent = std::os::unix::process::parent_id();
    let mut payload = Vec::new();
    // A payload that cannot be read is not worth a failure.
    let _ = std::io::stdin()
        .lock()
        .take(MAX_PAYLOAD)
        .read_to_end(&mut payload);
    if let [reads, home, volee @ ..] = args
        && reads == "reads"
    {
        return judge_a_read(home, volee, &payload);
    }
    if let [share, own @ ..] = args
        && share == "share"
    {
        return super::status_line::run(own, &payload);
    }
    if let [came, launch] = args
        && came == "came"
    {
        if let Some(tell) = say_it_came(launch, parent, &payload) {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(told(&tell).as_bytes());
            let _ = out.flush();
        }
        return ExitCode::SUCCESS;
    }
    if let Some(target) = target(args)
        && let Some(answer) = relay(&target, &payload, parent)
        && target.prints
        && !answer.is_empty()
    {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(&answer);
        let _ = out.flush();
    }
    ExitCode::SUCCESS
}

/// The hook of the session of the guided start (ADR 0081): lets a tool call go
/// on to Claude Code's own rules, or blocks it and says why on the standard
/// error, which the session reads. Never asks the daemon: it works with none.
fn judge_a_read(home: &str, volee: &[String], payload: &[u8]) -> ExitCode {
    let fence = volee_setup::reads::Fence {
        home: home.into(),
        volee: volee.to_vec(),
    };
    match fence.answer(payload) {
        volee_setup::reads::Verdict::Pass => ExitCode::SUCCESS,
        volee_setup::reads::Verdict::Refuse(why) => {
            let _ = writeln!(std::io::stderr().lock(), "{why}");
            ExitCode::from(volee_setup::reads::BLOCKS)
        }
    }
}

/// Says that the agent of `launch` came, and gives what it has to read. With no daemon,
/// or an older one, nothing: the next hook says it again.
fn say_it_came(launch: &str, parent: u32, payload: &[u8]) -> Option<String> {
    let paths = Paths::from_env().ok()?;
    let params = CameParams {
        id: launch.to_owned(),
        parent: Some(parent),
        words: words_of(payload),
    };
    match blocking::call::<LaunchCame>(&paths.socket, params, CAME) {
        Ok(came) => came.tell,
        Err(error) => {
            tracing::debug!(%error, "cannot say that the agent of a launch came");
            None
        }
    }
}

/// The prompt a session is about to read, when `payload` is of that hook. Not one of a
/// subagent.
fn words_of(payload: &[u8]) -> Option<FirstWords> {
    let value: serde_json::Value = serde_json::from_slice(payload).ok()?;
    let text = |key: &str| Some(value.get(key)?.as_str()?.to_owned());
    if text("hook_event_name")? != "UserPromptSubmit" || text("agent_id").is_some() {
        return None;
    }
    Some(FirstWords {
        session: text("session_id")?,
        prompt: text("prompt")?,
    })
}

/// The answer of a hook of a prompt that adds `tell` to it.
fn told(tell: &str) -> String {
    serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "UserPromptSubmit",
            "additionalContext": format!("From volee: {tell}"),
        }
    })
    .to_string()
}

/// The daemon's answer to the event, or `None` when there is no daemon or it
/// said anything but 200.
fn relay(target: &Target, payload: &[u8], parent: u32) -> Option<Vec<u8>> {
    let paths = Paths::from_env().ok()?;
    let port: u16 = std::fs::read_to_string(paths.state_dir.join(LISTENING_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let token = std::fs::read_to_string(paths.hook_token_file()).ok()?;
    post(port, token.trim(), target, payload, parent)
}

fn post(port: u16, token: &str, target: &Target, payload: &[u8], parent: u32) -> Option<Vec<u8>> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .ok()?;
    // No limit: a permission is held until the person decides, and the agent
    // ends this command when its own timeout is over. But an agent that was
    // killed ends nothing: each time, it is looked for.
    stream.set_read_timeout(Some(PARENT)).ok()?;
    let mut head = format!(
        "POST {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\
         Content-Type: application/json\r\nAuthorization: Bearer {token}\r\n\
         Content-Length: {}\r\n",
        target.path,
        payload.len()
    );
    if target.path == "/hooks/SessionStart" {
        for variable in volee_proto::ui::PANE_VARIABLES {
            let value = if *variable == "PPID" {
                Some(parent.to_string())
            } else {
                std::env::var(variable).ok()
            };
            if let Some(value) = value.filter(|value| header_safe(value)) {
                let _ = write!(
                    head,
                    "{}: {value}\r\n",
                    volee_proto::ui::pane_header(variable)
                );
            }
        }
    }
    if target.path == "/hooks/SessionStart" {
        // Where Claude Code keeps the temporary files of a background session: the
        // daemon counts what is there before a change of settings (ADR 0067).
        let folder = std::env::var("CLAUDE_JOB_DIR").ok();
        if let Some(folder) = folder.filter(|folder| header_safe(folder)) {
            let _ = write!(head, "{}: {folder}\r\n", volee_proto::tune::JOB_DIR_HEADER);
        }
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(payload).ok()?;
    let raw = read_while(&mut stream, || {
        std::os::unix::process::parent_id() == parent
    })?;
    body_of_ok(&raw)
}

/// Everything `stream` says, as long as somebody is `there` to hear it. The
/// connection closes with `None`: the daemon then knows that nobody took the
/// answer.
fn read_while(stream: &mut impl Read, there: impl Fn() -> bool) -> Option<Vec<u8>> {
    use std::io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    let mut raw = Vec::new();
    let mut part = [0; 8 * 1024];
    loop {
        match stream.read(&mut part) {
            Ok(0) => return Some(raw),
            Ok(read) => raw.extend_from_slice(&part[..read]),
            Err(error) => match error.kind() {
                Interrupted => {}
                TimedOut | WouldBlock if there() => {}
                _ => return None,
            },
        }
    }
}

/// A header value that cannot split the request.
fn header_safe(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| (b' '..0x7f).contains(&b))
}

/// The body of an HTTP/1.1 answer whose status is 200.
fn body_of_ok(raw: &[u8]) -> Option<Vec<u8>> {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..split]).ok()?;
    let mut lines = head.lines();
    if !lines.next()?.starts_with("HTTP/1.1 200") {
        return None;
    }
    let body = &raw[split + 4..];
    let chunked = lines.any(|line| {
        let line = line.to_ascii_lowercase();
        line.starts_with("transfer-encoding:") && line.contains("chunked")
    });
    Some(if chunked {
        unchunk(body)?
    } else {
        body.to_vec()
    })
}

fn unchunk(mut body: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let end = body.windows(2).position(|w| w == b"\r\n")?;
        let size =
            usize::from_str_radix(std::str::from_utf8(&body[..end]).ok()?.trim(), 16).ok()?;
        body = &body[end + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(body.get(..size)?);
        body = body.get(size + 2..)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &[&str]) -> Vec<String> {
        text.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn events_and_decisions_have_a_target_and_earlier_hooks_none() {
        assert_eq!(
            target(&words(&["PermissionRequest"])),
            Some(Target {
                path: "/hooks/PermissionRequest".to_owned(),
                prints: true
            })
        );
        // The hooks whose answer may carry the notice of a role print it; the
        // others, and `Stop` above all, never do.
        for (event, prints) in [
            ("SessionStart", true),
            ("UserPromptSubmit", true),
            ("PreToolUse", true),
            ("PostToolUse", true),
            ("Stop", false),
            ("Notification", false),
            ("SessionEnd", false),
        ] {
            assert_eq!(
                target(&words(&[event])).map(|t| t.prints),
                Some(prints),
                "{event}"
            );
        }
        assert_eq!(
            target(&words(&["decide", "AskUserQuestion"])).map(|t| t.path),
            Some("/decide/AskUserQuestion".to_owned())
        );
        for old in [
            &["stop", "--agent", "x"][..],
            &["wait"][..],
            &["../x"][..],
            &[][..],
        ] {
            assert_eq!(target(&words(old)), None, "{old:?}");
        }
    }

    #[test]
    fn only_a_prompt_of_the_session_itself_is_given_to_the_daemon() {
        let of = |event: &str, agent: Option<&str>| {
            let mut payload = serde_json::json!({
                "hook_event_name": event,
                "session_id": "s",
                "prompt": "Fix the total",
            });
            if let Some(agent) = agent {
                payload["agent_id"] = agent.into();
            }
            words_of(payload.to_string().as_bytes())
        };
        let words = FirstWords {
            session: "s".to_owned(),
            prompt: "Fix the total".to_owned(),
        };
        assert_eq!(of("UserPromptSubmit", None), Some(words));
        assert_eq!(of("UserPromptSubmit", Some("sub")), None);
        assert_eq!(of("Stop", None), None);
        assert_eq!(words_of(b"nonsense"), None);
        let answer: serde_json::Value = serde_json::from_str(&told("Stop there.")).unwrap();
        let said = &answer["hookSpecificOutput"];
        assert_eq!(said["hookEventName"], "UserPromptSubmit");
        assert_eq!(said["additionalContext"], "From volee: Stop there.");
        assert!(answer.get("decision").is_none(), "nothing is blocked");
    }

    #[test]
    fn only_a_200_has_a_body() {
        let ok = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}";
        assert_eq!(body_of_ok(ok), Some(b"{}".to_vec()));
        let chunked = b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n";
        assert_eq!(body_of_ok(chunked), Some(b"{}".to_vec()));
        assert_eq!(body_of_ok(b"HTTP/1.1 401 Unauthorized\r\n\r\n"), None);
        assert_eq!(body_of_ok(b"nonsense"), None);
    }

    /// Says nothing yet, `quiet` times, then `then`.
    struct Slow {
        quiet: usize,
        then: &'static [u8],
    }

    impl Read for Slow {
        fn read(&mut self, part: &mut [u8]) -> std::io::Result<usize> {
            if self.quiet > 0 {
                self.quiet -= 1;
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
            self.then.read(part)
        }
    }

    #[test]
    fn a_hook_waits_as_long_as_its_agent_is_there() {
        let slow = |quiet| Slow {
            quiet,
            then: b"yes",
        };
        assert_eq!(read_while(&mut slow(3), || true), Some(b"yes".to_vec()));
        assert_eq!(read_while(&mut slow(3), || false), None);
        // What is said at once is heard, whoever is there.
        assert_eq!(read_while(&mut slow(0), || false), Some(b"yes".to_vec()));
    }

    #[test]
    fn a_header_value_cannot_split_the_request() {
        assert!(header_safe("block:1"));
        assert!(!header_safe("a\r\nX: y"));
        assert!(!header_safe(""));
    }
}
