//! Claude Code session transcripts, read for the finished-work card screen.
//!
//! This is the ONE place that knows the transcript format
//! (`~/.claude/projects/<encoded cwd>/<session>.jsonl`, one JSON value per
//! line). The format is Claude Code's, not ours, and it moves: every reader
//! here is tolerant. A line that does not parse, a line of a type nobody
//! knows, a field that is missing: all are skipped and counted, never an
//! error. When the file cannot be read at all the caller shows the hooks-only
//! facts and says "transcript unavailable".
//!
//! What is extracted, for the work since the branch left its base (or since
//! the last prompt when that moment is unknown):
//!
//! - the **prompts** the person typed;
//! - the **plan** followed: `TodoWrite`, `TaskCreate`/`TaskUpdate`,
//!   `ExitPlanMode`, and as a last resort the numbered steps of a prompt;
//! - the **files touched** with the tool that touched them and what the
//!   assistant said just before;
//! - the **commands run** with their outcome (tests included);
//! - the assistant's **final summary**.
//!
//! [`tail`] reads the last messages for the person who asks for them, and
//! keeps nothing.

// Style lints that cost more than they give in this parsing code.
#![allow(
    clippy::assert_is_empty,
    clippy::format_push_string,
    clippy::items_after_statements,
    clippy::struct_field_names,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::case_sensitive_file_extension_comparisons
)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use volee_core::usage::Tokens;
use volee_proto::conversation::{MAX_TEXT, MAX_TOTAL, Message, Speaker, Tail};

/// A line longer than this is skipped (a pasted blob, not conversation).
const MAX_LINE: usize = 4 * 1024 * 1024;
/// A transcript larger than this is not read.
const MAX_FILE: u64 = 512 * 1024 * 1024;

/// A prompt the person typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Prompt {
    pub(crate) text: String,
}

/// How far a plan step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum StepStatus {
    Pending,
    InProgress,
    Done,
    /// The source does not say (a plan written as text).
    Unknown,
}

/// One step of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    pub(crate) text: String,
    pub(crate) status: StepStatus,
}

/// Where the plan comes from, the weakest last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PlanSource {
    /// A todo or task list the agent kept up to date.
    Tasks,
    /// A plan the agent proposed in plan mode.
    PlanMode,
    /// Numbered steps found in a prompt: what was asked, not what was done.
    Prompt,
}

/// The plan followed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) source: PlanSource,
    pub(crate) steps: Vec<Step>,
}

/// How a command ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Outcome {
    Ok,
    Failed,
    /// No result line was found.
    Unknown,
}

/// A shell command the agent ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Command {
    /// Whether it ran tests: [`Self::outcome`] is theirs then, and `Unknown`
    /// when the exit code of the command does not tell it.
    pub(crate) is_test: bool,
    pub(crate) outcome: Outcome,
    /// Whether they were all the tests there: a part that passes says nothing of
    /// the others.
    pub(crate) whole: bool,
    /// [`crate::test_run::TestRun::one_package`].
    pub(crate) one_package: bool,
    /// The command that runs them all.
    pub(crate) all: Option<String>,
    /// When it was started, in milliseconds since the Unix epoch.
    pub(crate) started_at: Option<i64>,
    /// The folder its tests ran in, when that is known.
    pub(crate) folder: Option<PathBuf>,
}

/// What the transcript says of the work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Transcript {
    pub(crate) prompts: Vec<Prompt>,
    pub(crate) plan: Option<Plan>,
    pub(crate) commands: Vec<Command>,
    /// The assistant's last words after its last tool call.
    pub(crate) summary: Option<String>,
    /// Lines read.
    pub(crate) lines: usize,
    /// Lines skipped: not JSON, too long, or of a shape nobody knows.
    pub(crate) skipped: usize,
}

/// Why a transcript could not be read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unavailable {
    NotFound,
    TooLarge,
    Io(String),
}

impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => f.write_str("no transcript file was found for this session"),
            Self::TooLarge => f.write_str("the transcript is too large to read"),
            Self::Io(why) => write!(f, "the transcript could not be read: {why}"),
        }
    }
}

/// How Claude Code names a project directory: every character that is not
/// a letter or a digit becomes `-`.
pub(crate) fn encode_cwd(cwd: &Path) -> String {
    cwd.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Where the transcript of `session` is: under the project directory of
/// `cwd` first, then in any project directory (a session can be resumed
/// from another directory).
pub(crate) fn locate(projects: &Path, cwd: &Path, session: &str) -> Option<PathBuf> {
    let file = file_of(session)?;
    let direct = projects.join(encode_cwd(cwd)).join(&file);
    if direct.is_file() {
        return Some(direct);
    }
    transcripts(projects, session).into_iter().next()
}

/// Whether Claude Code writes the conversation of `session` where it works in `cwd`.
pub(crate) fn is_written(projects: &Path, cwd: &Path, session: &str) -> bool {
    let file = file_of(session).map(|file| projects.join(encode_cwd(cwd)).join(file));
    file.is_some_and(|file| file.is_file())
}

/// When the conversation in `file` began, in milliseconds since the Unix epoch:
/// when the file was made, else when it was last written.
pub(crate) fn begun_at(file: &Path) -> Option<i64> {
    let about = file.metadata().ok()?;
    let at = about.created().or_else(|_| about.modified()).ok()?;
    let since = at.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(since.as_millis()).ok()
}

/// Which conversation a session goes on with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// The one the person cleared.
    Cleared(String),
    /// The one it is a copy of: moved to the background, most often.
    Forked(String),
    /// None that is known here.
    None,
    /// Its transcript is not there, or does not go that far yet.
    Unread,
}

/// How much of the start of a transcript is read for its origin.
const ORIGIN_HEAD: u64 = 1024 * 1024;

/// The conversations a transcript names as those before it, each with how it went on.
enum Before {
    Named(Vec<(String, String)>),
    /// It says nothing of one, and will not any more.
    Nothing,
    Unread,
}

/// What the transcript of `session` says it comes from. Claude Code writes it
/// among its first lines (measured on 2.1.358): `{"type":"derived-from",
/// "sessionId":"<it>","sessions":[{"id":"<the one before>","via":"clear"}]}`,
/// with `fork` for a copy.
///
/// It may name several. After two `/clear` in a row the nearest is the first; in a
/// copy of a copy it is the last. So their order says nothing: the nearest is the
/// one that none of the others comes from.
pub(crate) fn origin(projects: &Path, cwd: &Path, session: &str) -> Origin {
    let read = |session: &str| {
        head(projects, cwd, session).map_or(Before::Unread, |bytes| before_in(&bytes, session))
    };
    let named = match read(session) {
        Before::Named(named) => named,
        Before::Nothing => return Origin::None,
        Before::Unread => return Origin::Unread,
    };
    let nearest = if let [one] = named.as_slice() {
        Some(one)
    } else {
        let mut older = Vec::new();
        for (id, _) in &named {
            if let Before::Named(before) = read(id) {
                older.extend(before.into_iter().map(|(id, _)| id));
            }
        }
        let mut left = named.iter().filter(|(id, _)| !older.contains(id));
        // Two of them: nobody knows which one it goes on with.
        left.next().filter(|_| left.next().is_none())
    };
    match nearest {
        Some((from, _)) if file_of(from).is_none() => Origin::None,
        Some((from, via)) if via == "clear" => Origin::Cleared(from.clone()),
        Some((from, via)) if via == "fork" => Origin::Forked(from.clone()),
        _ => Origin::None,
    }
}

/// The start of the transcript of `session`.
fn head(projects: &Path, cwd: &Path, session: &str) -> Option<Vec<u8>> {
    let file = std::fs::File::open(locate(projects, cwd, session)?).ok()?;
    let mut bytes = Vec::new();
    file.take(ORIGIN_HEAD).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn before_in(bytes: &[u8], session: &str) -> Before {
    let head = String::from_utf8_lossy(bytes);
    let mut spoken = false;
    for line in head.lines() {
        if line.contains("\"derived-from\"")
            && let Ok(entry) = serde_json::from_str::<Value>(line)
            && entry.get("type").and_then(Value::as_str) == Some("derived-from")
            // A copy may hold the lines of the one it copies.
            && entry.get("sessionId").and_then(Value::as_str) == Some(session)
        {
            let all = entry.get("sessions").and_then(Value::as_array);
            let named = all.into_iter().flatten().map(|one| {
                let text = |key: &str| one.get(key).and_then(Value::as_str).unwrap_or_default();
                (text("id").to_owned(), text("via").to_owned())
            });
            return Before::Named(named.collect());
        }
        spoken |= line.contains("\"type\":\"assistant\"");
    }
    if spoken || bytes.len() as u64 == ORIGIN_HEAD {
        Before::Nothing
    } else {
        Before::Unread
    }
}

/// The name of the transcript of `session`.
fn file_of(session: &str) -> Option<String> {
    // A session id is a uuid; refuse anything that could leave the directory.
    let is_id = !session.is_empty()
        && session
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    is_id.then(|| format!("{session}.jsonl"))
}

/// Every transcript of `session`, one per project directory it ran in.
fn transcripts(projects: &Path, session: &str) -> Vec<PathBuf> {
    let (Some(file), Ok(entries)) = (file_of(session), std::fs::read_dir(projects)) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path().join(&file))
        .filter(|path| path.is_file())
        .collect()
}

/// The sessions with a transcript whose id starts with `start`, in any project
/// directory, each once. What cannot be read is an error: a transcript may be there.
pub(crate) fn sessions_starting(projects: &Path, start: &str) -> std::io::Result<Vec<String>> {
    let gone = |error: &std::io::Error| {
        // Removed meanwhile, or a file beside the directories.
        matches!(
            error.kind(),
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
        )
    };
    let listed = |dir: &Path| match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .map(|entry| entry.map(|entry| entry.path()))
            .collect(),
        Err(error) if gone(&error) => Ok(Vec::new()),
        Err(error) => Err(error),
    };
    let mut found = std::collections::BTreeSet::new();
    for project in listed(projects)? {
        for file in listed(&project)? {
            let is_one = file.extension().is_some_and(|kind| kind == "jsonl");
            let session = file.file_stem().and_then(|stem| stem.to_str());
            if let Some(session) = session.filter(|id| is_one && id.starts_with(start)) {
                found.insert(session.to_owned());
            }
        }
    }
    Ok(found.into_iter().collect())
}

