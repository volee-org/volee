//! The state of the window and its keys.

use ratatui::crossterm::event::KeyCode;
use serde_json::Value;
use volee_config::settings::{NONE, shown};
use volee_proto::language::KEY as LANGUAGE;
use volee_proto::settings::{Setting, Source, find};
use volee_sound::{Kind, Settings};

use crate::app::{App, Effect, Overlay};
use crate::language::{Field, Typed};

/// When a finished work is explained without being asked.
pub(super) const EXPLAIN: &str = volee_config::settings::EXPLAIN;

/// The one setting whose change is asked twice.
pub(super) const ANSWERS: &str = "lead.answers";

/// How much a key moves a number.
const STEP: u64 = 5;

/// The line the arrows are on, and what was said last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub(super) at: usize,
    /// Whether it asks to let the lead answer.
    pub(super) asks: bool,
    /// What became of the last change, and whether it was kept.
    pub(super) said: Option<(bool, String)>,
    /// The person's own instructions per role, read when the window opens:
    /// the row after the last setting.
    pub(super) own: Box<super::own::Files>,
    /// The language of the AI, while it is typed on its line.
    pub(super) typing: Option<Box<Field>>,
}

/// What a person reads of a setting.
pub(super) struct Words {
    pub(super) name: &'static str,
    /// What it does.
    pub(super) about: &'static str,
    /// What it never does.
    pub(super) limits: &'static [&'static str],
}

/// The words of `key`; none for a setting this interface is too old to know.
#[rustfmt::skip]
pub(super) fn words(key: &str) -> Option<Words> {
    let (name, about) = match key {
        ANSWERS => return Some(Words {
            name: "the lead answers for me",
            about: "When an agent asks you a question, the lead above it may answer. Its yes \
                    counts as yours, even to publish or to install.",
            limits: &[
                "It can never accept the permission of a tool, change this setting, or answer \
                 for the agent of another lead.",
                "No agent that volee knows can turn it on. Written by a program, it counts in \
                 config.lua only, and the Journal says so.",
            ],
        }),
        "review.auto" => ("automatic review", "Finished work is read by a small model as soon as it is there. It is an opinion: it stops nothing. When off, you ask for it with r."),
        EXPLAIN => return Some(Words {
            name: "explanation of a change",
            about: "What a finished work changes, explained by a small model before you read the \
                    diff. It is an opinion: it stops nothing. It uses your quota, and what one \
                    costs is said before it is asked.",
            limits: &[
                "only on a key: nothing is spent until you press a on a work. The default.",
                "when several parts: written ahead of time for a work that touches several \
                 parts of the project, on a key for the others.",
                "always: written ahead of time for every finished work. One was measured at \
                 about half a minute and 40,000 to 300,000 tokens of the small model, a cent or \
                 two as an equivalent.",
            ],
        }),
        LANGUAGE => ("language of the AI", crate::language::ABOUT),
        "reports" => ("reports", "When an agent finishes, fails or asks, the one above it hears of it. \"wake\": at once, even when it rests. \"wait\": at its next turn."),
        "sound.enabled" => ("sounds", "The daemon plays them, even when this window is closed."),
        "sound.volume" => ("volume", "From 0 to 100."),
        "sound.question" => ("a question", "The sound of a question that waits for you."),
        "sound.permission" => ("a permission", "The sound of a tool that waits for your yes."),
        "sound.opinion" => ("an opinion", "The sound of an agent that would like to know what you think, and goes on. It is heard once, with no reminder."),
        "sound.finished" => (
            "work to review",
            "The sound of finished work, which is in To review.",
        ),
        "sound.remind_after" => ("remind me after", "What still waits for you is heard once more after this time, and only once. Other times: volee config set sound.remind_after 45"),
        "sound.quiet_hours" => ("quiet hours", "Neither sound nor notification in these hours. What waits stays on screen, and calls you once at their end. Other hours: volee config set sound.quiet_hours 21:30-07:45"),
        "notifications" => ("system notification", "A notification of your system for what waits for you. \"when unseen\": no volee is in front of you, open or not. \"when closed\": none is open."),
        "theme" => ("theme", "It changes as you move, in every volee that is open."),
        "animations" => ("animations", "What moves in the Tree and around the birds."),
        "birds_after" => ("birds at rest", "The tree and its birds come by themselves once you no longer touch volee."),
        "birds.feathers" => ("plumage", "How the birds are drawn, the same everywhere."),
        _ => return None,
    };
    Some(Words { name, about, limits: &[] })
}

