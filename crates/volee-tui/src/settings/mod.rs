//! The settings of volee in the interface (ADR 0066): the window `,` opens,
//! what it asks the daemon to change, and what changes on screen when a setting
//! does, whoever changed it.
//!
//! The window shows the rows of the snapshot, in their order. It writes no file:
//! the daemon does, and says no when it must.

mod draw;
mod follow;
#[cfg(test)]
mod tests;
mod window;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use volee_config::settings::{self as rules, Kind, NONE, ROWS, Row, Shape, WAIT, WAKE};
use volee_proto::act::Acted;
use volee_proto::blocking;
use volee_proto::settings::{Group, SetParams, Setting, SettingsSet, Source, find};

pub(crate) use draw::draw;
pub(crate) use window::Window;

use crate::app::{App, Effect};

/// What was asked of the daemon and not answered yet. One change at a time, so
/// that the last one chosen is the one kept.
#[derive(Clone, Debug, Default)]
pub(crate) struct Changing {
    /// Where `config.lua` is, to open it.
    pub(crate) folder: Option<PathBuf>,
    sent: Option<Asked>,
    next: Vec<Asked>,
}

/// One change, and the setting as it was, for when it is refused.
#[derive(Clone, Debug)]
struct Asked {
    params: SetParams,
    before: Setting,
}

/// Asks the daemon for a change, off the loop.
pub(crate) fn ask(socket: &Path, params: SetParams) -> Acted {
    blocking::call::<SettingsSet>(socket, params, Duration::from_secs(10)).unwrap_or_else(|error| {
        Acted {
            ok: false,
            message: error.to_string(),
        }
    })
}

impl App {
    /// Changes the setting `key` on screen at once and asks the daemon to keep
    /// it; `None` puts its default back.
    pub(crate) fn change_setting(&mut self, key: &str, value: Option<Value>) -> Option<Effect> {
        let before = find(&self.snapshot.settings, key)?.clone();
        let source = if value.is_some() {
            Source::Chosen
        } else {
            Source::Default
        };
        let params = SetParams {
            key: key.to_owned(),
            value: value.clone(),
            command: false,
        };
        self.show_setting(Setting {
            value: value.unwrap_or_else(|| before.default.clone()),
            source,
            problem: None,
            ..before.clone()
        });
        let asked = Asked { params, before };
        if self.changing.sent.is_none() {
            let params = asked.params.clone();
            self.changing.sent = Some(asked);
            return Some(Effect::Setting(params));
        }
        let mut next = self.changing.next.iter_mut();
        match next.find(|later| later.params.key == key) {
            Some(later) => later.params = asked.params,
            None => self.changing.next.push(asked),
        }
        None
    }

    /// Puts one setting on screen, and what follows it.
    fn show_setting(&mut self, setting: Setting) {
        let mut now = self.snapshot.settings.clone();
        if let Some(row) = now.iter_mut().find(|row| row.key == setting.key) {
            *row = setting;
        }
        self.follow_settings(&now);
        self.snapshot.settings = now;
    }

    /// The settings of a snapshot on its way in: those the daemon has not
    /// answered about stay as they are on screen.
    pub(crate) fn take_settings(&mut self, now: &mut [Setting]) {
        for asked in self.changing.sent.iter().chain(&self.changing.next) {
            let key = &asked.params.key;
            let shown = find(&self.snapshot.settings, key);
            if let (Some(shown), Some(row)) = (shown, now.iter_mut().find(|row| row.key == *key)) {
                *row = shown.clone();
            }
        }
        self.follow_settings(now);
    }

    /// What the daemon said of the change sent; the next one goes.
    pub(crate) fn setting_said(&mut self, said: &Acted) -> Option<Effect> {
        let asked = self.changing.sent.take()?;
        if !said.ok {
            // What was chosen after it, on the same line, goes with it.
            let key = &asked.params.key;
            self.changing.next.retain(|next| next.params.key != *key);
            self.show_setting(asked.before);
            self.setting_refused(&said.message);
        }
        if self.changing.next.is_empty() {
            return None;
        }
        let next = self.changing.next.remove(0);
        let params = next.params.clone();
        self.changing.sent = Some(next);
        Some(Effect::Setting(params))
    }
}

/// The settings of a volee nobody changed, for the demo and the tests. The
/// sounds have the names of no machine in particular.
pub(crate) fn invented() -> Vec<Setting> {
    ROWS.iter().map(invent).collect()
}

fn invent(row: &Row) -> Setting {
    const SOUND: &str = "Glass";
    let parts: Vec<Value> = (row.parts.iter())
        .map(|spec| spec.default.value())
        .collect();
    let mut value = row.joined(&parts);
    if row.shape == Shape::Sound && value == "" {
        value = SOUND.into();
    }
    let (choices, up_to) = match (row.shape, row.parts[0].kind) {
        (Shape::Reports, _) => (vec![WAKE.into(), WAIT.into(), NONE.into()], None),
        (Shape::Sound, _) => {
            let names = [SOUND, "Hero", "Ping", NONE];
            (names.map(Value::from).to_vec(), None)
        }
        (Shape::One, Kind::Switch) => (vec![true.into(), false.into()], None),
        (Shape::One, Kind::UpTo(most)) => (Vec::new(), Some(most)),
        (Shape::One, Kind::OneOf(these)) => (these.iter().map(|one| one.value()).collect(), None),
        (Shape::One, Kind::Theme | Kind::Sound) => (Vec::new(), None),
    };
    Setting {
        key: row.key.to_owned(),
        group: match row.group {
            rules::Group::Decides => Group::Decides,
            rules::Group::Tells => Group::Tells,
            rules::Group::Looks => Group::Looks,
        },
        default: value.clone(),
        value,
        source: Source::Default,
        choices,
        up_to,
        refused: None,
        problem: None,
        lines: Vec::new(),
    }
}
