//! `volee review <agent>`: the change of an agent's branch as a pull request
//! shows it (ADR 0086), from a shell. The tree of its files in reading order,
//! with its groups and its counts; with `--file`, the diff of one of them.
//! It only reads: nothing is marked, sent or merged. With `--approve` it
//! ends the reading with nothing to report, and `--approve-back` takes that
//! back (ADR 0089): both are the person's, and the daemon refuses an agent.

use std::fmt::Write as _;

use anyhow::Result;
use volee_proto::change::{
    Approve, ApproveBack, ApproveBackParams, ApproveParams, Approving, ChangeTree, File,
    FileChange, FileDiff, FileParams, Group, GroupCount, LineKind, LinkChange, Parts, PartsParams,
    Status, Summary, SummaryParams, Told, TouchedParts, Tree, TreeParams, WorkSummary, Writer,
    folders,
};
use volee_proto::methods::Empty;
use volee_proto::ui::UiSubscribe;

use super::explain::Wanted;
use super::lead_acts::session;
use crate::connect::connect_or_start;
use crate::text::{one_line, printable};

/// How many folded files are named on the line of their group.
const NAMED_WHEN_FOLDED: usize = 3;

/// What `volee review` was asked.
#[derive(Debug, clap::Args)]
#[allow(clippy::struct_excessive_bools)] // The flags of a command.
pub(crate) struct Asked {
    /// The agent: its name, or the start of its session id.
    pub(crate) agent: String,
    /// Print the diff of this file of the change, not the tree.
    #[arg(long, value_name = "PATH")]
    pub(crate) file: Option<String>,
    /// Print what the daemon answers, as JSON.
    #[arg(long)]
    pub(crate) json: bool,
    /// List every file: unfold the lock files, the generated files and the
    /// folders of a large change.
    #[arg(long, conflicts_with = "file")]
    pub(crate) all: bool,
    /// Print the parts of the repository the change touches and the links
    /// between them, not the tree.
    #[arg(long, conflicts_with_all = ["file", "all"])]
    pub(crate) parts: bool,
    /// Print what the work is, in three parts: what was asked, what the
    /// agent says it did (its word, not a proof), and what volee checked
    /// itself. Each line says where it comes from.
    #[arg(long, conflicts_with_all = ["file", "all", "parts", "since", "approve", "approve_back"])]
    pub(crate) summary: bool,
    /// With --summary: print the whole request and the whole report, not
    /// their first sentence.
    #[arg(long, requires = "summary")]
    pub(crate) whole: bool,
    /// End your reading with nothing to report: volee keeps that you
    /// approved the commit the branch is at. Files you did not read are
    /// said, and do not refuse it. Only the person.
    #[arg(long, conflicts_with_all = ["file", "all", "parts", "since", "approve_back"])]
    pub(crate) approve: bool,
    /// Take your approval of this branch back. Only the person.
    #[arg(long, conflicts_with_all = ["file", "all", "parts", "since"])]
    pub(crate) approve_back: bool,
    /// Print the explanation of the change: what it does, why, what to look
    /// at first and one path through the code, each link found or not in
    /// the code, with the model that answered and what it cost. It is asked
    /// of the review session when this commit has none, which uses your
    /// quota, and costs nothing the second time. Only the person asks.
    #[arg(long, conflicts_with_all = ["file", "all", "parts", "since", "summary", "approve", "approve_back"])]
    pub(crate) explain: bool,
    /// With --explain: ask for the review too, in the same session.
    #[arg(long, requires = "explain")]
    pub(crate) with_review: bool,
    /// With --explain: ask again, for the last commit, even when an
    /// explanation is already written (of this commit or of an older one).
    #[arg(long, requires = "explain")]
    pub(crate) again: bool,
    /// Print what the explanation, the review, or both would cost (the time,
    /// then the tokens), and ask nothing.
    #[arg(long, conflicts_with_all = ["file", "all", "parts", "since", "summary", "approve", "approve_back", "explain"])]
    pub(crate) price: bool,
    /// Stop the explanation that is being written. Only the person.
    #[arg(long, conflicts_with_all = ["file", "all", "parts", "since", "summary", "approve", "approve_back", "explain", "price"])]
    pub(crate) stop_explain: bool,
    /// Only what changed after this commit, given by its whole name.
    #[arg(long, value_name = "COMMIT")]
    pub(crate) since: Option<String>,
    /// With --file: the first line to print, counted over the diff.
    #[arg(long, default_value_t = 0, requires = "file", value_name = "LINE")]
    pub(crate) offset: u32,
    /// With --file: how many lines to print at most; 0 for all of them.
    #[arg(long, requires = "file", value_name = "COUNT")]
    pub(crate) lines: Option<u32>,
}