/// The value as the person reads it.
pub(super) fn said(key: &str, value: &Value) -> String {
    match (key, value) {
        ("sound.volume", Value::Number(volume)) => format!("{volume}%"),
        ("birds_after", Value::Number(minutes)) => format!("after {minutes} min"),
        ("sound.remind_after", Value::Number(minutes)) => match minutes.as_u64() {
            Some(0) => "never".to_owned(),
            Some(60) => "1 h".to_owned(),
            _ => format!("{minutes} min"),
        },
        ("notifications", Value::String(when)) if when != NONE => format!("when {when}"),
        (EXPLAIN, Value::String(when)) => match when.as_str() {
            "on_a_key" => "only on a key".to_owned(),
            "several_parts" => "when several parts".to_owned(),
            _ => when.clone(),
        },
        (LANGUAGE, Value::String(name)) if name.is_empty() => "a guess".to_owned(),
        _ => shown(value),
    }
}

/// Whether `key` is one of those that `sounds` switches off together.
pub(super) fn under_sounds(key: &str) -> bool {
    key.starts_with("sound.") && !matches!(key, "sound.enabled" | "sound.quiet_hours")
}

/// Whether `key` is listed under `sounds`: the reminder comes further down.
pub(super) fn beneath_sounds(key: &str) -> bool {
    under_sounds(key) && key != "sound.remind_after"
}

/// Whether `p` plays the sound of `key`.
pub(super) fn is_heard(key: &str) -> bool {
    key.starts_with("sound.") && key != "sound.quiet_hours"
}

impl App {
    /// `,`: opens the window, on its first line.
    pub(crate) fn open_settings(&mut self) {
        self.open_settings_saying(None);
    }

    /// The same, with a line said in it.
    pub(super) fn open_settings_saying(&mut self, said: Option<String>) {
        if self.snapshot.settings.is_empty() {
            self.say("the settings come from the daemon, which has not said them".to_owned());
            return;
        }
        self.overlay = Some(Overlay::Settings(Window {
            own: Box::new(super::own::read(self.changing.folder.as_deref())),
            said: said.map(|said| (false, said)),
            ..Window::default()
        }));
    }

