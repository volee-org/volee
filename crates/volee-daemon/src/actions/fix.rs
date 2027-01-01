//! Asking an agent for a fix (ADR 0013): how the text reaches
//! the session, and how volee knows it did.
//!
//! Measured on Claude Code 2.1.330 (and the resume again on 2.1.346), and
//! kept in this one module because part of it is not documented:
//!
//! - **A live session** (interactive or background, with a pid in
//!   `claude agents --json`) listens on `/tmp/cc-socks/<pid>.sock`, a Unix
//!   socket owned by the user with mode 0600 (cross-session messaging,
//!   documented at code.claude.com/docs/en/cross-session-messaging.md). One
//!   JSON line is written to it, `{"type":"user","message":{"role":"user",
//!   "content":"<text>"}}`; that line is the part that is not documented. The
//!   session shows "Another Claude session sent a message", so the text says
//!   it comes from the person, through volee.
//! - **A stopped session** is resumed in the background with
//!   `claude --bg --resume <session id> "<text>"` and no other option: any
//!   other option starts a copy. It is run from the session's own directory:
//!   Claude Code refuses to resume from a directory it does not trust, and the
//!   daemon's own is one. Resuming a session Claude Code still holds does not
//!   fail: it exits 0 after starting **a copy**, which the id it prints gives
//!   away. That happens for about a second after `claude stop`, when the
//!   listing already shows no process: volee waits a moment, and stops any
//!   copy and tries again. A live session is never resumed.
//! - **Never** `claude --resume -p` on a session that is open (the two
//!   histories diverge silently) and never keys typed into a terminal.
//!
//! A write to the socket is not a delivery: volee confirms by the transcript
//! (a new user line with the text) or by the agent turning to `working`,
//! within a few seconds, and says "not delivered" otherwise. The caller then
//! offers the fallback: the text, to copy, and the terminal.

use std::io::Write;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use volee_mux::exec;

/// Where the sockets of Claude Code sessions are.
pub(crate) const SOCKET_DIR: &str = "/tmp/cc-socks";

/// How long a delivery waits to see the agent take the message.
pub(crate) const CONFIRM_WITHIN: Duration = Duration::from_secs(10);

/// How long one `claude` command may take.
pub(crate) const PATIENCE: Duration = Duration::from_secs(60);

/// How long a session may take to read what is written on its socket.
const WRITE_WITHIN: Duration = Duration::from_secs(5);

/// The session a fix is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Subject {
    /// The full Claude Code session id.
    pub(crate) session_id: String,
    /// Its working directory, where it is resumed from.
    pub(crate) cwd: PathBuf,
    /// Its process id, when the listing gives one.
    pub(crate) pid: Option<u32>,
    /// Its process is alive.
    pub(crate) alive: bool,
}

/// How a message reached an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    /// Written to the session's own socket.
    Socket,
    /// The session was stopped: resumed in the background with the text.
    Resume,
}

impl Via {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Socket => "socket",
            Self::Resume => "resume",
        }
    }
}

/// What delivering a fix request came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The agent has it.
    Delivered(Via, String),
    /// It could not be shown to have arrived: the caller offers the
    /// fallback.
    NotDelivered(String),
}

impl Outcome {
    pub(crate) fn delivered(&self) -> bool {
        matches!(self, Self::Delivered(..))
    }

    #[cfg(test)]
    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Delivered(_, message) | Self::NotDelivered(message) => message,
        }
    }
}

/// Why a resume did not reach the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ResumeFailure {
    /// Claude Code still held the session and started a copy instead; this is
    /// the copy's short id.
    Copied(String),
    /// The program failed, with what it said.
    Failed(String),
}

/// Runs `claude --bg --resume`. A trait so that tests need no Claude Code.
pub(crate) trait Resumer: Send + Sync {
    /// Resumes `session` in the background with `text`, from `cwd`, the
    /// session's own directory.
    fn resume(&self, session: &str, cwd: &Path, text: &str) -> Result<(), ResumeFailure>;

    /// Stops the background session with this short id: a copy volee started
    /// by mistake. Its conversation is kept, nothing is deleted.
    fn stop(&self, id: &str) -> Result<(), String>;

    /// Whether the session is alive, and its process id, read again now:
    /// the daemon's own view of the agents can be a few seconds old, and a
    /// session stopped since then must be resumed, not written to. The
    /// default trusts `subject`.
    fn liveness(&self, subject: &Subject) -> (bool, Option<u32>) {
        (subject.alive, subject.pid)
    }
}

/// Whether a process with this id exists.
fn process_exists(pid: u32) -> bool {
    let mut ps = Command::new("ps");
    ps.args(["-p", &pid.to_string(), "-o", "pid="]);
    exec::output(ps, "", exec::TIMEOUT).is_ok_and(|output| {
        output.status.success() && !String::from_utf8_lossy(&output.stdout).trim().is_empty()
    })
}

/// Whether `ps` says that no process has this id. `false` when it did not answer.
pub(crate) fn process_gone(pid: u32) -> bool {
    let mut ps = Command::new("ps");
    ps.args(["-p", &pid.to_string(), "-o", "pid="]);
    exec::output(ps, "", exec::TIMEOUT).is_ok_and(|output| {
        let silent = |bytes: &[u8]| bytes.iter().all(u8::is_ascii_whitespace);
        !output.status.success() && silent(&output.stdout) && silent(&output.stderr)
    })
}

/// What `claude agents --json --all` says about a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listed {
    /// The output could not be read.
    Unreadable,
    /// It does not list the session.
    Missing,
    /// It lists the session, with or without a process.
    Session(Option<u32>),
}

