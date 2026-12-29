//! What is chosen in volee over a line of `config.lua` (ADR 0066): the order, and
//! how such a choice is told from an older one, which had no effect.

use std::fs;

use serde_json::{Value, json};

use crate::chosen::{Chosen, Kept, choose, read};
use crate::settings::{Config, Memory, NONE, Said, Settled, Source, all, find, settle};

fn of(key: &str, config: Config<'_>, said: Said<'_>, memory: Memory<'_>) -> Settled {
    settle(find(key).expect("a setting"), config, said, memory)
}

#[test]
fn what_is_chosen_over_a_line_wins_and_both_are_said() {
    let (on, off) = (json!(true), json!(false));
    for (line, choice) in [(&on, &off), (&off, &on)] {
        for config in [Config::Says(line), Config::Unread(Some(line))] {
            let settled = of("review.auto", config, Said::Over(choice), Memory::None);
            assert_eq!((&settled.value, settled.source), (choice, Source::Chosen));
            assert_eq!(settled.config.as_ref(), Some(line));
            assert_eq!(settled.problem, None);
        }
    }
    // The line is gone: the choice holds as any other.
    let alone = of(
        "review.auto",
        Config::Silent,
        Said::Over(&off),
        Memory::None,
    );
    assert_eq!((alone.source, alone.config), (Source::Chosen, None));
    // Nobody knows what the file says: what was chosen over it still holds.
    let unknown = of(
        "review.auto",
        Config::Unknown,
        Said::Over(&on),
        Memory::None,
    );
    assert!(unknown.on() && unknown.problem.is_none());
}

/// The trap of the update: up to 0.30.0 such a choice had no effect.
#[test]
fn a_choice_that_was_not_made_over_the_line_does_not_win() {
    for spec in all() {
        let line = spec.default.value();
        for memory in [Memory::None, Memory::Nothing, Memory::This(&json!(true))] {
            let settled = settle(spec, Config::Says(&line), Said::This(&json!(true)), memory);
            assert_eq!(
                (settled.value, settled.source),
                (line.clone(), Source::ConfigLua),
                "{}",
                spec.key
            );
        }
    }
}

#[test]
fn the_right_of_the_lead_is_given_over_a_no_only_when_the_daemon_remembers_it() {
    let (on, off) = (json!(true), json!(false));
    let by = |config, said, memory| of("lead.answers", config, said, memory);
    let no = Config::Says(&off);
    assert!(by(no, Said::Over(&on), Memory::Over(&on)).on());
    for (memory, why) in [
        (Memory::None, "does not count"),
        (Memory::Nothing, "does not count"),
        (Memory::This(&on), "does not count"),
        (Memory::Over(&off), "you chose off in volee"),
    ] {
        let written = by(no, Said::Over(&on), memory);
        assert!(!written.on(), "{memory:?}");
        assert!(written.problem.expect("said").contains(why), "{memory:?}");
    }
    // Its mark, or the file, was taken away.
    for said in [Said::This(&on), Said::Nothing] {
        assert!(!by(no, said, Memory::Over(&on)).on());
    }
}

#[test]
fn a_no_over_the_yes_of_config_lua_holds_from_either_side() {
    let (on, off) = (json!(true), json!(false));
    let yes = Config::Says(&on);
    let by = |said, memory| of("lead.answers", yes, said, memory);
    assert!(!by(Said::Over(&off), Memory::None).on());
    for said in [Said::Nothing, Said::This(&on), Said::Over(&on)] {
        let kept = by(said, Memory::Over(&off));
        assert!(!kept.on() && kept.source == Source::Chosen, "{said:?}");
        assert!(kept.problem.expect("said").contains("no longer says it"));
    }
    // An older one, without its mark, had no effect: the line holds.
    assert!(by(Said::This(&off), Memory::This(&off)).on());
}