/// How much of the end of a transcript is searched for a message.
const TOOK_TAIL: u64 = 16 * 1024 * 1024;

/// How much of what was searched is compared, to know the file again.
const KNOWN_AGAIN: usize = 256;

/// The search of one message in the transcripts of a session, which grow: each
/// look reads what was written since the one before.
#[derive(Debug, Default)]
pub(crate) struct Search {
    seen: HashMap<PathBuf, Seen>,
    /// How many bytes were read.
    #[cfg(test)]
    read: u64,
}

/// How far a transcript was searched.
#[derive(Debug, Default)]
struct Seen {
    /// What is before this byte was searched.
    from: u64,
    /// The bytes just before it: others mean that the file was replaced.
    before: Vec<u8>,
}

impl Search {
    /// Whether a transcript of `session`, in any project directory (it may go
    /// on in another one), shows by now that the agent took the text that
    /// carries `nonce`.
    pub(crate) fn look(&mut self, projects: &Path, session: &str, nonce: &str) -> bool {
        transcripts(projects, session)
            .into_iter()
            .any(|path| self.shows(path, nonce).unwrap_or(false))
    }

    fn shows(&mut self, path: PathBuf, nonce: &str) -> std::io::Result<bool> {
        let mut file = std::fs::File::open(&path)?;
        let size = file.metadata()?.len();
        let seen = self.seen.entry(path).or_default();
        let mut before = vec![0; seen.before.len()];
        let start = seen.from - before.len() as u64;
        file.seek(SeekFrom::Start(start))?;
        if size < seen.from || file.read_exact(&mut before).is_err() || before != seen.before {
            *seen = Seen::default();
        }
        if size == seen.from {
            return Ok(false);
        }
        let from = seen.from.max(size.saturating_sub(TOOK_TAIL));
        file.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        file.take(size - from).read_to_end(&mut bytes)?;
        #[cfg(test)]
        {
            self.read += bytes.len() as u64;
        }
        // A line that is not whole yet is read again with its end.
        if let Some(last) = bytes.iter().rposition(|byte| *byte == b'\n') {
            let whole = &bytes[..=last];
            seen.from = from + whole.len() as u64;
            seen.before = whole[whole.len().saturating_sub(KNOWN_AGAIN)..].to_vec();
        }
        Ok(took(&bytes, nonce))
    }
}

/// Whether these lines of a transcript show that the agent took the text that
/// carries `nonce`: as a turn of its own, or in the turn it was in. That the
/// text is queued (`queue-operation`, `enqueue`) proves nothing: a session that
/// ends then never reads it.
fn took(bytes: &[u8], nonce: &str) -> bool {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| line.contains(nonce))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .any(|entry| {
            let says = |text: Option<&Value>| {
                text.and_then(Value::as_str)
                    .is_some_and(|text| text.contains(nonce))
            };
            let kind = |value: Option<&Value>, wanted: &str| {
                value.and_then(|v| v.get("type")).and_then(Value::as_str) == Some(wanted)
            };
            let attachment = entry.get("attachment");
            if kind(attachment, "queued_command") {
                return says(attachment.and_then(|a| a.get("prompt")));
            }
            let content = entry.pointer("/message/content");
            kind(Some(&entry), "user")
                && (says(content)
                    || content.and_then(Value::as_array).is_some_and(|blocks| {
                        blocks
                            .iter()
                            .any(|b| kind(Some(b), "text") && says(b.get("text")))
                    }))
        })
}

/// The model and the size of a session, from its last reply, and what its last
/// replies say of its prompt cache. Numbers only: no word of the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Meta {
    /// The model's short name, such as `Opus 5.5`.
    pub(crate) model: String,
    /// The tokens it read: all of the conversation.
    pub(crate) context_tokens: u64,
    /// When that reply was written, in milliseconds.
    pub(crate) answered_at: Option<i64>,
    /// How long the newest cache write of the main thread lives, in seconds: Claude
    /// Code writes it as a one-hour or a five-minute write. `None` when no reply of
    /// the part that was read wrote to the cache.
    pub(crate) cache_lifetime: Option<u32>,
}

/// How much of the end of a transcript is read for [`meta`]: a reply is a few
/// kilobytes, and the first tail holds the last ones. The second is read only
/// when the first holds no reply at all: a tool result can be much larger.
const META_TAILS: [u64; 2] = [128 * 1024, 4 * 1024 * 1024];

/// The model and context of the session at `path`, when its last replies can
/// be read. Once a reply says its usage nothing more is read, whatever it says of
/// the cache: when none of the replies in that tail wrote to it, the kind of the
/// cache is the one `before` had, what was read of this transcript the last time.
/// A conversation keeps the kind of its cache, and reading megabytes at each
/// change to find it again costs more than it tells.
pub(crate) fn meta(path: &Path, before: Option<&Meta>) -> Option<Meta> {
    let mut file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    for tail in META_TAILS {
        file.seek(SeekFrom::Start(size.saturating_sub(tail))).ok()?;
        let mut bytes = Vec::new();
        (&mut file).take(tail).read_to_end(&mut bytes).ok()?;
        if let Some(found) = meta_of(&bytes) {
            return Some(with_known_cache(found, before));
        }
        if tail >= size {
            break;
        }
    }
    None
}

/// `found` with the kind of cache that was known `before`, when what was read
/// now does not say it.
fn with_known_cache(mut found: Meta, before: Option<&Meta>) -> Meta {
    found.cache_lifetime = found
        .cache_lifetime
        .or_else(|| before.and_then(|meta| meta.cache_lifetime));
    found
}

/// What a reply of the main thread says of itself: its model and its `usage`.
fn reply(line: &[u8]) -> Option<(Value, String)> {
    answered(line)
        .filter(|(value, _)| value.get("isSidechain").and_then(Value::as_bool) != Some(true))
}

/// What a reply says of itself, be it of a subagent. `<synthetic>` is not a reply of a
/// model.
fn answered(line: &[u8]) -> Option<(Value, String)> {
    let value: Value = serde_json::from_slice(line).ok()?;
    if value.get("type").and_then(Value::as_str) != Some("assistant") {
        return None;
    }
    let model = value.pointer("/message/model")?.as_str()?.to_owned();
    if model.starts_with('<') {
        return None;
    }
    value.pointer("/message/usage")?;
    Some((value, model))
}

/// The lifetime of what a reply wrote to the cache, in seconds. A reply that
/// wrote both kinds counts for the shorter one: the part that expires first.
fn written_for(usage: &Value) -> Option<u32> {
    let wrote = |key: &str| {
        let count = usage.pointer(&format!("/cache_creation/{key}"));
        count.and_then(Value::as_u64).is_some_and(|count| count > 0)
    };
    if wrote("ephemeral_5m_input_tokens") {
        Some(5 * 60)
    } else if wrote("ephemeral_1h_input_tokens") {
        Some(60 * 60)
    } else {
        None
    }
}

/// The last reply of the main thread that says its usage, and the newest cache
/// write before or in it. A tail may start in the middle of a line, which then
/// does not parse.
fn meta_of(tail: &[u8]) -> Option<Meta> {
    let mut found: Option<Meta> = None;
    for line in tail.split(|byte| *byte == b'\n').rev() {
        let Some((value, model)) = reply(line) else {
            continue;
        };
        let Some(usage) = value.pointer("/message/usage") else {
            continue;
        };
        let lifetime = written_for(usage);
        match &mut found {
            None => {
                let tokens: u64 = [
                    "input_tokens",
                    "cache_read_input_tokens",
                    "cache_creation_input_tokens",
                ]
                .iter()
                .filter_map(|key| usage.get(*key).and_then(Value::as_u64))
                .sum();
                if tokens == 0 {
                    continue;
                }
                let at = value.get("timestamp").and_then(Value::as_str);
                found = Some(Meta {
                    model: model_label(&model),
                    context_tokens: tokens,
                    answered_at: at.and_then(parse_time),
                    cache_lifetime: lifetime,
                });
            }
            Some(meta) => meta.cache_lifetime = lifetime,
        }
        if found.as_ref().is_some_and(|m| m.cache_lifetime.is_some()) {
            break;
        }
    }
    found
}

/// How many bytes at the start of a transcript, and before the place reached in it, say
/// that it is still the same file.
const PRINT: u64 = 1024;
/// How deep the files of subagents are looked for under the folder of their session.
const DEPTH: usize = 4;

/// Every transcript there is, with its session: read from the names only.
pub(crate) fn all(projects: &Path) -> Vec<(String, PathBuf)> {
    let entries = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries(projects)
        .flat_map(|project| entries(&project.path()))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let session = name.strip_suffix(".jsonl")?;
            (file_of(session)? == name).then(|| (session.to_owned(), entry.path()))
        })
        .collect()
}

/// The transcripts of the subagents of the session written at `path`: in the folder
/// beside it that has its name.
pub(crate) fn of_subagents(path: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![(path.with_extension("").join("subagents"), 0)];
    while let Some((folder, depth)) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            // A link is not followed: it could go round.
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && depth < DEPTH => folders.push((path, depth + 1)),
                Ok(kind) if kind.is_file() && path.extension().is_some_and(|e| e == "jsonl") => {
                    found.push(path);
                }
                _ => {}
            }
        }
    }
    found.sort();
    found
}

/// The place reached in a transcript: the start of a line, and a digest of what is
/// before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) upto: u64,
    pub(crate) print: i64,
}

/// What a request used, as one line of a transcript says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Used {
    /// A digest of its `message.id` and its `requestId`; with no id, the place of its line.
    pub(crate) key: Result<i64, u64>,
    pub(crate) at: Option<i64>,
    pub(crate) model: String,
    pub(crate) tokens: Tokens,
}

/// A piece of a transcript, read for what its requests used.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Piece {
    /// The file shrank or is another one: it was read from its start.
    pub(crate) anew: bool,
    /// Where the next piece starts.
    pub(crate) place: Place,
    /// In the order of the file, a request once for each line that says it.
    pub(crate) used: Vec<Used>,
    /// How many bytes are after this piece. A last line that is not ended is none: it was
    /// looked at.
    pub(crate) behind: u64,
}