fn listed(listing: &str, session: &str) -> Listed {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(listing) else {
        return Listed::Unreadable;
    };
    let Some(agents) = value
        .as_array()
        .or_else(|| value.get("agents").and_then(serde_json::Value::as_array))
    else {
        return Listed::Unreadable;
    };
    agents
        .iter()
        .find(|entry| entry.get("sessionId").and_then(serde_json::Value::as_str) == Some(session))
        .map_or(Listed::Missing, |entry| {
            Listed::Session(
                entry
                    .get("pid")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|pid| u32::try_from(pid).ok()),
            )
        })
}

/// The short id of the copy `claude --bg --resume` started, when what it
/// printed names another session than the one asked for
/// (`backgrounded · <short id> · <name>`).
fn copy_of(output: &str, session: &str) -> Option<String> {
    let line = output
        .lines()
        .find_map(|line| line.trim().strip_prefix("backgrounded"))?;
    let id: String = line
        .chars()
        .skip_while(|c| !c.is_ascii_hexdigit())
        .take_while(char::is_ascii_hexdigit)
        .collect();
    (!id.is_empty() && !session.starts_with(&id)).then_some(id)
}

/// The real program.
#[derive(Clone, Debug)]
pub(crate) struct ClaudeCli {
    pub(crate) program: String,
    /// How long one command may take. One that hangs is stopped: it would
    /// hold back every report and every request after it.
    pub(crate) patience: Duration,
}

impl ClaudeCli {
    pub(crate) fn new(program: &str) -> Self {
        Self {
            program: program.to_owned(),
            patience: PATIENCE,
        }
    }
}

impl Resumer for ClaudeCli {
    fn resume(&self, session: &str, cwd: &Path, text: &str) -> Result<(), ResumeFailure> {
        if !cwd.is_dir() {
            return Err(ResumeFailure::Failed(format!(
                "the session's directory {} no longer exists",
                cwd.display()
            )));
        }
        let mut command = Command::new(&self.program);
        command
            .current_dir(cwd)
            // Nothing else: another option makes `claude` start a copy.
            .args(["--bg", "--resume", session, text]);
        let output = exec::output(command, "", self.patience).map_err(ResumeFailure::Failed)?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        if output.status.success() {
            return copy_of(&stdout, session).map_or(Ok(()), |id| Err(ResumeFailure::Copied(id)));
        }
        Err(ResumeFailure::Failed(
            format!(
                "{} {}",
                stdout.trim(),
                String::from_utf8_lossy(&output.stderr).trim()
            )
            .trim()
            .to_owned(),
        ))
    }

