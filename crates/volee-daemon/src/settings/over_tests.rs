//! What is chosen in volee over a line of `config.lua` (ADR 0066), with the files
//! and the database of a daemon.

use serde_json::json;
use volee_config::settings::{CLOSED, NONE, UNSEEN, WAIT, WAKE};
use volee_proto::settings::Source;

use super::tests::{Bench, row};
use super::{ANSWERS, By};

const YES: &str = "return { lead = { answers = true } }";
const NO: &str = "return { lead = { answers = false } }";

#[test]
fn a_line_is_changed_in_volee_and_r_goes_back_to_it() {
    let bench = Bench::new();
    let lua = "return {\n  reports = { wake = false },\n}\n";
    bench.write("config.lua", lua);
    let live = bench.live();
    assert!(live.set("reports", Some(&json!(WAKE)), By::Interface).ok);
    for live in [&live, &bench.live()] {
        let reports = row(live, "reports");
        assert_eq!(reports.value, json!(WAKE));
        assert_eq!(reports.source, Source::Chosen);
        assert_eq!(reports.config, Some(json!(WAIT)), "both are said");
        assert_eq!(reports.lines[0].number, 2);
        assert!(live.read_now().reports().wake);
    }
    let back = live.set("reports", None, By::Interface);
    assert!(
        back.ok && back.message.contains("wait (it was wake)"),
        "{back:?}"
    );
    let reports = row(&live, "reports");
    assert_eq!((reports.source, reports.config), (Source::ConfigLua, None));
    assert_eq!(bench.text("config.lua"), lua, "never written");
    assert_eq!(bench.text("settings.json"), "{}\n");
}

/// The files and the database as 0.30.0 left them: a choice made, then a line written
/// in `config.lua`, which won.
#[test]
fn an_update_brings_back_no_choice_that_had_no_effect() {
    let bench = Bench::new();
    let live = bench.live();
    let choose = |key: &str, value| live.set(key, Some(&value), By::Interface).ok;
    assert!(choose(ANSWERS, json!(true)));
    assert!(choose("review.auto", json!(false)));
    assert!(choose("sound.volume", json!(90)));
    assert!(choose("birds_after", json!(10)));
    assert!(!bench.text("settings.json").contains("over_config_lua"));
    bench.write(
        "config.lua",
        "return { lead = { answers = false }, review = { auto = true }, \
         sound = { volume = 20 }, birds_after = 1 }",
    );
    for live in [&live, &bench.live()] {
        assert!(!live.on(ANSWERS) && live.on("review.auto"));
        assert_eq!(row(live, "sound.volume").value, json!(20));
        assert_eq!(row(live, "birds_after").value, json!(1));
        for key in [ANSWERS, "review.auto", "sound.volume", "birds_after"] {
            assert_eq!(row(live, key).source, Source::ConfigLua, "{key}");
        }
    }
    // Chosen again, the same value wins.
    assert!(choose(ANSWERS, json!(true)) && live.on(ANSWERS));
    assert!(choose("sound.volume", json!(90)));
    assert_eq!(row(&live, "sound.volume").value, json!(90));
    let loud = volee_sound::Settings::load(&live.config_file, &live.home);
    assert_eq!(loud.volume, 90, "and it is the one heard");
}

#[test]
fn a_mark_written_by_something_else_gives_no_right() {
    let bench = Bench::new();
    bench.write("config.lua", NO);
    let live = bench.live();
    bench.write(
        "settings.json",
        r#"{"lead": {"answers": true}, "over_config_lua": {"lead.answers": true}}"#,
    );
    for live in [&live, &bench.live()] {
        assert!(!live.on(ANSWERS));
        let why = row(live, ANSWERS).problem.unwrap();
        assert!(why.contains("not chosen in volee"), "{why}");
    }
}

#[test]
fn a_no_written_in_config_lua_after_the_yes_holds() {
    let bench = Bench::new();
    bench.write("config.lua", NO);
    let live = bench.live();
    assert!(live.set(ANSWERS, Some(&json!(true)), By::Interface).ok);
    assert!(live.on(ANSWERS) && bench.live().on(ANSWERS));
    // Another comment is not another line.
    bench.write("config.lua", &format!("{NO} -- mine"));
    assert!(live.on(ANSWERS));
    bench.write("config.lua", "return {}");
    assert!(live.on(ANSWERS));
    bench.write("config.lua", NO);
    assert!(!live.on(ANSWERS), "written after the yes");
    assert!(!bench.live().on(ANSWERS));
}

#[test]
fn a_yes_of_config_lua_taken_away_in_volee_does_not_come_back_by_the_file() {
    let bench = Bench::new();
    bench.write("config.lua", YES);
    let live = bench.live();
    assert!(live.on(ANSWERS));
    assert!(live.set(ANSWERS, Some(&json!(false)), By::Interface).ok);
    assert!(!live.on(ANSWERS));
    for text in ["{}", r#"{"lead": {"answers": true}}"#, "{"] {
        bench.write("settings.json", text);
        assert!(!live.on(ANSWERS) && !bench.live().on(ANSWERS), "{text}");
        assert!(row(&live, ANSWERS).problem.is_some(), "{text}");
    }
    // Chosen again, by the person.
    bench.write("settings.json", "{}");
    assert!(live.set(ANSWERS, None, By::Interface).ok);
    assert!(live.on(ANSWERS) && bench.live().on(ANSWERS));
    assert_eq!(row(&live, ANSWERS).source, Source::ConfigLua);
}

#[test]
fn a_file_that_cannot_be_read_gives_no_right_whatever_the_other_says() {
    let bench = Bench::new();
    bench.write("config.lua", YES);
    bench.write("settings.json", "{");
    let live = bench.live();
    assert!(!live.on(ANSWERS));
    assert!(row(&live, ANSWERS).problem.is_some());
    // And a yes given while config.lua does not load is not one over its "no".
    let bench = Bench::new();
    bench.write("config.lua", "return {");
    let live = bench.live();
    live.set(ANSWERS, Some(&json!(true)), By::Interface);
    assert!(!live.on(ANSWERS));
    bench.write("config.lua", NO);
    assert!(!live.on(ANSWERS));
}

#[test]
fn a_line_of_two_keys_keeps_the_one_that_was_not_changed() {
    let bench = Bench::new();
    bench.write(
        "config.lua",
        "return { sound = { notify_unfocused = false, permission = { enabled = true, \
         name = 'Ping' }, quiet_hours = '22:00-07:00' } }",
    );
    let live = bench.live();
    let choose = |key: &str, value| live.set(key, Some(&value), By::Interface).ok;
    assert_eq!(row(&live, "notifications").value, json!(CLOSED));
    assert!(choose("notifications", json!(UNSEEN)));
    let shown = row(&live, "notifications");
    assert_eq!(
        (shown.value, shown.config),
        (json!(UNSEEN), Some(json!(CLOSED)))
    );
    // Off: the name stays the one of config.lua.
    assert!(choose("sound.permission", json!(NONE)));
    let shown = row(&live, "sound.permission");
    assert_eq!(
        (shown.value, shown.config),
        (json!(NONE), Some(json!("Ping")))
    );
    // No hours at all, over hours written there.
    assert!(choose("sound.quiet_hours", json!(NONE)));
    assert_eq!(row(&live, "sound.quiet_hours").value, json!(NONE));
    let loud = volee_sound::Settings::load(&live.config_file, &live.home);
    assert!(loud.quiet_hours.is_none());
    assert!(!loud.kind(volee_sound::Kind::Permission).enabled);
    // The program stays the one of the person's file.
    assert!(!choose("sound.player", json!("/tmp/x")));
}
