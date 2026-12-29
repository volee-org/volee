//! What the interface does of a setting that changed, whoever changed it: the
//! window, a command, a file, or another interface.

use serde_json::Value;
use volee_config::settings::NONE;
use volee_proto::settings::{Setting, Source, find};
use volee_sound::Kind;

use crate::app::{App, Overlay};
use crate::birds::Plumage;
use crate::idle::After;

impl App {
    /// Follows the settings of a new snapshot. Only what changed since the last
    /// one counts: a theme just picked here is not in the snapshot on its way.
    /// The files said the first ones already, but for what moves.
    pub(crate) fn follow_settings(&mut self, now: &[Setting]) {
        let known = !self.snapshot.settings.is_empty();
        if !known && let Some(animations) = find(now, "animations") {
            self.act.settings.animations = animations.on();
        }
        let changed: Vec<Setting> = (now.iter())
            .filter(|new| {
                let old = find(&self.snapshot.settings, &new.key);
                known && old.is_none_or(|old| (&old.value, old.source) != (&new.value, new.source))
            })
            .cloned()
            .collect();
        for setting in &changed {
            self.follow_one(setting);
        }
    }

    fn follow_one(&mut self, setting: &Setting) {
        let config = setting.source == Source::ConfigLua;
        let chosen = setting.source == Source::Chosen;
        let value = &setting.value;
        match setting.key.as_str() {
            "animations" => self.act.settings.animations = setting.on(),
            "theme" => {
                let Some(theme) = value.as_str() else { return };
                self.look.config = config.then(|| theme.to_owned());
                // The picker shows the one looked at until it closes.
                if let Some(Overlay::Themes(picker)) = &mut self.overlay {
                    theme.clone_into(&mut picker.theme);
                } else {
                    theme.clone_into(&mut self.look.theme);
                }
            }
            "birds_after" => {
                let after = After::read(value);
                self.saver.waits.config = after.filter(|_| config);
                self.saver.waits.chosen = after.filter(|_| chosen);
            }
            "birds.feathers" => {
                let plumage = value.as_str().and_then(Plumage::called);
                self.aviary.wear(plumage.unwrap_or_default());
            }
            "sound.enabled" => {
                let on = value.as_bool();
                self.sound.config.enabled = on.filter(|_| config);
                self.sound.chosen.enabled = on.filter(|_| chosen);
            }
            "sound.volume" => {
                let volume = value.as_u64().and_then(|volume| u8::try_from(volume).ok());
                self.sound.config.volume = volume.filter(|_| config);
                self.sound.chosen.volume = volume.filter(|_| chosen);
            }
            key => {
                let kind = (Kind::ALL.into_iter())
                    .find(|kind| key.strip_prefix("sound.") == Some(kind.word()));
                if let Some(kind) = kind {
                    follow_sound(
                        crate::chime::kind_mut(&mut self.sound.config, kind),
                        value,
                        config,
                    );
                    follow_sound(
                        crate::chime::kind_mut(&mut self.sound.chosen, kind),
                        value,
                        chosen,
                    );
                }
            }
        }
    }
}

