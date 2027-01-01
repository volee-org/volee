//! The AI pre-review of finished work.
//!
//! When an agent has finished work (commits its base does not have), the
//! daemon asks Claude Code for an **opinion** on the branch, in the agent's
//! worktree, with a small model, in a session that can only read (ADR 0092):
//! the request is volee's own, and the commits and the diff are given to it
//! as data. The opinion is stored (one review per `(repo, branch, tip)`,
//! never twice) and served as findings; it never gates anything by itself.
//!
//! # What a review gives
//!
//! Text, not typed data. The request asks for one line per finding,
//! `path:line - severity - text`, and a model may still answer otherwise
//! (a name where the line is expected, a JSON list: both were seen), so
//! [`read_review`] is tolerant, checks every place against the commit, counts
//! what it could not read, and the raw text is always kept.
//!
//! # No loop, no noise
//!
//! The review session runs with every hook disabled (`disableAllHooks`), so
//! it posts nothing to the daemon, and it carries the name prefix
//! [`SESSION_PREFIX`] and the environment variable [`ENV_MARKER`], so that
//! the agents view never shows it as an agent.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{Semaphore, watch};
use volee_proto::methods::AgentCard;
use volee_rules::{Change, FileChange};

use crate::rules::RulesService;
use volee_store::{NewFinding, NewReview, Store, StoredReview, review_status};

use crate::agents_view::{Agents, Now};
use crate::by_repo::ByRepo;
use crate::explain::{gitread, session};

/// The name prefix of a review session. The agents view ignores sessions
/// whose name starts with it.
pub(crate) const SESSION_PREFIX: &str = "volee-review";

/// The environment variable set to `1` in a review session.
pub(crate) const ENV_MARKER: &str = "VOLEE_REVIEW";

/// What the works that finished while the automatic review was off are kept as.
const PASSED: &str = "reviews-passed";

/// How many of them are kept, the newest.
const PASSED_KEPT: usize = 500;

/// Whether a session is one of the daemon's own reviews.
pub(crate) fn is_review_session(name: Option<&str>) -> bool {
    name.is_some_and(|name| name.starts_with(SESSION_PREFIX))
}

/// What a reviewer is asked.
#[derive(Clone, Debug)]
pub(crate) struct ReviewRequest {
    /// The worktree to run in.
    pub(crate) cwd: PathBuf,
    /// The branch the change goes into.
    pub(crate) base: String,
    /// The commit to review.
    pub(crate) tip: String,
    /// How far it looks: `low`, one quick pass, or `medium`, a thorough one.
    pub(crate) level: &'static str,
    /// The commits of the change, as git lists them.
    pub(crate) commits: String,
    /// The diff of the change, or the part of it one request can hold.
    pub(crate) diff: String,
    /// The project's own instructions, as volee gives them.
    pub(crate) instructions: String,
    /// The model name.
    pub(crate) model: String,
    /// The session name, which carries [`SESSION_PREFIX`].
    pub(crate) session_name: String,
}

/// What a reviewer said.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReviewOutput {
    /// The text of the review.
    pub(crate) text: String,
    /// What it cost, when known.
    pub(crate) cost_usd: Option<f64>,
}

/// Something that reviews a change. Claude Code in production, a fake in
/// tests.
pub(crate) trait Reviewer: Send + Sync {
    /// Runs one reviewer to the end, or fails with a reason.
    fn review(&self, request: &ReviewRequest) -> Result<ReviewOutput, String>;
}

/// Claude Code, run as a child process that can only read (ADR 0092): the
/// request is volee's own, and the change is given to it as data.
pub(crate) struct ClaudeReviewer {
    command: String,
    timeout: Duration,
    stop: watch::Receiver<bool>,
    language: Box<dyn Fn() -> Option<String> + Send + Sync>,
}

impl ClaudeReviewer {
    /// A review does not keep the daemon there once `stop` says so.
    pub(crate) fn new(command: String, timeout: Duration, stop: watch::Receiver<bool>) -> Self {
        Self {
            command,
            timeout,
            stop,
            language: Box::new(|| None),
        }
    }

    /// The language the findings are asked in; English when there is none.
    #[cfg(test)]
    pub(crate) fn speaking(mut self, language: Option<String>) -> Self {
        self.language = Box::new(move || language.clone());
        self
    }

    /// The findings are asked in the language of the AI as it is when each
    /// review starts: the person's choice, else a guess (ADR 0091).
    pub(crate) fn following(mut self, live: Arc<crate::settings::Live>) -> Self {
        self.language = Box::new(move || live.language().told().map(str::to_owned));
        self
    }

    /// The arguments of one run: three tools that read, no shell, no MCP
    /// server, no hook, a ceiling on its cost.
    pub(crate) fn args(request: &ReviewRequest) -> Vec<String> {
        session::args(&request.model, &request.session_name, &request.instructions)
    }

    /// What one run reads on its standard input.
    pub(crate) fn input(&self, request: &ReviewRequest) -> String {
        let language = crate::explain::tongue::bounded((self.language)().as_deref());
        let subject = session::Subject {
            base: &request.base,
            tip: &request.tip,
            language: &language,
            model: &request.model,
        };
        session::prompt(
            &subject,
            volee_proto::explain::Ask::Review,
            session::Depth::of(request.level),
            &request.commits,
            &request.diff,
        )
    }
}

impl Reviewer for ClaudeReviewer {
    fn review(&self, request: &ReviewRequest) -> Result<ReviewOutput, String> {
        // One way to run a session and to end it: the explanation's.
        let session =
            session::ClaudeSession::new(self.command.clone(), self.timeout, self.stop.clone());
        let asked = session::Asked {
            cwd: request.cwd.clone(),
            args: Self::args(request),
            input: Some(self.input(request)),
        };
        let never = std::sync::atomic::AtomicBool::new(false);
        match session::Session::run(&session, &asked, &never) {
            Ok(answered) => Ok(ReviewOutput {
                text: answered.text,
                cost_usd: answered.cost.usd,
            }),
            Err(session::Failure::Stopped) => Err("the review was stopped".to_owned()),
            Err(session::Failure::Failed(why)) => Err(why),
        }
    }
}

/// The most that is kept of what one program printed: a session that never
/// ends its answer does not fill the memory of the daemon.
pub(crate) const MOST_PRINTED: u64 = 16 * 1024 * 1024;

pub(crate) fn drain<R: Read + Send + 'static>(
    stream: Option<R>,
) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut stream) = stream {
            let mut bytes = Vec::new();
            let _ = stream.by_ref().take(MOST_PRINTED).read_to_end(&mut bytes);
            // The rest is read and forgotten, so that the program is not
            // kept waiting for a reader.
            let _ = std::io::copy(&mut stream, &mut std::io::sink());
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    })
}

/// Reads `claude -p --output-format json`: the text is `result`.
pub(crate) fn parse_output(stdout: &str) -> Result<ReviewOutput, String> {
    let value: serde_json::Value = serde_json::from_str(stdout.trim())
        .map_err(|error| format!("the review did not answer with JSON: {error}"))?;
    let text = value
        .get("result")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if value
        .get("is_error")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return Err(format!("the review failed: {}", text.trim()));
    }
    Ok(ReviewOutput {
        text,
        cost_usd: value
            .get("total_cost_usd")
            .and_then(serde_json::Value::as_f64),
    })
}

// ---------------------------------------------------------------------------
// Findings

/// Turns the text of a review into findings. Tolerant: a finding is a line
/// that starts (within its first words) with `path:line`, whatever the list
/// marker, emoji, backticks or separator around it. Text that has no such
/// line gives no finding; the raw text is kept by the caller.
#[cfg(test)]
pub(crate) fn parse_findings(text: &str, cwd: &Path) -> Vec<NewFinding> {
    parse_findings_at(text, cwd, &mut |_, _| None)
}

/// [`parse_findings`], for a review that names a function where a line
/// number is expected (`path:refund`). Such a finding is never lost: it is
/// kept on its file, with the name it gave at the head of its text, and on
/// the line `defined` gives for that name in that file, when it gives one.
#[cfg(test)]
pub(crate) fn parse_findings_at(
    text: &str,
    cwd: &Path,
    defined: &mut dyn FnMut(&str, &str) -> Option<u32>,
) -> Vec<NewFinding> {
    parsed(text, cwd, defined).0
}

