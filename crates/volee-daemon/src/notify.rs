//! Telling the person that an agent waits, when no terminal interface is open,
//! or none has the focus: one system notification per call, and one for all that
//! waits when the quiet hours end.
//!
//! The daemon has no notifier unless its caller gives one, so that a test
//! never shows anything.

use std::process::{Command, Stdio};

use volee_proto::ui::{Snapshot, UiAgent};
use volee_sound::Kind;

use crate::calls::{self, Call, Seen};
use crate::chime::Quiet;

/// The longest line of a notification.
const BODY: usize = 120;

/// The program that shows a notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notifier {
    program: String,
}

impl Notifier {
    /// The system's: `osascript` on macOS, `notify-send` elsewhere, found on
    /// the daemon's `PATH`.
    pub fn system() -> Self {
        Self::with(if cfg!(target_os = "macos") {
            "osascript"
        } else {
            "notify-send"
        })
    }

    /// Another program, called as `notify-send` is: `-- title body`.
    pub fn with(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// The words that show `title` and `body`. The texts come from agents:
    /// they are arguments, never part of a script.
    fn argv(&self, title: &str, body: &str) -> Vec<String> {
        let words: Vec<&str> = if self.program == "osascript" {
            vec![
                &self.program,
                "-e",
                "on run argv",
                "-e",
                "display notification (item 1 of argv) with title (item 2 of argv)",
                "-e",
                "end run",
                "--",
                body,
                title,
            ]
        } else {
            vec![&self.program, "--", title, body]
        };
        words.into_iter().map(str::to_owned).collect()
    }

    /// Shows one, without waiting for it. A machine without the program only
    /// goes without notifications.
    fn show(&self, title: &str, body: &str) {
        let argv = self.argv(title, body);
        let child = Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match child {
            Ok(mut child) => {
                // Reaped on a thread of its own: no zombie, no wait here.
                std::thread::spawn(move || child.wait());
            }
            Err(error) => tracing::debug!(%error, "cannot show a notification"),
        }
    }
}

/// Which calls were already told.
#[derive(Debug, Default)]
pub(crate) struct Told(Seen);

impl Told {
    pub(crate) fn new(started: i64) -> Self {
        Self(Seen::new(started))
    }

    /// The calls of `snapshot` that are new. All are remembered, so that one
    /// seen while an interface was open is not told after it closed.
    fn fresh<'a>(&mut self, snapshot: &'a Snapshot) -> Vec<Call<'a>> {
        let mut calls = calls::of(snapshot);
        let fresh = self.0.fresh(snapshot, &calls);
        calls.retain(|call| fresh.contains(&call.id));
        calls
    }

    /// Notifies the new calls of `snapshot`, unless somebody `watching` has
    /// them on screen, or as the quiet hours say.
    pub(crate) fn tell(
        &mut self,
        notifier: &Notifier,
        snapshot: &Snapshot,
        watching: bool,
        quiet: Quiet,
    ) {
        for (title, body) in self.says(snapshot, watching, quiet) {
            notifier.show(&title, &body);
        }
    }

    /// The title and the line of each notification.
    fn says(&mut self, snapshot: &Snapshot, watching: bool, quiet: Quiet) -> Vec<(String, String)> {
        // Read whatever is told: what came meanwhile is not new afterwards.
        let fresh = self.fresh(snapshot);
        let agents = &snapshot.agents;
        if watching {
            return Vec::new();
        }
        match quiet {
            Quiet::During => Vec::new(),
            Quiet::Over => Vec::from_iter(together(&calls::of(snapshot), agents)),
            Quiet::No => fresh.iter().map(|call| words(call, agents)).collect(),
        }
    }
}

