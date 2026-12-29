//! The settings of volee, as an interface lists and changes them (ADR 0066).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::act::Acted;
use crate::methods::{Empty, Method};

/// What a setting is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Who decides.
    Decides,
    /// How the person is told.
    Tells,
    /// How it looks.
    Looks,
}

/// Where a value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The person wrote it in `config.lua`, and chose nothing over it in volee.
    ConfigLua,
    /// It was chosen in volee.
    Chosen,
    /// Nobody said.
    Default,
}

/// Where `config.lua` writes a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// Its number, from 1.
    pub number: usize,
    /// What it says.
    pub text: String,
}

/// A setting as it holds now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    /// Its name, which does not change: `lead.answers`, `reports`.
    pub key: String,
    /// Where it is listed.
    pub group: Group,
    /// Its value: a boolean, a number or a word.
    pub value: Value,
    /// What it is when nobody says.
    pub default: Value,
    /// Where the value comes from.
    pub source: Source,
    /// What it can be, in order. Empty when it is a number up to `up_to`, or
    /// when only the client knows (the themes of this machine).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Value>,
    /// The most it can be, for a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up_to: Option<u16>,
    /// Why who asks cannot change it here; `None` when they can. In a snapshot,
    /// it is said for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// What `config.lua` says, when what was chosen in volee wins over it: what it
    /// goes back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    /// Why what a file says does not count, when it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// The lines of `config.lua` that say it, when it does and they are
    /// written plainly.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    /// The file it is read from, when a volee before this one kept it elsewhere
    /// than where a choice is written now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_from: Option<String>,
}

impl Setting {
    /// Whether it is on, for a switch.
    pub fn on(&self) -> bool {
        self.value == Value::Bool(true)
    }
}

/// The setting `key` of `settings`.
pub fn find<'a>(settings: &'a [Setting], key: &str) -> Option<&'a Setting> {
    settings.iter().find(|setting| setting.key == key)
}

/// Every setting, in the order it is shown.
#[derive(Clone, Copy, Debug)]
pub struct SettingsList;

impl Method for SettingsList {
    const NAME: &'static str = "settings.list";
    type Params = Empty;
    type Output = Vec<Setting>;
}

/// Parameters of [`SettingsSet`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetParams {
    /// The setting.
    pub key: String,
    /// Its new value; `None` puts its default back.
    #[serde(default)]
    pub value: Option<Value>,
}

/// Changes a setting, for the person only. What was refused says why.
#[derive(Clone, Copy, Debug)]
pub struct SettingsSet;

impl Method for SettingsSet {
    const NAME: &'static str = "settings.set";
    type Params = SetParams;
    type Output = Acted;
}