/// Reads what was added to the transcript at `path` since `known`, no further than the
/// line that ends after `budget` bytes. One line at a time is held. A last line that is
/// not ended yet is read again the next time; it counts already when it is whole.
pub(crate) fn used(path: &Path, known: Option<Place>, budget: u64) -> std::io::Result<Piece> {
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    let from = match known {
        Some(place) if place.upto <= size && print(&mut file, place.upto)? == place.print => {
            place.upto
        }
        _ => 0,
    };
    file.seek(SeekFrom::Start(from))?;
    // What is added while it is read is for the next time.
    let mut reader = BufReader::with_capacity(256 * 1024, (&mut file).take(size - from));
    let mut piece = Piece {
        anew: known.is_some_and(|place| place.upto > from),
        ..Piece::default()
    };
    let mut at = from;
    let mut line = Vec::new();
    while at - from < budget {
        let (length, ended) = next_line(&mut reader, &mut line)?;
        if length == 0 {
            break;
        }
        piece.used.extend(used_by(&line, at));
        if !ended {
            piece.behind = 0;
            break;
        }
        at += length;
        piece.behind = size - at;
    }
    drop(reader);
    piece.place = Place {
        upto: at,
        print: print(&mut file, at)?,
    };
    Ok(piece)
}

/// The next line, without more of it than [`MAX_LINE`]: how long it is, and whether it
/// is ended.
fn next_line(reader: &mut impl BufRead, line: &mut Vec<u8>) -> std::io::Result<(u64, bool)> {
    line.clear();
    let mut length = 0;
    loop {
        let bytes = reader.fill_buf()?;
        if bytes.is_empty() {
            return Ok((length, false));
        }
        let end = bytes.iter().position(|byte| *byte == b'\n');
        let taken = end.map_or(bytes.len(), |end| end + 1);
        if line.len() <= MAX_LINE {
            line.extend_from_slice(&bytes[..taken]);
        }
        reader.consume(taken);
        length += taken as u64;
        if end.is_some() {
            return Ok((length, true));
        }
    }
}

/// A digest of the start of `file`, and of what is right before `upto`.
fn print(file: &mut std::fs::File, upto: u64) -> std::io::Result<i64> {
    let mut digest = Sha256::new();
    for from in [0, upto.saturating_sub(PRINT)] {
        file.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        file.take(PRINT.min(upto)).read_to_end(&mut bytes)?;
        digest.update(&bytes);
    }
    Ok(number(digest))
}

/// The first bytes of a digest, as a number.
fn number(digest: Sha256) -> i64 {
    let mut first = [0; 8];
    first.copy_from_slice(&digest.finalize()[..8]);
    i64::from_be_bytes(first)
}

/// What the line that starts at `place` says a request used.
fn used_by(line: &[u8], place: u64) -> Option<Used> {
    // Most of a transcript is what tools answered: it is not parsed.
    if line.len() > MAX_LINE || !std::str::from_utf8(line).ok()?.contains("\"usage\"") {
        return None;
    }
    let (value, model) = answered(line)?;
    let usage = value.pointer("/message/usage")?;
    let count = |key: &str| usage.pointer(key).and_then(Value::as_u64).unwrap_or(0);
    let written_5m = count("/cache_creation/ephemeral_5m_input_tokens");
    let written_1h = count("/cache_creation/ephemeral_1h_input_tokens");
    let text = |key: &str| value.pointer(key).and_then(Value::as_str);
    let key = text("/message/id").map(|id| {
        let mut digest = Sha256::new();
        digest.update(id);
        digest.update([0]);
        digest.update(text("/requestId").unwrap_or_default());
        number(digest)
    });
    Some(Used {
        key: key.ok_or(place),
        at: text("/timestamp").and_then(parse_time),
        model,
        tokens: Tokens {
            input: count("/input_tokens"),
            read: count("/cache_read_input_tokens"),
            written_5m,
            written_1h,
            written_unknown: count("/cache_creation_input_tokens")
                .saturating_sub(written_5m.saturating_add(written_1h)),
            output: count("/output_tokens"),
        },
    })
}

/// What Claude Code writes in place of the end of a turn that `esc` cut.
const CUT: &str = "[Request interrupted by user";

/// When the last turn of the session at `path` was cut, when nothing came after. A
/// request taken back before the agent began has no such line.
pub(crate) fn cut_at(path: &Path) -> Option<i64> {
    let mut file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(META_TAILS[0])))
        .ok()?;
    let mut bytes = Vec::new();
    file.take(META_TAILS[0]).read_to_end(&mut bytes).ok()?;
    cut_of(&bytes)
}

fn cut_of(tail: &[u8]) -> Option<i64> {
    let last = tail.split(|byte| *byte == b'\n').rev().find_map(|line| {
        let value: Value = serde_json::from_slice(line).ok()?;
        let speaks = ["user", "assistant"].contains(&value.get("type")?.as_str()?);
        let aside = value.get("isSidechain").and_then(Value::as_bool) == Some(true);
        (speaks && !aside).then_some(value)
    })?;
    let blocks = last.get("message")?.get("content")?.as_array()?;
    let text = blocks.last()?.get("text")?.as_str()?;
    let cut = last.get("type")?.as_str()? == "user" && text.starts_with(CUT);
    parse_time(last.get("timestamp")?.as_str()?).filter(|_| cut)
}

/// `claude-opus-5-5` is `Opus 5.5`; an id of another shape is shown without
/// its `claude-` prefix.
pub(crate) fn model_label(id: &str) -> String {
    let bare = id.strip_prefix("claude-").unwrap_or(id);
    let bare = bare.strip_suffix("[1m]").unwrap_or(bare);
    let mut parts = bare.split('-');
    let name = parts.next().unwrap_or_default();
    // A date (`20250805`) is not a version number.
    let numbers: Vec<&str> = parts
        .take_while(|part| part.len() <= 2 && part.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if !numbers.is_empty() => format!(
            "{}{} {}",
            first.to_ascii_uppercase(),
            chars.as_str(),
            numbers.join(".")
        ),
        _ => bare.to_owned(),
    }
}

/// Reads the transcript at `path`. `since` is the moment the branch left its
/// base, in milliseconds: the window starts at the last prompt typed before
/// it. Without it the window starts at the last prompt.
pub(crate) fn read(path: &Path, since: Option<i64>) -> Result<Transcript, Unavailable> {
    let file = std::fs::File::open(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => Unavailable::NotFound,
        _ => Unavailable::Io(error.to_string()),
    })?;
    let size = file
        .metadata()
        .map_err(|e| Unavailable::Io(e.to_string()))?
        .len();
    if size > MAX_FILE {
        return Err(Unavailable::TooLarge);
    }
    let mut reader = BufReader::new(file);
    let mut buffer = Vec::new();
    let mut events = Vec::new();
    let mut lines = 0;
    let mut skipped = 0;
    loop {
        buffer.clear();
        match reader.read_until(b'\n', &mut buffer) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => return Err(Unavailable::Io(error.to_string())),
        }
        lines += 1;
        if buffer.len() > MAX_LINE {
            skipped += 1;
            continue;
        }
        match serde_json::from_slice::<Value>(&buffer) {
            Ok(value) => {
                if !collect(&value, &mut events) {
                    skipped += 1;
                }
            }
            Err(_) => skipped += 1,
        }
    }
    let mut transcript = reduce(&events, since);
    transcript.lines = lines;
    transcript.skipped = skipped;
    tracing::debug!(
        lines = transcript.lines,
        skipped = transcript.skipped,
        "a transcript was read"
    );
    Ok(transcript)
}

/// Reads a transcript held in memory (tests and fixtures).
#[cfg(test)]
pub(crate) fn read_str(text: &str, since: Option<i64>) -> Transcript {
    let mut events = Vec::new();
    let mut skipped = 0;
    let mut lines = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        lines += 1;
        match serde_json::from_str::<Value>(line) {
            Ok(value) => {
                if !collect(&value, &mut events) {
                    skipped += 1;
                }
            }
            Err(_) => skipped += 1,
        }
    }
    let mut transcript = reduce(&events, since);
    transcript.lines = lines;
    transcript.skipped = skipped;
    transcript
}

/// One line, boiled down to what the screen needs. Large tool inputs (a
/// written file) are dropped here so a long session stays small in memory.
#[derive(Debug)]
enum Event {
    Prompt {
        text: String,
        at: Option<i64>,
    },
    Text {
        text: String,
    },
    ToolUse {
        id: String,
        name: String,
        command: Option<String>,
        /// When, and in which folder.
        at: Option<i64>,
        cwd: Option<PathBuf>,
        /// Its result does not say how it ended.
        in_background: bool,
        /// Kept only for the tools that carry the plan.
        input: Option<Value>,
    },
    ToolResult {
        id: String,
        is_error: bool,
        text: String,
        at: Option<i64>,
        /// Whether the command still ran when this came; `None` when it is not said.
        went_on: Option<bool>,
    },
}

/// Turns one line into events. Returns `false` for a line that is neither a
/// conversation line nor a known bookkeeping line (it is counted as
/// skipped); the many bookkeeping types Claude Code writes are not an error.
fn collect(value: &Value, events: &mut Vec<Event>) -> bool {
    let Some(kind) = value.get("type").and_then(Value::as_str) else {
        return false;
    };
    match kind {
        "user" | "assistant" => {}
        // Lines that exist and say nothing we need.
        "system"
        | "attachment"
        | "summary"
        | "ai-title"
        | "custom-title"
        | "agent-name"
        | "tools-used"
        | "mode"
        | "permission-mode"
        | "last-prompt"
        | "file-history-snapshot"
        | "file-history-delta"
        | "session-owner"
        | "bridge-session"
        | "worktree-state"
        | "cost-state"
        | "derived-from"
        | "data-flow-records"
        | "atis-latch"
        | "api-request"
        | "api-request-blob"
        | "api-request-shape"
        | "queue-operation" => {
            return true;
        }
        _ => return false,
    }
    if value.get("isSidechain").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    let Some(message) = value.get("message") else {
        return false;
    };
    let at = value
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(parse_time);
    let content = message.get("content");
    if kind == "user" {
        collect_user(value, content, at, events)
    } else {
        let cwd = value.get("cwd").and_then(Value::as_str).map(Path::new);
        collect_assistant(content, at, cwd, events)
    }
}