/// What is said where a file would be, of what is not in one file.
pub(crate) const NO_FILE: &str = "(the review)";

/// The findings of a review, each checked against the change it is about
/// (ADR 0092): what a review says is a text somebody else wrote, so a place
/// is shown as one only when it is one. `file_at` gives a file of the
/// repository as it is at the commit reviewed.
///
/// A finding is never lost: one whose path leaves the repository, whose file
/// is not at that commit or whose line is not in the file is kept, without
/// its place and saying so; and what could not be read as a finding at all
/// is counted in one entry more.
pub(crate) fn read_review(
    text: &str,
    cwd: &Path,
    file_at: &mut dyn FnMut(&str) -> Option<String>,
) -> Vec<NewFinding> {
    let mut files: std::collections::BTreeMap<String, Option<String>> =
        std::collections::BTreeMap::default();
    let mut file = |path: &str| -> Option<String> {
        let path = crate::explain::read::inside(path)?;
        files
            .entry(path.to_owned())
            .or_insert_with(|| file_at(path))
            .clone()
    };
    let mut defined = |path: &str, name: &str| defined_once(&file(path)?, name);
    let (mut findings, unread) = parsed(text, cwd, &mut defined);
    for finding in &mut findings {
        let said = match finding.line {
            Some(line) => format!("{}:{line}", finding.file),
            None => finding.file.clone(),
        };
        let Some(path) = crate::explain::read::inside(&finding.file) else {
            finding.summary = format!(
                "[said of `{said}`, which is not a file of this repository] {}",
                finding.summary
            );
            NO_FILE.clone_into(&mut finding.file);
            finding.line = None;
            continue;
        };
        finding.file = path.to_owned();
        let Some(content) = file(&finding.file) else {
            finding.summary = format!("[no such file at this commit] {}", finding.summary);
            finding.line = None;
            continue;
        };
        let lines = content.lines().count();
        if let Some(line) = finding.line
            && (line == 0 || usize::try_from(line).is_ok_and(|line| line > lines))
        {
            finding.summary = format!(
                "[the file has no line {line} at this commit] {}",
                finding.summary
            );
            finding.line = None;
        }
    }
    if unread > 0 {
        findings.push(NewFinding {
            file: NO_FILE.to_owned(),
            line: None,
            severity: NOT_READ.to_owned(),
            summary: format!(
                "{unread} finding(s) of the review could not be read as one: read its text"
            ),
            failure_scenario: None,
        });
    }
    findings
}

/// The findings of a text, and how many more it seems to hold that could not
/// be read as one.
fn parsed(
    text: &str,
    cwd: &Path,
    defined: &mut dyn FnMut(&str, &str) -> Option<u32>,
) -> (Vec<NewFinding>, usize) {
    // A list in a fence and lines beside it are both read: neither hides
    // the other.
    let (mut findings, mut unread, around) = listed_findings(text, cwd);
    let text = around.as_deref().unwrap_or(text);
    let lines: Vec<&str> = text.lines().collect();
    let starts: Vec<(usize, Place, &str)> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| locate(line).map(|(place, rest)| (index, place, rest)))
        .collect();
    let canonical = cwd.canonicalize().ok();
    for (position, (index, place, rest)) in starts.iter().enumerate() {
        let end = starts
            .get(position + 1)
            .map_or(lines.len(), |next| next.0)
            .max(index + 1);
        let lowered = lines[*index].to_lowercase();
        let (summary, mut scenario) = split_scenario(rest);
        let mut summary = summary.to_owned();
        if scenario.is_none() {
            scenario = lines[index + 1..end].iter().find_map(|line| {
                let trimmed = line.trim();
                scenario_after(trimmed).map(str::to_owned)
            });
        }
        summary = clean_summary(&summary);
        if summary.is_empty() {
            unread += 1;
            continue;
        }
        let file = relative(&place.file, cwd, canonical.as_deref());
        let mut line = place.line;
        if let Some(name) = &place.name {
            line = defined(&file, name);
            summary = format!("`{name}`: {summary}");
        }
        findings.push(NewFinding {
            file,
            line,
            severity: severity_of(&lowered).to_owned(),
            summary,
            failure_scenario: scenario.filter(|text| !text.is_empty()),
        });
    }
    (findings, unread)
}

/// The findings of a review that answered with a JSON list of objects
/// (`file`, `line`, `summary`, `failure_scenario`, `severity`), alone or in a
/// fence: a form a review may take instead of one line per finding. With
/// them, how many elements of the list could not be read as a finding, and
/// the text around the list when there was one.
fn listed_findings(text: &str, cwd: &Path) -> (Vec<NewFinding>, usize, Option<String>) {
    let fenced = text.split_once("```json").and_then(|(before, rest)| {
        let (inside, after) = rest.split_once("```")?;
        Some((inside, format!("{before}\n{after}")))
    });
    let (inside, around) = match &fenced {
        Some((inside, around)) => (*inside, around.clone()),
        None => (text, String::new()),
    };
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(inside.trim()) else {
        return (Vec::new(), 0, None);
    };
    let canonical = std::fs::canonicalize(cwd).ok();
    let said = |item: &serde_json::Value, key: &str| {
        let text = item.get(key)?.as_str()?.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    let findings: Vec<NewFinding> = list
        .iter()
        .filter_map(|item| {
            let severity = said(item, "severity").unwrap_or_default().to_lowercase();
            Some(NewFinding {
                file: relative(&said(item, "file")?, cwd, canonical.as_deref()),
                line: item
                    .get("line")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|line| u32::try_from(line).ok()),
                severity: if severity.contains("nit") {
                    "nit"
                } else {
                    "important"
                }
                .to_owned(),
                summary: said(item, "summary")?,
                failure_scenario: said(item, "failure_scenario"),
            })
        })
        .collect();
    let unread = list.len() - findings.len();
    (findings, unread, Some(around))
}

/// Where a finding says it is.
#[derive(Debug, PartialEq, Eq)]
struct Place {
    file: String,
    line: Option<u32>,
    /// The name given where a line number is expected.
    name: Option<String>,
}

/// The line of `text` where `name` is defined, when exactly one line looks
/// like its definition: the name as a whole word, followed by `(`, on a line
/// that opens a body or carries a word that declares a function.
pub(crate) fn defined_once(text: &str, name: &str) -> Option<u32> {
    let bare = name.rsplit(['.', ':']).next().unwrap_or(name);
    if bare.is_empty() {
        return None;
    }
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let defines = |line: &str| {
        let declared = ["fn ", "def ", "function ", "func ", "sub "]
            .iter()
            .any(|word| line.contains(word));
        let opens = line.trim_end().ends_with(['{', ':']);
        (declared || opens)
            && line.match_indices(bare).any(|(at, found)| {
                !line[..at].chars().next_back().is_some_and(part)
                    && line[at + found.len()..].trim_start().starts_with('(')
            })
    };
    let mut found = text
        .lines()
        .enumerate()
        .filter(|(_, line)| defines(line))
        .map(|(index, _)| index + 1);
    let first = found.next()?;
    found.next().is_none().then(|| u32::try_from(first).ok())?
}

/// The place and the rest of a line that opens a finding.
fn locate(line: &str) -> Option<(Place, &str)> {
    let mut offset = 0;
    for (index, word) in line.split(' ').enumerate() {
        let end = offset + word.len();
        if index > 6 {
            break;
        }
        if let Some(place) = path_and_line(word) {
            return Some((place, &line[end..]));
        }
        offset = end + 1;
    }
    None
}

fn path_and_line(word: &str) -> Option<Place> {
    let trimmed = word.trim_matches(|c: char| "`()[]*,:;".contains(c));
    let (file, tail) = trimmed.rsplit_once(':')?;
    let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
    if file.is_empty() || file.contains(char::is_whitespace) {
        return None;
    }
    let name = file.rsplit('/').next().unwrap_or(file);
    let (_, extension) = name.rsplit_once('.')?;
    if !extension.chars().next().is_some_and(char::is_alphabetic) {
        return None;
    }
    if !digits.is_empty() {
        return Some(Place {
            file: file.to_owned(),
            line: digits.parse().ok(),
            name: None,
        });
    }
    // A name where the line is expected: only for a path with a folder, so
    // that a word of a sentence is not taken for one.
    let named = tail
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && tail
            .chars()
            .all(|c| c.is_alphanumeric() || "_.$".contains(c))
        && file.contains('/')
        && !file.contains("//");
    named.then(|| Place {
        file: file.to_owned(),
        line: None,
        name: Some(tail.to_owned()),
    })
}

