//! The theme step of the setup: the screen takes the colors of the line the
//! cursor is on; `↵` keeps them for the choices, `esc` skips. Nothing is
//! written here: `tui.json` is one of the lines `y` writes, and leaving the
//! setup without writing it gives the colors back.

use ratatui::crossterm::event::KeyCode;

use super::{Item, Step, Task, Wizard};
use crate::theme::Look;
use crate::theme::settings::{Background, Settings};

/// The theme step, once shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThemeStep {
    /// The line the cursor is on.
    pub(crate) at: usize,
    /// The colors the step shows: those of that line, kept while the setup is
    /// elsewhere.
    shown: (String, Background),
    /// The colors the setup was opened with.
    pub(crate) before: (String, Background),
    /// What `↵` kept, when it is not what was there.
    pub(crate) chosen: Option<Settings>,
}

impl ThemeStep {
    fn kept(&self) -> (String, Background) {
        self.chosen.as_ref().map_or_else(
            || self.before.clone(),
            |c| {
                let theme = c.theme.clone().unwrap_or_else(|| self.before.0.clone());
                (theme, c.background)
            },
        )
    }
}

impl Wizard {
    /// What the proposal would write in `tui.json`.
    pub(crate) fn chosen_theme(&self) -> Option<&Settings> {
        self.theme.as_ref()?.chosen.as_ref()
    }

    /// The keys of the theme step; `false` when `key` is one of the setup's.
    pub(crate) fn theme_key(&mut self, key: KeyCode, look: &mut Look) -> bool {
        let Some(mut step) = self.theme.take() else {
            return false;
        };
        let mut taken = true;
        match key {
            KeyCode::Enter => {
                let kept = (look.theme.clone(), look.background);
                step.chosen = (kept != step.before).then_some(Settings {
                    theme: Some(kept.0),
                    background: kept.1,
                });
                step.shown = (look.theme.clone(), look.background);
                self.leave_theme(&step);
            }
            KeyCode::Esc => {
                step.chosen = None;
                (look.theme, look.background) = step.before.clone();
                step.shown = step.before.clone();
                step.at = look.position();
                self.leave_theme(&step);
            }
            KeyCode::Char('b') => look.toggle_background(),
            _ => match look.moved(step.at, key) {
                Some(at) => {
                    step.at = at;
                    look.theme.clone_from(&look.themes()[at].id);
                }
                None => taken = false,
            },
        }
        if key != KeyCode::Enter && key != KeyCode::Esc && taken {
            step.shown = (look.theme.clone(), look.background);
        }
        self.theme = Some(step);
        taken
    }

    fn leave_theme(&mut self, step: &ThemeStep) {
        self.items.retain(|(item, _)| *item != Item::Theme);
        if step.chosen.is_some() {
            self.items.push((Item::Theme, true));
        }
        self.step = Step::Choices;
        self.cursor = 0;
    }

    /// Makes the screen's colors those of where the setup is: on the theme
    /// step, those of its cursor; further on, what will be or was written;
    /// else what was there.
    pub(crate) fn follow_theme(&mut self, look: &mut Look) {
        if self.step == Step::Theme && self.theme.is_none() {
            self.theme = Some(ThemeStep {
                at: look.position(),
                shown: (look.theme.clone(), look.background),
                before: (look.theme.clone(), look.background),
                chosen: None,
            });
            return;
        }
        let ticked = self.items.contains(&(Item::Theme, true));
        let written = self
            .wrote
            .iter()
            .any(|(task, done)| matches!(task, Task::Theme(_)) && done.is_ok());
        let step_shown = self.step;
        let Some(step) = &mut self.theme else {
            return;
        };
        match step_shown {
            Step::Theme => (look.theme, look.background) = step.shown.clone(),
            Step::Choices if ticked => (look.theme, look.background) = step.kept(),
            Step::Ai | Step::Following | Step::Projects | Step::Done | Step::Known if written => {
                (look.theme, look.background) = step.kept();
            }
            _ => (look.theme, look.background) = step.before.clone(),
        }
    }

    /// Gives back the colors the setup was opened with, unless its theme was
    /// written.
    pub(crate) fn drop_theme(&mut self, look: &mut Look) {
        if let Some(step) = &self.theme
            && !self
                .wrote
                .iter()
                .any(|(task, done)| matches!(task, Task::Theme(_)) && done.is_ok())
        {
            (look.theme, look.background) = step.before.clone();
        }
    }
}