/// One notification for all that waits, if something does.
fn together(calls: &[Call<'_>], agents: &[UiAgent]) -> Option<(String, String)> {
    match calls {
        [] => None,
        [call] => Some(words(call, agents)),
        _ => {
            let mut names: Vec<String> = Vec::new();
            for call in calls {
                let name = name_of(call, agents);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            let title = format!("volee: {} things wait for you", calls.len());
            Some((title, one_line(&names.join(", "))))
        }
    }
}

fn name_of(call: &Call<'_>, agents: &[UiAgent]) -> String {
    agents
        .iter()
        .find(|agent| agent.session_id == call.session)
        .and_then(|agent| agent.name.clone())
        .unwrap_or_else(|| "an agent".to_owned())
}

/// `text` on one line, cut when it is long.
fn one_line(text: &str) -> String {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if line.chars().count() > BODY {
        format!("{}…", line.chars().take(BODY - 1).collect::<String>())
    } else {
        line
    }
}

fn words(call: &Call<'_>, agents: &[UiAgent]) -> (String, String) {
    let name = name_of(call, agents);
    let what = match call.kind {
        _ if call.in_words => "waits for you",
        Kind::Permission => "waits for a permission",
        _ => "waits for a question",
    };
    (format!("volee: {name} {what}"), one_line(call.line))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use volee_proto::ui::{DecisionCard, DecisionKind};

    use super::*;

    fn with(decisions: Vec<DecisionCard>) -> Snapshot {
        Snapshot {
            decisions,
            ..Snapshot::default()
        }
    }

    fn said(card: DecisionCard) -> (String, String) {
        words(&calls::of(&with(vec![card]))[0], &[])
    }

    fn card(id: &str, summary: &str) -> DecisionCard {
        DecisionCard {
            asked_by: None,
            id: id.to_owned(),
            kind: DecisionKind::Permission,
            session_id: "s".to_owned(),
            tool_name: "Bash".to_owned(),
            summary: summary.to_owned(),
            tool_input: Value::Null,
            suggestions: Vec::new(),
            questions: Value::Null,
            created_at: 0,
            expires_at: 0,
        }
    }

    #[test]
    fn a_request_is_new_once() {
        let mut told = Told::default();
        let one = with(vec![card("a", "ls")]);
        assert_eq!(told.fresh(&one).len(), 1);
        assert_eq!(told.fresh(&one).len(), 0);
        let two = with(vec![card("a", "ls"), card("b", "rm")]);
        assert_eq!(told.fresh(&two)[0].id, "b");
    }

    #[test]
    fn a_request_from_before_the_daemon_started_was_told_then() {
        let mut told = Told::new(100);
        let mut old = card("old", "?");
        old.created_at = 99;
        let mut new = card("new", "?");
        new.created_at = 100;
        let cards = with(vec![old, new]);
        let fresh = told.fresh(&cards);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].id, "new");
    }

    #[test]
    fn the_quiet_hours_are_told_once_at_their_end() {
        let mut told = Told::default();
        let one = with(vec![card("a", "ls")]);
        assert_eq!(told.says(&one, false, Quiet::No).len(), 1);
        let mut two = with(vec![card("a", "ls"), card("b", "rm")]);
        two.decisions[1].session_id = "t".to_owned();
        two.agents = ["s", "t"].map(named).to_vec();
        assert_eq!(told.says(&two, false, Quiet::During), []);
        let end = told.says(&two, false, Quiet::Over);
        let title = "volee: 2 things wait for you".to_owned();
        assert_eq!(end, [(title, "the s, the t".to_owned())]);
        assert_eq!(told.says(&two, false, Quiet::No), []);
    }

    #[test]
    fn one_thing_left_at_the_end_is_told_in_its_words() {
        let mut told = Told::default();
        let one = with(vec![card("a", "ls")]);
        told.says(&one, false, Quiet::During);
        let end = told.says(&one, false, Quiet::Over);
        let title = "volee: an agent waits for a permission".to_owned();
        assert_eq!(end, [(title, "ls".to_owned())]);
    }

    #[test]
    fn nothing_is_told_at_the_end_to_somebody_who_looks() {
        let mut told = Told::default();
        let one = with(vec![card("a", "ls")]);
        assert_eq!(told.says(&one, true, Quiet::Over), []);
        assert_eq!(told.says(&one, false, Quiet::No), []);
    }

    fn named(session: &str) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            name: Some(format!("the {session}")),
            ..UiAgent::default()
        }
    }

    #[test]
    fn the_words_of_an_agent_are_arguments_of_one_line() {
        let (title, body) = said(card("a", "echo \"x\"\ndo shell script"));
        assert_eq!(title, "volee: an agent waits for a permission");
        assert_eq!(body, "echo \"x\" do shell script");
        let notifier = Notifier {
            program: "osascript".to_owned(),
        };
        let argv = notifier.argv(&title, &body);
        assert_eq!(argv[argv.len() - 3..], ["--", &body, &title]);
        assert!(!argv[..argv.len() - 3].iter().any(|w| w.contains("echo")));
    }

    #[test]
    fn a_long_line_is_cut() {
        let (_, body) = said(card("a", &"é".repeat(400)));
        assert_eq!(body.chars().count(), BODY);
    }
}