/// Where `needle`, which is ASCII, is in `text`, whatever its case. The
/// text is searched as it is: a copy in lower case may have another length.
fn find_ascii(text: &str, needle: &str) -> Option<usize> {
    text.as_bytes()
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

fn scenario_after(text: &str) -> Option<&str> {
    let at = find_ascii(text, "failure scenario")?;
    let after = &text[at + "failure scenario".len()..];
    Some(after.trim_start_matches([':', ' ', '*']).trim())
}

fn split_scenario(rest: &str) -> (&str, Option<String>) {
    match find_ascii(rest, "failure scenario") {
        Some(at) => (
            rest[..at].trim_end(),
            scenario_after(&rest[at..]).map(str::to_owned),
        ),
        None => (rest, None),
    }
}

fn clean_summary(text: &str) -> String {
    const SEPARATORS: &[char] = &[' ', ':', '\u{2014}', '\u{2013}', '-', '*'];
    let mut text = text.trim_start_matches(SEPARATORS);
    for _ in 0..3 {
        let Some(word) = ["important", "pre-existing", "pre_existing", "nit"]
            .into_iter()
            .find(|word| find_ascii(text, word) == Some(0))
        else {
            break;
        };
        text = text[word.len()..].trim_start_matches(SEPARATORS);
    }
    text.trim().to_owned()
}

fn severity_of(lowered_line: &str) -> &'static str {
    let words: Vec<&str> = lowered_line
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    if lowered_line.contains("pre-existing")
        || lowered_line.contains("preexisting")
        || words.contains(&"pre_existing")
    {
        "pre_existing"
    } else if words.contains(&"nit") && !words.contains(&"important") {
        "nit"
    } else {
        "important"
    }
}

fn relative(file: &str, cwd: &Path, canonical: Option<&Path>) -> String {
    let path = Path::new(file);
    let stripped = path
        .strip_prefix(cwd)
        .ok()
        .or_else(|| canonical.and_then(|canonical| path.strip_prefix(canonical).ok()));
    stripped
        .map_or(file, |stripped| stripped.to_str().unwrap_or(file))
        .trim_start_matches("./")
        .to_owned()
}

/// Merges the findings of several reviewers: what a later one says of a
/// file and a line an earlier one already reported is said once. Two
/// findings of one reviewer are both kept, and so is one with no line.
pub(crate) fn merge_findings(groups: Vec<Vec<NewFinding>>) -> Vec<NewFinding> {
    let mut seen: HashSet<(String, u32)> = HashSet::new();
    let mut merged = Vec::new();
    for group in groups {
        let new: Vec<NewFinding> = group
            .into_iter()
            .filter(|finding| {
                finding
                    .line
                    .is_none_or(|line| !seen.contains(&(finding.file.clone(), line)))
            })
            .collect();
        seen.extend(new.iter().filter_map(|f| Some((f.file.clone(), f.line?))));
        merged.extend(new);
    }
    merged
}

// ---------------------------------------------------------------------------
// Planning

/// How a change is reviewed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The model name.
    pub(crate) model: String,
    /// How many reviewers; 0 skips the review.
    pub(crate) reviewers: u32,
}

/// How far each reviewer looks, in the order they run. One reviewer is a
/// `low` pass, quick (few, confident findings); the second, for a risky
/// change, is a `medium` pass, thorough: it reads every changed file whole.
const LEVELS: [&str; 2] = ["low", "medium"];

/// The severity of what is not a defect but a file the review did not get.
pub(crate) const NOT_READ: &str = "not read";

/// What the reviewers were given, said first in what is kept of a review.
fn read_line(whole: &str, given: &str, left: &[session::Left]) -> String {
    let kb = |text: &str| text.len().div_ceil(1024);
    let files = |text: &str| {
        text.lines()
            .filter(|line| line.starts_with("diff --git "))
            .count()
    };
    let beyond = "What the reviewers opened beyond it with their reading tools is not known.";
    if left.is_empty() {
        format!(
            "volee gave the whole diff of the change: {} file(s), {} KB. {beyond}",
            files(whole),
            kb(whole)
        )
    } else {
        format!(
            "volee gave the diff of {} file(s) of {}, {} KB of {} KB: the diff of {} file(s) was \
             left out, each said below. {beyond}",
            files(given),
            files(whole),
            kb(given),
            kb(whole),
            left.len()
        )
    }
}

/// Which instructions of the project the reviewers were given.
fn rules_line(rules: &gitread::Instructions) -> String {
    let mut line = if rules.given.is_empty() {
        "The project has no CLAUDE.md nor AGENTS.md on its base branch: none was given.".to_owned()
    } else {
        format!(
            "The project's instructions given, as they are on the base branch: {}.",
            rules.given.join(", ")
        )
    };
    if !rules.left.is_empty() {
        line = format!("{line} Left out: {}.", rules.left.join(", "));
    }
    line
}

/// A file whose diff the request could not hold, said where findings are.
fn left_out(left: &session::Left) -> NewFinding {
    NewFinding {
        file: left.file.clone(),
        line: None,
        severity: NOT_READ.to_owned(),
        summary: format!(
            "the diff of this file ({} KB) was left out of the review: the change is larger \
             than one request holds ({} KB). Read it yourself.",
            left.bytes.div_ceil(1024),
            volee_proto::explain::MOST_DIFF_BYTES / 1024
        ),
        failure_scenario: None,
    }
}

/// The facts of a change for the rules, read from git.
pub(crate) fn change_of(target: &Target, tip: &str) -> Change {
    let numstat = gitread::numstat(&target.cwd, &target.base, tip).unwrap_or_default();
    let files: Vec<FileChange> = numstat
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let added = parts.next()?.parse().unwrap_or(0);
            let removed = parts.next()?.parse().unwrap_or(0);
            Some(FileChange {
                path: parts.next()?.to_owned(),
                added,
                removed,
            })
        })
        .collect();
    let commits = gitread::count(&target.cwd, &target.base, tip).unwrap_or(0);
    let lower = |file: &FileChange| file.path.to_lowercase();
    Change {
        repo: target.repo_name.clone(),
        branch: target.branch.clone(),
        base: target.base.clone(),
        tests_touched: files
            .iter()
            .any(|file| lower(file).contains("test") || lower(file).contains("spec")),
        migrations: files.iter().any(|file| lower(file).contains("migration")),
        files,
        commits,
        agent: "claude".to_owned(),
        developer: std::env::var("USER").unwrap_or_default(),
    }
}

/// Asks the Lua rules (the daemon's loaded ones, the same as the card's) how
/// to review `change`: the model and the number of reviewers (more when the
/// risk is high). Rules that fail or answer late give the safest plan.
pub(crate) fn plan_for(rules: &RulesService, change: &Change, repo_root: &Path, tip: &str) -> Plan {
    let report = rules.evaluate(repo_root, tip, change);
    Plan {
        model: report.evaluation.review.model.clone(),
        reviewers: u32::from(report.evaluation.review.reviewers),
    }
}

/// What `git` prints in `cwd`, or nothing when it fails or takes too long.
pub(crate) fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(cwd).args(args);
    answer(command, GIT_WITHIN)
}

/// How long one of these reads may take.
const GIT_WITHIN: Duration = Duration::from_secs(30);

/// What `command` prints, or nothing when it fails or takes longer than
/// `within`: a stuck one would keep a daemon that stops there for ever.
fn answer(mut command: Command, within: Duration) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let out = drain(child.stdout.take());
    let asked = Instant::now();
    let mut pause = Duration::from_millis(1);
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if asked.elapsed() >= within {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(20));
    };
    let said = out.join().unwrap_or_default();
    status.success().then(|| said.trim_end().to_owned())
}

// ---------------------------------------------------------------------------
// The service