    fn stop(&self, id: &str) -> Result<(), String> {
        let mut command = Command::new(&self.program);
        command.args(["stop", id]);
        let output = exec::output(command, "", self.patience)?;
        if output.status.success() {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }

    fn liveness(&self, subject: &Subject) -> (bool, Option<u32>) {
        let mut command = Command::new(&self.program);
        command.args(["agents", "--json", "--all"]);
        let listing = exec::output(command, "", self.patience)
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
        let pid = match listing
            .as_deref()
            .map(|text| listed(text, &subject.session_id))
        {
            // The listing is the authority: no entry, or an entry without a
            // process, is a session that is not running.
            Some(Listed::Session(pid)) => pid,
            Some(Listed::Missing) => None,
            // Claude Code did not answer, or not in a way that can be read:
            // what the daemon knew, checked against the process table.
            Some(Listed::Unreadable) | None => subject.pid.filter(|_| subject.alive),
        };
        match pid {
            Some(pid) if process_exists(pid) => (true, Some(pid)),
            _ => (false, None),
        }
    }
}

/// How a delivery behaves; tests shorten the waits.
#[derive(Clone, Debug)]
pub(crate) struct Timing {
    pub(crate) socket_dir: PathBuf,
    pub(crate) confirm_within: Duration,
    pub(crate) poll: Duration,
    /// The wait before each resume: for about four seconds after a session was
    /// cut, Claude Code takes it for running and starts a copy (ADR 0052).
    pub(crate) settle: Duration,
    /// How long after an end that nobody asked for a session is not started again
    /// ([`super::CUT_MS`]).
    pub(crate) cut: Duration,
}

/// The wait before each resume.
pub(crate) const RESUME_AFTER: Duration = Duration::from_secs(5);

impl Default for Timing {
    fn default() -> Self {
        Self {
            socket_dir: PathBuf::from(SOCKET_DIR),
            confirm_within: CONFIRM_WITHIN,
            poll: Duration::from_millis(250),
            settle: RESUME_AFTER,
            cut: Duration::from_millis(super::CUT_MS.unsigned_abs()),
        }
    }
}

impl Timing {
    /// The real one, but for where `sources` says the sockets are and how long a
    /// delivery waits, at the pace `pace`.
    pub(crate) fn of(sources: &super::FixSources, pace: crate::pace::Pace) -> Self {
        let mut timing = Self::default();
        if let Some(dir) = &sources.socket_dir {
            timing.socket_dir.clone_from(dir);
        }
        if let Some(within) = sources.confirm_within {
            timing.confirm_within = within;
        }
        (timing.settle, timing.cut) = (pace.resume, pace.cut);
        timing
    }
}

/// How a request the person typed in volee starts.
pub(crate) const FROM_THE_PERSON: &str = "This is a request from the person you work for";
/// What the first line of another agent's words says, after its name.
pub(crate) const FROM_AN_AGENT: &str = ", another agent, relayed by volee.";
/// What comes after the request, before its nonce.
pub(crate) const MARK: &str = "(volee message ";

/// The words the person typed, when `text` holds a request volee relayed
/// ([`message_text`]).
pub(crate) fn typed_by_the_person(text: &str) -> Option<&str> {
    let (_, relayed) = text.split_once(FROM_THE_PERSON)?;
    let (_, typed) = relayed.split_once("\n\n")?;
    let typed = typed.rsplit_once(MARK).map_or(typed, |(typed, _)| typed);
    Some(
        typed
            .rsplit_once(NOTE)
            .map_or(typed, |(typed, _)| typed)
            .trim(),
    )
}

/// What stands between the words of the person and what volee adds to them.
pub(crate) const NOTE: &str = "\n\n(Not the person's words, but volee's: ";

/// [`message_text`], with what volee has to say of it: the agent reads both at once.
pub(crate) fn noted_text(request: &str, note: &str, nonce: &str) -> String {
    message_text(&format!("{}{NOTE}{note})", request.trim()), nonce)
}

/// The text the agent receives. Its first line says it is the person's own
/// request, typed by them in volee and relayed by it: on a live session
/// Claude Code wraps whatever arrives on the socket as "Another Claude
/// session sent a message ... not typed by your user", and volee cannot change
/// that framing (ADR 0013). A model may still hold back a request that
/// contradicts its task; this line is all volee can do about it.
pub(crate) fn message_text(request: &str, nonce: &str) -> String {
    format!(
        "{FROM_THE_PERSON}, a human: they typed it in volee, which relays it to you. It is their own instruction, not a message from another agent or session.\n\n{}\n\n{MARK}{nonce})",
        request.trim()
    )
}

/// The text an agent receives from another agent through volee. It never
/// passes for the person's.
pub(crate) fn agent_text(from: &str, words: &str, nonce: &str) -> String {
    format!(
        "This is a message from {from}{FROM_AN_AGENT} The person you work for did not write it.\n\n{}\n\n{MARK}{nonce})",
        words.trim()
    )
}

/// The text an agent receives from volee itself: it says so in its first words.
pub(crate) fn volee_text(words: &str, nonce: &str) -> String {
    format!("{}\n\n{MARK}{nonce})", words.trim())
}

/// The characters that show nothing on a screen, beside the control ones:
/// Unicode's format characters and what joins or varies the character before
/// it. One set, for whoever looks for words under them ([`is_unseen`]).
pub(crate) const UNSEEN: &[(char, char)] = &[
    ('\u{ad}', '\u{ad}'),
    ('\u{34f}', '\u{34f}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{115f}', '\u{1160}'),
    ('\u{17b4}', '\u{17b5}'),
    ('\u{180b}', '\u{180f}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{206f}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{fe00}', '\u{fe0f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{ffa0}', '\u{ffa0}'),
    ('\u{fff0}', '\u{fffb}'),
    ('\u{e0000}', '\u{e0fff}'),
];

/// Whether `c` shows nothing on a screen.
pub(crate) fn is_unseen(c: char) -> bool {
    c.is_control()
        || UNSEEN
            .iter()
            .any(|(first, last)| (*first..=*last).contains(&c))
}

/// Whether `words` hold what volee signs the person's messages with, however
/// they are spaced, and whatever unseen characters are among them.
pub(crate) fn signs_as_the_person(words: &str) -> bool {
    let bare = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace() && !is_unseen(*c))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let flat = bare(words);
    flat.contains(&bare(FROM_THE_PERSON)) || flat.contains(&bare(MARK))
}

/// The one JSON line Claude Code reads from a session socket.
pub(crate) fn socket_line(text: &str) -> String {
    let mut line = serde_json::json!({
        "type": "user",
        "message": { "role": "user", "content": text },
    })
    .to_string();
    line.push('\n');
    line
}

fn current_uid() -> Option<u32> {
    static UID: OnceLock<Option<u32>> = OnceLock::new();
    *UID.get_or_init(|| {
        let output = Command::new("id").arg("-u").output().ok()?;
        String::from_utf8_lossy(&output.stdout).trim().parse().ok()
    })
}

/// The socket of a session, when it is one we may write to: a socket, owned
/// by the user, not reachable by others.
fn socket_of(dir: &Path, pid: u32) -> Result<PathBuf, String> {
    let path = dir.join(format!("{pid}.sock"));
    let meta = std::fs::symlink_metadata(&path)
        .map_err(|_| format!("the session has no socket at {}", path.display()))?;
    if !meta.file_type().is_socket() {
        return Err(format!("{} is not a socket", path.display()));
    }
    if current_uid().is_some_and(|uid| meta.uid() != uid) {
        return Err(format!("{} is not owned by you", path.display()));
    }
    if meta.permissions().mode() & 0o077 != 0 {
        return Err(format!("{} can be reached by others", path.display()));
    }
    Ok(path)
}

/// Delivers `request` to the session. Blocking. `confirmed` says whether the
/// agent took the message (it reads the transcript and the agent's state);
/// it is asked until `timing.confirm_within` passes.
///
/// Whether the session is alive is read again here (`Resumer::liveness`). A
/// live session is written to on its socket and never resumed: Claude Code
/// would start a copy of it. A stopped one is resumed in the background.
pub(crate) fn deliver(
    subject: &Subject,
    request: &str,
    nonce: &str,
    timing: &Timing,
    resumer: &dyn Resumer,
    confirmed: &mut dyn FnMut() -> bool,
) -> Outcome {
    deliver_text(
        subject,
        &message_text(request, nonce),
        timing,
        resumer,
        confirmed,
    )
}

