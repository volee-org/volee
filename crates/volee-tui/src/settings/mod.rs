//! The settings of volee in the interface (ADR 0066): the window `,` opens,
//! what it asks the daemon to change, and what changes on screen when a setting
//! does, whoever changed it.
//!
//! The window shows the rows of the snapshot, in their order. It writes no file:
//! the daemon does, and says no when it must.

pub(crate) mod agent;
mod draw;
mod follow;
mod own;
pub(crate) mod practice;
#[cfg(test)]
mod tests;
mod window;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use volee_config::settings::{self as rules, NONE, ROWS, Row, Shape};
use volee_proto::act::Acted;
use volee_proto::blocking;
use volee_proto::settings::{Group, SetParams, Setting, SettingsSet, Source, find};

pub(crate) use draw::{draw, paragraph};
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
    /// it; `None` takes the choice away: `config.lua` holds again, or the default.
    pub(crate) fn change_setting(&mut self, key: &str, value: Option<Value>) -> Option<Effect> {
        let before = find(&self.snapshot.settings, key)?.clone();
        let below = before.config.clone();
        let (source, config) = match (&value, &below) {
            (Some(_), _) => (Source::Chosen, line_under(&before)),
            (None, Some(_)) => (Source::ConfigLua, None),
            (None, None) => (Source::Default, None),
        };
        let params = SetParams {
            key: key.to_owned(),
            value: value.clone(),
        };
        self.show_setting(Setting {
            value: (value.or(below)).unwrap_or_else(|| before.default.clone()),
            source,
            config,
            problem: None,
            read_from: None,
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

    /// The setting `key` was kept without the daemon: what it still says of a change
    /// asked before does not bring back what was there before that one.
    pub(crate) fn setting_kept(&mut self, key: &str, value: Value) {
        let Some(row) = find(&self.snapshot.settings, key).cloned() else {
            return;
        };
        let kept = Setting {
            value,
            source: Source::Chosen,
            config: line_under(&row),
            problem: None,
            read_from: None,
            ..row
        };
        self.changing.next.retain(|next| next.params.key != key);
        if let Some(sent) = self.changing.sent.as_mut().filter(|a| a.params.key == key) {
            sent.before = kept.clone();
        }
        self.show_setting(kept);
    }

    /// The changes that wait for the answer to the one sent.
    pub(crate) fn settings_to_ask(&self) -> impl Iterator<Item = &str> {
        self.changing
            .next
            .iter()
            .map(|next| next.params.key.as_str())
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

/// What `config.lua` says under a choice made on `setting`.
fn line_under(setting: &Setting) -> Option<Value> {
    if setting.source == Source::ConfigLua {
        Some(setting.value.clone())
    } else {
        setting.config.clone()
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
    let (mut choices, up_to) = row.offered();
    if row.shape == Shape::Sound {
        choices.extend([SOUND, "Hero", "Ping", NONE].map(Value::from));
    }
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
        config: None,
        problem: None,
        lines: Vec::new(),
        read_from: None,
    }
}
