//! What arrives by itself: the result of a launch, an answer of the daemon, an
//! agent that just started. None of it was asked by the key being pressed now,
//! so none of it takes the keyboard or erases what is being typed: it is said in
//! the bottom line, and its window opens when the person's hands are free.

use crate::act::Mode;
use crate::app::{App, Effect, Overlay, Report};
use crate::terminal::Attach;

/// How long a word said by itself stays while the person types on.
const HEARD_MS: i64 = 5_000;

impl App {
    /// Says `words` in the bottom line, long enough to be read by someone who
    /// goes on typing.
    pub(crate) fn mention(&mut self, words: String) {
        self.note = Some(words);
        self.note_until = self.now + HEARD_MS;
    }

    /// The same where a conversation is open: no window covers the agent.
    pub(crate) fn tell(&mut self, words: String) {
        if self.live.is_some() {
            self.mention(words);
        } else {
            self.say(words);
        }
    }

    /// Whether the person is typing, choosing or reading something that a
    /// window, or a view opened by itself, would take from them.
    pub(crate) fn hands_full(&self) -> bool {
        self.overlay.is_some()
            || self.setup.is_some()
            || self.live.is_some()
            || self.popup.is_some()
            || self.filtering
            || !matches!(
                self.act.mode,
                Mode::None | Mode::Work(_) | Mode::Projects | Mode::Next(_)
            )
    }

    /// Tells `report` in a window: now when nothing is in the way, else as
    /// soon as nothing is, with its first line at the bottom meanwhile.
    pub(crate) fn hear(&mut self, report: Report) {
        if self.hands_full() || !self.unheard.is_empty() {
            self.mention(match report.lines.first() {
                Some(line) => format!("{}: {line}", report.title),
                None => report.title.clone(),
            });
            self.unheard.push_back(report);
        } else {
            self.overlay = Some(Overlay::Told(report));
        }
    }

    /// Gives back a text that was refused after it was sent: in a window that
    /// only `esc` closes, now or as soon as nothing is in the way.
    pub(crate) fn give_back(&mut self, title: String, lines: Vec<String>, text: String) {
        if self.hands_full() {
            let why = lines.first().map_or("", String::as_str);
            self.mention(format!("{title}: {why}"));
            self.unsent.push_back((title, lines, text));
        } else {
            self.keep_text(&title, lines, text);
        }
    }

    /// The window of what was said meanwhile, once the hands are free. Called
    /// after every key.
    pub(crate) fn catch_up(&mut self) {
        self.back_to_the_review();
        if self.hands_full() {
            return;
        }
        if let Some((title, lines, text)) = self.unsent.pop_front() {
            self.keep_text(&title, lines, text);
        } else if let Some(report) = self.unheard.pop_front() {
            self.overlay = Some(Overlay::Told(report));
        }
    }

    /// Whether the window that says `name` starts is still the one on screen:
    /// the person waits for it.
    fn waits_for_launch(&self, name: &str) -> bool {
        matches!(&self.overlay, Some(Overlay::Told(told))
            if told.lines == Report::starting("", name).lines)
            && self.live.is_none()
    }

    /// What the launch of `name` said: in place of the window that announced
    /// it, else like anything that arrives by itself.
    /// `unsent` is its task, when it did not start.
    pub(crate) fn launch_said(&mut self, name: &str, report: Report, unsent: Option<String>) {
        if self.waits_for_launch(name) {
            self.overlay = None;
        }
        match unsent {
            Some(task) => self.give_back(report.title, report.lines, task),
            None => self.hear(report),
        }
    }

    /// An agent started in Claude Code's background. Its screen opens, and
    /// takes the keyboard, only while the person waits for it; if they went on
    /// to something else, the bottom line says that it started.
    pub(crate) fn launched_here(&mut self, attach: Attach) -> Option<Effect> {
        if self.waits_for_launch(&attach.name) {
            return Some(self.open_terminal(attach, None));
        }
        self.mention(format!("{} started: ↵ on it opens it.", attach.name));
        None
    }
}

#[cfg(test)]
mod tests {
    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::layout::Rect;
    use volee_proto::act::Acted;

    use super::*;
    use crate::act::{GUARD_MS, Mode, Reply};
    use crate::fixture::{NOW, snapshot};