/// `value` in one of the two places a sound is chosen: here or not.
fn follow_sound(sound: &mut volee_config::SoundKind, value: &Value, here: bool) {
    let name = value.as_str().filter(|name| *name != NONE);
    sound.enabled = here.then_some(name.is_some());
    // A sound switched off keeps its name.
    if !here || name.is_some() {
        sound.name = name.filter(|_| here).map(str::to_owned);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_proto::settings::Group;

    use super::*;
    use crate::fixture::{NOW, snapshot};

    fn setting(key: &str, value: Value, source: Source) -> Setting {
        Setting {
            key: key.to_owned(),
            group: Group::Looks,
            default: value.clone(),
            value,
            source,
            choices: Vec::new(),
            up_to: None,
            refused: None,
            config: None,
            problem: None,
            lines: Vec::new(),
            read_from: None,
        }
    }

    fn take(app: &mut App, settings: Vec<Setting>) {
        let mut next = snapshot();
        next.settings = settings;
        app.take(next);
    }

    #[test]
    fn a_setting_changed_elsewhere_is_followed_and_one_that_did_not_is_left() {
        let mut app = App::new("volee");
        app.now = NOW;
        app.look.theme = "nord".to_owned();
        let said = |theme: &str, moves: bool, source| {
            vec![
                setting("theme", json!(theme), source),
                setting("animations", json!(moves), Source::Default),
                setting("birds_after", json!(10), Source::Chosen),
            ]
        };
        // The first one says what this interface already read.
        take(&mut app, said("nord", false, Source::Chosen));
        assert!(!app.act.settings.animations);
        // A theme picked here: the next snapshot may still say the old one.
        app.look.theme = "dracula".to_owned();
        take(&mut app, said("nord", true, Source::Chosen));
        assert_eq!(app.look.theme, "dracula");
        assert!(app.act.settings.animations);
        take(&mut app, said("gruvbox-dark", true, Source::Chosen));
        assert_eq!(app.look.theme, "gruvbox-dark");
        assert_eq!(app.look.config, None);
        take(&mut app, said("nord", true, Source::ConfigLua));
        assert_eq!(app.look.config.as_deref(), Some("nord"));
        // Said again by nobody: back to what the daemon says it is.
        take(&mut app, said("auto", true, Source::Default));
        assert_eq!((app.look.theme.as_str(), &app.look.config), ("auto", &None));
    }

    #[test]
    fn the_plumage_is_the_one_of_the_birds_and_keeps_their_pixels() {
        use volee_config::settings::{Kind as Accepts, find as spec};
        // The list of the settings and the birds know the same ones.
        let known = spec("birds.feathers").expect("a setting");
        let Accepts::OneOf(names) = known.kind else {
            panic!("{:?}", known.kind);
        };
        let names: Vec<Value> = names.iter().map(|name| name.value()).collect();
        let drawn: Vec<Value> = Plumage::ALL.iter().map(|p| json!(p.name())).collect();
        assert_eq!(names, drawn);
        assert_eq!(known.default.value(), json!(Plumage::default().name()));

        let mut app = App::new("volee");
        app.now = NOW;
        let pixels = app.aviary.taste.pixels.next();
        app.aviary.taste.pixels = pixels;
        let say = |feathers: &str, source| vec![setting("birds.feathers", json!(feathers), source)];
        take(&mut app, say("swallow", Source::Default));
        take(&mut app, say("pompon", Source::Chosen));
        assert_eq!(app.aviary.taste.plumage, Plumage::Pompon);
        assert_eq!(app.aviary.taste.pixels, pixels);
        // What the daemon writes there is read by the birds, and back.
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("tui.json");
        crate::theme::settings::save_birds(&file, app.aviary.taste).expect("written");
        let one = json!("nightingale");
        volee_config::chosen::choose(&file, &[(known, Some(&one))], |_| false).expect("written");
        let taste = crate::theme::settings::load_birds(&file);
        assert_eq!(taste.plumage, Plumage::Nightingale);
        assert_eq!(taste.pixels, pixels);
    }

    #[test]
    fn the_birds_and_the_sounds_follow_too() {
        let mut app = App::new("volee");
        app.now = NOW;
        let say = |minutes: Value, sound: &str, volume: u8, source| {
            vec![
                setting("birds_after", minutes, source),
                setting("sound.question", json!(sound), source),
                setting("sound.volume", json!(volume), source),
            ]
        };
        take(&mut app, say(json!(5), "Glass", 70, Source::Default));
        take(&mut app, say(json!("never"), "Ping", 40, Source::Chosen));
        assert_eq!(app.saver.waits.chosen, Some(After::Never));
        assert_eq!(app.sound.chosen.volume, Some(40));
        assert_eq!(app.sound.chosen.question.name.as_deref(), Some("Ping"));
        take(&mut app, say(json!(1), "none", 40, Source::Chosen));
        assert_eq!(app.sound.chosen.question.enabled, Some(false));
        assert_eq!(app.sound.chosen.question.name.as_deref(), Some("Ping"));
        take(&mut app, say(json!(1), "Hero", 40, Source::ConfigLua));
        assert_eq!(app.sound.config.question.name.as_deref(), Some("Hero"));
        assert_eq!(app.sound.chosen.question.name, None);
        assert_eq!(app.saver.waits.config, Some(After::Minutes(1)));
    }
}