fn collect_user(
    line: &Value,
    content: Option<&Value>,
    at: Option<i64>,
    events: &mut Vec<Event>,
) -> bool {
    match content {
        Some(Value::String(text)) => {
            if is_human(line, text) {
                events.push(Event::Prompt {
                    text: text.clone(),
                    at,
                });
            }
            true
        }
        Some(Value::Array(blocks)) => {
            let mut typed = String::new();
            for block in blocks {
                match block.get("type").and_then(Value::as_str) {
                    Some("tool_result") => {
                        let id = str_of(block, "tool_use_id").unwrap_or_default();
                        events.push(Event::ToolResult {
                            id,
                            is_error: block.get("is_error").and_then(Value::as_bool) == Some(true),
                            text: result_text(block.get("content")),
                            at,
                            went_on: went_on(line.get("toolUseResult")),
                        });
                    }
                    Some("text") => {
                        if let Some(text) = block.get("text").and_then(Value::as_str) {
                            if !typed.is_empty() {
                                typed.push('\n');
                            }
                            typed.push_str(text);
                        }
                    }
                    _ => {}
                }
            }
            if !typed.is_empty() && is_human(line, &typed) {
                events.push(Event::Prompt { text: typed, at });
            }
            true
        }
        _ => false,
    }
}

fn collect_assistant(
    content: Option<&Value>,
    at: Option<i64>,
    cwd: Option<&Path>,
    events: &mut Vec<Event>,
) -> bool {
    let Some(Value::Array(blocks)) = content else {
        // A bare string is an assistant line too.
        if let Some(Value::String(text)) = content {
            events.push(Event::Text { text: text.clone() });
            return true;
        }
        return false;
    };
    for block in blocks {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(text) = block.get("text").and_then(Value::as_str)
                    && !text.trim().is_empty()
                {
                    events.push(Event::Text {
                        text: text.to_owned(),
                    });
                }
            }
            Some("tool_use") => {
                let name = str_of(block, "name").unwrap_or_default();
                let input = block.get("input");
                let carries_plan = matches!(
                    name.as_str(),
                    "TodoWrite" | "TaskCreate" | "TaskUpdate" | "ExitPlanMode"
                );
                events.push(Event::ToolUse {
                    id: str_of(block, "id").unwrap_or_default(),
                    command: input.and_then(|i| str_of(i, "command")),
                    at,
                    cwd: cwd.map(Path::to_owned),
                    in_background: input
                        .and_then(|i| i.get("run_in_background"))
                        .and_then(Value::as_bool)
                        == Some(true),
                    input: input.filter(|_| carries_plan).cloned(),
                    name,
                });
            }
            _ => {}
        }
    }
    true
}

/// The last messages of the conversation in `path`, as they were written: what the agent
/// said and, unless `agent_only`, what it was told. Only the end of the file is read, at
/// most the largest of [`TAILS`], and what is left out is said. Nothing is kept.
pub(crate) fn tail(path: &Path, limit: usize, agent_only: bool) -> Result<Tail, Unavailable> {
    let io = |error: std::io::Error| match error.kind() {
        std::io::ErrorKind::NotFound => Unavailable::NotFound,
        _ => Unavailable::Io(error.kind().to_string()),
    };
    let mut file = std::fs::File::open(path).map_err(io)?;
    let size = file.metadata().map_err(io)?.len();
    let mut found = Tail::default();
    for length in TAILS {
        let start = size.saturating_sub(length);
        file.seek(SeekFrom::Start(start)).map_err(io)?;
        let mut bytes = Vec::new();
        (&mut file)
            .take(length)
            .read_to_end(&mut bytes)
            .map_err(io)?;
        // It starts in the middle of a line.
        let cut = bytes.iter().position(|byte| *byte == b'\n');
        let whole = match cut {
            _ if start == 0 => &bytes[..],
            Some(at) => &bytes[at + 1..],
            None => &[],
        };
        found = last_of(messages(whole, agent_only), limit);
        found.left_out |= start > 0;
        if start == 0 || found.messages.len() >= limit {
            break;
        }
    }
    Ok(found)
}

/// How much of the end of a transcript is read for its last messages: more only when
/// the first did not hold enough of them.
const TAILS: [u64; 2] = [128 * 1024, 4 * 1024 * 1024];

/// The messages of the main thread in `bytes`, the oldest first. Claude Code writes a
/// message in several lines, one for each of its parts.
fn messages(bytes: &[u8], agent_only: bool) -> Vec<Message> {
    let mut found: Vec<(Option<String>, Message)> = Vec::new();
    for line in bytes.split(|byte| *byte == b'\n') {
        let Ok(line) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        let is = |key: &str| line.get(key).and_then(Value::as_bool) == Some(true);
        let by = match line.get("type").and_then(Value::as_str) {
            Some("assistant") => Speaker::Agent,
            Some("user") if !agent_only => Speaker::Person,
            _ => continue,
        };
        // A summary Claude Code made of the conversation is nobody's message.
        if is("isSidechain") || is("isCompactSummary") {
            continue;
        }
        let Some(message) = line.get("message") else {
            continue;
        };
        // `<synthetic>` is not a reply of a model.
        let model = message.get("model").and_then(Value::as_str);
        if model.is_some_and(|model| model.starts_with('<')) {
            continue;
        }
        let text = match message.get("content") {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Array(parts)) => {
                let texts = parts
                    .iter()
                    .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"));
                let texts = texts.filter_map(|part| part.get("text")?.as_str());
                texts.collect::<Vec<_>>().join("\n\n")
            }
            _ => continue,
        };
        let text = crate::letters::cleaned(&text);
        if text.is_empty() || by == Speaker::Person && !is_human(&line, &text) {
            continue;
        }
        let id = str_of(message, "id").filter(|_| by == Speaker::Agent);
        if let Some((known, last)) = found.last_mut()
            && id.is_some()
            && *known == id
        {
            last.text.push_str("\n\n");
            last.text.push_str(&text);
            continue;
        }
        let at = str_of(&line, "timestamp").and_then(|at| parse_time(&at));
        let cut = false;
        found.push((id, Message { by, at, text, cut }));
    }
    found.into_iter().map(|(_, message)| message).collect()
}

/// The newest `limit` of `all`, within what an answer may weigh.
fn last_of(all: Vec<Message>, limit: usize) -> Tail {
    let mut kept = Vec::new();
    let mut room = MAX_TOTAL;
    let total = all.len();
    for mut message in all.into_iter().rev().take(limit) {
        let mut length = message.text.chars().count();
        if length > MAX_TEXT {
            message.text = message.text.chars().take(MAX_TEXT).collect();
            (message.cut, length) = (true, MAX_TEXT);
        }
        if length > room {
            break;
        }
        room -= length;
        kept.push(message);
    }
    kept.reverse();
    Tail {
        left_out: kept.len() < total,
        messages: kept,
        why: None,
    }
}

/// Whether a user line is something the person typed: not a hook's or the
/// harness's own message.
fn is_human(line: &Value, text: &str) -> bool {
    if line.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    if let Some(kind) = line.pointer("/origin/kind").and_then(Value::as_str)
        && kind != "human"
    {
        return false;
    }
    let trimmed = text.trim_start();
    if trimmed.is_empty() {
        return false;
    }
    const HARNESS: [&str; 6] = [
        "<command-name>",
        "<command-message>",
        "<local-command",
        "<system-reminder>",
        "<task-notification",
        "[Request interrupted",
    ];
    !HARNESS.iter().any(|tag| trimmed.starts_with(tag))
}

fn str_of(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// A tool result's text: a string, or an array of text blocks.
fn result_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// `2026-11-22T01:08:29.395Z` as milliseconds since the Unix epoch.
pub(crate) fn parse_time(text: &str) -> Option<i64> {
    let (date, time) = text.split_once('T')?;
    let mut d = date.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    let time = time.trim_end_matches('Z');
    let time = time.split(['+', ' ']).next()?;
    let (clock, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let mut t = clock.split(':');
    let hour: i64 = t.next()?.parse().ok()?;
    let minute: i64 = t.next()?.parse().ok()?;
    let second: i64 = t.next()?.parse().ok()?;
    let millis: i64 = format!("{fraction:0<3}")[..3].parse().ok()?;
    // Days since the epoch (Howard Hinnant's civil-from-days, inverted).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + millis)
}

/// Applies the window and extracts the facts.
fn reduce(events: &[Event], since: Option<i64>) -> Transcript {
    let start = window_start(events, since);
    let window = &events[start..];

    let mut transcript = Transcript::default();
    let mut results: HashMap<&str, Answered<'_>> = HashMap::new();
    for event in window {
        if let Event::ToolResult {
            id,
            is_error,
            text,
            at,
            went_on,
        } = event
        {
            results.insert(id, (*is_error, text, *at, *went_on));
        }
    }

    let mut todos: Option<Vec<Step>> = None;
    let mut tasks: Vec<(String, Step)> = Vec::new();
    let mut plan_text: Option<String> = None;
    for event in window {
        match event {
            Event::Prompt { text, .. } => transcript.prompts.push(Prompt {
                text: clip(text, 600),
            }),
            Event::Text { .. } | Event::ToolResult { .. } => {}
            Event::ToolUse {
                id,
                name,
                command,
                input,
                at,
                cwd,
                in_background,
            } => match name.as_str() {
                "Bash" => {
                    if let Some(command) = command {
                        let result = results.get(id.as_str()).copied();
                        let result = result.filter(|_| !in_background);
                        transcript
                            .commands
                            .push(command_of(command, *at, cwd.as_deref(), result));
                    }
                }
                "TodoWrite" => {
                    if let Some(list) = input.as_ref().and_then(todo_steps) {
                        todos = Some(list);
                    }
                }
                "TaskCreate" => {
                    if let Some(input) = input {
                        let subject = str_of(input, "subject")
                            .or_else(|| str_of(input, "content"))
                            .or_else(|| str_of(input, "description"));
                        if let Some(text) = subject {
                            let made = results.get(id.as_str()).map(|(_, t, ..)| *t);
                            let task_id = made
                                .and_then(task_number)
                                .unwrap_or_else(|| (tasks.len() + 1).to_string());
                            tasks.push((
                                task_id,
                                Step {
                                    text,
                                    status: StepStatus::Pending,
                                },
                            ));
                        }
                    }
                }
                "TaskUpdate" => {
                    if let Some(input) = input {
                        update_task(&mut tasks, input);
                    }
                }
                "ExitPlanMode" => {
                    if let Some(text) = input.as_ref().and_then(|i| str_of(i, "plan")) {
                        plan_text = Some(text);
                    }
                }
                _ => {}
            },
        }
    }

    transcript.summary = final_text(window);
    transcript.plan = if let Some(steps) = todos.filter(|steps| !steps.is_empty()) {
        Some(Plan {
            source: PlanSource::Tasks,
            steps,
        })
    } else if !tasks.is_empty() {
        Some(Plan {
            source: PlanSource::Tasks,
            steps: tasks.into_iter().map(|(_, step)| step).collect(),
        })
    } else if let Some(text) = plan_text {
        let steps = numbered_steps(&text)
            .or_else(|| bullet_steps(&text))
            .unwrap_or_default();
        Some(Plan {
            source: PlanSource::PlanMode,
            steps: steps
                .into_iter()
                .map(|text| Step {
                    text,
                    status: StepStatus::Unknown,
                })
                .collect(),
        })
    } else {
        transcript
            .prompts
            .iter()
            .rev()
            .find_map(|prompt| numbered_steps(&prompt.text))
            .map(|steps| Plan {
                source: PlanSource::Prompt,
                steps: steps
                    .into_iter()
                    .map(|text| Step {
                        text,
                        status: StepStatus::Unknown,
                    })
                    .collect(),
            })
    };
    transcript
}

/// Index of the first event of the window.
fn window_start(events: &[Event], since: Option<i64>) -> usize {
    let prompts = events
        .iter()
        .enumerate()
        .filter_map(|(index, event)| match event {
            Event::Prompt { at, .. } => Some((index, *at)),
            _ => None,
        });
    match since {
        Some(since) => prompts
            .filter(|(_, at)| at.is_some_and(|at| at <= since))
            .map(|(index, _)| index)
            .next_back()
            .unwrap_or(0),
        None => prompts.map(|(index, _)| index).next_back().unwrap_or(0),
    }
}

/// The assistant's words after its last tool call or result.
fn final_text(window: &[Event]) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for event in window.iter().rev() {
        match event {
            Event::Text { text } => parts.push(text),
            Event::Prompt { .. } if parts.is_empty() => {}
            _ => break,
        }
    }
    if parts.is_empty() {
        return None;
    }
    parts.reverse();
    Some(parts.join("\n\n").trim().to_owned()).filter(|text| !text.is_empty())
}

/// The result of a tool: whether it is an error, its text, when it came, and
/// whether the command still ran then.
type Answered<'a> = (bool, &'a str, Option<i64>, Option<bool>);