/// What the reviewers said: the raw text, the cost and the findings, or why they failed.
pub(crate) type Reviewed = Result<(String, Option<f64>, Vec<NewFinding>), String>;

/// A branch to review, from an agent's card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    /// The repository's display name.
    pub(crate) repo_name: String,
    /// Its main checkout: what reviews are keyed by.
    pub(crate) repo_root: PathBuf,
    /// The worktree the review runs in.
    pub(crate) cwd: PathBuf,
    /// The branch.
    pub(crate) branch: String,
    /// The branch it goes into.
    pub(crate) base: String,
    /// The base is one volee picked: nothing says where the work goes.
    pub(crate) guessed: bool,
}

impl Target {
    /// The target of an agent's card, when it has a branch and a base.
    pub(crate) fn of(card: &AgentCard) -> Option<Self> {
        let repo = card.repo.as_ref()?;
        Some(Self {
            repo_name: repo.name.clone(),
            repo_root: repo.root.clone(),
            // The work of a mission is not where its coordinator is.
            cwd: repo.worktree.clone().unwrap_or_else(|| card.cwd.clone()),
            branch: repo.branch.clone()?,
            base: repo.base.clone()?,
            guessed: repo.base_source.as_deref() == Some(volee_git::BaseSource::Guess.label()),
        })
    }

    /// The commit the branch points at, read from git.
    pub(crate) fn tip(&self) -> Option<String> {
        git(
            &self.cwd,
            &[
                "rev-parse",
                "--verify",
                &format!("refs/heads/{}", self.branch),
            ],
        )
    }

    pub(crate) fn repo_key(&self) -> String {
        self.repo_root.to_string_lossy().into_owned()
    }
}

/// What asking for a review did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Requested {
    /// A review was queued now.
    Queued,
    /// The tip already has a review (any status): nothing was queued.
    Exists,
    /// The rules say not to review this change (0 reviewers).
    Skipped,
    /// The review is switched off.
    Disabled,
    /// The branch has no readable tip.
    NoTip,
}

/// What taking the review of a commit into another session did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joined {
    /// The review of that commit began: its number.
    Began(i64),
    /// That commit has a review already, or none can be recorded.
    Exists,
}

/// The review service: queue, cache and runner.
pub(crate) struct Reviews {
    settings: volee_config::Review,
    /// The settings of the moment.
    live: Option<Arc<crate::settings::Live>>,
    rules: Arc<RulesService>,
    store: Arc<Mutex<Store>>,
    reviewer: Arc<dyn Reviewer>,
    slots: Arc<Semaphore>,
    /// The works that finished while the automatic review was off, as
    /// repository, branch and tip: switched on, it leaves them alone.
    passed: Mutex<Vec<[String; 3]>>,
    /// The reviews nobody asked for that wait for a slot.
    unasked: Mutex<HashSet<i64>>,
}

impl std::fmt::Debug for Reviews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reviews").finish_non_exhaustive()
    }
}

/// Now, in milliseconds.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

