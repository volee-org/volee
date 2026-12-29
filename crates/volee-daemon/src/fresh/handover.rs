//! What a fresh lead starts from (ADR 0080, section 2): a handover volee writes
//! from what it stores, with no model, the notes the lead keeps as it goes, and
//! its brief with one more line. Each line of the handover comes from a row.
//!
//! volee never reads, shows or stores what the notes say: it gives the lead a
//! place to write them, and knows when it did.

use std::fmt::Write as _;
use std::fs::{DirBuilder, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde_json::Value;
use volee_proto::mission::display_name;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::Step;
use volee_store::JournalEntry;

/// The folder of the notes of the leads, in the state directory.
const NOTES: &str = "notes";
/// The folder of the handovers.
const HANDOVERS: &str = "handovers";
/// How many entries of the Journal a handover quotes.
const DECIDED: usize = 20;

/// Where the files of one lead are. `launch` is the id of its launch: it stays
/// the same from one conversation to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Paths {
    state: PathBuf,
    launch: String,
}

impl Paths {
    /// `state` is volee's state directory.
    pub(crate) fn new(state: &Path, launch: &str) -> Self {
        // An id is letters, digits and dashes: nothing of it leaves the folder.
        let safe = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        Self {
            state: state.to_owned(),
            launch: launch.chars().filter(|c| safe(*c)).collect(),
        }
    }

    /// The notes the lead keeps.
    pub(crate) fn notes(&self) -> PathBuf {
        self.state.join(NOTES).join(format!("{}.md", self.launch))
    }

    /// The handover written at `at`.
    pub(crate) fn handover(&self, at: i64) -> PathBuf {
        let name = format!("{}-{at}.md", self.launch);
        self.state.join(HANDOVERS).join(name)
    }

    /// What the person wrote to the lead, kept beside the handover.
    pub(crate) fn said(&self, at: i64) -> PathBuf {
        let name = format!("{}-{at}-said.md", self.launch);
        self.state.join(HANDOVERS).join(name)
    }

    /// The brief of the fresh lead: the one it had, with one more line.
    pub(crate) fn brief(&self, at: i64) -> PathBuf {
        let name = format!("{}-{at}-brief.md", self.launch);
        self.state.join(HANDOVERS).join(name)
    }
}

/// Writes `text` in `file`, which only the person reads. One that is there is
/// written over: a step taken up again writes the same thing.
pub(crate) fn write(file: &Path, text: &str) -> std::io::Result<()> {
    make_folder(file)?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    options.open(file)?.write_all(text.as_bytes())
}