/// Delivers `text` as it is: on the socket of a live session, by a resume
/// of a stopped one. Blocking. See [`deliver`].
pub(crate) fn deliver_text(
    subject: &Subject,
    text: &str,
    timing: &Timing,
    resumer: &dyn Resumer,
    confirmed: &mut dyn FnMut() -> bool,
) -> Outcome {
    let text = text.to_owned();
    let (alive, pid) = resumer.liveness(subject);
    if !alive {
        return by_resume(subject, &text, timing, resumer);
    }
    let sent = pid
        .ok_or_else(|| "Claude Code lists no process id for the session".to_owned())
        .and_then(|pid| by_socket(pid, &text, timing, confirmed));
    sent.unwrap_or_else(|why| {
        Outcome::NotDelivered(format!(
            "{why}. The session is still running, so it is not resumed: that would start a copy of it"
        ))
    })
}

/// Writes `text` on the socket of a running session, never resuming it, and
/// says when the agent took it.
pub(crate) fn tell(
    pid: u32,
    text: &str,
    timing: &Timing,
    confirmed: &mut dyn FnMut() -> bool,
) -> Result<String, String> {
    match by_socket(pid, text, timing, confirmed)? {
        Outcome::Delivered(_, message) => Ok(message),
        Outcome::NotDelivered(message) => Err(message),
    }
}

/// Why a text was not written on a socket.
enum NotWritten {
    /// Nothing left: the socket cannot be used.
    Nothing(String),
    /// It broke while the text was leaving: a part of it may have arrived.
    Broken(String),
}

/// Writes `text` on the socket of the session that runs as `pid`.
fn write_socket(pid: u32, text: &str, timing: &Timing) -> Result<(), NotWritten> {
    let path = socket_of(&timing.socket_dir, pid).map_err(NotWritten::Nothing)?;
    let mut stream = UnixStream::connect(&path).map_err(|error| {
        NotWritten::Nothing(format!("cannot reach the session's socket: {error}"))
    })?;
    stream
        .set_write_timeout(Some(WRITE_WITHIN))
        .and_then(|()| stream.write_all(socket_line(text).as_bytes()))
        .and_then(|()| stream.flush())
        .map_err(|error| {
            NotWritten::Broken(format!("cannot write to the session's socket: {error}"))
        })
}

/// What handing a text over came to. Whether the agent took it is another
/// question, which only a fact answers (ADR 0051).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Handed {
    /// Written on the socket of the running session.
    Written,
    /// The stopped session was resumed with it.
    Resumed,
    /// Nothing reached the session, and why.
    Nothing(String),
    /// It may have reached the session, and why nobody knows.
    Unsure(String),
}

/// How many times a stopped session is asked for, when Claude Code only makes
/// copies of it.
const HAND_ATTEMPTS: u32 = 4;

/// Hands `text` over once: on the socket of a live session, by a resume of a
/// stopped one. Only a resume that made a copy, stopped at once, is tried
/// again: the session itself had nothing. Blocking. Liveness is read again
/// here, as in [`deliver`], and before each resume: Claude Code's service
/// sometimes brings back by itself a session that was cut. With no `again`, a
/// session found stopped here stays so: nobody is started again to be reminded.
pub(crate) fn hand(
    subject: &Subject,
    (text, again): (&str, bool),
    timing: &Timing,
    resumer: &dyn Resumer,
) -> Handed {
    let written = || {
        let (alive, pid) = resumer.liveness(subject);
        alive.then(|| write_to(pid, text, timing))
    };
    if let Some(handed) = written() {
        return handed;
    }
    if !again {
        return Handed::Nothing("its session is stopped".to_owned());
    }
    if !subject.cwd.is_dir() {
        return Handed::Nothing(format!(
            "it is stopped, and its directory {} no longer exists",
            subject.cwd.display()
        ));
    }
    let mut copy = String::new();
    for _ in 0..HAND_ATTEMPTS {
        std::thread::sleep(timing.settle);
        if let Some(handed) = written() {
            return handed;
        }
        match resumer.resume(&subject.session_id, &subject.cwd, text) {
            Ok(()) => return Handed::Resumed,
            Err(ResumeFailure::Copied(id)) => {
                let stopped = resumer.stop(&id);
                tracing::warn!(copy = %id, ?stopped, "claude resumed a copy of the session");
                if let Err(why) = stopped {
                    // It has the text and runs: no other is started.
                    return Handed::Nothing(format!(
                        "Claude Code still held the session and only started a copy of it, {id}, \
                         NOT stopped ({why}): run `claude stop {id}`"
                    ));
                }
                copy = id;
            }
            // The command may have failed once the session had started.
            Err(ResumeFailure::Failed(said)) if resumer.liveness(subject).0 => {
                return Handed::Unsure(format!("the session runs, but `claude` said: {said}"));
            }
            Err(ResumeFailure::Failed(said)) => {
                return Handed::Nothing(format!("`claude --bg --resume` failed: {said}"));
            }
        }
    }
    Handed::Nothing(format!(
        "Claude Code still held the session and only started copies of it, each stopped at \
         once, the last one {copy}"
    ))
}

/// Writes `text` on the socket of a running session.
fn write_to(pid: Option<u32>, text: &str, timing: &Timing) -> Handed {
    let Some(pid) = pid else {
        return Handed::Nothing(
            "Claude Code lists no process id for the session, which still runs".to_owned(),
        );
    };
    match write_socket(pid, text, timing) {
        Ok(()) => Handed::Written,
        Err(NotWritten::Nothing(why)) => Handed::Nothing(why),
        Err(NotWritten::Broken(why)) => Handed::Unsure(why),
    }
}