    fn screen(app: &mut App, width: u16, height: u16) -> String {
        let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
        crate::draw::draw(app, &mut buffer);
        (0..height)
            .map(|y| {
                let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                line.trim_end().to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn app() -> App {
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(snapshot());
        screen(&mut app, 100, 30);
        app.now += GUARD_MS;
        app
    }

    fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
        app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn keys(app: &mut App, typed: &str) {
        for c in typed.chars() {
            key(app, KeyCode::Char(c));
        }
    }

    fn report() -> Report {
        Report {
            title: "new worker".to_owned(),
            lines: vec!["✗ worker first did not start: no space left".to_owned()],
        }
    }

    fn attach() -> Attach {
        crate::terminal::attach_background(
            "/bin/claude",
            "1a2b3c4d",
            std::path::Path::new("/code/api"),
            "first",
            Some("s1".to_owned()),
        )
    }

    /// The name typed so far in the launch form.
    fn typed(app: &App) -> Option<String> {
        match &app.overlay {
            Some(Overlay::New(form)) => Some(form.request().name),
            _ => None,
        }
    }

    #[test]
    fn a_form_being_typed_survives_the_result_of_another_launch() {
        let mut app = app();
        keys(&mut app, " awsecond");
        assert_eq!(typed(&app).as_deref(), Some("second"));
        app.hear(report());
        assert_eq!(typed(&app).as_deref(), Some("second"));
        assert!(
            screen(&mut app, 100, 30).contains("first did not start"),
            "said at once"
        );
        // Nor by a daemon that refuses, or an action that failed.
        app.reply(Reply::Failed("busy".to_owned()));
        keys(&mut app, "-two");
        assert_eq!(typed(&app).as_deref(), Some("second-two"));
        // Closed, what was said meanwhile is there to read, in its order.
        key(&mut app, KeyCode::Esc);
        assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if r.title == "new worker"));
        key(&mut app, KeyCode::Esc);
        assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if r.title == "the daemon"));
        key(&mut app, KeyCode::Esc);
        assert!(app.overlay.is_none());
    }

    #[test]
    fn an_agent_that_started_never_takes_the_keyboard_of_a_form() {
        let mut app = app();
        keys(&mut app, " awsecond");
        assert_eq!(app.launched_here(attach()), None);
        assert!(app.live.is_none());
        assert_eq!(typed(&app).as_deref(), Some("second"));
        // Said long enough to be read while the letters go on.
        keys(&mut app, "-two");
        assert!(screen(&mut app, 100, 30).contains("first started"));
        app.now += HEARD_MS;
        keys(&mut app, "x");
        assert!(!screen(&mut app, 100, 30).contains("first started"));
    }

    #[test]
    fn an_agent_opens_by_itself_only_while_the_person_waits_for_it() {
        // Its launch is on screen: it opens.
        let mut app = app();
        app.overlay = Some(Overlay::Told(Report::starting("worker", "first")));
        assert!(matches!(
            app.launched_here(attach()),
            Some(Effect::Terminal(..))
        ));
        assert!(app.live.is_some());
        // They went on: the letters they type are for volee.
        let mut app = self::app();
        app.overlay = Some(Overlay::Told(Report::starting("worker", "first")));
        keys(&mut app, "2j");
        assert_eq!(app.launched_here(attach()), None);
        assert!(app.live.is_none());
    }

    #[test]
    fn a_line_being_typed_survives_too() {
        // A fix request, a reason, a filter, and the answer to a question.
        let mut reason = app();
        keys(&mut reason, "o");
        reason.now += crate::messages::READ_MS;
        screen(&mut reason, 100, 30);
        keys(&mut reason, "ibecause");
        reason.hear(report());
        assert!(reason.overlay.is_none());
        assert!(matches!(&reason.act.mode, Mode::Words(id) if id == "d1"));
        assert_eq!(reason.inbox_item().unwrap().words, "because");
        assert_eq!(reason.launched_here(attach()), None);

        let mut filter = app();
        keys(&mut filter, "/api");
        filter.hear(report());
        assert!(filter.overlay.is_none() && filter.filtering);
        keys(&mut filter, "-o");
        assert_eq!(filter.filter, "api-o".into());
    }

    #[test]
    fn the_view_of_an_agent_is_not_covered_and_the_word_waits_for_its_end() {
        let mut app = app();
        key(&mut app, KeyCode::Enter);
        app.hear(report());
        assert!(app.live.is_some() && app.overlay.is_none());
        app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        assert!(app.live.is_none());
        assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if r.title == "new worker"));
    }

    #[test]
    fn a_result_takes_the_place_of_the_window_that_announced_it() {
        let mut app = app();
        app.overlay = Some(Overlay::Told(Report::starting("worker", "first")));
        app.launch_said("first", report(), None);
        assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if *r == report()));
        // One not read yet is not replaced: the next comes after it.
        app.reply(Reply::Acted {
            title: "merge",
            acted: Acted {
                ok: false,
                message: "refused".to_owned(),
            },
        });
        assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if *r == report()));
        key(&mut app, KeyCode::Esc);
        assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if r.title == "merge"));
    }

    #[test]
    fn two_launches_in_a_row_each_keep_their_own_window() {
        let mut app = app();
        app.overlay = Some(Overlay::Told(Report::starting("worker", "second")));
        app.launch_said("first", report(), None);
        // The person waits for the second: it still opens by itself.
        let mut second = attach();
        second.name = "second".to_owned();
        assert!(app.launched_here(second).is_some());
    }

    #[test]
    fn the_answer_to_p_does_not_leave_for_another_pane_while_a_form_is_typed() {
        let mut app = app();
        keys(&mut app, " aw");
        let sight = crate::live::Sight {
            found: Some(("Rex", true)),
            there: Some("Rex"),
            ..crate::live::Sight::default()
        };
        let selected = app.selected.clone().expect("a selection");
        assert_eq!(app.located(&selected, Ok(sight)), None);
        assert!(matches!(app.overlay, Some(Overlay::New(_))));
    }
}
