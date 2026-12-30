//! The machine agents share, on screen (ADR 0079, 5.16): how many whole test
//! runs volee sees at once, and the next action that waits for them, with the
//! key that lets it go. Said as facts: volee delays no command.

use volee_proto::share::{Held, LetGo, runs_say};
use volee_proto::ui::UiAgent;

use crate::app::{App, Effect};
use crate::draw::age;
use crate::settings::practice::Ask;

/// The key that lets a held action go, said where one waits.
pub(crate) const KEY: char = 'U';

impl App {
    /// The action that waits in the mission of `agent`.
    pub(crate) fn held_of(&self, agent: &UiAgent) -> Option<&Held> {
        let machine = self.snapshot.machine.as_ref()?;
        let mission = self.mission_of(agent)?;
        machine.held_of(&mission.name)
    }

    /// What `H` lets go: the action of the mission the cursor is in, else the
    /// one that waits for the longest.
    fn held_here(&self) -> Option<&Held> {
        let here = self.selected_agent().and_then(|agent| self.held_of(agent));
        here.or_else(|| self.snapshot.machine.as_ref()?.held.first())
    }

    /// `H`: the person lets a next action go on.
    pub(crate) fn let_held_go(&mut self) -> Option<Effect> {
        let Some(held) = self.held_here() else {
            self.say("no next action waits for the machine now".to_owned());
            return None;
        };
        let mission = held.mission.clone();
        self.note = Some(format!("{mission}: its next action goes on"));
        Some(Effect::Practice(Ask::LetGo(LetGo {
            mission: Some(mission),
        })))
    }

    /// `at least 2 whole test runs at once · 4m`, from two runs.
    pub(crate) fn runs_line(&self) -> Option<String> {
        let machine = self.snapshot.machine.as_ref()?;
        if machine.runs < 2 {
            return None;
        }
        let since = machine
            .since
            .map(|at| format!(" for {}", age(self.now - at)));
        Some(format!(
            "{}{}",
            runs_say(machine.runs),
            since.unwrap_or_default()
        ))
    }

    /// `cart: next action held 3m (12m more at most) · U lets it go`.
    pub(crate) fn held_line(&self) -> Option<String> {
        let machine = self.snapshot.machine.as_ref()?;
        let held = self.held_here()?;
        let others = machine.held.len() - 1;
        let more = if others > 0 {
            format!(" and {others} more")
        } else {
            String::new()
        };
        Some(format!(
            "{}{more}: next action held {} ({} more at most) · {KEY} lets it go",
            held.mission,
            age(self.now - held.since),
            age((held.until - self.now).max(0)),
        ))
    }

    /// The same for the panel of an agent of that mission, in full sentences.
    pub(crate) fn held_says(&self, agent: &UiAgent) -> Option<[String; 2]> {
        let held = self.held_of(agent)?;
        Some([
            format!(
                "Its next action (#{}) waits for {}: {}.",
                held.action,
                age(self.now - held.since),
                runs_say(held.runs),
            ),
            format!(
                "It goes on when one ends, and in {} at most. {KEY} lets it go now.",
                age((held.until - self.now).max(0)),
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyCode, KeyEvent};
    use volee_proto::share::Machine;

    use super::*;

    const NOW: i64 = 10_000_000;

    fn app(runs: u32, held: &[&str]) -> App {
        let mut app = App::new("volee");
        app.now = NOW;
        app.snapshot.machine = Some(Box::new(Machine {
            runs,
            since: Some(NOW - 4 * 60_000),
            held: held
                .iter()
                .map(|mission| Held {
                    mission: (*mission).to_owned(),
                    action: 3,
                    since: NOW - 3 * 60_000,
                    until: NOW + 12 * 60_000,
                    runs: 2,
                })
                .collect(),
        }));
        app
    }

    #[test]
    fn one_run_and_no_machine_say_nothing() {
        let mut quiet = App::new("volee");
        assert_eq!((quiet.runs_line(), quiet.held_line()), (None, None));
        assert_eq!(app(1, &[]).runs_line(), None);
        // The key says that nothing waits, and asks nothing of the daemon.
        assert_eq!(quiet.let_held_go(), None);
        assert!(quiet.note.is_some());
    }

    #[test]
    fn two_runs_are_said_as_at_least_with_since_when() {
        let said = app(2, &[]).runs_line().unwrap();
        assert!(
            said.starts_with("at least 2 whole test runs at once for "),
            "{said}"
        );
        assert_eq!(app(2, &[]).held_line(), None);
    }

    #[test]
    fn a_held_action_is_said_with_its_bound_and_its_key() {
        let app = app(2, &["cart", "blog"]);
        let said = app.held_line().unwrap();
        assert!(
            said.starts_with("cart and 1 more: next action held "),
            "{said}"
        );
        assert!(said.ends_with("more at most) · U lets it go"), "{said}");
    }

    #[test]
    fn the_key_lets_the_oldest_go_when_the_cursor_is_elsewhere() {
        let mut app = app(1, &["cart", "blog"]);
        let effect = app.key(KeyEvent::from(KeyCode::Char(KEY)));
        let asked = Ask::LetGo(LetGo {
            mission: Some("cart".to_owned()),
        });
        assert_eq!(effect, Some(Effect::Practice(asked)));
    }
}