pub(crate) async fn run(asked: Asked) -> Result<()> {
    let client = connect_or_start().await?;
    let snapshot = client.call::<UiSubscribe>(Empty {}).await?;
    let session_id = session(&snapshot.agents, &asked.agent)?;
    let explain = if asked.explain {
        Some(Wanted::Explain {
            with_review: asked.with_review,
            again: asked.again,
        })
    } else if asked.price {
        Some(Wanted::Price)
    } else {
        asked.stop_explain.then_some(Wanted::Stop)
    };
    if let Some(wanted) = explain {
        return super::explain::run(&client, session_id, &asked.agent, wanted, asked.json).await;
    }
    if asked.summary {
        let params = SummaryParams { session_id };
        let summary = client.call::<Summary>(params).await?;
        if asked.json {
            println!("{}", serde_json::to_string_pretty(&summary)?);
        } else {
            print!("{}", summary_text(&summary, &asked.agent, asked.whole));
        }
        return Ok(());
    }
    let tree = client
        .call::<Tree>(TreeParams {
            session_id: session_id.clone(),
            since: asked.since.clone(),
            to: None,
            uncounted: false,
        })
        .await?;
    if asked.approve || asked.approve_back {
        let approving = if asked.approve {
            // The tip just read: a branch that moves meanwhile is refused.
            let params = ApproveParams {
                session_id,
                tip: tree.to.clone(),
            };
            client.call::<Approve>(params).await?
        } else {
            let params = ApproveBackParams { session_id };
            client.call::<ApproveBack>(params).await?
        };
        if asked.json {
            println!("{}", serde_json::to_string_pretty(&approving)?);
        } else {
            print!(
                "{}",
                approving_text(&approving, &asked.agent, asked.approve)
            );
        }
        if !approving.ok {
            anyhow::bail!("nothing changed");
        }
        return Ok(());
    }
    if asked.parts {
        let parts = client
            .call::<TouchedParts>(PartsParams {
                session_id,
                from: Some(tree.from.clone()),
                to: Some(tree.to.clone()),
            })
            .await?;
        if asked.json {
            println!("{}", serde_json::to_string_pretty(&parts)?);
        } else {
            print!("{}", parts_text(&parts, &asked.agent));
        }
        return Ok(());
    }
    let Some(path) = &asked.file else {
        if asked.json {
            println!("{}", serde_json::to_string_pretty(&tree)?);
        } else {
            print!("{}", tree_text(&tree, &asked.agent, asked.all));
        }
        return Ok(());
    };
    // The two commits of the tree: the diff is of the change it listed.
    let diff = client
        .call::<File>(FileParams {
            session_id,
            path: path.clone(),
            from: Some(tree.from.clone()),
            to: Some(tree.to.clone()),
            offset: asked.offset,
            lines: asked.lines,
            context: None,
        })
        .await?;
    if asked.json {
        println!("{}", serde_json::to_string_pretty(&diff)?);
    } else {
        print!("{}", file_text(&diff, &asked.agent));
    }
    Ok(())
}

/// Where a line of a summary was read, in words.
fn read_in(from: &str) -> &str {
    use volee_proto::change::from;
    match from {
        from::LAUNCH_TASK => "the task it was launched with",
        from::ACTION => "the action of its mission",
        from::FIRST_PROMPT => "the first request of its session",
        from::OBJECTIVE => "the objective of its mission",
        from::RESULT => "what it said when it ended its action",
        from::LAST_WORDS => "the last words of its conversation",
        from::CHECK => "the check volee saw run",
        from::GIT => "git",
        from::MANIFESTS => "the manifests",
        from::ORDER => "the reading order",
        from::MARKS => "your marks",
        from::APPROVAL => "your approval",
        other => other,
    }
}