impl Reviews {
    /// The service over the database at `database`. Reviews a stopped daemon
    /// left unfinished are failed: nothing is resumed.
    pub(crate) fn open(
        settings: volee_config::Review,
        rules: Arc<RulesService>,
        database: &Path,
        reviewer: Arc<dyn Reviewer>,
    ) -> Result<Self, volee_store::StoreError> {
        let store = Store::open(database)?;
        match store.interrupt_reviews(now()) {
            Ok(0) => {}
            Ok(count) => tracing::info!(count, "failed the reviews a stop interrupted"),
            Err(error) => tracing::warn!(%error, "cannot fail the interrupted reviews"),
        }
        let passed = store.kept(PASSED).unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read which works are not to be reviewed");
            None
        });
        let passed = passed.and_then(|text| serde_json::from_str(&text).ok());
        Ok(Self {
            passed: Mutex::new(passed.unwrap_or_default()),
            unasked: Mutex::default(),
            slots: Arc::new(Semaphore::new(settings.concurrency.max(1))),
            settings,
            live: None,
            rules,
            store: Arc::new(Mutex::new(store)),
            reviewer,
        })
    }

    /// Follows the settings as they change: a "no" to the automatic review
    /// holds at once.
    #[must_use]
    pub(crate) fn following(mut self, live: Arc<crate::settings::Live>) -> Self {
        self.live = Some(live);
        self
    }

    /// Whether finished work is reviewed as soon as it appears.
    pub(crate) fn automatic(&self) -> bool {
        self.settings.enabled
            && self
                .live
                .as_ref()
                .map_or(self.settings.auto, |live| live.on("review.auto"))
    }

    /// Whether reviews are on at all.
    pub(crate) fn enabled(&self) -> bool {
        self.settings.enabled
    }

    /// How the rules say to review `target` at `tip`. Blocking.
    pub(crate) fn plan(&self, target: &Target, tip: &str) -> Plan {
        plan_for(&self.rules, &change_of(target, tip), &target.repo_root, tip)
    }

    /// The slots the sessions share: never more at once than the setting says.
    pub(crate) fn slots(&self) -> Arc<Semaphore> {
        Arc::clone(&self.slots)
    }

    /// Begins the review of `target` at `tip` for a session that writes it
    /// with the explanation (ADR 0092): the same record as a review asked
    /// alone, so that one commit never has two. A failed one is begun again.
    pub(crate) fn join(&self, target: &Target, tip: &str, plan: &Plan, asked: bool) -> Joined {
        let store = self.lock();
        let new = NewReview {
            repo: &target.repo_key(),
            branch: &target.branch,
            tip,
            base: &target.base,
            reviewers: 1,
            model: &plan.model,
            at: now(),
        };
        let id = match store.begin_review(&new) {
            Ok(Some(id)) => id,
            Ok(None) => {
                let existing = store.review(new.repo, &target.branch, tip).ok().flatten();
                match existing {
                    Some(review)
                        if review.status == review_status::FAILED
                            && store.retry_review(review.id, now()).unwrap_or(false) =>
                    {
                        review.id
                    }
                    Some(review) if asked => {
                        self.unasked().remove(&review.id);
                        return Joined::Exists;
                    }
                    _ => return Joined::Exists,
                }
            }
            Err(error) => {
                tracing::warn!(%error, "cannot record the review");
                return Joined::Exists;
            }
        };
        store.start_review(id, now()).ok();
        Joined::Began(id)
    }

    /// Keeps what the session of [`Self::join`] said of the review `id`.
    pub(crate) fn joined(&self, id: i64, outcome: Reviewed) {
        self.settle(id, Ok(outcome));
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The review of a branch at its current tip, if one was asked for.
    pub(crate) fn current(&self, target: &Target) -> Option<StoredReview> {
        let tip = target.tip()?;
        self.lock()
            .review(&target.repo_key(), &target.branch, &tip)
            .map_err(|error| tracing::warn!(%error, "cannot read the review"))
            .ok()
            .flatten()
    }

    /// Queues the review the person asks for of the branch at its current tip,
    /// unless the tip has one already. `retry` also redoes a failed one.
    /// Blocking (git, the rules): call it from a blocking thread. The review
    /// itself runs on the Tokio runtime `handle`.
    pub(crate) fn request(
        self: &Arc<Self>,
        handle: &tokio::runtime::Handle,
        target: &Target,
        retry: bool,
    ) -> Requested {
        self.queue(handle, target, retry, true)
    }

    /// [`Self::request`]; `asked` says whether the person did.
    fn queue(
        self: &Arc<Self>,
        handle: &tokio::runtime::Handle,
        target: &Target,
        retry: bool,
        asked: bool,
    ) -> Requested {
        if !self.settings.enabled {
            return Requested::Disabled;
        }
        let Some(tip) = target.tip() else {
            return Requested::NoTip;
        };
        let plan = self.plan(target, &tip);
        if plan.reviewers == 0 {
            return Requested::Skipped;
        }
        let id = {
            let store = self.lock();
            let new = NewReview {
                repo: &target.repo_key(),
                branch: &target.branch,
                tip: &tip,
                base: &target.base,
                reviewers: plan.reviewers.min(2),
                model: &plan.model,
                at: now(),
            };
            match store.begin_review(&new) {
                Ok(Some(id)) => {
                    if !asked {
                        self.unasked().insert(id);
                    }
                    id
                }
                Ok(None) => {
                    let existing = store.review(new.repo, &target.branch, &tip).ok().flatten();
                    match existing {
                        Some(review)
                            if retry
                                && review.status == review_status::FAILED
                                && store.retry_review(review.id, now()).unwrap_or(false) =>
                        {
                            review.id
                        }
                        Some(review) if asked => {
                            // It waits: now it is the person's.
                            self.unasked().remove(&review.id);
                            return Requested::Exists;
                        }
                        _ => return Requested::Exists,
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "cannot record the review");
                    return Requested::Exists;
                }
            }
        };
        let service = Arc::clone(self);
        let target = target.clone();
        handle.spawn(async move {
            service.run(id, target, tip, plan).await;
        });
        Requested::Queued
    }

    async fn run(self: Arc<Self>, id: i64, target: Target, tip: String, plan: Plan) {
        let Ok(_slot) = Arc::clone(&self.slots).acquire_owned().await else {
            return;
        };
        let service = Arc::clone(&self);
        let outcome = tokio::task::spawn_blocking(move || {
            // Switched off while it waited: it does not start.
            if service.unasked().remove(&id) && !service.automatic() {
                if let Err(error) = service.lock().forget_pending_review(id) {
                    tracing::warn!(%error, "cannot forget a review that did not start");
                }
                service.pass(&target, tip);
                return None;
            }
            service.lock().start_review(id, now()).ok();
            Some(service.run_reviewers(&target, &tip, &plan))
        })
        .await;
        if let Some(outcome) = outcome.transpose() {
            self.settle(id, outcome);
        }
    }

    fn unasked(&self) -> std::sync::MutexGuard<'_, HashSet<i64>> {
        self.unasked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Leaves `target` at `tip` to the person: it finished while the automatic
    /// review was off.
    fn pass(&self, target: &Target, tip: String) {
        let work = [target.repo_key(), target.branch.clone(), tip];
        let kept = {
            let mut passed = self
                .passed
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if passed.contains(&work) {
                return;
            }
            passed.push(work);
            let old = passed.len().saturating_sub(PASSED_KEPT);
            passed.drain(..old);
            serde_json::to_string(&*passed).unwrap_or_default()
        };
        if let Err(error) = self.lock().keep(PASSED, &kept) {
            tracing::warn!(%error, "cannot remember a work that is not to be reviewed");
        }
    }

    /// Whether `target` finished while the automatic review was off, and did not
    /// move since.
    fn was_passed(&self, target: &Target) -> bool {
        let passed: Vec<String> = {
            let passed = self
                .passed
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let repo = target.repo_key();
            let its = |work: &&[String; 3]| work[0] == repo && work[1] == target.branch;
            passed
                .iter()
                .filter(its)
                .map(|work| work[2].clone())
                .collect()
        };
        // Git is asked only when there is something to compare with.
        !passed.is_empty() && target.tip().is_some_and(|tip| passed.contains(&tip))
    }

    fn settle(&self, id: i64, outcome: Result<Reviewed, tokio::task::JoinError>) {
        let mut store = self.lock();
        match outcome {
            Ok(Ok((raw, cost, findings))) => {
                if let Err(error) = store.finish_review(id, now(), &raw, cost, &findings) {
                    tracing::warn!(%error, "cannot store the review");
                }
            }
            Ok(Err(reason)) => {
                tracing::info!(%reason, "a review failed");
                store.fail_review(id, now(), &reason).ok();
            }
            Err(error) => {
                store
                    .fail_review(id, now(), &format!("the review task failed: {error}"))
                    .ok();
            }
        }
    }

    /// Runs the reviewers one after the other (frugal: never two models at
    /// once) and merges what they found.
    fn run_reviewers(&self, target: &Target, tip: &str, plan: &Plan) -> Reviewed {
        let commits = gitread::commits(&target.cwd, &target.base, tip);
        let whole = crate::explain::diff_of(target, tip);
        let (Some(commits), Some(whole)) = (commits, whole) else {
            return Err("git could not read the change".to_owned());
        };
        // What one request cannot hold is left out by whole files, and each
        // is said: nothing is cut in silence.
        let most = usize::try_from(volee_proto::explain::MOST_DIFF_BYTES).unwrap_or(usize::MAX);
        let (diff, left) = session::fit(&whole, most);
        let rules = gitread::instructions(&target.cwd, &target.base);
        let mut raw = vec![read_line(&whole, &diff, &left), rules_line(&rules)];
        let mut cost: Option<f64> = None;
        let mut groups = vec![left.iter().map(left_out).collect()];
        for level in LEVELS.iter().take(plan.reviewers.clamp(1, 2) as usize) {
            let request = ReviewRequest {
                cwd: target.cwd.clone(),
                base: target.base.clone(),
                tip: tip.to_owned(),
                level,
                commits: commits.clone(),
                diff: diff.clone(),
                instructions: rules.text.clone(),
                model: plan.model.clone(),
                session_name: format!("{SESSION_PREFIX}-{}-{level}", &tip[..tip.len().min(8)]),
            };
            let output = self.reviewer.review(&request)?;
            let mut file_at = |file: &str| gitread::blob(&target.cwd, tip, file);
            groups.push(read_review(&output.text, &target.cwd, &mut file_at));
            raw.push(format!("## {level}\n{}", output.text.trim()));
            cost = match (cost, output.cost_usd) {
                (Some(a), Some(b)) => Some(a + b),
                (a, b) => a.or(b),
            };
        }
        Ok((raw.join("\n\n"), cost, merge_findings(groups)))
    }

    /// Reviews the finished work of every card that has none for its tip. While
    /// the automatic review is off, only notes it, so that switching it on does
    /// not review all that is there at once.
    pub(crate) fn review_finished(
        self: &Arc<Self>,
        handle: &tokio::runtime::Handle,
        cards: &[AgentCard],
        explains: Option<&Arc<crate::explain::Explains>>,
    ) {
        let automatic = self.automatic();
        // An agent that ended is reviewed when the person asks, not on its own.
        for card in cards.iter().filter(|card| card.finished_work && card.alive) {
            if is_review_session(card.name.as_deref()) {
                continue;
            }
            // It would ask git what git does not say.
            if card.git_silence.is_some() {
                continue;
            }
            let Some(target) = Target::of(card) else {
                continue;
            };
            let review = automatic && !self.was_passed(&target);
            // An explanation written ahead of time carries the review that is
            // due: one session for one commit, never two (ADR 0092).
            let taken = explains.is_some_and(|explains| explains.finished(handle, &target, review));
            if review {
                if !taken {
                    self.queue(handle, &target, false, false);
                }
            } else if !automatic && let Some(tip) = target.tip() {
                self.pass(&target, tip);
            }
        }
    }
}