#[test]
fn what_cannot_be_read_gives_nothing_away() {
    let (on, off) = (json!(true), json!(false));
    let yes = Config::Says(&on);
    for memory in [
        Memory::None,
        Memory::Nothing,
        Memory::This(&on),
        Memory::Over(&on),
    ] {
        assert!(!of("lead.answers", yes, Said::Unreadable, memory).on());
        for config in [Config::Unknown, Config::Unread(Some(&on))] {
            assert!(!of("lead.answers", config, Said::Over(&on), memory).on());
        }
    }
    // The reviews: what is remembered, and nothing spent on a file never read.
    let review = |memory| of("review.auto", yes, Said::Unreadable, memory);
    assert!(!review(Memory::Over(&off)).on());
    assert!(!review(Memory::None).on() && review(Memory::None).problem.is_some());
    assert!(review(Memory::Nothing).on());
    // Nobody is silenced.
    assert!(of("reports.enabled", yes, Said::Unreadable, Memory::None).on());
}

/// A folder with what `text` says in the file of `key`.
fn said(key: &str, text: &str) -> Value {
    let dir = tempfile::tempdir().expect("a directory");
    let config = dir.path().join("config.lua");
    let spec = find(key).expect("a setting");
    fs::write(spec.kept.beside(&config), text).expect("written");
    match Chosen::read(&config).said(spec) {
        Said::Over(value) => json!({ "over": value }),
        Said::This(value) => json!({ "this": value }),
        Said::Nothing => Value::Null,
        Said::Unreadable => json!("unreadable"),
    }
}

#[test]
fn the_mark_counts_only_while_it_says_the_same_as_the_value() {
    let mark = r#""over_config_lua": {"review.auto": false}"#;
    let review = |rest: &str| said("review.auto", &format!("{{{mark}{rest}}}"));
    assert_eq!(
        review(r#", "review": {"auto": false}"#),
        json!({ "over": false })
    );
    // Changed by an older volee or by hand, and taken away.
    assert_eq!(
        review(r#", "review": {"auto": true}"#),
        json!({ "this": true })
    );
    assert_eq!(review(""), Value::Null);
    // As a volee before wrote it, and a mark that is no table.
    for text in [
        r#"{"review": {"auto": false}}"#,
        r#"{"review": {"auto": false}, "over_config_lua": true}"#,
    ] {
        assert_eq!(said("review.auto", text), json!({ "this": false }));
    }
}

#[test]
fn a_choice_is_marked_when_config_lua_holds_it_and_the_rest_of_the_file_stays() {
    let dir = tempfile::tempdir().expect("a directory");
    let config = dir.path().join("config.lua");
    let file = Kept::Settings.beside(&config);
    fs::write(&file, r#"{"mine": 1}"#).expect("written");
    let auto = find("review.auto").expect("a setting");
    let off = json!(false);
    choose(&file, &[(auto, Some(&off))], |_| true).expect("written");
    assert_eq!(
        Value::Object(read(&file).expect("read")),
        json!({
            "mine": 1,
            "review": { "auto": false },
            "over_config_lua": { "review.auto": false },
        }),
        "the value stays where an older volee reads it"
    );
    // Chosen again with no line there, then taken away.
    choose(&file, &[(auto, Some(&off))], |_| false).expect("written");
    assert_eq!(Chosen::read(&config).said(auto), Said::This(&off));
    choose(&file, &[(auto, Some(&off))], |_| true).expect("written");
    choose(&file, &[(auto, None)], |_| true).expect("written");
    assert_eq!(
        Value::Object(read(&file).expect("read")),
        json!({ "mine": 1 })
    );
}

/// The file of an older volee expects hours: `none` is in the mark alone.
#[test]
fn no_quiet_hours_are_chosen_over_those_of_config_lua() {
    let dir = tempfile::tempdir().expect("a directory");
    let config = dir.path().join("config.lua");
    let hours = find("sound.quiet_hours").expect("a setting");
    let none = json!(NONE);
    choose(
        &Kept::Sound.beside(&config),
        &[(hours, Some(&none))],
        |_| true,
    )
    .expect("written");
    let text = fs::read_to_string(Kept::Sound.beside(&config)).expect("read");
    assert!(!text.contains("\"quiet_hours\""), "{text}");
    assert_eq!(Chosen::read(&config).said(hours), Said::Over(&none));
}