/// One text somebody wrote, under its label: who wrote it and where volee
/// read it, then its first sentence as written, or the whole text.
fn told_text(text: &mut String, title: &str, told: &Told, whole: bool) {
    let by = match &told.by {
        Writer::Person => "written by you".to_owned(),
        Writer::Agent { name } => format!("written by the agent {}", one_line(name)),
        Writer::Unknown => "volee cannot tell who wrote it".to_owned(),
    };
    // Who launched is a fact of its own: it never says who wrote the text.
    let by = match &told.launched {
        Some(Writer::Person) => format!("launched by you, {by}"),
        Some(Writer::Agent { name }) if told.by != (Writer::Agent { name: name.clone() }) => {
            format!("launched by the agent {}, {by}", one_line(name))
        }
        _ => by,
    };
    let _ = writeln!(
        text,
        "{title:<8} {}: {by}, read in {}",
        told.voice.label(),
        read_in(&told.from)
    );
    if whole {
        for line in printable(&told.whole).lines() {
            let _ = writeln!(text, "           {line}");
        }
        if told.cut {
            let _ = writeln!(text, "           (volee keeps only this start of it)");
        }
        return;
    }
    match &told.line {
        Some(line) if !told.own_words() => {
            let _ = writeln!(text, "           {}", one_line(&line.text));
            let _ = writeln!(
                text,
                "           (said again in {} by {})",
                one_line(&line.language),
                one_line(&line.by)
            );
        }
        _ => {
            let more = if told.whole.trim() == told.sentence.trim() {
                ""
            } else {
                "  (its first sentence, as written: --whole prints all of it)"
            };
            let _ = writeln!(
                text,
                "           \u{201c}{}\u{201d}{more}",
                one_line(&told.sentence)
            );
        }
    }
}

/// What a work is, in three parts, each line with where it comes from.
pub(crate) fn summary_text(summary: &WorkSummary, who: &str, whole: bool) -> String {
    let mut text = String::new();
    let at = summary.tip.as_deref().map_or("no commit", short);
    let _ = writeln!(text, "{} at {at}", one_line(who));
    if let Some(subject) = &summary.subject {
        let by = match subject.by {
            volee_proto::ui::DescribedBy::Model => "written by a small model",
            volee_proto::ui::DescribedBy::Excerpt => "an excerpt of its task",
        };
        let _ = writeln!(text, "{:<8} {}  ({by})", "SUBJECT", one_line(&subject.text));
    }
    text.push('\n');
    match &summary.asked {
        Some(asked) => told_text(&mut text, "ASKED", asked, whole),
        None => {
            let _ = writeln!(text, "{:<8} volee has no request for this agent", "ASKED");
        }
    }
    text.push('\n');
    if summary.done.is_empty() {
        let _ = writeln!(text, "{:<8} it said nothing volee can read", "DONE");
    }
    for (at, done) in summary.done.iter().enumerate() {
        told_text(&mut text, if at == 0 { "DONE" } else { "" }, done, whole);
    }
    text.push('\n');
    let _ = writeln!(
        text,
        "{:<8} {}",
        "TO KNOW",
        volee_proto::change::Voice::Volee.label()
    );
    if summary.know.is_empty() {
        let _ = writeln!(text, "           nothing could be read");
    }
    for fact in &summary.know {
        let _ = writeln!(
            text,
            "           {}  [{}]",
            one_line(&fact.text),
            read_in(&fact.from)
        );
    }
    for note in &summary.notes {
        let _ = writeln!(text, "note: {}", one_line(note));
    }
    text
}

/// What came of an approval, or of taking one back.
pub(crate) fn approving_text(approving: &Approving, who: &str, approve: bool) -> String {
    let mut text = String::new();
    let who = one_line(who);
    match (&approving.approved, approving.ok, approve) {
        (Some(approved), true, _) => {
            let _ = writeln!(text, "{who}: {}", approved.says());
        }
        (None, true, _) => {
            let _ = writeln!(text, "{who}: the approval is taken back");
        }
        (_, false, true) => {
            let _ = writeln!(text, "{who}: not approved");
        }
        (_, false, false) => {
            let _ = writeln!(text, "{who}: nothing was taken back");
        }
    }
    if let Some(note) = &approving.note {
        let _ = writeln!(text, "{}", printable(note));
    }
    text
}

/// `3 files`, `1 file`.
fn files(count: u32) -> String {
    match count {
        1 => "1 file".to_owned(),
        n => format!("{n} files"),
    }
}

/// `+12 −3`; nothing for what has no lines.
fn counts(added: Option<u32>, removed: Option<u32>) -> String {
    match (added, removed) {
        (Some(added), Some(removed)) => format!("+{added} \u{2212}{removed}"),
        _ => String::new(),
    }
}

