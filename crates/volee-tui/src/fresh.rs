//! A lead and its fresh conversation (ADR 0080): the one quiet line, and the
//! one key, which says what it costs before the yes.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use volee_proto::ui::UiAgent;

use crate::act::Call;
use crate::app::{App, Effect, Overlay, Report};

/// The title of the window that waits for the yes.
const TITLE: &str = "a fresh conversation";
/// Its last line.
const KEYS: &str = "y yes   any other key no";

/// The quiet line of `agent`, when it has one.
pub(crate) fn line(app: &App, agent: &UiAgent) -> Option<String> {
    let fresh = agent.fresh.as_ref()?;
    let mut line = fresh.line(&app.title(agent));
    if fresh.can_be_replaced() || fresh.way_back().is_some() {
        let key = crate::leader::sequence(crate::leader::Act::Fresh);
        line.push_str(" · ");
        line.push_str(&key);
    }
    Some(line)
}

impl App {
    /// What the key would ask of the selection: its session, and whether it is
    /// the way back.
    fn fresh_of(&self) -> Result<(&UiAgent, bool), String> {
        let agent = self.agent_here()?;
        let no = || {
            let name = self.title(agent);
            let why = agent.fresh.as_ref().map(|fresh| fresh.line(&name));
            why.unwrap_or_else(|| {
                format!("{name} is not a lead whose conversation has grown heavy.")
            })
        };
        let fresh = agent.fresh.as_ref().ok_or_else(no)?;
        if fresh.way_back().is_some() {
            return Ok((agent, true));
        }
        if fresh.can_be_replaced() {
            return Ok((agent, false));
        }
        Err(no())
    }

    /// Whether the key does something on the selection.
    pub(crate) fn can_fresh(&self) -> Result<(), String> {
        self.fresh_of().map(drop)
    }

    /// The key: says what it does and what it costs, and waits for `y`.
    pub(crate) fn fresh_key(&mut self) -> Option<Effect> {
        let (agent, back) = self.fresh_of().ok()?;
        let name = self.title(agent);
        let fresh = agent.fresh.as_ref()?;
        let lines = if back {
            vec![
                format!("{name} goes back to its earlier conversation, once it rests."),
                format!("It costs: {}.", fresh.way_back().unwrap_or_default()),
                "What it did meanwhile stays, and the fresh conversation stays readable."
                    .to_owned(),
                KEYS.to_owned(),
            ]
        } else {
            let mut lines = vec![fresh.line(&name)];
            if matches!(
                fresh.state,
                volee_proto::fresh::State::Ready { note: true, .. }
            ) {
                lines.push(
                    "Its notes are older than your last word to it: volee asks it for them \
                     first. That is one more turn of its conversation, its cache warm."
                        .to_owned(),
                );
            }
            lines.extend([
                "Same name, same role, same agents under it. It starts from a handover volee \
                 writes and from its own notes; what was only said in its conversation and is \
                 in neither is not carried."
                    .to_owned(),
                "Its earlier conversation is stopped, stays readable, and the same key goes \
                 back to it."
                    .to_owned(),
                KEYS.to_owned(),
            ]);
            lines
        };
        let title = TITLE.to_owned();
        self.overlay = Some(Overlay::Told(Report { title, lines }));
        None
    }

    /// What the window on screen waits for a yes about, by a name of its own.
    pub(crate) fn fresh_asks(&self) -> Option<String> {
        let asks = matches!(&self.overlay, Some(Overlay::Told(told)) if told.title == TITLE
            && told.lines.last().is_some_and(|line| line == KEYS));
        let (agent, back) = self.fresh_of().ok().filter(|_| asks)?;
        Some(format!("fresh {} {back}", agent.session_id))
    }

    /// `y` on that window: the yes.
    pub(crate) fn fresh_yes(&mut self, key: KeyEvent) -> Option<Effect> {
        self.fresh_asks()?;
        if key.code != KeyCode::Char('y') {
            return None;
        }
        let (agent, back) = self.fresh_of().ok()?;
        let session = agent.session_id.clone();
        self.overlay = None;
        Some(Effect::Call(Call::Fresh(session, back)))
    }
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::KeyModifiers;
    use volee_proto::fresh::{Fresh, State};
    use volee_proto::ui::{Place, Snapshot};

    use super::*;

    fn app(state: State) -> App {
        let lead = UiAgent {
            session_id: "s-lead".to_owned(),
            name: Some("chief".to_owned()),
            place: Place::Lead,
            alive: true,
            background: true,
            fresh: Some(Box::new(Fresh { state, since: 0 })),
            ..UiAgent::default()
        };
        let mut app = App::new("volee");
        app.take(Snapshot {
            agents: vec![lead],
            updated_at: Some(1),
            ..Snapshot::default()
        });
        app.selected = Some("s-lead".to_owned());
        app
    }

    /// A key, pressed long after the window it answers came (ADR 0041).
    fn press(app: &mut App, c: char) -> Option<Effect> {
        app.note_confirm();
        app.now += 10_000;
        app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE))
    }

    #[test]
    fn the_cost_is_said_before_the_yes_and_only_y_says_it() {
        let went = State::Fresh {
            earlier: "s-old".to_owned(),
            tokens: Some(260_000),
            read: true,
            gone: false,
        };
        let mut app = app(went);
        assert_eq!(app.can_fresh(), Ok(()));
        assert_eq!(app.fresh_key(), None);
        let Some(Overlay::Told(told)) = &app.overlay else {
            panic!("no window");
        };
        assert!(told.lines[1].contains("260k"), "{:?}", told.lines);
        // Another key closes it and commits nothing.
        assert!(!matches!(
            press(&mut app, 'n'),
            Some(Effect::Call(Call::Fresh(..)))
        ));
        assert!(app.fresh_asks().is_none());
        app.fresh_key();
        let yes = press(&mut app, 'y');
        assert_eq!(
            yes,
            Some(Effect::Call(Call::Fresh("s-lead".to_owned(), true)))
        );
        assert!(app.overlay.is_none());
    }

    #[test]
    fn a_lead_that_is_not_ready_has_no_key() {
        let refused = State::Refused {
            why: "not replaced: you are writing to it".to_owned(),
        };
        let mut app = app(refused);
        let why = app.can_fresh().unwrap_err();
        assert_eq!(why, "chief: not replaced: you are writing to it");
        assert_eq!(app.fresh_key(), None);
        assert!(app.overlay.is_none());
        let ready = State::Ready {
            tokens: 300_000,
            cold: false,
            note: true,
        };
        let mut app = tests::app(ready);
        app.fresh_key();
        let yes = press(&mut app, 'y');
        assert_eq!(
            yes,
            Some(Effect::Call(Call::Fresh("s-lead".to_owned(), false)))
        );
    }
}