    /// The keys of the row of the person's own instructions.
    fn own_key(&mut self, mut window: Window, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Left | KeyCode::Char('h') => window.own.step(false),
            KeyCode::Right | KeyCode::Char('l' | ' ') => window.own.step(true),
            KeyCode::Char('e') => {
                let Some(file) = window.own.shown().cloned() else {
                    let said = format!(
                        "volee creates no file: write {} yourself",
                        window.own.would_go()
                    );
                    window.said = Some((false, said));
                    self.overlay = Some(Overlay::Settings(window));
                    return None;
                };
                let name = file.path.file_name()?.to_string_lossy().into_owned();
                let folder = file.path.parent()?.to_path_buf();
                self.overlay = None;
                return self.edit(None, Some(folder), Some(name), 1);
            }
            _ => {}
        }
        self.overlay = Some(Overlay::Settings(window));
        None
    }

    /// Says why a change was not kept, in the window when it is still open.
    pub(super) fn setting_refused(&mut self, why: &str) {
        if let Some(Overlay::Settings(window)) = &mut self.overlay {
            window.said = Some((false, why.to_owned()));
        } else {
            self.note = Some(format!("setting not kept: {why}"));
        }
    }

    pub(crate) fn settings_key(&mut self, mut window: Window, code: KeyCode) -> Option<Effect> {
        // The row of the person's instructions comes after the last setting.
        let settings = self.snapshot.settings.len();
        let count = settings + usize::from(window.own.listed());
        window.at = window.at.min(count.saturating_sub(1));
        if settings == 0 {
            self.overlay = None;
            return None;
        }
        let on_own = window.at == settings;
        let at = window.at.min(settings - 1);
        let setting = self.snapshot.settings[at].clone();
        window.said = None;
        if let Some(field) = window.typing.take() {
            // The list may be another one since: what is typed is a language.
            if setting.key == LANGUAGE {
                return self.language_key(window, &setting, field, code);
            }
            self.overlay = Some(Overlay::Settings(window));
            return None;
        }
        if window.asks {
            window.asks = false;
            // The list may be another one since: a yes is for what was asked.
            let yes = code == KeyCode::Char('y') && setting.key == ANSWERS;
            return if yes {
                // Over a "no" chosen here, it is what config.lua says again.
                let back = setting.config == Some(Value::Bool(true));
                self.set(window, &setting, (!back).then(|| true.into()))
            } else {
                self.overlay = Some(Overlay::Settings(window));
                None
            };
        }
        match code {
            KeyCode::Esc | KeyCode::Char(',' | 'q') => {
                self.overlay = None;
                return None;
            }
            KeyCode::Tab if self.snapshot.practice.known => {
                self.open_practice();
                return None;
            }
            // Where 0.32 had the settings of the agent.
            KeyCode::Tab => window.said = self.settings_moved().map(|said| (false, said)),
            KeyCode::Up | KeyCode::Char('k') => window.at = (window.at + count - 1) % count,
            KeyCode::Down | KeyCode::Char('j') => window.at = (window.at + 1) % count,
            _ if on_own => return self.own_key(window, code),
            KeyCode::Left | KeyCode::Char('h') => {
                return self.settings_step(window, &setting, false);
            }
            KeyCode::Right | KeyCode::Char('l' | ' ') => {
                return self.settings_step(window, &setting, true);
            }
            KeyCode::Enter if setting.key == LANGUAGE => {
                if let Some(why) = &setting.refused {
                    window.said = Some((false, why.clone()));
                } else {
                    window.typing = Some(Box::new(Field::of(self.snapshot.language.as_deref())));
                }
            }
            // What it goes back to may give the right: it is asked as well.
            KeyCode::Char('r')
                if setting.key == ANSWERS
                    && !setting.on()
                    && setting.config == Some(Value::Bool(true)) =>
            {
                window.asks = true;
            }
            KeyCode::Char('r') if setting.source == Source::Chosen => {
                return self.set(window, &setting, None);
            }
            KeyCode::Char('p') if is_heard(&setting.key) => {
                self.overlay = Some(Overlay::Settings(window));
                return Some(self.hear_setting(&setting.key));
            }
            KeyCode::Char('e') if in_config(&setting) => {
                let folder = self.changing.folder.clone()?;
                let line = setting.lines.first().map_or(1, |line| line.number);
                self.overlay = None;
                return self.edit(
                    None,
                    Some(folder),
                    Some("config.lua".to_owned()),
                    u32::try_from(line).unwrap_or(1),
                );
            }
            _ => {}
        }
        self.overlay = Some(Overlay::Settings(window));
        None
    }

    /// A key while the language is typed on its line: `↵` keeps it, `esc`
    /// leaves the line as it was.
    fn language_key(
        &mut self,
        mut window: Window,
        setting: &Setting,
        mut field: Box<Field>,
        code: KeyCode,
    ) -> Option<Effect> {
        match field.key(code) {
            Typed::Kept(name) => return self.set(window, setting, Some(name.into())),
            Typed::Refused(why) => {
                window.said = Some((false, why));
                window.typing = Some(field);
            }
            Typed::Stay => window.typing = Some(field),
            Typed::Left => {}
        }
        self.overlay = Some(Overlay::Settings(window));
        None
    }

    /// The next value of the line, or the one before.
    fn settings_step(
        &mut self,
        mut window: Window,
        setting: &Setting,
        forward: bool,
    ) -> Option<Effect> {
        if setting.refused.is_some() {
            window.said = setting.refused.clone().map(|why| (false, why));
            self.overlay = Some(Overlay::Settings(window));
            return None;
        }
        let Some(value) = self.beside(setting, forward) else {
            self.overlay = Some(Overlay::Settings(window));
            return None;
        };
        if setting.key == ANSWERS && value == true {
            window.asks = true;
            self.overlay = Some(Overlay::Settings(window));
            return None;
        }
        self.set(window, setting, Some(value))
    }

    fn set(
        &mut self,
        mut window: Window,
        setting: &Setting,
        value: Option<Value>,
    ) -> Option<Effect> {
        let below = setting.config.as_ref();
        let now = (value.as_ref().or(below)).unwrap_or(&setting.default);
        let name = words(&setting.key).map_or(setting.key.as_str(), |words| words.name);
        let how = match (&value, below) {
            (Some(_), _) if setting.key == LANGUAGE => ", your choice",
            (Some(_), _) => "",
            (None, Some(_)) => ", as config.lua says",
            (None, None) => ", the default",
        };
        let text = if setting.key == LANGUAGE && value.is_none() && below.is_none() {
            format!("✓ {name}: back to the guess")
        } else {
            format!("✓ {name}: {}{how}", said(&setting.key, now))
        };
        window.said = Some((true, text));
        self.overlay = Some(Overlay::Settings(window));
        self.change_setting(&setting.key, value)
    }

    /// The value after the one of `setting`, or before; nothing at the end of a
    /// number, or when there is no other.
    fn beside(&self, setting: &Setting, forward: bool) -> Option<Value> {
        if let Some(most) = setting.up_to {
            let now = setting.value.as_u64()?;
            let to = if forward {
                (now + STEP).min(u64::from(most))
            } else {
                now.saturating_sub(STEP)
            };
            return (to != now).then(|| to.into());
        }
        // Only the interface knows the themes of this machine.
        let themes: Vec<Value> = if setting.key == "theme" {
            let themes = self.look.themes();
            let had = themes.iter().filter(|theme| theme.unavailable.is_none());
            had.map(|theme| Value::from(theme.id.as_str())).collect()
        } else {
            Vec::new()
        };
        let choices = if themes.is_empty() {
            &setting.choices
        } else {
            &themes
        };
        let count = choices.len();
        let at = choices.iter().position(|one| *one == setting.value);
        let to = match (at, forward) {
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
            // One that is no longer there: from the first.
            (None, _) => 0,
        };
        choices
            .get(to)
            .filter(|one| **one != setting.value)
            .cloned()
    }

    /// The sound of a line, as the daemon would play it, even when it is off.
    fn hear_setting(&self, key: &str) -> Effect {
        let settings = Settings::merge(&self.sound.config, &self.sound.chosen);
        let kind = (key.strip_prefix("sound."))
            .and_then(Kind::parse)
            .unwrap_or(Kind::Question);
        // What is on screen, which the files may not say yet.
        let on_screen = find(&self.snapshot.settings, &format!("sound.{}", kind.word()))
            .and_then(|setting| setting.value.as_str())
            .filter(|name| *name != NONE);
        Effect::PlaySound {
            name: on_screen.unwrap_or(&settings.kind(kind).name).to_owned(),
            volume: settings.volume.max(1),
            player: settings.player,
        }
    }
}

/// Whether `config.lua` says something of it, chosen over or not.
pub(super) fn in_config(setting: &Setting) -> bool {
    setting.source == Source::ConfigLua || setting.config.is_some()
}