/// Whether a command was cut, or sent to the background while it ran, as Claude
/// Code notes it next to its result.
fn went_on(noted: Option<&Value>) -> Option<bool> {
    let noted = noted?.as_object()?;
    let has = |key: &str| noted.get(key).is_some_and(|value| !value.is_null());
    let cut = noted.get("interrupted").and_then(Value::as_bool) == Some(true);
    Some(cut || has("backgroundTaskId") || has("timedOutAfterMs"))
}

/// What a launcher says first when it has no such command: no test ran.
const NOT_THERE: &[&str] = &[
    "no such command",
    "Missing script",
    "does not contain recipe",
];

fn command_of(
    command: &str,
    started_at: Option<i64>,
    cwd: Option<&Path>,
    result: Option<Answered<'_>>,
) -> Command {
    let tests = crate::test_run::of(command);
    let told = |passed: bool| match &tests {
        Some(tests) if passed => tests.tells_pass,
        Some(tests) => tests.tells_failure,
        None => true,
    };
    let outcome = match result {
        Some((is_error, text, _, went_on)) => {
            let code = exit_code(text).filter(|code| *code != 0);
            // One that gave its exit code ended.
            let went_on = code.is_none()
                && went_on.unwrap_or_else(|| text.to_lowercase().contains("background"));
            let first = text.lines().nth(1).unwrap_or_default();
            let there = !NOT_THERE.iter().any(|said| first.contains(said));
            match is_error || code.is_some() {
                // Tests that were refused, or cut, did not fail.
                true if tests.is_none()
                    || told(false) && there && code.is_some_and(|c| c < 126) =>
                {
                    Outcome::Failed
                }
                false if told(true) && !went_on => Outcome::Ok,
                _ => Outcome::Unknown,
            }
        }
        None => Outcome::Unknown,
    };
    let folder = tests.as_ref().and_then(|tests| tests.folder.as_ref());
    let folder = folder.and_then(|to| Some(cwd?.join(to)));
    Command {
        is_test: tests.is_some(),
        outcome,
        whole: tests.as_ref().is_some_and(|tests| tests.whole),
        one_package: tests.as_ref().is_some_and(|tests| tests.one_package),
        all: tests.and_then(|tests| tests.all),
        started_at,
        folder,
    }
}

/// `Exit code N` as Claude Code writes it at the top of a failed result.
fn exit_code(text: &str) -> Option<i32> {
    let rest = text.trim_start().strip_prefix("Exit code ")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn todo_steps(input: &Value) -> Option<Vec<Step>> {
    let todos = input.get("todos")?.as_array()?;
    Some(
        todos
            .iter()
            .filter_map(|todo| {
                let text = str_of(todo, "content").or_else(|| str_of(todo, "subject"))?;
                Some(Step {
                    text,
                    status: status_of(todo.get("status").and_then(Value::as_str)),
                })
            })
            .collect(),
    )
}

fn status_of(status: Option<&str>) -> StepStatus {
    match status {
        Some("completed" | "done") => StepStatus::Done,
        Some("in_progress") => StepStatus::InProgress,
        Some("pending") => StepStatus::Pending,
        _ => StepStatus::Unknown,
    }
}

/// `Task #3 created...` gives `3`.
fn task_number(text: &str) -> Option<String> {
    let rest = text.split('#').nth(1)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some(digits).filter(|digits| !digits.is_empty())
}

fn update_task(tasks: &mut Vec<(String, Step)>, input: &Value) {
    let id = match input.get("taskId") {
        Some(Value::String(id)) => id.clone(),
        Some(Value::Number(id)) => id.to_string(),
        _ => return,
    };
    let status = input.get("status").and_then(Value::as_str);
    if status == Some("deleted") {
        tasks.retain(|(task, _)| *task != id);
        return;
    }
    if let Some((_, step)) = tasks.iter_mut().find(|(task, _)| *task == id) {
        if status.is_some() {
            step.status = status_of(status);
        }
        if let Some(subject) = str_of(input, "subject") {
            step.text = subject;
        }
    }
}

/// Steps written `1) first 2) second` or one per line as `1. first`; at
/// least two, numbered from 1 without gaps.
pub(crate) fn numbered_steps(text: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let mut marks: Vec<(usize, usize, u32)> = Vec::new(); // (marker start, text start, number)
    let mut expect = 1;
    let mut i = 0;
    while i < chars.len() {
        let boundary = i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(';
        if boundary && chars[i].is_ascii_digit() {
            let mut j = i;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let number: Option<u32> = chars[i..j].iter().collect::<String>().parse().ok();
            let closes = j < chars.len() && matches!(chars[j], '.' | ')');
            let spaced = j + 1 < chars.len() && chars[j + 1].is_whitespace();
            if closes && spaced && number == Some(expect) {
                marks.push((i, j + 2, expect));
                expect += 1;
                i = j + 2;
                continue;
            }
        }
        i += 1;
    }
    if marks.len() < 2 {
        return None;
    }
    let mut steps = Vec::new();
    for (index, (_, from, _)) in marks.iter().enumerate() {
        let to = marks
            .get(index + 1)
            .map_or(chars.len(), |(start, _, _)| *start);
        let raw: String = chars[*from..to].iter().collect();
        // The last step ends at the first line break or sentence break: what
        // follows it is the rest of the prompt, not another step.
        let step = if index + 1 == marks.len() {
            let first = raw.split('\n').next().unwrap_or(&raw);
            first
                .split_once(". ")
                .map_or(first, |(head, _)| head)
                .to_owned()
        } else {
            raw
        };
        let step = step.trim().trim_end_matches([',', ';']).trim();
        if !step.is_empty() {
            steps.push(clip(step, 200));
        }
    }
    Some(steps).filter(|steps| steps.len() >= 2)
}

/// Steps written as a bulleted or checkbox list.
fn bullet_steps(text: &str) -> Option<Vec<String>> {
    let steps: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let rest = line
                .strip_prefix("- [ ] ")
                .or_else(|| line.strip_prefix("- [x] "))
                .or_else(|| line.strip_prefix("- "))
                .or_else(|| line.strip_prefix("* "))?;
            Some(clip(rest.trim(), 200))
        })
        .collect();
    Some(steps).filter(|steps| steps.len() >= 2)
}

