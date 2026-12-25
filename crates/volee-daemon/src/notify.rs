//! Telling the person that an agent waits, when no terminal interface is
//! open: one system notification per new held request.
//!
//! The daemon has no notifier unless its caller gives one, so that a test
//! never shows anything.

use std::collections::HashSet;
use std::process::{Command, Stdio};

use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot, UiAgent};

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

/// Whether `card` calls the person for the first time. `seen` holds the
/// requests of the last snapshot. Before the first one, what was asked before
/// the daemon `started` already called: a question of `ask_human` outlives it.
pub(crate) fn is_news(seen: Option<&HashSet<String>>, card: &DecisionCard, started: i64) -> bool {
    if crate::prepare::cards::is_quiet(card) {
        return false;
    }
    match seen {
        Some(seen) => !seen.contains(&card.id),
        None => card.created_at >= started,
    }
}

/// Which requests were already seen.
#[derive(Debug, Default)]
pub(crate) struct Told {
    /// When the daemon started, in milliseconds since the Unix epoch.
    started: i64,
    seen: Option<HashSet<String>>,
}

impl Told {
    pub(crate) fn new(started: i64) -> Self {
        Self {
            started,
            seen: None,
        }
    }

    /// The requests of `cards` that are new. All are remembered, so that one
    /// seen while an interface was open is not told after it closed.
    fn fresh<'a>(&mut self, cards: &'a [DecisionCard]) -> Vec<&'a DecisionCard> {
        let fresh = cards
            .iter()
            .filter(|card| is_news(self.seen.as_ref(), card, self.started))
            .collect();
        self.seen = Some(cards.iter().map(|card| card.id.clone()).collect());
        fresh
    }

    /// Notifies the new requests of `snapshot`, unless somebody `watching`
    /// has them on screen.
    pub(crate) fn tell(&mut self, notifier: &Notifier, snapshot: &Snapshot, watching: bool) {
        for card in self.fresh(&snapshot.decisions) {
            if !watching {
                let (title, body) = words(card, &snapshot.agents);
                notifier.show(&title, &body);
            }
        }
    }
}

fn words(card: &DecisionCard, agents: &[UiAgent]) -> (String, String) {
    let name = agents
        .iter()
        .find(|agent| agent.session_id == card.session_id)
        .and_then(|agent| agent.name.clone())
        .unwrap_or_else(|| "an agent".to_owned());
    let asks = match card.kind {
        DecisionKind::Permission => "permission",
        DecisionKind::Question => "question",
    };
    let line: String = card
        .summary
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let body = if line.chars().count() > BODY {
        format!("{}…", line.chars().take(BODY - 1).collect::<String>())
    } else {
        line
    };
    (format!("volee: {name} waits for a {asks}"), body)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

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
        let one = [card("a", "ls")];
        assert_eq!(told.fresh(&one).len(), 1);
        assert_eq!(told.fresh(&one).len(), 0);
        let two = [card("a", "ls"), card("b", "rm")];
        assert_eq!(told.fresh(&two)[0].id, "b");
    }

    #[test]
    fn a_request_from_before_the_daemon_started_was_told_then() {
        let mut told = Told::new(100);
        let mut old = card("old", "?");
        old.created_at = 99;
        let mut new = card("new", "?");
        new.created_at = 100;
        let cards = [old, new];
        let fresh = told.fresh(&cards);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].id, "new");
    }

    #[test]
    fn the_words_of_an_agent_are_arguments_of_one_line() {
        let (title, body) = words(&card("a", "echo \"x\"\ndo shell script"), &[]);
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
        let (_, body) = words(&card("a", &"é".repeat(400)), &[]);
        assert_eq!(body.chars().count(), BODY);
    }
}