fn make_folder(file: &Path) -> std::io::Result<()> {
    let Some(folder) = file.parent() else {
        return Ok(());
    };
    DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

/// Adds the words of the lead to its notes, under their date. What is added is
/// never read again here.
pub(crate) fn note(file: &Path, words: &str, date: &str) -> std::io::Result<()> {
    make_folder(file)?;
    let mut options = OpenOptions::new();
    options.append(true).create(true).mode(0o600);
    let text = format!("## {date}\n{}\n\n", words.trim());
    options.open(file)?.write_all(text.as_bytes())
}

/// When the file system says `file` was last written, in milliseconds.
/// `Ok(None)`: there is no such file.
pub(crate) fn written_at(file: &Path) -> std::io::Result<Option<i64>> {
    let meta = match std::fs::metadata(file) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let since = meta.modified()?.duration_since(std::time::UNIX_EPOCH);
    let millis = since.map_err(std::io::Error::other)?.as_millis();
    Ok(Some(i64::try_from(millis).unwrap_or(i64::MAX)))
}

/// How the one more line of the brief starts: a brief has it once.
pub(crate) const GOES_ON: &str = "YOU GO ON FROM AN EARLIER CONVERSATION";

/// The one more line of the brief of a fresh lead.
pub(crate) fn brief_line(handover: &Path) -> String {
    format!(
        "\n\n{GOES_ON}\n\
         Your conversation had grown heavy and volee gave you a fresh one: same name, same role, \
         same missions and agents. Your handover is the file {}: read it first, with the Read \
         tool, before you answer anything. This is not your first turn: do not take stock again.\n",
        handover.display()
    )
}

/// The most of its notes a brief holds: the latest ones.
const NOTES_IN_BRIEF: usize = 8_000;
/// The most of its handover a brief holds: its beginning, which is what is
/// under the lead and what waits. What was decided, from the Journal, and the
/// paths come last and are cut first.
const HANDOVER_IN_BRIEF: usize = 24_000;

/// What ends the brief of a fresh lead: that it goes on, then its handover and
/// its latest notes, whole. Seen for real: a lead told to read a file first does
/// not always read it, and what is in its brief is always before it. `notes`:
/// what its notes file says.
pub(crate) fn brief_end(handover: &Path, text: &str, notes: &Path, said: &str) -> String {
    let mut from = said.len().saturating_sub(NOTES_IN_BRIEF);
    while !said.is_char_boundary(from) {
        from += 1;
    }
    let cut = if from > 0 {
        format!(" (the latest; the whole is the file {})", notes.display())
    } else {
        String::new()
    };
    let text = text.trim();
    let mut to = text.len().min(HANDOVER_IN_BRIEF);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    let rest = if to < text.len() {
        format!(
            "\n\n(Cut here: the rest is in the file {}.)",
            handover.display()
        )
    } else {
        String::new()
    };
    format!(
        "\n\n{GOES_ON}\n\
         Your conversation had grown heavy and volee gave you a fresh one: same name, same role, \
         same missions and agents. This is not your first turn: do not take stock again. What \
         follows is your handover, as volee wrote it then (it is also the file {}), and then \
         your own notes of what the person decided{cut}. Both are older than anything you are \
         told from now on.\n\n{}{rest}\n\n# Your notes\n\n{}\n",
        handover.display(),
        &text[..to],
        said[from..].trim()
    )
}

/// Whether the hook `event` with `payload` says that the session read `file`.
pub(crate) fn is_read_of(event: &str, payload: &Value, file: &Path) -> bool {
    let tool = payload.get("tool_name").and_then(Value::as_str);
    let path = payload
        .get("tool_input")
        .and_then(|input| input.get("file_path"));
    event == "PostToolUse"
        && tool == Some("Read")
        && path
            .and_then(Value::as_str)
            .is_some_and(|path| Path::new(path) == file)
}

/// What the handover names beside what it says.
#[derive(Clone, Copy)]
pub(crate) struct Named<'a> {
    /// The command that runs volee, quoted for a shell.
    pub(crate) volee: &'a str,
    pub(crate) notes: &'a Path,
    pub(crate) said: &'a Path,
    /// The folder of the temporary files of the earlier conversation, and how
    /// many entries it holds, when there are some.
    pub(crate) temporary: Option<(&'a Path, usize)>,
    /// A date as a person reads it.
    pub(crate) when: &'a dyn Fn(i64) -> String,
    pub(crate) now: i64,
}

/// The agents under `lead`, at any depth, in the order of the snapshot.
pub(crate) fn under<'a>(snapshot: &'a Snapshot, lead: &str) -> Vec<&'a UiAgent> {
    // A mission the lead asked for and coordinates itself has no agent between
    // the two: who was linked to it by hand is under the lead all the same.
    let of_its_mission = |agent: &UiAgent| {
        let named = |card: &volee_proto::ui::MissionCard, name: &str| {
            card.name == name
                || card.shown.as_deref() == Some(name)
                || card.before.iter().any(|before| before == name)
        };
        agent.mission.as_deref().is_some_and(|name| {
            let mut cards = snapshot.missions.iter();
            cards.any(|card| card.parent.as_deref() == Some(lead) && named(card, name))
        })
    };
    let is_under = |agent: &&UiAgent| {
        let above = crate::delegation::above(snapshot, &agent.session_id);
        agent.session_id != lead
            && (above.iter().any(|one| one.session_id == lead) || of_its_mission(agent))
    };
    snapshot.agents.iter().filter(is_under).collect()
}