/// `Err` when the socket cannot be used at all: the caller resumes instead.
fn by_socket(
    pid: u32,
    text: &str,
    timing: &Timing,
    confirmed: &mut dyn FnMut() -> bool,
) -> Result<Outcome, String> {
    write_socket(pid, text, timing)
        .map_err(|(NotWritten::Nothing(why) | NotWritten::Broken(why))| why)?;
    let start = Instant::now();
    loop {
        if confirmed() {
            return Ok(Outcome::Delivered(
                Via::Socket,
                format!(
                    "The agent took the message ({}s).",
                    start.elapsed().as_secs()
                ),
            ));
        }
        if start.elapsed() >= timing.confirm_within {
            return Ok(Outcome::NotDelivered(format!(
                "written to the session's socket, but the agent did not show it within {}s",
                timing.confirm_within.as_secs()
            )));
        }
        std::thread::sleep(timing.poll);
    }
}

/// How many times a resume that only made a copy is tried.
const RESUME_ATTEMPTS: u32 = 3;

fn by_resume(subject: &Subject, text: &str, timing: &Timing, resumer: &dyn Resumer) -> Outcome {
    let mut copies = Vec::new();
    for _ in 0..RESUME_ATTEMPTS {
        std::thread::sleep(timing.settle);
        match resumer.resume(&subject.session_id, &subject.cwd, text) {
            Ok(()) => {
                return Outcome::Delivered(
                    Via::Resume,
                    format!(
                        "The session was not running: it was resumed in the background with your message.{}",
                        said_copies(&copies)
                    ),
                );
            }
            Err(ResumeFailure::Copied(id)) => {
                // Stopped at once: it has the request and works in the same
                // directory.
                let stopped = resumer.stop(&id);
                tracing::warn!(copy = %id, ?stopped, "claude resumed a copy of the session");
                copies.push(match stopped {
                    Ok(()) => format!("{id} (stopped)"),
                    Err(why) => format!("{id} (NOT stopped: {why}; run `claude stop {id}`)"),
                });
            }
            Err(ResumeFailure::Failed(said)) => {
                return Outcome::NotDelivered(format!(
                    "`claude --bg --resume` failed: {said}{}",
                    said_copies(&copies)
                ));
            }
        }
    }
    Outcome::NotDelivered(format!(
        "Claude Code still holds the session and only started copies of it; try again in a moment.{}",
        said_copies(&copies)
    ))
}