/// The first seven characters of a commit.
fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// What is said of a file after its path.
fn said_of(file: &FileChange, with_reason: bool) -> String {
    let mut said = Vec::new();
    if let Some(old) = &file.old_path {
        let how = match file.status {
            Status::Copied => "copied from",
            _ => "was",
        };
        said.push(format!("{how} {}", one_line(old)));
    }
    if file.binary {
        said.push("binary".to_owned());
    }
    if let Some(mode) = &file.mode {
        said.push(format!("mode {} to {}", mode.old, mode.new));
    }
    if file.edited {
        said.push("edited, not committed".to_owned());
    }
    if with_reason && let Some(reason) = &file.reason {
        said.push(one_line(reason).into_owned());
    }
    said.join(", ")
}

/// One group of the tree: its title and its counts, then its files, or one
/// line when it is folded, or its folders when the change is large.
fn group_text(text: &mut String, tree: &ChangeTree, group: &GroupCount, width: usize, all: bool) {
    let inside: Vec<&FileChange> = tree
        .files
        .iter()
        .filter(|file| file.group == group.group)
        .collect();
    let _ = write!(
        text,
        "\n{}  {}  {}",
        group.group.title(),
        files(group.files),
        counts(Some(group.added), Some(group.removed))
    );
    if group.folded && !all {
        let named: Vec<String> = inside
            .iter()
            .take(NAMED_WHEN_FOLDED)
            .map(|file| {
                let why = file.reason.as_deref().unwrap_or("folded");
                format!("{} ({})", one_line(&file.path), one_line(why))
            })
            .collect();
        let more = match inside.len().saturating_sub(NAMED_WHEN_FOLDED) {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        let _ = writeln!(text, "  folded: {}{more}", named.join(", "));
        return;
    }
    text.push('\n');
    if tree.folders_folded && !all {
        for folder in folders(&inside, 2) {
            let path = match folder.path.as_str() {
                "" => ".".to_owned(),
                path => format!("{}/", one_line(path)),
            };
            let _ = writeln!(
                text,
                "  {path:<width$}  {}  {}",
                files(folder.files),
                counts(Some(folder.added), Some(folder.removed))
            );
        }
        return;
    }
    for file in inside {
        let line = format!(
            "  {} {:<width$}  {:<10} {}",
            file.status.letter(),
            one_line(&file.path),
            counts(file.added, file.removed),
            said_of(file, group.group != Group::Code)
        );
        let _ = writeln!(text, "{}", line.trim_end());
    }
}

/// The tree as text: one line of counts, then each group with its files.
/// Folded groups hold on one line, and so do the folders of a large change,
/// unless `all`.
pub(crate) fn tree_text(tree: &ChangeTree, who: &str, all: bool) -> String {
    let mut text = String::new();
    let total = tree.counts;
    let what = if tree.since {
        "what changed since"
    } else {
        "against"
    };
    let from = if tree.since {
        short(&tree.from).to_owned()
    } else {
        format!("{} ({})", one_line(&tree.base), short(&tree.from))
    };
    let _ = writeln!(
        text,
        "{} {what} {from}, at {}",
        one_line(who),
        short(&tree.to)
    );
    let mut first = vec![files(total.files)];
    if !tree.uncounted {
        first.push(counts(Some(total.added), Some(total.removed)));
    }
    if total.folded > 0 {
        first.push(format!("{} folded", total.folded));
    }
    if total.binary > 0 {
        first.push(format!("{} binary", total.binary));
    }
    if total.edited > 0 {
        first.push(format!("{} edited, not committed", total.edited));
    }
    if tree.left_out > 0 {
        first.push(format!("{} not listed", tree.left_out));
    }
    let _ = writeln!(text, "{}", first.join("  "));
    if let Some(approved) = &tree.approved {
        let waits = if approved.holds() {
            ""
        } else {
            ": it waits to be read again"
        };
        let _ = writeln!(text, "{}{waits}", approved.says());
    }
    for note in &tree.notes {
        let _ = writeln!(text, "note: {}", one_line(note));
    }
    if tree.files.is_empty() {
        text.push_str("Nothing changed.\n");
    }
    let width = tree
        .files
        .iter()
        .map(|file| file.path.chars().count())
        .max()
        .unwrap_or(0)
        .min(72);
    for group in &tree.groups {
        group_text(&mut text, tree, group, width, all);
    }
    if !tree.uncommitted.is_empty() {
        let _ = writeln!(text, "\nEdited in the worktree, in no commit of the change");
        for path in &tree.uncommitted {
            let _ = writeln!(text, "  {}", one_line(path));
        }
    }
    if tree.folders_folded && !all {
        let _ = writeln!(
            text,
            "\nMore than {} files: the folders are folded. --all lists every file.",
            tree.limits.files_unfolded
        );
    }
    text
}

/// The parts a change touches as text: each with its counts, then the links
/// between them, those the change adds or removes marked.
pub(crate) fn parts_text(parts: &Parts, who: &str) -> String {
    let mut text = String::new();
    let _ = writeln!(
        text,
        "{}: {} touched of {} declared, at {}",
        one_line(who),
        match parts.touched {
            1 => "1 part".to_owned(),
            n => format!("{n} parts"),
        },
        parts.declared,
        short(&parts.to)
    );
    for note in &parts.notes {
        let _ = writeln!(text, "note: {}", one_line(note));
    }
    let width = parts
        .parts
        .iter()
        .map(|part| part.name.chars().count())
        .max()
        .unwrap_or(0);
    for part in &parts.parts {
        let mut said = vec![if part.files == 0 {
            "not touched".to_owned()
        } else {
            format!(
                "{}  {}",
                files(part.files),
                counts(Some(part.added), Some(part.removed))
            )
        }];
        if part.new {
            said.push("new".to_owned());
        }
        if part.gone {
            said.push("removed".to_owned());
        }
        let folder = match part.path.as_str() {
            "" => ".".to_owned(),
            path => one_line(path).into_owned(),
        };
        let _ = writeln!(
            text,
            "  {:<width$}  {}  ({folder})",
            one_line(&part.name),
            said.join(", ")
        );
    }
    if parts.outside > 0 {
        let _ = writeln!(text, "  {} in no part", files(parts.outside));
    }
    if !parts.links.is_empty() {
        text.push_str("\nLinks\n");
    }
    for link in &parts.links {
        let change = match link.change {
            LinkChange::Added => "  added by this change",
            LinkChange::Removed => "  removed by this change",
            LinkChange::Kept | LinkChange::Unknown => "",
        };
        let _ = writeln!(
            text,
            "  {} needs {}{change}",
            one_line(&link.from),
            one_line(&link.to)
        );
    }
    if !parts.worth_drawing() {
        text.push_str("One part and no link that changes: nothing to draw.\n");
    }
    text
}

/// The diff of one file as text: what it is, then its lines with their
/// numbers in the old and in the new file.
pub(crate) fn file_text(diff: &FileDiff, who: &str) -> String {
    let mut text = String::new();
    let file = &diff.file;
    let mut first = vec![
        format!("{} {}", file.status.letter(), one_line(&file.path)),
        counts(file.added, file.removed),
        file.group.title().to_owned(),
    ];
    first.push(said_of(file, true));
    first.retain(|part| !part.is_empty());
    let _ = writeln!(text, "{}", first.join("  "));
    for note in &diff.notes {
        let _ = writeln!(text, "{}", one_line(note));
    }
    let last = diff
        .hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .filter_map(|line| line.old.max(line.new))
        .max()
        .unwrap_or(0);
    let width = last.to_string().len();
    let number = |n: Option<u32>| n.map_or_else(String::new, |n| n.to_string());
    for hunk in &diff.hunks {
        if !hunk.continued {
            let _ = writeln!(
                text,
                "@@ -{},{} +{},{} @@ {}",
                hunk.old_start,
                hunk.old_lines,
                hunk.new_start,
                hunk.new_lines,
                one_line(hunk.section.as_deref().unwrap_or(""))
            );
        }
        for line in &hunk.lines {
            let sign = match line.kind {
                LineKind::Unknown => '?',
                kind => kind.sign(),
            };
            let _ = write!(
                text,
                "{:>width$} {:>width$} {sign} {}",
                number(line.old),
                number(line.new),
                printable(&line.text).replace('\n', " ")
            );
            if line.clipped > 0 {
                let _ = write!(text, " [{} more bytes]", line.clipped);
            }
            text.push('\n');
            if line.no_newline {
                let _ = writeln!(text, "{:>width$} {:>width$}   (no end of line)", "", "");
            }
        }
    }
    if let Some(rest) = diff.rest {
        let _ = writeln!(
            text,
            "{} more lines: {} review {} --file {} --offset {}",
            rest.lines,
            super::name(),
            one_line(who),
            one_line(&file.path),
            rest.offset
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use volee_proto::change::{Counts, Hunk, Limits, Line, ModeChange, Rest};

    use super::*;

    fn file(path: &str, group: Group, added: u32, removed: u32) -> FileChange {
        FileChange {
            path: path.to_owned(),
            status: Status::Modified,
            added: Some(added),
            removed: Some(removed),
            group,
            ..FileChange::default()
        }
    }

    fn tree(files: Vec<FileChange>) -> ChangeTree {
        let (files, groups, counts) = volee_core::reading::arrange(files);
        ChangeTree {
            base: "main".to_owned(),
            from: "a".repeat(40),
            to: "b".repeat(40),
            files,
            groups,
            counts,
            ..ChangeTree::default()
        }
    }

    #[test]
    fn a_summary_says_whose_word_each_line_is() {
        use volee_proto::change::{Piece, Voice, from};
        let asked = Told {
            sentence: "Let a customer be refunded from the order page".to_owned(),
            whole: "Let a customer be refunded from the order page. Keep the reason.".to_owned(),
            voice: Voice::Request,
            from: from::LAUNCH_TASK.to_owned(),
            by: Writer::Person,
            ..Told::default()
        };
        let launched = Told {
            by: Writer::Unknown,
            launched: Some(Writer::Person),
            ..asked.clone()
        };
        let mut printed = String::new();
        told_text(&mut printed, "ASKED", &launched, false);
        assert!(
            printed.contains("launched by you, volee cannot tell who wrote it"),
            "{printed}"
        );
        let started = Told {
            by: Writer::agent(Some("lead".to_owned())),
            ..launched
        };
        let mut printed = String::new();
        told_text(&mut printed, "ASKED", &started, false);
        assert!(
            printed.contains("launched by you, written by the agent lead")
                && !printed.contains("by you,  "),
            "{printed}"
        );
        let done = Told {
            sentence: "endpoint and policy written".to_owned(),
            whole: "endpoint and policy written".to_owned(),
            voice: Voice::Agent,
            from: from::RESULT.to_owned(),
            by: Writer::agent(Some("refunds-api".to_owned())),
            ..Told::default()
        };
        let summary = WorkSummary {
            session_id: "s".to_owned(),
            tip: Some("4f1c2ab".repeat(6)),
            asked: Some(asked),
            done: vec![done],
            know: vec![Piece {
                text: "12 files".to_owned(),
                voice: Voice::Volee,
                from: from::GIT.to_owned(),
            }],
            ..WorkSummary::default()
        };
        let text = summary_text(&summary, "refunds-api", false);
        let wanted = "refunds-api at 4f1c2ab\n\n\
            ASKED    the request: written by you, read in the task it was launched with\n           \
            \u{201c}Let a customer be refunded from the order page\u{201d}  \
            (its first sentence, as written: --whole prints all of it)\n\n\
            DONE     its word, not a proof: written by the agent refunds-api, read in what it said when it \
            ended its action\n           \u{201c}endpoint and policy written\u{201d}\n\n\
            TO KNOW  checked by volee\n           12 files  [git]\n";
        assert_eq!(text, wanted);
        let whole = summary_text(&summary, "refunds-api", true);
        assert!(
            whole.contains(
                "\n           Let a customer be refunded from the order page. Keep the reason.\n"
            ),
            "{whole}"
        );

        // An agent wrote these texts: what acts on a terminal is not printed.
        let mut planted = summary.clone();
        let escape = "done\u{1b}[2J\u{1b}]0;owned\u{7}\u{202e} and more\rover";
        planted.done[0].whole = escape.to_owned();
        planted.done[0].sentence = escape.to_owned();
        planted.done[0].by = Writer::agent(Some("refunds\u{1b}[31m-api".to_owned()));
        planted.know[0].text = "12 files\u{1b}[8m".to_owned();
        planted.notes = vec!["a note\u{1b}[1A".to_owned()];
        for whole in [false, true] {
            let printed = summary_text(&planted, "cart\u{1b}[0m", whole);
            let acts = |c: char| (c.is_control() && c != '\n') || c == '\u{202e}';
            assert!(!printed.contains(acts), "{printed:?}");
        }

        let nothing = summary_text(&WorkSummary::default(), "cart-totals", false);
        assert!(
            nothing.contains("ASKED    volee has no request for this agent"),
            "{nothing}"
        );
        assert!(
            nothing.contains("DONE     it said nothing volee can read"),
            "{nothing}"
        );
    }

    #[test]
    fn what_is_approved_is_said_with_how_far_the_branch_went() {
        use volee_proto::change::{Approval, Approved};
        let approval = Approval {
            commit: "4f1c2ab".repeat(6),
            read: 3,
            files: 5,
            ..Approval::default()
        };
        let mut approved = Approved {
            approval,
            since: Some(0),
            ..Approved::default()
        };
        let mut read = tree(vec![file("src/a.rs", Group::Code, 1, 1)]);
        read.approved = Some(approved.clone());
        let text = tree_text(&read, "cart-totals", false);
        assert!(text.contains("\napproved at 4f1c2ab\n"), "{text}");

        approved.since = Some(1);
        read.approved = Some(approved.clone());
        let text = tree_text(&read, "cart-totals", false);
        let moved = "\napproved at 4f1c2ab, 1 commit since: it waits to be read again\n";
        assert!(text.contains(moved), "{text}");

        approved.since = Some(0);
        let done = Approving {
            ok: true,
            note: approved.unread(),
            approved: Some(approved),
        };
        assert_eq!(
            approving_text(&done, "cart-totals", true),
            "cart-totals: approved at 4f1c2ab\n2 of 5 files were not read\n"
        );
        let refused = Approving {
            ok: false,
            approved: None,
            note: Some("refused: only the person approves a work: it is their word on it".into()),
        };
        let text = approving_text(&refused, "cart-totals", true);
        assert!(text.starts_with("cart-totals: not approved\nrefused: only the person"));
        let back = Approving {
            ok: true,
            ..Approving::default()
        };
        assert_eq!(
            approving_text(&back, "cart-totals", false),
            "cart-totals: the approval is taken back\n"
        );
    }

    #[test]
    fn the_tree_is_printed_by_group_with_its_counts() {
        let mut renamed = file("src/new.rs", Group::Code, 0, 0);
        renamed.status = Status::Renamed;
        renamed.old_path = Some("src/old.rs".to_owned());
        let mut script = file("run.sh", Group::Code, 0, 0);
        script.mode = Some(ModeChange {
            old: "100644".to_owned(),
            new: "100755".to_owned(),
        });
        let mut logo = file("logo.png", Group::Code, 0, 0);
        (logo.added, logo.removed, logo.binary) = (None, None, true);
        let mut test = file("tests/api.rs", Group::Tests, 40, 2);
        test.status = Status::Added;
        test.reason = Some("in a folder named tests".to_owned());
        test.edited = true;
        let mut lock = file("Cargo.lock", Group::Lock, 300, 12);
        lock.reason = Some("lock file".to_owned());
        let seen = tree_text(
            &tree(vec![
                renamed,
                script,
                logo,
                test,
                lock,
                file("src/lib.rs", Group::Code, 3, 1),
            ]),
            "invoices",
            false,
        );
        assert_eq!(
            seen,
            "invoices against main (aaaaaaa), at bbbbbbb\n\
             6 files  +343 \u{2212}15  1 folded  1 binary  1 edited, not committed\n\
             \n\
             Tests  1 file  +40 \u{2212}2\n\
             \x20 A tests/api.rs  +40 \u{2212}2     edited, not committed, in a folder named tests\n\
             \n\
             Code  4 files  +3 \u{2212}1\n\
             \x20 M logo.png                 binary\n\
             \x20 M run.sh        +0 \u{2212}0      mode 100644 to 100755\n\
             \x20 M src/lib.rs    +3 \u{2212}1\n\
             \x20 R src/new.rs    +0 \u{2212}0      was src/old.rs\n\
             \n\
             Lock files  1 file  +300 \u{2212}12  folded: Cargo.lock (lock file)\n"
        );
    }

    #[test]
    fn a_large_change_shows_its_folders_until_all_is_asked() {
        let files: Vec<FileChange> = (0..6)
            .map(|n| file(&format!("crates/p{}/src/f{n}.rs", n % 2), Group::Code, 2, 1))
            .collect();
        let mut large = tree(files);
        large.folders_folded = true;
        large.limits = Limits {
            files_unfolded: 5,
            ..Limits::default()
        };
        let seen = tree_text(&large, "big", false);
        let folder = seen.lines().find(|line| line.starts_with("  crates/p0/ "));
        assert!(
            folder.is_some_and(|line| line.ends_with("  3 files  +6 \u{2212}3")),
            "{seen}"
        );
        assert!(seen.contains("More than 5 files: the folders are folded."));
        assert!(!seen.contains("f0.rs"));
        let all = tree_text(&large, "big", true);
        assert!(
            all.contains("  M crates/p0/src/f0.rs  +2 \u{2212}1\n"),
            "{all}"
        );
    }

    #[test]
    fn what_is_edited_and_what_git_said_are_printed() {
        let mut since = tree(Vec::new());
        since.since = true;
        since.notes = vec!["renames were not looked for".to_owned()];
        since.uncommitted = vec!["notes.txt".to_owned()];
        since.counts = Counts {
            edited: 1,
            ..Counts::default()
        };
        since.groups = Vec::<GroupCount>::new();
        let seen = tree_text(&since, "a", false);
        assert!(seen.starts_with("a what changed since aaaaaaa, at bbbbbbb\n"));
        assert!(seen.contains("note: renames were not looked for\nNothing changed.\n"));
        assert!(seen.contains("in no commit of the change\n  notes.txt\n"));
    }

    #[test]
    fn the_parts_are_printed_with_their_links() {
        use volee_proto::change::{Link, Part};

        let part = |name: &str, files: u32, added: u32| Part {
            name: name.to_owned(),
            path: format!("crates/{name}"),
            files,
            added,
            ..Part::default()
        };
        let link = |from: &str, to: &str, change| Link {
            from: from.to_owned(),
            to: to.to_owned(),
            change,
        };
        let mut new = part("mux", 4, 120);
        new.new = true;
        let parts = Parts {
            to: "b".repeat(40),
            parts: vec![new, part("cli", 1, 2), part("core", 0, 0)],
            links: vec![
                link("cli", "core", LinkChange::Kept),
                link("mux", "core", LinkChange::Added),
            ],
            declared: 12,
            touched: 2,
            outside: 1,
            ..Parts::default()
        };
        assert_eq!(
            parts_text(&parts, "invoices"),
            "invoices: 2 parts touched of 12 declared, at bbbbbbb\n\
             \x20 mux   4 files  +120 \u{2212}0, new  (crates/mux)\n\
             \x20 cli   1 file  +2 \u{2212}0  (crates/cli)\n\
             \x20 core  not touched  (crates/core)\n\
             \x20 1 file in no part\n\
             \nLinks\n\
             \x20 cli needs core\n\
             \x20 mux needs core  added by this change\n"
        );
        let one = Parts {
            touched: 1,
            declared: 1,
            parts: vec![part("cli", 1, 2)],
            ..Parts::default()
        };
        assert!(parts_text(&one, "a").ends_with("nothing to draw.\n"));
    }

    #[test]
    fn a_diff_is_printed_with_both_numbers_and_what_is_left() {
        let line = |kind, old, new, text: &str| Line {
            kind,
            old,
            new,
            text: text.to_owned(),
            ..Line::default()
        };
        let mut escape = line(LineKind::Added, None, Some(101), "new \u{1b}[31mred");
        escape.clipped = 12;
        let mut last = line(LineKind::Removed, Some(100), None, "old");
        last.no_newline = true;
        let diff = FileDiff {
            file: file("src/lib.rs", Group::Code, 1, 1),
            hunks: vec![Hunk {
                old_start: 99,
                old_lines: 2,
                new_start: 99,
                new_lines: 2,
                section: Some("fn main() {".to_owned()),
                lines: vec![
                    line(LineKind::Context, Some(99), Some(99), "keep"),
                    last,
                    escape,
                ],
                continued: false,
            }],
            lines: 500,
            rest: Some(Rest {
                offset: 3,
                lines: 497,
            }),
            ..FileDiff::default()
        };
        assert_eq!(
            file_text(&diff, "invoices"),
            "M src/lib.rs  +1 \u{2212}1  Code\n\
             @@ -99,2 +99,2 @@ fn main() {\n\
             \x2099  99   keep\n\
             100     - old\n\
             \x20         (no end of line)\n\
             \x20   101 + new [31mred [12 more bytes]\n\
             497 more lines: volee review invoices --file src/lib.rs --offset 3\n"
        );
    }
}