fn role(agent: &UiAgent) -> &'static str {
    match agent.place {
        Place::Lead => "lead",
        Place::Mission => "coordinator",
        Place::Worker => "worker",
        Place::Own => "on its own",
    }
}

fn state(agent: &UiAgent) -> String {
    if let Some(ended) = &agent.ended {
        let _ = ended;
        return "ended".to_owned();
    }
    let word = agent
        .state
        .as_ref()
        .map_or("not seen", |state| state.label());
    match &agent.waiting_for {
        Some(what) => format!("{word}, waits for {what}"),
        None => word.to_owned(),
    }
}

/// The handover of the lead of the session `lead`, as `snapshot` and the
/// `journal` (newest first) say it.
#[allow(clippy::too_many_lines)] // One document, written in the order it is read.
pub(crate) fn text(
    snapshot: &Snapshot,
    lead: &str,
    journal: &[JournalEntry],
    named: &Named<'_>,
) -> String {
    let find = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    let name = find(lead).map_or_else(|| lead.to_owned(), display_name);
    let below = under(snapshot, lead);
    let is_below = |session: &str| below.iter().any(|a| a.session_id == session);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Handover of the lead {name}\n\n\
         Written by volee on {}, from what it stores: each line below comes from a record, none \
         from a model. You are {name}: you go on with the same role, the same missions and the \
         same agents. Your earlier conversation is the session {lead}; it is stopped and stays \
         readable.\n",
        (named.when)(named.now)
    );

    out.push_str("## Missions under you\n\n");
    let missions = (snapshot.missions.iter()).filter(|card| {
        let by_parent = card.parent.as_deref() == Some(lead);
        let by_agent = below
            .iter()
            .any(|a| a.mission.as_deref() == Some(&card.name));
        card.closed_on.is_none() && (by_parent || by_agent)
    });
    let mut any = false;
    for card in missions {
        any = true;
        let shown = card.shown.as_deref().unwrap_or(&card.name);
        let goal = card.objective.as_deref().unwrap_or("no objective written");
        let _ = writeln!(out, "- {shown}: {goal}");
        for action in &card.actions {
            let step = match action.state {
                Step::Next => "next",
                Step::Doing => "in progress",
                Step::Done => "done",
            };
            let by = action.agent.as_deref().and_then(find).map(display_name);
            let by = by.map_or_else(String::new, |by| format!(", {by}"));
            let _ = writeln!(out, "  - {} ({step}{by}): {}", action.id, action.goal);
        }
        let _ = writeln!(out, "  See it: {} mission show {}", named.volee, card.name);
    }
    if !any {
        out.push_str("None is open.\n");
    }

    out.push_str("\n## Agents under you\n\n");
    for agent in &below {
        let mission = agent.mission.as_deref();
        let mission = mission.map_or_else(String::new, |m| format!(", mission {m}"));
        let doing = agent.description.as_ref().map(|d| d.text.clone());
        let doing = doing.or_else(|| agent.doing.clone());
        let doing = doing.map_or_else(String::new, |what| format!(": {what}"));
        let _ = writeln!(
            out,
            "- {} ({}{mission}, {}, in {}){doing}",
            display_name(agent),
            role(agent),
            state(agent),
            agent.folder().display()
        );
    }
    if below.is_empty() {
        out.push_str("None.\n");
    }

    out.push_str("\n## Questions that wait\n\n");
    let cards = snapshot.decisions.iter();
    let cards: Vec<_> = cards.filter(|card| is_below(&card.session_id)).collect();
    for card in &cards {
        let who = find(&card.session_id).map_or_else(String::new, display_name);
        let _ = writeln!(
            out,
            "- {who} asks ({}): {}\n  Answer it only when the person lets you: {} answer {who} \
             --question {} \"<answer>\"",
            card.id, card.summary, named.volee, card.id
        );
    }
    if cards.is_empty() {
        out.push_str("None.\n");
    }

    out.push_str("\n## What was decided, from the Journal\n\n");
    let decided = journal.iter().filter(|entry| !entry.automatic);
    let decided: Vec<_> = decided.take(DECIDED).collect();
    for entry in decided.iter().rev() {
        let ok = if entry.ok { "" } else { " (failed)" };
        let _ = writeln!(
            out,
            "- {}, {} {}{ok}: {}",
            (named.when)(entry.at),
            entry.kind,
            entry.branch,
            entry.message
        );
    }
    if decided.is_empty() {
        out.push_str("Nothing is written there.\n");
    }

    let _ = writeln!(
        out,
        "\n## Standing rules, and what is not loaded here\n\n\
         - Your notes, what the person decided and the rules they gave, in their words: {}\n  \
         Read them now. Keep adding to them as before.\n\
         - What the person wrote to you, word for word: {}\n  Read it on need.\n\
         - Your earlier conversation: the session {lead}, stopped. The person can go back to it \
         from volee.",
        named.notes.display(),
        named.said.display()
    );
    if let Some((folder, count)) = named.temporary {
        let _ = writeln!(
            out,
            "- The temporary files of your earlier conversation ({count}) were left where they \
             are: {}",
            folder.display()
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_core::state::AgentState;
    use volee_proto::ui::{DecisionCard, MissionCard};
    use volee_proto::work::Action;

    use super::*;

    fn agent(session: &str, name: &str, place: Place, parent: Option<&str>) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            name: Some(name.to_owned()),
            place,
            parent: parent.map(str::to_owned),
            state: Some(AgentState::Idle),
            cwd: PathBuf::from("/work").join(name),
            ..UiAgent::default()
        }
    }

    fn snapshot() -> Snapshot {
        let mut coordinator = agent("c1", "billing", Place::Mission, Some("l1"));
        coordinator.mission = Some("billing".to_owned());
        let mut worker = agent("w1", "api", Place::Worker, Some("c1"));
        worker.mission = Some("billing".to_owned());
        worker.state = Some(AgentState::Working);
        worker.doing = Some("cargo test".to_owned());
        let mission = MissionCard {
            name: "billing".to_owned(),
            objective: Some("invoices by mail".to_owned()),
            parent: Some("l1".to_owned()),
            actions: vec![
                Action {
                    id: 1,
                    goal: "the template".to_owned(),
                    state: Step::Done,
                    ..Action::default()
                },
                Action {
                    id: 2,
                    goal: "the sender".to_owned(),
                    state: Step::Doing,
                    agent: Some("w1".to_owned()),
                    ..Action::default()
                },
            ],
            ..MissionCard::default()
        };
        let closed = MissionCard {
            name: "old".to_owned(),
            parent: Some("l1".to_owned()),
            closed_on: Some("main".to_owned()),
            ..MissionCard::default()
        };
        let card = |id: &str, session: &str, summary: &str| DecisionCard {
            id: id.to_owned(),
            kind: volee_proto::ui::DecisionKind::Question,
            session_id: session.to_owned(),
            tool_name: String::new(),
            summary: summary.to_owned(),
            tool_input: Value::Null,
            suggestions: Vec::new(),
            questions: Value::Null,
            created_at: 0,
            expires_at: 0,
            asked_by: None,
        };
        let question = card("d7", "w1", "Which provider?");
        let other = card("d8", "x1", "");
        Snapshot {
            agents: vec![
                agent("l1", "main-lead", Place::Lead, None),
                coordinator,
                worker,
                agent("x1", "stranger", Place::Own, None),
            ],
            missions: vec![mission, closed],
            decisions: vec![question, other],
            ..Snapshot::default()
        }
    }

    fn entry(at: i64, automatic: bool, message: &str) -> JournalEntry {
        JournalEntry {
            id: at,
            at,
            repo: String::new(),
            branch: "billing".to_owned(),
            tip: String::new(),
            kind: "merge".to_owned(),
            ok: true,
            automatic,
            message: message.to_owned(),
        }
    }

    #[test]
    fn the_handover_says_what_volee_stores_and_names_the_rest() {
        let when = |at: i64| format!("t{at}");
        let named = Named {
            volee: "volee",
            notes: Path::new("/state/notes/L.md"),
            said: Path::new("/state/handovers/L-9-said.md"),
            temporary: Some((Path::new("/jobs/l1/tmp"), 3)),
            when: &when,
            now: 9,
        };
        let journal = [entry(5, false, "merged billing"), entry(4, true, "looked")];
        let text = text(&snapshot(), "l1", &journal, &named);
        for line in [
            "# Handover of the lead main-lead",
            "Written by volee on t9",
            "Your earlier conversation is the session l1",
            "- billing: invoices by mail",
            "  - 1 (done): the template",
            "  - 2 (in progress, api): the sender",
            "  See it: volee mission show billing",
            "- billing (coordinator, mission billing, idle, in /work/billing)",
            "- api (worker, mission billing, working, in /work/api): cargo test",
            "- api asks (d7): Which provider?",
            "volee answer api --question d7 \"<answer>\"",
            "- t5, merge billing: merged billing",
            "in their words: /state/notes/L.md",
            "word for word: /state/handovers/L-9-said.md",
            "(3) were left where they are: /jobs/l1/tmp",
        ] {
            assert!(text.contains(line), "{line}\n---\n{text}");
        }
        // Not the closed mission, the stranger, its question nor what volee did alone.
        for absent in ["old", "stranger", "d8", "looked"] {
            assert!(!text.contains(absent), "{absent}\n---\n{text}");
        }
    }

    #[test]
    fn a_lead_with_nothing_under_it_is_told_so() {
        let snapshot = Snapshot {
            agents: vec![agent("l1", "main-lead", Place::Lead, None)],
            ..Snapshot::default()
        };
        let when = |_: i64| "now".to_owned();
        let named = Named {
            volee: "volee",
            notes: Path::new("/n"),
            said: Path::new("/s"),
            temporary: None,
            when: &when,
            now: 0,
        };
        let text = text(&snapshot, "l1", &[], &named);
        assert!(text.contains("## Missions under you\n\nNone is open.\n"));
        assert!(text.contains("## Agents under you\n\nNone.\n"));
        assert!(text.contains("## Questions that wait\n\nNone.\n"));
        assert!(text.contains("Nothing is written there.\n"));
        assert!(!text.contains("temporary files"));
    }

    #[test]
    fn the_files_of_a_lead_are_its_own_and_only_the_person_reads_them() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path(), "../a1-b2");
        // Nothing of an id leaves the folder.
        assert_eq!(paths.notes(), dir.path().join("notes/a1-b2.md"));
        assert_eq!(paths.handover(7), dir.path().join("handovers/a1-b2-7.md"));
        assert_eq!(written_at(&paths.notes()).unwrap(), None);
        note(
            &paths.notes(),
            " never merge on Friday \n",
            "2026-12-29 10:00",
        )
        .unwrap();
        note(&paths.notes(), "nothing to keep", "2026-12-29 11:00").unwrap();
        let kept = std::fs::read_to_string(paths.notes()).unwrap();
        assert_eq!(
            kept,
            "## 2026-12-29 10:00\nnever merge on Friday\n\n## 2026-12-29 11:00\nnothing to keep\n\n"
        );
        assert!(written_at(&paths.notes()).unwrap().is_some_and(|at| at > 0));
        write(&paths.handover(7), "one").unwrap();
        write(&paths.handover(7), "two").unwrap();
        assert_eq!(std::fs::read_to_string(paths.handover(7)).unwrap(), "two");
        for file in [paths.notes(), paths.handover(7)] {
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{}", file.display());
            let folder = std::fs::metadata(file.parent().unwrap()).unwrap();
            assert_eq!(folder.permissions().mode() & 0o777, 0o700);
        }
    }

    #[test]
    fn only_a_read_of_the_handover_itself_proves_that_it_was_read() {
        let file = Path::new("/state/handovers/L-9.md");
        let read =
            |tool: &str, path: &str| json!({"tool_name": tool, "tool_input": {"file_path": path}});
        assert!(is_read_of(
            "PostToolUse",
            &read("Read", "/state/handovers/L-9.md"),
            file
        ));
        assert!(!is_read_of(
            "PreToolUse",
            &read("Read", "/state/handovers/L-9.md"),
            file
        ));
        assert!(!is_read_of(
            "PostToolUse",
            &read("Read", "/state/handovers/L-8.md"),
            file
        ));
        assert!(!is_read_of(
            "PostToolUse",
            &read("Bash", "/state/handovers/L-9.md"),
            file
        ));
        assert!(!is_read_of(
            "PostToolUse",
            &json!({"tool_name": "Read"}),
            file
        ));
    }

    #[test]
    fn the_brief_of_a_fresh_lead_names_its_handover() {
        let line = brief_line(Path::new("/state/handovers/L-9.md"));
        assert!(line.contains("Your handover is the file /state/handovers/L-9.md: read it first"));
    }

    #[test]
    fn the_brief_of_a_fresh_lead_holds_its_handover_and_its_latest_notes() {
        let (file, notes) = (Path::new("/s/handovers/L-9.md"), Path::new("/s/notes/L.md"));
        let end = brief_end(
            file,
            "# Handover\n\nmission billing\n",
            notes,
            "2026: blue\n",
        );
        assert!(end.starts_with(&format!("\n\n{GOES_ON}\n")));
        assert!(end.contains("(it is also the file /s/handovers/L-9.md)"));
        assert!(end.contains("# Handover\n\nmission billing\n\n# Your notes\n\n2026: blue\n"));
        assert!(!end.contains("the whole is the file"));
        // Long notes: the latest, cut where a character begins, and the file is named.
        let long = "é".repeat(NOTES_IN_BRIEF) + "the last one";
        let end = brief_end(file, "h", notes, &long);
        assert!(end.contains("(the latest; the whole is the file /s/notes/L.md)"));
        assert!(end.ends_with("the last one\n") && end.len() < NOTES_IN_BRIEF + 1_000);
        // A long handover keeps its beginning, and says where the rest is.
        let long = "é".repeat(HANDOVER_IN_BRIEF);
        let end = brief_end(file, &long, notes, "n");
        assert!(end.contains("(Cut here: the rest is in the file /s/handovers/L-9.md.)"));
        assert!(end.len() < HANDOVER_IN_BRIEF + 1_000);
    }

    #[test]
    fn who_was_linked_to_a_mission_of_the_lead_is_under_it() {
        let mut snapshot = snapshot();
        // Linked by hand: no launch names an agent above it.
        let mut linked = agent("x1", "guest", Place::Worker, None);
        linked.mission = Some("billing".to_owned());
        let mut elsewhere = agent("x2", "other", Place::Worker, None);
        elsewhere.mission = Some("not of this lead".to_owned());
        snapshot.agents.extend([linked, elsewhere]);
        let names = |lead: &str| {
            let below = under(&snapshot, lead);
            below
                .iter()
                .map(|a| a.session_id.clone())
                .collect::<Vec<_>>()
        };
        let below = names("l1");
        assert!(below.contains(&"x1".to_owned()), "{below:?}");
        assert!(!below.contains(&"x2".to_owned()) && !below.contains(&"l1".to_owned()));
        assert_eq!(names("someone else"), [] as [String; 0]);
    }
}
