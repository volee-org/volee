//! `volee hook`: hidden. Two kinds of caller.
//!
//! - `volee hook <Event>` and `volee hook decide <Tool>` are the hooks that
//!   `volee agents setup` writes into an agent's settings. The command reads
//!   the hook's JSON on its standard input, finds the daemon of its own home
//!   by itself (the port the daemon listens on and the token, both in volee's
//!   state directory: nothing of them is in the agent's files), relays the
//!   event and prints the daemon's answer when there is one to give (a
//!   decision). It never starts a daemon, never waits for one that is not
//!   there and always exits 0, so a hook never blocks a session (ADR 0022).
//! - Anything else (`hook stop --agent x`) is a hook of an earlier volee that
//!   a session still calls: the payload is read and the command succeeds in
//!   silence, because an unknown command would exit 2, which Claude Code
//!   reads as "block this".

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::ExitCode;
use std::time::Duration;

use volee_proto::paths::Paths;

/// How long to wait for the daemon to accept the connection. It is on the
/// loopback interface: a daemon that is there answers at once.
const CONNECT: Duration = Duration::from_millis(300);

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
    let mut payload = Vec::new();
    // A payload that cannot be read is not worth a failure.
    let _ = std::io::stdin()
        .lock()
        .take(MAX_PAYLOAD)
        .read_to_end(&mut payload);
    if let Some(target) = target(args)
        && let Some(answer) = relay(&target, &payload)
        && target.prints
        && !answer.is_empty()
    {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(&answer);
        let _ = out.flush();
    }
    ExitCode::SUCCESS
}

/// The daemon's answer to the event, or `None` when there is no daemon or it
/// said anything but 200.
fn relay(target: &Target, payload: &[u8]) -> Option<Vec<u8>> {
    let paths = Paths::from_env().ok()?;
    let port: u16 = std::fs::read_to_string(paths.state_dir.join(LISTENING_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let token = std::fs::read_to_string(paths.hook_token_file()).ok()?;
    post(port, token.trim(), target, payload)
}

fn post(port: u16, token: &str, target: &Target, payload: &[u8]) -> Option<Vec<u8>> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .ok()?;
    // No read timeout: a permission is held until the person decides, and
    // the agent ends this command when its own timeout is over.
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
                Some(std::os::unix::process::parent_id().to_string())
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
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(payload).ok()?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).ok()?;
    body_of_ok(&raw)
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
    fn only_a_200_has_a_body() {
        let ok = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}";
        assert_eq!(body_of_ok(ok), Some(b"{}".to_vec()));
        let chunked = b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n";
        assert_eq!(body_of_ok(chunked), Some(b"{}".to_vec()));
        assert_eq!(body_of_ok(b"HTTP/1.1 401 Unauthorized\r\n\r\n"), None);
        assert_eq!(body_of_ok(b"nonsense"), None);
    }

    #[test]
    fn a_header_value_cannot_split_the_request() {
        assert!(header_safe("block:1"));
        assert!(!header_safe("a\r\nX: y"));
        assert!(!header_safe(""));
    }
}