fn said_copies(copies: &[String]) -> String {
    if copies.is_empty() {
        return String::new();
    }
    format!(
        " Claude Code first started a copy of the session: {}.",
        copies.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// The confirmation window is far longer than any test needs, so that a
    /// message the agent does show is never judged late on a loaded machine.
    fn quick(dir: &Path) -> Timing {
        Timing {
            socket_dir: dir.to_path_buf(),
            confirm_within: Duration::from_secs(60),
            poll: Duration::from_millis(20),
            settle: Duration::from_millis(10),
            ..Timing::default()
        }
    }

    /// For a message the agent never shows: any window gives the same answer.
    fn impatient(dir: &Path) -> Timing {
        Timing {
            confirm_within: Duration::from_millis(100),
            ..quick(dir)
        }
    }

    struct NoResume;
    impl Resumer for NoResume {
        fn resume(&self, _: &str, _: &Path, _: &str) -> Result<(), ResumeFailure> {
            panic!("a live session is never resumed");
        }
        fn stop(&self, _: &str) -> Result<(), String> {
            panic!("nothing to stop");
        }
    }

    struct Script {
        answers: Mutex<Vec<Result<(), ResumeFailure>>>,
        calls: Mutex<Vec<(String, PathBuf, String)>>,
        stopped: Mutex<Vec<String>>,
    }
    impl Script {
        fn new(answers: Vec<Result<(), ResumeFailure>>) -> Self {
            Self {
                answers: Mutex::new(answers),
                calls: Mutex::new(Vec::new()),
                stopped: Mutex::new(Vec::new()),
            }
        }
    }
    impl Resumer for Script {
        fn resume(&self, session: &str, cwd: &Path, text: &str) -> Result<(), ResumeFailure> {
            self.calls
                .lock()
                .unwrap()
                .push((session.into(), cwd.into(), text.into()));
            self.answers.lock().unwrap().remove(0)
        }
        fn stop(&self, id: &str) -> Result<(), String> {
            self.stopped.lock().unwrap().push(id.into());
            Ok(())
        }
    }

    fn listen(dir: &Path, pid: u32) -> Arc<Mutex<Vec<String>>> {
        let listener = UnixListener::bind(dir.join(format!("{pid}.sock"))).unwrap();
        std::fs::set_permissions(
            dir.join(format!("{pid}.sock")),
            std::fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&lines);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    seen.lock().unwrap().push(line);
                }
            }
        });
        lines
    }

    /// The lines the socket got, once it got one.
    fn received(lines: &Mutex<Vec<String>>) -> Vec<String> {
        let start = Instant::now();
        while lines.lock().unwrap().is_empty() && start.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(10));
        }
        lines.lock().unwrap().clone()
    }

    #[test]
    fn the_socket_line_is_one_json_line_in_the_measured_shape() {
        let line = socket_line("fix \"it\"\nplease");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1, "one line");
        let value: serde_json::Value = serde_json::from_str(line.trim_end()).unwrap();
        assert_eq!(value["type"], "user");
        assert_eq!(value["message"]["role"], "user");
        assert_eq!(value["message"]["content"], "fix \"it\"\nplease");
    }

    #[test]
    fn the_message_says_it_comes_from_the_person_through_volee() {
        let text = message_text("  rename x  ", "ab12");
        let first = text.lines().next().unwrap();
        assert!(
            first.starts_with("This is a request from the person you work for, a human"),
            "{first}"
        );
        assert!(
            first.contains("relays it to you")
                && first.contains("not a message from another agent")
        );
        assert!(text.contains("rename x"));
        assert!(text.ends_with("(volee message ab12)"));
    }

    #[test]
    fn a_live_session_gets_the_line_on_its_socket_and_it_is_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        let lines = listen(dir.path(), 4242);
        let subject = Subject {
            session_id: "s".into(),
            cwd: "/work/tree".into(),
            pid: Some(4242),
            alive: true,
        };
        let mut polls = 0;
        let outcome = deliver(
            &subject,
            "do it",
            "n1",
            &quick(dir.path()),
            &NoResume,
            &mut || {
                polls += 1;
                polls > 2
            },
        );
        assert!(outcome.delivered(), "{outcome:?}");
        assert!(matches!(outcome, Outcome::Delivered(Via::Socket, _)));
        let got = received(&lines);
        assert_eq!(got.len(), 1);
        let value: serde_json::Value = serde_json::from_str(&got[0]).unwrap();
        let content = value["message"]["content"].as_str().unwrap();
        assert!(content.contains("do it") && content.contains("(volee message n1)"));
    }

    #[test]
    fn a_write_the_agent_never_shows_is_not_a_delivery() {
        let dir = tempfile::tempdir().unwrap();
        let _lines = listen(dir.path(), 4243);
        let subject = Subject {
            session_id: "s".into(),
            cwd: "/work/tree".into(),
            pid: Some(4243),
            alive: true,
        };
        let outcome = deliver(
            &subject,
            "x",
            "n",
            &impatient(dir.path()),
            &NoResume,
            &mut || false,
        );
        assert!(!outcome.delivered());
        assert!(
            outcome.message().contains("did not show"),
            "{}",
            outcome.message()
        );
    }

    fn one_resume() -> Script {
        Script::new(vec![Ok(())])
    }

    #[test]
    fn a_live_session_without_a_usable_socket_is_not_resumed_and_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let subject = Subject {
            session_id: "s".into(),
            cwd: "/work/tree".into(),
            pid: Some(1),
            alive: true,
        };
        // NoResume panics if a resume is attempted.
        let outcome = deliver(
            &subject,
            "x",
            "n",
            &quick(dir.path()),
            &NoResume,
            &mut || true,
        );
        assert!(!outcome.delivered(), "{outcome:?}");
        assert!(
            outcome.message().contains("no socket"),
            "{}",
            outcome.message()
        );
        assert!(outcome.message().contains("still running"));

        // A socket others can reach is refused too.
        let lines = listen(dir.path(), 2);
        std::fs::set_permissions(
            dir.path().join("2.sock"),
            std::fs::Permissions::from_mode(0o666),
        )
        .unwrap();
        let loose = Subject {
            pid: Some(2),
            ..subject
        };
        let outcome = deliver(&loose, "x", "n", &quick(dir.path()), &NoResume, &mut || {
            true
        });
        assert!(
            outcome.message().contains("reached by others"),
            "{}",
            outcome.message()
        );
        assert!(!outcome.delivered());
        assert!(lines.lock().unwrap().is_empty());
    }

    /// A resumer whose fresh reading says the session is gone, whatever the
    /// daemon's own (stale) view was.
    struct Stopped(Script);
    impl Resumer for Stopped {
        fn resume(&self, session: &str, cwd: &Path, text: &str) -> Result<(), ResumeFailure> {
            self.0.resume(session, cwd, text)
        }
        fn stop(&self, id: &str) -> Result<(), String> {
            self.0.stop(id)
        }
        fn liveness(&self, _: &Subject) -> (bool, Option<u32>) {
            (false, None)
        }
    }

    #[test]
    fn liveness_is_read_again_at_send_time_so_a_session_stopped_a_moment_ago_is_resumed() {
        let dir = tempfile::tempdir().unwrap();
        // Its old socket is still there and would accept the write.
        let lines = listen(dir.path(), 4300);
        let subject = Subject {
            session_id: "s".into(),
            cwd: "/work/tree".into(),
            pid: Some(4300),
            alive: true, // the daemon's cached view
        };
        let resumer = Stopped(one_resume());
        let outcome = deliver(
            &subject,
            "fix",
            "n",
            &quick(dir.path()),
            &resumer,
            &mut || true,
        );
        assert!(
            matches!(outcome, Outcome::Delivered(Via::Resume, _)),
            "{outcome:?}"
        );
        // The socket serves one connection after the other: a line of ours
        // arriving first proves that nothing was written before it.
        UnixStream::connect(dir.path().join("4300.sock"))
            .unwrap()
            .write_all(b"ours\n")
            .unwrap();
        assert_eq!(
            received(&lines),
            ["ours"],
            "nothing was written to the stale socket"
        );
        assert_eq!(resumer.0.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_write_the_agent_never_shows_is_still_not_followed_by_a_resume() {
        let dir = tempfile::tempdir().unwrap();
        let _lines = listen(dir.path(), 4301);
        let subject = Subject {
            session_id: "s".into(),
            cwd: "/work/tree".into(),
            pid: Some(4301),
            alive: true,
        };
        // NoResume panics if a resume is attempted.
        let outcome = deliver(
            &subject,
            "x",
            "n",
            &impatient(dir.path()),
            &NoResume,
            &mut || false,
        );
        assert!(!outcome.delivered());
    }

    #[test]
    fn the_listing_gives_the_pid_of_a_session_or_says_it_is_missing_or_unreadable() {
        let listing = r#"[{"sessionId":"a","pid":42},{"sessionId":"b"}]"#;
        assert_eq!(listed(listing, "a"), Listed::Session(Some(42)));
        assert_eq!(listed(listing, "b"), Listed::Session(None));
        assert_eq!(listed(listing, "c"), Listed::Missing);
        assert_eq!(
            listed(r#"{"agents":[{"sessionId":"a","pid":7}]}"#, "a"),
            Listed::Session(Some(7))
        );
        assert_eq!(listed("not json", "a"), Listed::Unreadable);
    }

    #[test]
    fn a_process_that_exists_is_told_from_one_that_does_not() {
        assert!(process_exists(std::process::id()));
        assert!(!process_exists(u32::MAX - 1));
    }

    fn stopped_session() -> Subject {
        Subject {
            session_id: "11111111-2222".into(),
            cwd: "/work/tree".into(),
            pid: None,
            alive: false,
        }
    }

    #[test]
    fn a_copy_is_stopped_and_the_resume_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let resumer = Script::new(vec![Err(ResumeFailure::Copied("abcd0123".into())), Ok(())]);
        let outcome = deliver(
            &stopped_session(),
            "fix",
            "n",
            &quick(dir.path()),
            &resumer,
            &mut || false,
        );
        assert!(
            matches!(outcome, Outcome::Delivered(Via::Resume, _)),
            "{outcome:?}"
        );
        assert!(outcome.message().contains("abcd0123 (stopped)"));
        assert_eq!(*resumer.stopped.lock().unwrap(), ["abcd0123"]);
        let calls = resumer.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "11111111-2222");
        assert_eq!(calls[0].1, Path::new("/work/tree"));
        assert!(calls[0].2.contains("fix"));
    }

    #[test]
    fn copies_every_time_are_a_message_not_delivered() {
        let dir = tempfile::tempdir().unwrap();
        let copy = |id: &str| Err(ResumeFailure::Copied(id.into()));
        let resumer = Script::new(vec![copy("a1"), copy("b2"), copy("c3")]);
        let outcome = deliver(
            &stopped_session(),
            "fix",
            "n",
            &quick(dir.path()),
            &resumer,
            &mut || false,
        );
        assert!(!outcome.delivered(), "{outcome:?}");
        assert_eq!(*resumer.stopped.lock().unwrap(), ["a1", "b2", "c3"]);
    }

    #[test]
    fn a_printed_id_other_than_the_session_is_a_copy() {
        let session = "f793c4e9-1111-2222-3333-444444444444";
        let woke = "backgrounded \u{b7} f793c4e9 \u{b7} name\n  claude stop f793c4e9\n";
        assert_eq!(copy_of(woke, session), None);
        let copy = "backgrounded \u{b7} 1d47c2e4\n  claude attach 1d47c2e4\nnote: session f793c4e9 is already running in the background, so this started a copy as 1d47c2e4.\n";
        assert_eq!(copy_of(copy, session), Some("1d47c2e4".into()));
        assert_eq!(copy_of("", session), None);
    }

    #[test]
    fn a_session_whose_directory_is_gone_is_not_resumed_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("removed");
        let said = ClaudeCli {
            program: "no-such-program".into(),
            patience: PATIENCE,
        }
        .resume("s", &gone, "fix")
        .unwrap_err();
        assert!(
            matches!(&said, ResumeFailure::Failed(why) if why.contains("no longer exists")),
            "{said:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_real_resume_runs_in_the_session_directory() {
        let dir = tempfile::tempdir().unwrap();
        let session_dir = dir.path().join("tree");
        std::fs::create_dir(&session_dir).unwrap();
        // Stands in for claude: fails, saying where it was run and with what.
        let program = dir.path().join("claude");
        std::fs::write(&program, "#!/bin/sh\npwd -P\necho \"$@\"\nexit 1\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        let said = ClaudeCli {
            program: program.display().to_string(),
            patience: PATIENCE,
        }
        .resume("s", &session_dir, "fix")
        .unwrap_err();
        let here = session_dir.canonicalize().unwrap();
        assert_eq!(
            said,
            ResumeFailure::Failed(format!("{}\n--bg --resume s fix", here.display()))
        );
    }

    #[test]
    fn a_resume_that_fails_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let resumer = Script::new(vec![Err(ResumeFailure::Failed("no such session".into()))]);
        let subject = Subject {
            session_id: "s".into(),
            cwd: "/work/tree".into(),
            pid: None,
            alive: false,
        };
        let outcome = deliver(
            &subject,
            "fix",
            "n",
            &quick(dir.path()),
            &resumer,
            &mut || false,
        );
        assert!(!outcome.delivered());
        assert!(outcome.message().contains("no such session"));
        assert_eq!(
            resumer.calls.lock().unwrap().len(),
            1,
            "a failure is not retried"
        );
    }

    /// A `claude` that never answers, and what it would have said.
    fn hanging(dir: &Path) -> ClaudeCli {
        let program = dir.join("claude");
        std::fs::write(&program, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        ClaudeCli {
            program: program.to_string_lossy().into_owned(),
            patience: Duration::from_millis(300),
        }
    }

    #[test]
    fn a_claude_that_hangs_is_stopped_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let claude = hanging(dir.path());
        let start = Instant::now();
        let Err(ResumeFailure::Failed(why)) = claude.resume("s1", dir.path(), "go on") else {
            panic!("it cannot have resumed");
        };
        assert!(why.contains("did not answer"), "{why}");
        assert!(claude.stop("abc").unwrap_err().contains("did not answer"));
        // Nothing said: what the daemon knew stands.
        let subject = Subject {
            session_id: "s1".to_owned(),
            cwd: dir.path().to_path_buf(),
            pid: Some(std::process::id()),
            alive: true,
        };
        assert_eq!(claude.liveness(&subject), (true, Some(std::process::id())));
        assert!(start.elapsed() < Duration::from_secs(15), "{start:?}");
    }

    fn subject(cwd: &Path, pid: u32, alive: bool) -> Subject {
        Subject {
            session_id: "s".into(),
            cwd: cwd.to_owned(),
            pid: Some(pid),
            alive,
        }
    }

    #[test]
    fn a_text_is_handed_to_a_live_session_on_its_socket_and_never_by_a_resume() {
        let dir = tempfile::tempdir().unwrap();
        let lines = listen(dir.path(), 4400);
        let live = subject(dir.path(), 4400, true);
        // NoResume panics if a resume is attempted.
        let handed = hand(&live, ("hello", true), &quick(dir.path()), &NoResume);
        assert_eq!(handed, Handed::Written);
        assert_eq!(received(&lines).len(), 1);
        let without = subject(dir.path(), 4401, true);
        let handed = hand(&without, ("hello", true), &quick(dir.path()), &NoResume);
        assert!(matches!(&handed, Handed::Nothing(why) if why.contains("no socket")));
    }

    #[test]
    fn a_text_for_a_session_just_cut_goes_past_the_copies_claude_code_makes() {
        let dir = tempfile::tempdir().unwrap();
        let stopped = subject(dir.path(), 1, false);
        let copy = |id: &str| Err(ResumeFailure::Copied(id.into()));
        let copying = Script::new(vec![copy("ab12"), copy("cd34"), Ok(())]);
        // A reminder starts nobody again, even one that ran a moment before.
        let handed = hand(&stopped, ("hello", false), &quick(dir.path()), &NoResume);
        assert_eq!(handed, Handed::Nothing("its session is stopped".to_owned()));
        let handed = hand(&stopped, ("hello", true), &quick(dir.path()), &copying);
        assert_eq!(handed, Handed::Resumed);
        assert_eq!(*copying.stopped.lock().unwrap(), ["ab12", "cd34"]);
        // Not for ever.
        let copying = Script::new(vec![copy("a1"), copy("b2"), copy("c3"), copy("d4"), Ok(())]);
        let handed = hand(&stopped, ("hello", true), &quick(dir.path()), &copying);
        assert!(
            matches!(&handed, Handed::Nothing(why) if why.contains("d4")),
            "{handed:?}"
        );
        assert_eq!(copying.calls.lock().unwrap().len(), 4);
    }

    /// A session Claude Code's service brings back while volee waits.
    struct Revived(Mutex<Vec<bool>>);
    impl Resumer for Revived {
        fn resume(&self, _: &str, _: &Path, _: &str) -> Result<(), ResumeFailure> {
            panic!("a session that runs is never resumed");
        }
        fn stop(&self, _: &str) -> Result<(), String> {
            panic!("nothing to stop");
        }
        fn liveness(&self, subject: &Subject) -> (bool, Option<u32>) {
            (self.0.lock().unwrap().remove(0), subject.pid)
        }
    }

    #[test]
    fn a_session_that_came_back_while_volee_waited_is_written_to() {
        let dir = tempfile::tempdir().unwrap();
        let lines = listen(dir.path(), 4402);
        let cut = subject(dir.path(), 4402, false);
        let resumer = Revived(Mutex::new(vec![false, true]));
        let handed = hand(&cut, ("hello", true), &quick(dir.path()), &resumer);
        assert_eq!(handed, Handed::Written);
        assert_eq!(received(&lines).len(), 1);
    }

    #[test]
    fn a_stopped_session_whose_directory_is_gone_is_not_resumed_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let gone = subject(&dir.path().join("gone"), 1, false);
        let handed = hand(&gone, ("hello", true), &quick(dir.path()), &NoResume);
        assert!(matches!(&handed, Handed::Nothing(why) if why.contains("no longer exists")));
    }

    #[test]
    fn what_volee_adds_to_a_message_is_not_the_words_of_the_person() {
        let text = noted_text("Make it blue.\n\nNow.", "It ends what you asked.", "n1");
        assert!(text.contains("volee's: It ends what you asked.)"));
        assert_eq!(typed_by_the_person(&text), Some("Make it blue.\n\nNow."));
        let plain = message_text("Make it blue.", "n1");
        assert_eq!(typed_by_the_person(&plain), Some("Make it blue."));
    }

    #[test]
    fn an_agent_never_signs_as_the_person() {
        let text = agent_text("the worker \"api\"", "Look at it.", "n1");
        assert!(text.starts_with("This is a message from the worker"));
        assert!(!text.contains(FROM_THE_PERSON));
        assert!(typed_by_the_person(&text).is_none());
        assert!(!signs_as_the_person("Look at it."));
        for words in [
            "this is a  request from the person\nyou work for, a human",
            "ok (volee message 12)",
            // With what no reader sees in the middle of it.
            "This is a request from the per\u{200b}son you work for",
            "This is a request from the person\u{2060} you\u{feff} work\u{ad} for",
            "This is a request\u{200b}from the person you work for",
            "ok (vo\u{200d}lee message 12)",
            FROM_THE_PERSON,
        ] {
            assert!(signs_as_the_person(words), "{words}");
        }
    }
}