/// Reviews finished work as it appears, while the setting says so, until `stop`, and
/// explains it where the person's setting says ahead of time. One repository beside the
/// other: git may be silent in one of them.
pub(crate) async fn watch_finished(
    reviews: Arc<Reviews>,
    explains: Option<Arc<crate::explain::Explains>>,
    agents: Arc<Agents>,
    mut stop: watch::Receiver<bool>,
) {
    let mut revisions = agents.subscribe();
    let handle = tokio::runtime::Handle::current();
    let mut looking = ByRepo::default();
    let mut over: Option<PathBuf> = None;
    loop {
        let only = over.take();
        // Work that moved since git was read is not finished in it.
        if let Some(Now {
            mut view, unread, ..
        }) = agents.now().await
        {
            let read = |card: &AgentCard| !unread.contains(&card.session_id);
            view.agents
                .retain(|card| card.finished_work && card.alive && read(card));
            let (reviews, handle) = (Arc::clone(&reviews), handle.clone());
            let explains = explains.clone();
            looking.each(view.agents, only.as_deref(), move |cards| {
                reviews.review_finished(&handle, cards, explains.as_ref());
            });
        }
        tokio::select! {
            root = looking.over() => over = Some(root),
            moved = revisions.changed() => if moved.is_err() { return },
            _ = stop.changed() => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // What `/code-review low` printed on a two-bug branch (Claude Code
    // 2.1.330, haiku), and what `medium` printed. Real outputs, trimmed.
    const LOW: &str = "util.py:10 \u{2014} important \u{2014} `last(xs)` lit `xs[len(xs)]`, hors bornes. Fix : `return xs[-1]`.\n\nutil.py:14 \u{2014} important \u{2014} `percent(a, b)` divise sans garde : `percent(1, 0)` l\u{e8}ve `ZeroDivisionError`.\n\nBoth functions are new in this diff.";
    const MEDIUM: &str = "Le diff a \u{e9}t\u{e9} lu.\n\n2 findings (2 \u{1f534} Important):\n\n1. \u{1f534} Important `/work/trial/util.py:8`: last(xs) crashes on any list. Fix: return xs[-1].\n\n   Failure scenario: last([1, 2, 3]) \u{2192} IndexError.\n\n2. \u{1f534} Important `/work/trial/util.py:12`: percent(a, b) ne g\u{e8}re pas b == 0. Fix: lever ValueError.\n\n   Failure scenario: percent(5, 0) \u{2192} ZeroDivisionError.\n\nAucun autre d\u{e9}faut.";

    #[test]
    fn a_stuck_command_is_given_up() {
        let run = |script: &str, ms| {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            answer(command, Duration::from_millis(ms))
        };
        assert_eq!(run("echo done", 10_000).as_deref(), Some("done"));
        assert_eq!(run("echo no; exit 1", 10_000), None);
        let asked = Instant::now();
        assert_eq!(run("exec sleep 20", 200), None);
        assert!(asked.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn the_low_layout_gives_file_line_severity_and_summary() {
        let findings = parse_findings(LOW, Path::new("/work/trial"));
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].file, "util.py");
        assert_eq!(findings[0].line, Some(10));
        assert_eq!(findings[0].severity, "important");
        assert!(findings[0].summary.starts_with("`last(xs)` lit"));
        assert_eq!(findings[1].line, Some(14));
        assert!(findings[1].summary.contains("ZeroDivisionError"));
    }

    #[test]
    fn the_numbered_layout_gives_absolute_paths_made_relative_and_the_scenario() {
        let findings = parse_findings(MEDIUM, Path::new("/work/trial"));
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].file, "util.py");
        assert_eq!(findings[0].line, Some(8));
        assert_eq!(findings[0].severity, "important");
        assert!(findings[0].summary.starts_with("last(xs) crashes"));
        assert!(
            findings[0]
                .failure_scenario
                .as_deref()
                .unwrap()
                .starts_with("last([1, 2, 3])")
        );
        assert_eq!(findings[1].line, Some(12));
    }

    #[test]
    fn nits_and_pre_existing_findings_are_told_apart() {
        let text = "src/a.rs:3 - nit - rename x\nsrc/b.rs:9 - pre-existing - old unwrap\n";
        let findings = parse_findings(text, Path::new("/w"));
        assert_eq!(findings[0].severity, "nit");
        assert_eq!(findings[0].summary, "rename x");
        assert_eq!(findings[1].severity, "pre_existing");
        assert_eq!(findings[1].summary, "old unwrap");
    }

    /// A real answer of `/code-review low` (Claude Code 2.1.358, haiku): three
    /// of its four findings name a function where the line is expected.
    #[test]
    fn a_finding_that_names_a_function_and_no_line_is_never_lost() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/explain/medium-review-no-lines.txt"
        );
        let text = std::fs::read_to_string(path)
            .unwrap()
            .replace("{DASH}", "\u{2014}");
        let source = "export class PaymentGateway {\n  async refund(order, amount) {\n    \
                      return this.client.refund(order.id);\n  }\n}\n";
        let mut defined = |file: &str, name: &str| {
            file.ends_with("gateway.ts")
                .then(|| defined_once(source, name))?
        };
        let findings = parse_findings_at(&text, Path::new("/w"), &mut defined);
        let found: Vec<(&str, Option<u32>, &str)> = findings
            .iter()
            .map(|f| (f.file.as_str(), f.line, f.severity.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("packages/api/src/refunds/policy.ts", Some(11), "important"),
                ("packages/payments/src/gateway.ts", Some(2), "important"),
                ("packages/api/src/refunds/service.ts", None, "important"),
                ("packages/payments/src/gateway.ts", Some(2), "nit"),
            ]
        );
        assert!(
            findings[1].summary.starts_with("`refund`: "),
            "{}",
            findings[1].summary
        );
        assert!(
            findings[2]
                .summary
                .starts_with("`create`: le remboursement part")
        );
        // Two findings of one reviewer on one function are two findings.
        assert_eq!(merge_findings(vec![findings.clone()]).len(), 4);
        // With nothing to find the name in, all four are kept on their file.
        let kept = parse_findings(&text, Path::new("/w"));
        assert_eq!(kept.len(), 4);
        assert_eq!(kept.iter().filter(|f| f.line.is_none()).count(), 3);
    }

    #[test]
    fn a_name_is_on_a_line_only_when_one_line_defines_it() {
        let text = "fn refund(order) {\n  check(order);\n}\nfn check(order) {\n}\n\
                    def check(x):\n  refund(x)\n";
        assert_eq!(
            defined_once(text, "refund"),
            Some(1),
            "the call is not a definition"
        );
        assert_eq!(defined_once(text, "Gateway.refund"), Some(1));
        assert_eq!(defined_once(text, "check"), None, "two definitions");
        assert_eq!(defined_once(text, "absent"), None);
        assert_eq!(defined_once(text, "fund"), None, "a part of a name");
    }

    #[test]
    fn letters_that_change_length_in_lower_case_do_not_cut_a_character() {
        let text =
            "src/a.rs:3 - important - \u{1e9e}\u{130}\u{e9} wrong. FAILURE Scenario: \u{130} x";
        let findings = parse_findings(text, Path::new("/w"));
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].summary, "\u{1e9e}\u{130}\u{e9} wrong.");
        assert_eq!(findings[0].failure_scenario.as_deref(), Some("\u{130} x"));
        assert_eq!(
            scenario_after("\u{1e9e}\u{e9}failure scenario: x"),
            Some("x")
        );
        assert_eq!(
            clean_summary("\u{130}nit - NIT - x"),
            "\u{130}nit - NIT - x"
        );
        assert_eq!(clean_summary("Important - NIT - x"), "x");
    }

    #[test]
    fn a_finding_is_a_place_only_when_the_change_has_that_place() {
        let text = "src/a.rs:2 - important - real\n\
                    ../outside/secret.txt:1 - important - planted\n\
                    /etc/conf.d/x.conf:3 - important - absolute\n\
                    src/gone.rs:4 - nit - no file\n\
                    src/a.rs:99 - important - no line\n\
                    src/a.rs:0 - important - line zero\n";
        let mut file_at = |file: &str| (file == "src/a.rs").then(|| "one\ntwo\nthree\n".to_owned());
        let findings = read_review(text, Path::new("/w"), &mut file_at);
        let shown: Vec<(&str, Option<u32>)> =
            findings.iter().map(|f| (f.file.as_str(), f.line)).collect();
        assert_eq!(
            shown,
            [
                ("src/a.rs", Some(2)),
                (NO_FILE, None),
                (NO_FILE, None),
                ("src/gone.rs", None),
                ("src/a.rs", None),
                ("src/a.rs", None),
            ]
        );
        assert_eq!(findings[0].summary, "real");
        assert!(findings[1].summary.starts_with(
            "[said of `../outside/secret.txt:1`, which is not a file of this repository] planted"
        ));
        assert!(findings[2].summary.contains("`/etc/conf.d/x.conf:3`"));
        assert_eq!(findings[3].summary, "[no such file at this commit] no file");
        assert_eq!(
            findings[4].summary,
            "[the file has no line 99 at this commit] no line"
        );
        assert!(findings[5].summary.starts_with("[the file has no line 0"));
    }

    #[test]
    fn what_cannot_be_read_as_a_finding_is_counted_never_dropped() {
        let text = "Two remarks.\n\n```json\n[\n  {\"file\": \"src/a.rs\", \"line\": 1, \
                    \"summary\": \"in the list\"},\n  {\"line\": 2, \"summary\": \"no file\"},\n  \
                    {\"file\": \"src/a.rs\"}\n]\n```\n\nsrc/a.rs:2 - nit - beside the list\n\
                    src/a.rs:3 - important -\n";
        let mut file_at = |_: &str| Some("one\ntwo\nthree\n".to_owned());
        let findings = read_review(text, Path::new("/w"), &mut file_at);
        let said: Vec<(&str, &str)> = findings
            .iter()
            .map(|f| (f.severity.as_str(), f.summary.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                ("important", "in the list"),
                ("nit", "beside the list"),
                (
                    NOT_READ,
                    "3 finding(s) of the review could not be read as one: read its text"
                ),
            ]
        );
        assert_eq!(findings[2].file, NO_FILE);
    }

    #[test]
    fn a_word_of_a_sentence_is_not_a_finding_without_a_line() {
        for prose in [
            "see v1.2:beta for more",
            "README.md:intro says it",
            "https://example.com/a.html:top - nit - x",
        ] {
            assert_eq!(parse_findings(prose, Path::new("/w")), [], "{prose}");
        }
    }

    #[test]
    fn prose_and_a_clean_review_give_no_finding() {
        let text = "No issues found. Listening on localhost:8080 was fine, see v1.2:3.";
        assert_eq!(parse_findings(text, Path::new("/w")).len(), 0);
        assert_eq!(parse_findings("", Path::new("/w")).len(), 0);
    }

    #[test]
    fn two_reviewers_report_a_line_once() {
        let one = parse_findings(LOW, Path::new("/work/trial"));
        let mut two = parse_findings(MEDIUM, Path::new("/work/trial"));
        two[0].line = Some(10);
        let merged = merge_findings(vec![one, two]);
        assert_eq!(merged.len(), 3);
    }

    #[test]
    fn the_command_is_read_only_hookless_and_named() {
        let request = ReviewRequest {
            cwd: PathBuf::from("/w"),
            base: "main".into(),
            tip: "abc".into(),
            level: "medium",
            commits: "abc fix".into(),
            diff: "+x".into(),
            instructions: "Never join SQL.".into(),
            model: "haiku".into(),
            session_name: "volee-review-abc-medium".into(),
        };
        let args = ClaudeReviewer::args(&request);
        assert!(args.windows(2).any(|w| w == ["--model", "haiku"]));
        assert!(args.windows(2).any(|w| w == ["--tools", "Read,Grep,Glob"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["--disallowedTools", "mcp__*"])
        );
        assert!(args.iter().any(|a| a == "--strict-mcp-config"));
        assert!(args.windows(2).any(|w| w == ["--setting-sources", "user"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["--append-system-prompt", "Never join SQL."])
        );
        assert!(args.iter().any(|a| a == "--max-budget-usd"));
        assert!(args.iter().any(|a| a.contains("disableAllHooks")));
        for never in ["Bash", "plan", "/code-review", "--fix", "Edit"] {
            assert!(!args.iter().any(|a| a.contains(never)), "{never}");
        }
        let (_stop, stopped) = watch::channel(false);
        let reviewer = ClaudeReviewer::new("claude".into(), Duration::from_secs(1), stopped)
            .speaking(Some("fran\u{e7}ais".into()));
        let input = reviewer.input(&request);
        assert!(input.starts_with("Review a change before a person reads it."));
        assert!(input.contains(
            "Write this whole answer in the language named \"fran\u{e7}ais\" (these quotes hold"
        ));
        assert!(input.contains("Look further than a first pass would"));
        assert!(input.contains("commits (git log main..abc)\nabc fix\n"));
        assert!(is_review_session(Some(&request.session_name)));
        assert!(!is_review_session(Some("my work")));
        assert!(!is_review_session(None));
    }

    #[test]
    fn what_the_review_did_not_get_is_said_file_by_file() {
        let left = [session::Left {
            file: "src/big.rs".into(),
            bytes: 300 * 1024,
        }];
        let one = format!("diff --git a/x b/x\n{}\n", "+".repeat(100 * 1024 - 20));
        let whole = format!(
            "{one}diff --git a/src/big.rs b/src/big.rs\n{}",
            "+".repeat(300 * 1024)
        );
        let line = read_line(&whole, &one, &left);
        assert!(line.contains("1 file(s) of 2, 100 KB of 401 KB"), "{line}");
        assert!(line.contains("the diff of 1 file(s) was left out"));
        let all = read_line(&one, &one, &[]);
        assert!(
            all.contains("the whole diff of the change: 1 file(s), 100 KB."),
            "{all}"
        );
        assert!(all.contains("is not known"));
        let finding = left_out(&left[0]);
        assert_eq!((finding.file.as_str(), finding.line), ("src/big.rs", None));
        assert_eq!(finding.severity, NOT_READ);
        assert!(finding.summary.contains("(300 KB)") && finding.summary.contains("(250 KB)"));
    }

    #[test]
    fn the_json_output_gives_the_text_and_the_cost() {
        let ok = parse_output(r#"{"is_error":false,"result":"a.py:1 - x","total_cost_usd":0.02}"#)
            .unwrap();
        assert_eq!(ok.text, "a.py:1 - x");
        assert_eq!(ok.cost_usd, Some(0.02));
        assert!(parse_output(r#"{"is_error":true,"result":"boom"}"#).is_err());
        assert!(parse_output("not json").is_err());
    }

    // ---- the service, over a real temporary repository and a fake reviewer

    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Fake {
        calls: AtomicUsize,
        running: AtomicUsize,
        most: AtomicUsize,
        fail: bool,
        levels: Mutex<Vec<String>>,
    }

    impl Reviewer for Fake {
        fn review(&self, request: &ReviewRequest) -> Result<ReviewOutput, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(150));
            self.running.fetch_sub(1, Ordering::SeqCst);
            self.levels.lock().unwrap().push(format!(
                "{} {} {}",
                request.level, request.model, request.session_name
            ));
            if self.fail {
                return Err("the fake failed".to_owned());
            }
            let line = if request.level == "low" { 8 } else { 9 };
            Ok(ReviewOutput {
                text: format!(
                    "util.py:{line} - important - bug found by {}",
                    request.level
                ),
                cost_usd: Some(0.01),
            })
        }
    }

    fn run_git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A repository with `main` and a branch that adds a line.
    fn repo(branch: &str) -> (tempfile::TempDir, Target) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        run_git(root, &["init", "-q", "-b", "main"]);
        std::fs::write(root.join("util.py"), "a = 1\n").unwrap();
        run_git(root, &["add", "-A"]);
        run_git(root, &["commit", "-qm", "base"]);
        run_git(root, &["switch", "-qc", branch]);
        std::fs::write(root.join("util.py"), "a = 1\nb = 2\n".repeat(6)).unwrap();
        run_git(root, &["commit", "-qam", "work"]);
        let target = Target {
            guessed: false,
            repo_name: "trial".to_owned(),
            repo_root: root.to_owned(),
            cwd: root.to_owned(),
            branch: branch.to_owned(),
            base: "main".to_owned(),
        };
        (dir, target)
    }

    fn service(
        fake: &Arc<Fake>,
        concurrency: usize,
        enabled: bool,
    ) -> (tempfile::TempDir, Arc<Reviews>) {
        let dir = tempfile::tempdir().unwrap();
        let settings = volee_config::Review {
            enabled,
            concurrency,
            ..volee_config::Review::default()
        };
        let reviews = Reviews::open(
            settings,
            RulesService::new(dir.path().join("config")),
            &dir.path().join("volee.db"),
            fake.clone(),
        )
        .unwrap();
        (dir, Arc::new(reviews))
    }

    async fn ask(reviews: &Arc<Reviews>, target: &Target, retry: bool) -> Requested {
        let handle = tokio::runtime::Handle::current();
        let (reviews, target) = (Arc::clone(reviews), target.clone());
        tokio::task::spawn_blocking(move || reviews.request(&handle, &target, retry))
            .await
            .unwrap()
    }

    async fn settled(reviews: &Arc<Reviews>, target: &Target) -> StoredReview {
        for _ in 0..1200 {
            if let Some(review) = reviews.current(target)
                && (review.status == review_status::DONE || review.status == review_status::FAILED)
            {
                return review;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the review did not settle");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_tip_is_reviewed_once_and_its_findings_are_stored() {
        let fake = Arc::new(Fake::default());
        let (_db, reviews) = service(&fake, 1, true);
        let (_repo, target) = repo("feat");
        assert_eq!(ask(&reviews, &target, false).await, Requested::Queued);
        let done = settled(&reviews, &target).await;
        assert_eq!(done.status, review_status::DONE);
        assert_eq!(done.findings.len(), 1);
        assert_eq!(done.findings[0].file, "util.py");
        assert_eq!(done.findings[0].line, Some(8));
        assert_eq!(done.model, "haiku");
        assert_eq!(done.cost_usd, Some(0.01));
        // The same tip, asked again (even with retry): never reviewed twice.
        assert_eq!(ask(&reviews, &target, true).await, Requested::Exists);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
        let levels = fake.levels.lock().unwrap().clone();
        assert!(
            levels[0].starts_with("low haiku volee-review-"),
            "{levels:?}"
        );
        let name = levels[0].split(' ').nth(2).unwrap();
        assert!(is_review_session(Some(name)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_review_is_not_redone_unless_asked() {
        let fake = Arc::new(Fake {
            fail: true,
            ..Fake::default()
        });
        let (_db, reviews) = service(&fake, 1, true);
        let (_repo, target) = repo("feat");
        assert_eq!(ask(&reviews, &target, false).await, Requested::Queued);
        let failed = settled(&reviews, &target).await;
        assert_eq!(failed.status, review_status::FAILED);
        assert!(failed.error.unwrap().contains("the fake failed"));
        assert_eq!(ask(&reviews, &target, false).await, Requested::Exists);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
        assert_eq!(ask(&reviews, &target, true).await, Requested::Queued);
        for _ in 0..1200 {
            if fake.calls.load(Ordering::SeqCst) >= 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_switched_off_service_reviews_nothing() {
        let fake = Arc::new(Fake::default());
        let (_db, reviews) = service(&fake, 1, false);
        let (_repo, target) = repo("feat");
        assert_eq!(ask(&reviews, &target, true).await, Requested::Disabled);
        assert!(!reviews.enabled() && !reviews.automatic());
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
    }

    /// The card of an agent whose work on `target` is finished.
    fn finished(target: &Target) -> AgentCard {
        AgentCard {
            handle: None,
            session_id: "s1".to_owned(),
            name: Some("trial".to_owned()),
            background: true,
            alive: true,
            pid: None,
            cwd: target.cwd.clone(),
            started_at: None,
            state: volee_core::state::AgentState::Idle,
            waiting_for: None,
            repo: Some(volee_proto::methods::RepoFacts {
                name: target.repo_name.clone(),
                root: target.repo_root.clone(),
                worktree: None,
                branch: Some(target.branch.clone()),
                base: Some(target.base.clone()),
                base_source: None,
            }),
            git: None,
            git_error: None,
            git_silence: None,
            hooks: volee_proto::methods::HookFacts::default(),
            waits_for_person: None,
            asks_above: None,
            interrupted: None,
            finished_work: true,
        }
    }

    async fn look(reviews: &Arc<Reviews>, targets: &[&Target]) {
        let handle = tokio::runtime::Handle::current();
        let reviews = Arc::clone(reviews);
        let cards: Vec<AgentCard> = targets.iter().map(|target| finished(target)).collect();
        tokio::task::spawn_blocking(move || reviews.review_finished(&handle, &cards, None))
            .await
            .unwrap();
    }

    /// A service that follows `settings.json`, and a way to write it.
    fn following(fake: &Arc<Fake>) -> (tempfile::TempDir, Arc<Reviews>, impl Fn(bool)) {
        let (dir, reviews) = service(fake, 1, true);
        let config = dir.path().join("config.lua");
        let live = crate::settings::Live::new(config, &volee_config::Config::default(), None);
        let reviews = Arc::into_inner(reviews).unwrap().following(Arc::new(live));
        let file = dir.path().join("settings.json");
        let switch = move |on: bool| {
            std::fs::write(&file, format!("{{\"review\": {{\"auto\": {on}}}}}")).unwrap();
        };
        (dir, Arc::new(reviews), switch)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_automatic_review_follows_the_setting_at_once_both_ways() {
        let fake = Arc::new(Fake::default());
        let (dir, reviews, switch) = following(&fake);
        let (_repo_old, old) = repo("feat-old");
        let (repo_new, new) = repo("feat-new");
        switch(false);
        look(&reviews, &[&old]).await;
        assert!(reviews.current(&old).is_none(), "it is off");
        // On: what was there is left alone, what finishes now is reviewed.
        switch(true);
        look(&reviews, &[&old, &new]).await;
        settled(&reviews, &new).await;
        assert!(reviews.current(&old).is_none(), "it was there before");
        // Off again: the next work is not.
        switch(false);
        std::fs::write(repo_new.path().join("util.py"), "a = 3\n").unwrap();
        run_git(repo_new.path(), &["commit", "-qam", "more"]);
        look(&reviews, &[&old, &new]).await;
        assert!(reviews.current(&new).is_none());
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
        // A daemon that starts remembers which ones, and the person still asks.
        let again = Reviews::open(
            volee_config::Review::default(),
            RulesService::new(dir.path().join("config")),
            &dir.path().join("volee.db"),
            fake.clone(),
        )
        .unwrap();
        assert!(again.was_passed(&old) && again.was_passed(&new));
        assert_eq!(ask(&reviews, &old, false).await, Requested::Queued);
        settled(&reviews, &old).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_review_that_waits_does_not_start_once_it_is_switched_off() {
        let fake = Arc::new(Fake::default());
        let (_db, reviews, switch) = following(&fake);
        let (_repo_a, a) = repo("feat-a");
        let (_repo_b, b) = repo("feat-b");
        switch(true);
        // Nothing starts while the only slot is taken.
        let slot = Arc::clone(&reviews.slots).acquire_owned().await.unwrap();
        look(&reviews, &[&a, &b]).await;
        assert!(reviews.current(&a).is_some() && reviews.current(&b).is_some());
        // The person asks for one of the two themselves.
        assert_eq!(ask(&reviews, &b, false).await, Requested::Exists);
        switch(false);
        drop(slot);
        settled(&reviews, &b).await;
        for _ in 0..1200 {
            if reviews.current(&a).is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(reviews.current(&a).is_none(), "it never started");
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn at_most_the_configured_number_of_reviews_run_at_once() {
        let fake = Arc::new(Fake::default());
        let (_db, reviews) = service(&fake, 1, true);
        let (_repo_a, a) = repo("feat-a");
        let (_repo_b, b) = repo("feat-b");
        ask(&reviews, &a, false).await;
        ask(&reviews, &b, false).await;
        settled(&reviews, &a).await;
        settled(&reviews, &b).await;
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
        assert_eq!(fake.most.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_rules_choose_the_reviewers_and_can_skip_the_review() {
        let fake = Arc::new(Fake::default());
        let (_db, reviews) = service(&fake, 1, true);
        let (repo_dir, target) = repo("feat");
        std::fs::create_dir_all(repo_dir.path().join(".volee")).unwrap();
        std::fs::write(
            repo_dir.path().join(".volee/rules.lua"),
            "return { sensitive_paths = { \"*.py\" } }\n",
        )
        .unwrap();
        ask(&reviews, &target, false).await;
        let done = settled(&reviews, &target).await;
        // A sensitive path is high risk: two reviewers, `low` then `medium`.
        assert_eq!(done.reviewers, 2);
        let levels = fake.levels.lock().unwrap().clone();
        assert_eq!(levels.len(), 2, "{levels:?}");
        assert!(levels[0].starts_with("low ") && levels[1].starts_with("medium "));
        assert_eq!(done.findings.len(), 2, "the passes found different lines");

        let (repo_dir, target) = repo("feat-skip");
        std::fs::create_dir_all(repo_dir.path().join(".volee")).unwrap();
        std::fs::write(
            repo_dir.path().join(".volee/rules.lua"),
            "return { review = { reviewers = 0 } }\n",
        )
        .unwrap();
        assert_eq!(ask(&reviews, &target, false).await, Requested::Skipped);
    }
}