/// `text` cut to `max` characters, with an ellipsis when it was cut.
pub(crate) fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max).collect();
    format!("{}...", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../tests/fixtures/haiku-two-tasks.jsonl");

    /// Measured on 2.1.358: the nearest is the first after two `/clear`, and the
    /// last in a copy of a copy.
    fn replied(id: Option<&str>, output: u64) -> String {
        let mut line = serde_json::json!({
            "type": "assistant", "timestamp": "2027-01-02T10:00:00.000Z", "requestId": "r",
            "message": {"model": "claude-opus-5-6", "usage": {
                "input_tokens": 1, "cache_read_input_tokens": 20,
                "cache_creation_input_tokens": 600, "output_tokens": output,
                "cache_creation": {"ephemeral_5m_input_tokens": 100,
                                   "ephemeral_1h_input_tokens": 200}}}});
        if let Some(id) = id {
            line["message"]["id"] = id.into();
        }
        format!("{line}\n")
    }

    fn outputs(piece: &Piece) -> Vec<u64> {
        piece.used.iter().map(|used| used.tokens.output).collect()
    }

    #[test]
    fn a_request_is_read_with_its_kinds_and_a_line_without_an_id_by_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let first = replied(Some("m"), 5);
        let side = replied(None, 7).replace("\"type\"", "\"isSidechain\":true,\"type\"");
        let none = replied(Some("x"), 9).replace("claude-opus-5-6", "<synthetic>");
        std::fs::write(
            &path,
            format!("{first}not json \"usage\"\n{none}{first}{side}"),
        )
        .unwrap();
        let piece = used(&path, None, u64::MAX).unwrap();
        assert_eq!(outputs(&piece), [5, 5, 7]);
        assert_eq!(piece.used[0], piece.used[1]);
        assert!(piece.used[0].key.is_ok() && piece.used[0].at.is_some());
        assert!(piece.used[2].key.is_err_and(|place| place > 0));
        let expected = Tokens {
            input: 1,
            read: 20,
            written_5m: 100,
            written_1h: 200,
            written_unknown: 300,
            output: 5,
        };
        assert_eq!(piece.used[0].tokens, expected);
    }

    #[test]
    fn only_what_was_added_is_read_and_a_cut_last_line_is_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let (one, two, three) = (
            replied(Some("1"), 1),
            replied(Some("2"), 2),
            replied(Some("3"), 3),
        );
        std::fs::write(&path, format!("{one}{}", &two[..60])).unwrap();
        let first = used(&path, None, u64::MAX).unwrap();
        assert_eq!((outputs(&first), first.behind), (vec![1], 0));
        assert_eq!(first.place.upto, one.len() as u64);
        // Whole, and its end not written yet: it counts, and is read again.
        std::fs::write(&path, format!("{one}{two}{}", three.trim_end())).unwrap();
        let next = used(&path, Some(first.place), u64::MAX).unwrap();
        assert_eq!((outputs(&next), next.anew), (vec![2, 3], false));
        std::fs::write(&path, format!("{one}{two}{three}")).unwrap();
        let last = used(&path, Some(next.place), u64::MAX).unwrap();
        assert_eq!((outputs(&last), last.behind), (vec![3], 0));
        let quiet = used(&path, Some(last.place), u64::MAX).unwrap();
        assert_eq!((outputs(&quiet), quiet.place), (vec![], last.place));
    }

    #[test]
    fn a_file_that_shrank_or_changed_is_read_again_and_a_long_one_by_pieces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let lines: Vec<String> = (1..=3).map(|n| replied(Some(&n.to_string()), n)).collect();
        std::fs::write(&path, lines.concat()).unwrap();
        let first = used(&path, None, 1).unwrap();
        assert_eq!(outputs(&first), [1]);
        assert_eq!(first.behind, (lines[1].len() + lines[2].len()) as u64);
        let rest = used(&path, Some(first.place), u64::MAX).unwrap();
        assert_eq!((outputs(&rest), rest.behind), (vec![2, 3], 0));
        std::fs::write(&path, &lines[1]).unwrap();
        let shrank = used(&path, Some(rest.place), u64::MAX).unwrap();
        assert_eq!((outputs(&shrank), shrank.anew), (vec![2], true));
        std::fs::write(&path, lines[2].repeat(4)).unwrap();
        let other = used(&path, Some(rest.place), u64::MAX).unwrap();
        assert_eq!((outputs(&other), other.anew), (vec![3; 4], true));
    }

    #[test]
    fn the_transcripts_of_subagents_are_found_beside_the_one_of_their_session() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("-work");
        let deep = project.join("s-1/subagents/workflows/w");
        std::fs::create_dir_all(&deep).unwrap();
        let of = [
            project.join("s-1/subagents/agent-a.jsonl"),
            deep.join("agent-b.jsonl"),
        ];
        let main = project.join("s-1.jsonl");
        for path in of
            .iter()
            .chain([&main, &project.join("s-1/subagents/a.meta.json")])
        {
            std::fs::write(path, "").unwrap();
        }
        assert_eq!(all(dir.path()), [("s-1".to_owned(), main.clone())]);
        assert_eq!(of_subagents(&main), of);
    }

    #[test]
    fn a_session_goes_on_with_the_nearest_one_its_transcript_names() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("-w");
        std::fs::create_dir_all(&project).unwrap();
        let names = |session: &str, before: &[(&str, &str)]| {
            let of = |(id, via): &(&str, &str)| serde_json::json!({"id": id, "via": via});
            let line = serde_json::json!({"type": "derived-from", "sessionId": session,
                "sessions": before.iter().map(of).collect::<Vec<_>>()});
            std::fs::write(
                project.join(format!("{session}.jsonl")),
                format!("{line}\n"),
            )
            .unwrap();
        };
        let of = |session: &str| origin(dir.path(), Path::new("/w"), session);
        names("b", &[("a", "clear")]);
        names("c", &[("b", "clear"), ("a", "clear")]);
        assert_eq!(of("b"), Origin::Cleared("a".to_owned()));
        assert_eq!(of("c"), Origin::Cleared("b".to_owned()));
        names("y", &[("x", "fork")]);
        names("z", &[("x", "fork"), ("y", "fork")]);
        assert_eq!(of("z"), Origin::Forked("y".to_owned()));
        // Moved to the background after a `/clear`.
        names("m", &[("a", "clear"), ("b", "fork")]);
        assert_eq!(of("m"), Origin::Forked("b".to_owned()));
        // Nothing says which of the two is the nearest.
        names("n", &[("b", "fork"), ("y", "fork")]);
        assert_eq!(of("n"), Origin::None);
        names("o", &[("gone", "fork"), ("lost", "fork")]);
        assert_eq!(of("o"), Origin::None);
        names("p", &[]);
        assert_eq!(of("p"), Origin::None);
        assert_eq!(of("nowhere"), Origin::Unread);
    }

    #[test]
    fn the_model_and_context_come_from_the_last_main_reply() {
        let reply = |model: &str, tokens: u64, side: bool| {
            format!(
                r#"{{"type":"assistant","isSidechain":{side},"timestamp":"2026-01-02T03:04:05.000Z","message":{{"model":"{model}","usage":{{"input_tokens":{tokens},"cache_read_input_tokens":0}}}}}}"#
            )
        };
        let text = [
            "{\"cut in the middle",
            &reply("claude-opus-5-5", 50_000, false),
            &reply("claude-haiku-4-5-20251001", 9_000, true),
            &reply("<synthetic>", 0, false),
        ]
        .join("\n");
        assert_eq!(
            meta_of(text.as_bytes()),
            Some(Meta {
                model: "Opus 5.5".to_owned(),
                context_tokens: 50_000,
                answered_at: parse_time("2026-01-02T03:04:05.000Z"),
                cache_lifetime: None,
            })
        );
        assert!(parse_time("2026-01-02T03:04:05.000Z").is_some());
        assert_eq!(meta_of(b"{}\nnot json"), None);
        assert_eq!(model_label("claude-opus-4-1-20250805"), "Opus 4.1");
        assert_eq!(model_label("claude-haiku-4-5-20251001"), "Haiku 4.5");
        assert_eq!(model_label("gpt-4o"), "gpt-4o");
    }

    /// The lifetime of the cache is the kind of the newest write of the main
    /// thread: the last reply may only have read it.
    #[test]
    fn the_lifetime_of_the_cache_is_the_kind_of_its_newest_write() {
        let reply = |side: bool, read: u64, written: &str| {
            format!(
                r#"{{"type":"assistant","isSidechain":{side},"timestamp":"2026-01-02T03:04:05Z","message":{{"model":"claude-opus-5-5","usage":{{"input_tokens":3,"cache_read_input_tokens":{read},"cache_creation":{{{written}}}}}}}}}"#
            )
        };
        let hour = r#""ephemeral_1h_input_tokens":900,"ephemeral_5m_input_tokens":0"#;
        let five = r#""ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":40"#;
        let none = r#""ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0"#;
        let life = |lines: &[String]| meta_of(lines.join("\n").as_bytes()).unwrap().cache_lifetime;
        assert_eq!(life(&[reply(false, 10, hour)]), Some(3_600));
        assert_eq!(life(&[reply(false, 10, five)]), Some(300));
        // The last reply wrote nothing: the write before it says the kind.
        let read_only = [reply(false, 10, hour), reply(false, 70_000, none)];
        let meta = meta_of(read_only.join("\n").as_bytes()).unwrap();
        assert_eq!(
            (meta.context_tokens, meta.cache_lifetime),
            (70_003, Some(3_600))
        );
        // A subagent's cache is another one.
        assert_eq!(life(&[reply(true, 10, five), reply(false, 10, none)]), None);
        // Nothing written in what was read: it is not known.
        assert_eq!(life(&[reply(false, 10, none)]), None);
        let both = r#""ephemeral_1h_input_tokens":5,"ephemeral_5m_input_tokens":5"#;
        assert_eq!(life(&[reply(false, 10, both)]), Some(300));
    }

    /// One reply of the main thread: what it read, and what it wrote to the cache.
    fn usage_line(read: u64, written: &str) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"2026-01-02T03:04:05Z","message":{{"model":"claude-opus-5-5","usage":{{"input_tokens":3,"cache_read_input_tokens":{read},"cache_creation":{{{written}}}}}}}}}"#
        )
    }

    /// A transcript: a reply that wrote to the cache for an hour, then `between`
    /// bytes of what a tool gave back, then `last`.
    fn long_transcript(between: usize, last: &[String]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        let hour = r#""ephemeral_1h_input_tokens":900,"ephemeral_5m_input_tokens":0"#;
        let result = format!(
            r#"{{"type":"user","message":{{"content":"{}"}}}}"#,
            "x".repeat(between)
        );
        let mut lines = vec![usage_line(10, hour), result];
        lines.extend(last.iter().cloned());
        std::fs::write(&path, lines.join("\n")).unwrap();
        (dir, path)
    }

    const WROTE_NOTHING: &str = r#""ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0"#;

    /// Measured in 0.32.0: a reply that wrote nothing to the cache had the last
    /// four megabytes read at each change, to find an older one that did.
    #[test]
    fn a_transcript_is_read_no_further_once_its_usage_is_there() {
        let far = usize::try_from(META_TAILS[0]).unwrap() + 1024;
        let (_dir, path) = long_transcript(far, &[usage_line(70_000, WROTE_NOTHING)]);
        let found = meta(&path, None).unwrap();
        // The write of an hour is further than the first tail: it was not looked for.
        assert_eq!((found.context_tokens, found.cache_lifetime), (70_003, None));
    }

    #[test]
    fn the_last_kind_of_cache_known_is_kept_when_a_reply_does_not_say_it() {
        let far = usize::try_from(META_TAILS[0]).unwrap() + 1024;
        let (_dir, path) = long_transcript(far, &[usage_line(70_000, WROTE_NOTHING)]);
        let before = Meta {
            model: "Opus 5.5".to_owned(),
            context_tokens: 60_000,
            answered_at: None,
            cache_lifetime: Some(3_600),
        };
        let found = meta(&path, Some(&before)).unwrap();
        assert_eq!(
            (found.context_tokens, found.cache_lifetime),
            (70_003, Some(3_600))
        );
        // What a reply says now wins over what was known.
        let five = r#""ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":40"#;
        let (_dir, path) = long_transcript(far, &[usage_line(70_000, five)]);
        assert_eq!(
            meta(&path, Some(&before)).unwrap().cache_lifetime,
            Some(300)
        );
    }

    /// A tool result larger than the first tail hides the last reply: only then
    /// is more of the file read.
    #[test]
    fn a_tail_with_no_reply_at_all_is_read_further() {
        let (_dir, path) = long_transcript(16, &[]);
        let bytes = std::fs::read(&path).unwrap();
        let far = "x".repeat(usize::try_from(META_TAILS[0]).unwrap() + 1024);
        let after = format!(r#"{{"type":"user","message":{{"content":"{far}"}}}}"#);
        std::fs::write(&path, [bytes, after.into_bytes()].join(&b'\n')).unwrap();
        let found = meta(&path, None).unwrap();
        assert_eq!(
            (found.context_tokens, found.cache_lifetime),
            (13, Some(3_600))
        );
    }

    #[test]
    fn project_directory_names_follow_claude_code() {
        assert_eq!(
            encode_cwd(Path::new("/home/you/code/my.repo/.claude/worktrees/x")),
            "-home-you-code-my-repo--claude-worktrees-x"
        );
    }

    #[test]
    fn time_parsing_matches_known_instants() {
        assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_time("2000-03-01T00:00:00.5Z"), Some(951_868_800_500));
        assert_eq!(
            parse_time("2026-11-22T01:08:29.395Z"),
            Some(1_795_309_709_395)
        );
        assert_eq!(parse_time("not a time"), None);
    }

    #[test]
    fn real_transcript_gives_the_whole_story() {
        let t = read_str(REAL, None);
        // No `since`: the window starts at the last prompt (the div task).
        assert_eq!(t.prompts.len(), 1);
        assert!(t.prompts[0].text.contains("div"));
        let t = read_str(REAL, Some(0));
        // `since` before everything: the window starts at the first prompt.
        assert_eq!(t.prompts.len(), 2);
        assert!(t.prompts[0].text.contains("mul"));
        assert!(t.skipped < t.lines);
    }

    #[test]
    fn real_transcript_commands_and_summary() {
        let t = read_str(REAL, Some(0));
        let tests: Vec<&Command> = t.commands.iter().filter(|c| c.is_test).collect();
        assert!(!tests.is_empty(), "a bun test run is a test");
        // `bun ...; echo "exit=$?"`: the line ends well whatever they did.
        assert!(tests.iter().all(|c| c.outcome == Outcome::Unknown));
        let mut others = t.commands.iter().filter(|c| !c.is_test);
        assert!(others.all(|c| c.outcome != Outcome::Unknown));
        let summary = t.summary.expect("a final summary");
        assert!(summary.len() > 20);
    }

    #[test]
    fn real_transcript_plan_falls_back_to_the_prompts_numbered_steps() {
        let t = read_str(REAL, Some(0));
        let plan = t.plan.expect("a plan");
        assert_eq!(plan.source, PlanSource::Prompt);
        assert_eq!(plan.steps.len(), 3);
        assert!(plan.steps[0].text.contains("mul"));
        assert!(plan.steps.iter().all(|s| s.status == StepStatus::Unknown));
    }

    fn line(value: &Value) -> String {
        value.to_string()
    }

    fn user(text: &str, at: &str) -> String {
        line(&serde_json::json!({
            "type": "user", "timestamp": at, "origin": {"kind": "human"},
            "message": {"role": "user", "content": text}
        }))
    }

    fn assistant(blocks: &Value, at: &str) -> String {
        line(&serde_json::json!({
            "type": "assistant", "timestamp": at,
            "message": {"role": "assistant", "content": blocks}
        }))
    }

    fn result(id: &str, content: &Value, is_error: bool) -> String {
        line(&serde_json::json!({
            "type": "user", "timestamp": "2026-01-01T00:00:10Z",
            "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": id, "content": content, "is_error": is_error}
            ]}
        }))
    }

    #[test]
    fn todo_write_keeps_the_last_list_and_its_statuses() {
        let text = [
            user("do it", "2026-01-01T00:00:00Z"),
            assistant(
                &serde_json::json!([{"type": "tool_use", "id": "a", "name": "TodoWrite", "input": {"todos": [
                    {"content": "one", "status": "pending", "activeForm": "x"},
                    {"content": "two", "status": "pending", "activeForm": "y"}]}}]),
                "2026-01-01T00:00:01Z",
            ),
            assistant(
                &serde_json::json!([{"type": "tool_use", "id": "b", "name": "TodoWrite", "input": {"todos": [
                    {"content": "one", "status": "completed", "activeForm": "x"},
                    {"content": "two", "status": "in_progress", "activeForm": "y"}]}}]),
                "2026-01-01T00:00:02Z",
            ),
        ]
        .join("\n");
        let plan = read_str(&text, None).plan.unwrap();
        assert_eq!(plan.source, PlanSource::Tasks);
        assert_eq!(plan.steps[0].status, StepStatus::Done);
        assert_eq!(plan.steps[1].status, StepStatus::InProgress);
    }

    #[test]
    fn task_create_and_update_follow_ids() {
        let text = [
            user("go", "2026-01-01T00:00:00Z"),
            assistant(
                &serde_json::json!([{"type": "tool_use", "id": "c1", "name": "TaskCreate", "input": {"subject": "first", "description": "d"}}]),
                "2026-01-01T00:00:01Z",
            ),
            result("c1", &serde_json::json!("Task #7 created successfully: first"), false),
            assistant(
                &serde_json::json!([{"type": "tool_use", "id": "c2", "name": "TaskCreate", "input": {"subject": "second", "description": "d"}}]),
                "2026-01-01T00:00:02Z",
            ),
            result("c2", &serde_json::json!("Task #8 created"), false),
            assistant(
                &serde_json::json!([{"type": "tool_use", "id": "u1", "name": "TaskUpdate", "input": {"taskId": "7", "status": "completed"}},
                                    {"type": "tool_use", "id": "u2", "name": "TaskUpdate", "input": {"taskId": 8, "status": "deleted"}}]),
                "2026-01-01T00:00:03Z",
            ),
        ]
        .join("\n");
        let plan = read_str(&text, None).plan.unwrap();
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].text, "first");
        assert_eq!(plan.steps[0].status, StepStatus::Done);
    }

    #[test]
    fn exit_plan_mode_gives_the_plan_text_and_its_steps() {
        let text = [
            user("plan it", "2026-01-01T00:00:00Z"),
            assistant(
                &serde_json::json!([{"type": "tool_use", "id": "p", "name": "ExitPlanMode", "input": {"plan": "## Plan\n\n1. Add the parser\n2. Wire the route\n3. Test it\n"}}]),
                "2026-01-01T00:00:01Z",
            ),
        ]
        .join("\n");
        let plan = read_str(&text, None).plan.unwrap();
        assert_eq!(plan.source, PlanSource::PlanMode);
        assert_eq!(plan.steps.len(), 3);
    }

    #[test]
    fn failed_commands_and_tests_are_recognised() {
        let text = [
            user("run", "2026-01-01T00:00:00Z"),
            assistant(
                &serde_json::json!([{"type": "tool_use", "id": "t", "name": "Bash", "input": {"command": "cargo test", "description": "Run the tests"}},
                                    {"type": "tool_use", "id": "g", "name": "Bash", "input": {"command": "false"}}]),
                "2026-01-01T00:00:01Z",
            ),
            result("t", &serde_json::json!("Exit code 101\nfailures:\n  foo"), true),
            result("g", &serde_json::json!([{"type": "text", "text": "Exit code 1"}]), false),
        ]
        .join("\n");
        let t = read_str(&text, None);
        assert!(t.commands[0].is_test);
        assert_eq!(t.commands[0].outcome, Outcome::Failed);
        assert_eq!(t.commands[1].outcome, Outcome::Failed);
        assert!(!t.commands[1].is_test);
    }

    #[test]
    fn odd_lines_are_skipped_never_fatal() {
        let text = [
            "not json at all".to_owned(),
            "{\"type\":\"brand-new-line-type\",\"x\":1}".to_owned(),
            "{\"no_type\":true}".to_owned(),
            "[1,2,3]".to_owned(),
            "{\"type\":\"user\"}".to_owned(),
            "{\"type\":\"user\",\"message\":{\"content\":42}}".to_owned(),
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"future_block\"},7,null]}}".to_owned(),
            "{\"type\":\"assistant\",\"timestamp\":5,\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Edit\",\"input\":\"oops\"}]}}".to_owned(),
            user("hello", "garbage"),
            assistant(&serde_json::json!([{"type": "text", "text": "done."}]), "2026-01-01T00:00:00Z"),
        ]
        .join("\n");
        let t = read_str(&text, None);
        assert_eq!(t.prompts.len(), 1);
        assert_eq!(t.summary.as_deref(), Some("done."));
        assert!(t.skipped >= 5);
    }

    #[test]
    fn harness_messages_are_not_prompts() {
        let meta = line(&serde_json::json!({
            "type": "user", "isMeta": true, "message": {"content": "caveat"}}));
        let notif = line(&serde_json::json!({
            "type": "user", "origin": {"kind": "task-notification"}, "message": {"content": "done"}}));
        let reminder = user(
            "<system-reminder>x</system-reminder>",
            "2026-01-01T00:00:00Z",
        );
        let real = user("real one", "2026-01-01T00:00:01Z");
        let t = read_str(&[meta, notif, reminder, real].join("\n"), None);
        assert_eq!(t.prompts.len(), 1);
        assert_eq!(t.prompts[0].text, "real one");
    }

    fn tail_of(text: &str, limit: usize, agent_only: bool) -> Tail {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("s.jsonl");
        std::fs::write(&path, text).unwrap();
        tail(&path, limit, agent_only).unwrap()
    }

    fn said(id: &str, text: &str) -> String {
        line(
            &serde_json::json!({"type": "assistant", "timestamp": "2026-01-01T00:00:01Z",
            "message": {"id": id, "model": "claude-haiku-4-5",
                "content": [{"type": "text", "text": text}]}}),
        )
    }

    #[test]
    fn the_last_messages_are_what_was_written_and_nothing_else() {
        let of = |blocks: Value| assistant(&blocks, "2026-01-01T00:00:02Z");
        let text = [
            user("Read the cart.", "2026-01-01T00:00:00Z"),
            of(serde_json::json!([{"type": "thinking", "thinking": "hm"}])),
            said("m1", "I look at **it**:\n\n\t- `cart.rs`\u{1b}[31m\u{7}"),
            of(serde_json::json!([{"type": "tool_use", "id": "t", "name": "Bash", "input": {"command": "ls"}}])),
            result("t", &serde_json::json!("out"), false),
            said("m2", "First."),
            said("m2", "Second."),
            user("<system-reminder>x</system-reminder>", "2026-01-01T00:00:03Z"),
            line(&serde_json::json!({"type": "user", "isCompactSummary": true,
                "message": {"content": "so far"}})),
            line(&serde_json::json!({"type": "assistant",
                "message": {"model": "<synthetic>", "content": [{"type": "text", "text": "API Error"}]}})),
            "{ not json".to_owned(),
        ]
        .join("\n");
        let found = tail_of(&text, 5, false);
        let all: Vec<(Speaker, &str)> = found
            .messages
            .iter()
            .map(|m| (m.by, m.text.as_str()))
            .collect();
        assert_eq!(
            all,
            [
                (Speaker::Person, "Read the cart."),
                (Speaker::Agent, "I look at **it**:\n\n\t- `cart.rs`[31m"),
                (Speaker::Agent, "First.\n\nSecond."),
            ]
        );
        assert!(!found.left_out && found.why.is_none());
        assert!(found.messages.iter().all(|m| m.at.is_some() && !m.cut));
        let only = tail_of(&text, 5, true);
        assert!(only.messages.iter().all(|m| m.by == Speaker::Agent));
        let one = tail_of(&text, 1, false);
        assert_eq!(one.messages[0].text, "First.\n\nSecond.");
        assert!(one.left_out);
        assert_eq!(tail_of("", 5, false), Tail::default());
    }

    #[test]
    fn a_subagents_words_are_not_the_agents() {
        let side = line(
            &serde_json::json!({"type": "assistant", "isSidechain": true,
            "message": {"id": "x", "content": [{"type": "text", "text": "from below"}]}}),
        );
        let found = tail_of(&[said("m1", "mine"), side].join("\n"), 5, false);
        assert_eq!(found.messages.len(), 1);
        assert_eq!(found.messages[0].text, "mine");
    }

    #[test]
    fn the_last_messages_are_bounded_and_say_what_they_left_out() {
        let long = "é".repeat(MAX_TEXT + 1);
        let many: Vec<String> = (0..20).map(|n| said(&format!("m{n}"), &long)).collect();
        let found = tail_of(&many.join("\n"), 200, false);
        let total: usize = found.messages.iter().map(|m| m.text.chars().count()).sum();
        assert!(total <= MAX_TOTAL && total > MAX_TOTAL / 2, "{total}");
        assert!(found.left_out && found.messages.iter().all(|m| m.cut));
        // The answer of a tool fills the end of the file: more of it is read, once.
        let noise = |size: usize| result("t", &serde_json::json!("x".repeat(size)), false);
        let hidden = [said("m1", "before"), noise(200 * 1024), said("m2", "after")].join("\n");
        let found = tail_of(&hidden, 2, false);
        assert_eq!(found.messages.len(), 2);
        assert!(!found.left_out);
        let far = [
            said("m1", "before"),
            noise(5 * 1024 * 1024),
            said("m2", "after"),
        ]
        .join("\n");
        let found = tail_of(&far, 2, false);
        assert_eq!(found.messages.len(), 1);
        assert!(found.left_out, "nobody knows what is before");
    }

    #[test]
    fn a_conversation_that_is_not_there_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let gone = tail(&folder.path().join("no.jsonl"), 5, false);
        assert_eq!(gone, Err(Unavailable::NotFound));
    }

    #[test]
    fn sidechain_lines_are_ignored() {
        let side = line(&serde_json::json!({
            "type": "assistant", "isSidechain": true,
            "message": {"content": [{"type": "tool_use", "id": "x", "name": "Write", "input": {"file_path": "/a/b.rs", "content": "..."}}]}}));
        let t = read_str(&[user("hi", "2026-01-01T00:00:00Z"), side].join("\n"), None);
        assert_eq!((t.prompts.len(), t.summary), (1, None));
    }

    #[test]
    fn numbered_steps_need_a_run_from_one() {
        assert_eq!(
            numbered_steps("1) add a  2) add b 3) add c. Then stop.")
                .unwrap()
                .len(),
            3
        );
        assert_eq!(numbered_steps("1. a\n2. b").unwrap(), ["a", "b"]);
        // The last step stops where the rest of the prompt begins.
        assert_eq!(
            numbered_steps("1) one 2) two and more. Then run the tests.").unwrap(),
            ["one", "two and more"]
        );
        assert!(numbered_steps("version 2.0 is out, see 3) here").is_none());
        assert!(numbered_steps("1. alone").is_none());
    }

    #[test]
    fn a_missing_file_is_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            read(&dir.path().join("none.jsonl"), None).unwrap_err(),
            Unavailable::NotFound
        );
        assert!(locate(dir.path(), Path::new("/x"), "../etc").is_none());
    }

    #[test]
    fn locate_finds_a_session_by_cwd_then_anywhere() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("-work-repo");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("abc-1.jsonl"), "").unwrap();
        let direct = locate(dir.path(), Path::new("/work/repo"), "abc-1").unwrap();
        assert!(direct.ends_with("-work-repo/abc-1.jsonl"));
        let elsewhere = locate(dir.path(), Path::new("/other/place"), "abc-1").unwrap();
        assert_eq!(elsewhere, direct);
        assert!(locate(dir.path(), Path::new("/work/repo"), "zzz").is_none());
    }

    #[test]
    fn a_file_reads_like_a_string() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        std::fs::write(&path, REAL).unwrap();
        let from_file = read(&path, Some(0)).unwrap();
        assert_eq!(from_file.prompts, read_str(REAL, Some(0)).prompts);
        assert_eq!(from_file.lines, REAL.lines().count());
    }

    #[test]
    fn a_message_only_queued_was_not_taken() {
        let took_with = |line: &str| {
            took(
                format!("{{\"type\":\"system\"}}\n{line}\n").as_bytes(),
                "n1",
            )
        };
        assert!(!took_with(
            r#"{"type":"queue-operation","operation":"enqueue","content":"Do it. n1"}"#
        ));
        assert!(!took_with(
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"n1"}]}}"#
        ));
        assert!(!took_with(
            r#"{"type":"assistant","message":{"content":"n1"}}"#
        ));
        assert!(took_with(
            r#"{"type":"user","message":{"content":"Another session: Do it. n1"}}"#
        ));
        assert!(took_with(
            r#"{"type":"user","message":{"content":[{"type":"text","text":"Do it. n1"}]}}"#
        ));
        assert!(took_with(
            r#"{"type":"attachment","attachment":{"type":"queued_command","prompt":"Do it. n1"}}"#
        ));
    }

    #[test]
    fn a_transcript_replaced_or_gone_on_elsewhere_is_searched_from_its_start() {
        let dir = tempfile::tempdir().unwrap();
        let (first, second) = (dir.path().join("-a"), dir.path().join("-b"));
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        let line = r#"{"type":"user","message":{"content":"Do it. n1"}}"#;
        let mut search = Search::default();
        let old = "{\"type\":\"system\"}\n".repeat(10);
        std::fs::write(first.join("s.jsonl"), &old).unwrap();
        let mut look = || search.look(dir.path(), "s", "n1");
        assert!(!look());
        let more = "{\"type\":\"summary\"}\n".repeat(20);
        std::fs::write(first.join("s.jsonl"), format!("{line}\n{more}")).unwrap();
        assert!(look(), "replaced by a bigger one");
        std::fs::write(first.join("s.jsonl"), &old).unwrap();
        assert!(!look());
        std::fs::write(second.join("s.jsonl"), format!("{line}\n")).unwrap();
        assert!(look(), "gone on in another directory");
    }

    #[test]
    fn a_message_is_searched_for_only_in_what_was_written_since() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("-a").join("s.jsonl");
        let mut search = Search::default();
        assert!(!search.look(dir.path(), "s", "n1"), "no transcript yet");
        std::fs::create_dir(dir.path().join("-a")).unwrap();
        let noise = "{\"type\":\"system\"}\n".repeat(50_000);
        std::fs::write(&path, &noise).unwrap();
        let mut look = || {
            let found = search.look(dir.path(), "s", "n1");
            (found, std::mem::take(&mut search.read))
        };
        assert_eq!(look(), (false, noise.len() as u64));
        for _ in 0..100 {
            assert_eq!(look(), (false, 0), "nothing was written: nothing is read");
        }
        let append = |text: &str| {
            use std::io::Write as _;
            let mut file = std::fs::OpenOptions::new().append(true).open(&path);
            file.as_mut().unwrap().write_all(text.as_bytes()).unwrap();
        };
        let line = r#"{"type":"user","message":{"content":"Do it. n1"}}"#;
        let (start, end) = line.split_at(20);
        append(start);
        assert_eq!(look(), (false, 20), "a line that is not whole");
        append(&format!("{end}\n"));
        assert_eq!(look(), (true, line.len() as u64 + 1));
        // Written over again, shorter.
        std::fs::write(&path, format!("{line}\n")).unwrap();
        assert!(look().0);
    }

    /// The shapes Claude Code 2.1.358 writes, with a request taken back before the agent
    /// began, which leaves no line.
    #[test]
    fn a_turn_is_cut_when_nothing_follows_the_line_that_says_so() {
        const AT: &str = "2026-12-28T19:07:38.525Z";
        let user = |text: &str| {
            serde_json::json!({"type": "user", "timestamp": AT, "message": {"role": "user",
                "content": [{"type": "text", "text": text}]}})
            .to_string()
        };
        let other = r#"{"type":"tools-used"}"#.to_owned();
        let side = user("Look").replacen('{', r#"{"isSidechain":true,"#, 1);
        let typed = r#"{"type":"user","message":{"content":"Say ok."}}"#.to_owned();
        let said = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"ok"}]}}"#;
        let cut = |lines: &[String]| cut_of(lines.join("\n").as_bytes());
        for words in [
            "[Request interrupted by user]",
            "[Request interrupted by user for tool use]",
        ] {
            let line = user(words);
            assert_eq!(cut(&[typed.clone(), line.clone()]), parse_time(AT));
            assert_eq!(
                cut(&[line.clone(), other.clone(), side.clone()]),
                parse_time(AT)
            );
            assert_eq!(cut(&[line.clone(), typed.clone()]), None);
            assert_eq!(cut(&[line, said.to_owned()]), None);
        }
        assert_eq!(cut(&[typed]), None);
        assert_eq!(cut(&[]), None);
    }
}
