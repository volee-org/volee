//! The hooks of an agent against a home of its own: nothing outside the
//! temporary directory is read or written.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use volee_mux::Vars;

use super::*;

struct World {
    _dir: tempfile::TempDir,
    env: Env,
    wiring: Wiring,
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap().join("home");
        let bin = home.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("claude"), "").unwrap();
        let vars = Vars::from([
            ("HOME".to_owned(), home.display().to_string()),
            ("PATH".to_owned(), bin.display().to_string()),
        ]);
        Self {
            _dir: dir,
            env: Env { home, vars },
            wiring: Wiring {
                program: PathBuf::from("/opt/volee/bin/volee"),
                state_dir: None,
                legacy_port: Some(47835),
                permission_timeout: 600,
            },
        }
    }

    /// How many entries volee writes.
    fn wiring_len(&self) -> usize {
        claude::EVENTS.len()
    }

    fn account(&self) -> PathBuf {
        self.env.home.join(".claude/settings.json")
    }

    fn write(&self, value: &Value) {
        let file = self.account();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, serde_json::to_string_pretty(value).unwrap() + "\n").unwrap();
    }

    fn read(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.account()).unwrap()).unwrap()
    }

    fn setup(&self) -> Outcome {
        setup(
            &self.env,
            &Scope::Account,
            &self.wiring,
            Some(Agent::Claude),
            false,
        )
        .remove(0)
    }

    fn remove(&self) -> Outcome {
        remove(
            &self.env,
            &Scope::Account,
            &self.wiring,
            Some(Agent::Claude),
            false,
        )
        .remove(0)
    }

    fn status(&self) -> Report {
        status(
            &self.env,
            &Scope::Account,
            &self.wiring,
            Some(Agent::Claude),
        )
        .remove(0)
    }
}

/// The shape of a real account file: other tools' global hooks on every
/// event, a command on `SessionStart`, a status line and other settings.
fn shaped() -> Value {
    let mut hooks = serde_json::Map::new();
    for event in claude::EVENTS {
        hooks.insert(
            (*event).to_owned(),
            json!([{ "hooks": [{ "type": "command",
                "command": "tuios agent-hook claude-code --integration 3" }] }]),
        );
    }
    hooks
        .get_mut("SessionStart")
        .and_then(Value::as_array_mut)
        .unwrap()
        .push(
            json!({ "hooks": [{ "type": "command", "command": "rex __internal session-start" }] }),
        );
    json!({
        "model": "opus",
        "env": { "ZED": "1", "ALPHA": "2" },
        "permissions": { "defaultMode": "auto", "allow": ["Bash(ls:*)"] },
        "statusLine": { "type": "command", "command": "~/.claude/statusline.sh" },
        "hooks": hooks,
    })
}

#[test]
fn setup_adds_its_entries_and_touches_nothing_else() {
    let world = World::new();
    let before = shaped();
    world.write(&before);
    let outcome = world.setup();
    assert!(matches!(outcome.change, Change::Wrote(16)), "{outcome:?}");
    let after = world.read();
    for key in ["model", "env", "permissions", "statusLine"] {
        assert_eq!(after[key], before[key], "{key}");
    }
    // The key order of the file is the person's.
    let keys: Vec<_> = after.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["model", "env", "permissions", "statusLine", "hooks"]);
    for event in claude::EVENTS {
        let list = after["hooks"][*event].as_array().unwrap();
        // What was there stays first, in its order; volee's entry follows.
        let old = before["hooks"][*event].as_array().unwrap();
        assert_eq!(&list[..old.len()], &old[..], "{event}");
        assert!(
            list[old.len()]["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .starts_with("VOLEE_HOOK=1 /opt/volee/bin/volee hook "),
            "{event}"
        );
    }
    assert_eq!(after["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
    assert_eq!(world.status().hooks, Hooks::Current);
    assert_eq!(world.status().others, 17);
}

#[test]
fn a_second_setup_changes_nothing_down_to_the_byte() {
    let world = World::new();
    world.write(&shaped());
    world.setup();
    let first = fs::read(world.account()).unwrap();
    let again = world.setup();
    assert_eq!(again.change, Change::Nothing);
    assert_eq!(fs::read(world.account()).unwrap(), first);
}

#[test]
fn remove_takes_out_its_own_entries_only() {
    let world = World::new();
    let before = shaped();
    world.write(&before);
    world.setup();
    let outcome = world.remove();
    assert_eq!(outcome.change, Change::Removed(16));
    assert!(!outcome.now_empty);
    assert_eq!(world.read(), before);
    assert_eq!(world.remove().change, Change::Nothing);
}

#[test]
fn earlier_http_entries_of_this_home_are_replaced_and_removed() {
    let world = World::new();
    let mut settings = shaped();
    let earlier = json!({ "hooks": [{ "type": "http",
        "url": "http://127.0.0.1:47835/hooks/Stop",
        "headers": { "Authorization": "Bearer secret" } }] });
    settings["hooks"]["Stop"]
        .as_array_mut()
        .unwrap()
        .push(earlier.clone());
    world.write(&settings);
    assert_eq!(world.status().hooks, Hooks::Outdated);
    assert_eq!(world.status().earlier, 1);
    world.setup();
    let stop = world.read()["hooks"]["Stop"].clone();
    assert!(!serde_json::to_string(&stop).unwrap().contains("127.0.0.1"));
    assert_eq!(world.status().hooks, Hooks::Current);
    // And `remove` takes an earlier entry out too.
    world.write(&settings);
    assert_eq!(world.remove().change, Change::Removed(1));
}

/// The entry volee wrote before 0.19.2 for a question, as that version wrote it.
fn held_question_entry(world: &World) -> Value {
    json!({ "matcher": "AskUserQuestion", "hooks": [{
        "type": "command",
        "command": format!(
            "VOLEE_HOOK=1 {} hook decide AskUserQuestion",
            world.wiring.program.display()
        ),
        "timeout": 1215,
    }] })
}

#[test]
fn the_entry_that_held_a_question_before_0_19_2_is_outdated_and_goes() {
    let world = World::new();
    world.setup();
    assert_eq!(world.status().hooks, Hooks::Current);
    // A connection as 0.19.1 wrote it: one more `PreToolUse` entry.
    let mut old = world.read();
    old["hooks"]["PreToolUse"]
        .as_array_mut()
        .unwrap()
        .push(held_question_entry(&world));
    world.write(&old);
    let report = world.status();
    assert_eq!(report.hooks, Hooks::Outdated);
    assert_eq!(report.earlier, 1);
    assert_eq!(report.other_volee, 0);
    // Setup takes it out and leaves what is not volee's.
    let done = world.setup();
    assert_eq!(done.change, Change::Wrote(1));
    let text = serde_json::to_string(&world.read()).unwrap();
    assert!(!text.contains("decide AskUserQuestion"), "{text}");
    assert_eq!(world.status().hooks, Hooks::Current);
    // And `remove` takes it out of a connection that was never updated.
    world.write(&old);
    assert_eq!(
        world.remove().change,
        Change::Removed(world.wiring_len() + 1)
    );
}

#[test]
fn a_question_has_no_entry_of_its_own_any_more() {
    let world = World::new();
    world.setup();
    let text = serde_json::to_string(&world.read()).unwrap();
    assert!(!text.contains("AskUserQuestion"), "{text}");
    assert!(text.contains("hook PermissionRequest"), "{text}");
}

#[test]
fn another_volee_s_entries_are_left_alone_and_said() {
    let world = World::new();
    let mut settings = shaped();
    let other_binary = json!({ "hooks": [{ "type": "command",
        "command": "VOLEE_HOOK=1 /elsewhere/volee hook Stop" }] });
    let other_port = json!({ "hooks": [{ "type": "http",
        "url": "http://127.0.0.1:50000/hooks/Stop" }] });
    let list = settings["hooks"]["Stop"].as_array_mut().unwrap();
    list.push(other_binary.clone());
    list.push(other_port.clone());
    world.write(&settings);
    let outcome = world.setup();
    assert_eq!(outcome.other_volee, 2);
    let stop = world.read()["hooks"]["Stop"].clone();
    assert!(stop.as_array().unwrap().contains(&other_binary));
    assert!(stop.as_array().unwrap().contains(&other_port));
    let outcome = world.remove();
    assert_eq!(outcome.other_volee, 2);
    assert_eq!(world.read(), settings);
}

#[test]
fn a_file_that_cannot_be_read_is_not_written_and_not_quoted() {
    let world = World::new();
    let file = world.account();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, r#"{ "token": "secret" "#).unwrap();
    for outcome in [world.setup(), world.remove()] {
        let Change::Skipped(why) = &outcome.change else {
            panic!("{outcome:?}");
        };
        assert!(
            why.contains("not valid JSON") && !why.contains("secret"),
            "{why}"
        );
    }
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        r#"{ "token": "secret" "#
    );
    assert!(matches!(world.status().hooks, Hooks::Unreadable(_)));
    fs::write(&file, r#"{"hooks": {"Stop": "no"}}"#).unwrap();
    assert!(matches!(world.setup().change, Change::Skipped(_)));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        r#"{"hooks": {"Stop": "no"}}"#
    );
}

#[test]
fn a_dry_run_writes_nothing() {
    let world = World::new();
    let outcome = setup(
        &world.env,
        &Scope::Account,
        &world.wiring,
        Some(Agent::Claude),
        true,
    )
    .remove(0);
    assert!(matches!(outcome.change, Change::Wrote(_)));
    assert!(outcome.created_file && outcome.created_directory);
    assert!(!world.account().exists());
    world.write(&shaped());
    let bytes = fs::read(world.account()).unwrap();
    let _ = setup(&world.env, &Scope::Account, &world.wiring, None, true);
    let _ = remove(&world.env, &Scope::Account, &world.wiring, None, true);
    assert_eq!(fs::read(world.account()).unwrap(), bytes);
}

#[test]
fn a_link_is_followed_and_stays_a_link() {
    let world = World::new();
    let real = world.env.home.join("dotfiles/settings.json");
    fs::create_dir_all(real.parent().unwrap()).unwrap();
    fs::write(&real, "{\"model\": \"opus\"}\n").unwrap();
    fs::create_dir_all(world.account().parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, world.account()).unwrap();
    world.setup();
    assert!(fs::symlink_metadata(world.account()).unwrap().is_symlink());
    assert!(fs::read_to_string(&real).unwrap().contains("VOLEE_HOOK=1"));
}

#[test]
fn the_state_directory_and_odd_paths_are_quoted_into_the_command() {
    let mut world = World::new();
    world.wiring.program = PathBuf::from("/Users/a b/bin/volee");
    world.wiring.state_dir = Some(PathBuf::from("/tmp/vj/state"));
    world.setup();
    let command = world.read()["hooks"]["Stop"][0]["hooks"][0]["command"].clone();
    assert_eq!(
        command,
        "VOLEE_HOOK=1 VOLEE_STATE_DIR=/tmp/vj/state '/Users/a b/bin/volee' hook Stop"
    );
    assert_eq!(world.status().hooks, Hooks::Current);
    // Another binary is another volee's.
    world.wiring.program = PathBuf::from("/new/volee");
    assert_eq!(world.status().hooks, Hooks::Missing);
    assert_eq!(world.status().other_volee, 16);
}

#[test]
fn status_says_found_and_unsupported_for_the_other_agents() {
    let world = World::new();
    let all = status(&world.env, &Scope::Account, &world.wiring, None);
    assert_eq!(all.len(), 3);
    assert!(all[0].found && all[0].hooks == Hooks::Missing);
    assert!(!all[1].found && all[1].hooks == Hooks::Unsupported);
    fs::create_dir_all(world.env.home.join(".config/opencode")).unwrap();
    let all = status(&world.env, &Scope::Account, &world.wiring, None);
    assert!(all[2].found && all[2].hooks == Hooks::Unsupported);
    let outcomes = setup(&world.env, &Scope::Account, &world.wiring, None, false);
    assert_eq!(outcomes[1].change, Change::Unsupported);
    assert_eq!(outcomes[2].change, Change::Unsupported);
    assert!(!world.env.home.join(".codex").exists());
}

#[test]
fn an_agent_that_is_not_there_gets_nothing_unless_asked_by_name() {
    let mut world = World::new();
    world.env.vars.remove("PATH");
    let outcomes = setup(&world.env, &Scope::Account, &world.wiring, None, false);
    assert_eq!(outcomes[0].change, Change::NotFound);
    assert!(!world.account().exists());
    let asked = setup(
        &world.env,
        &Scope::Account,
        &world.wiring,
        Some(Agent::Claude),
        false,
    );
    assert!(matches!(asked[0].change, Change::Wrote(_)));
}

#[test]
fn a_project_has_its_own_file_and_claude_config_dir_moves_the_account_one() {
    let mut world = World::new();
    let root = world.env.home.join("repo");
    let scope = Scope::Project(root.clone());
    let outcomes = setup(
        &world.env,
        &scope,
        &world.wiring,
        Some(Agent::Claude),
        false,
    );
    assert!(outcomes[0].created_file && outcomes[0].created_directory);
    assert!(root.join(".claude/settings.local.json").is_file());
    assert!(!world.account().exists());
    let removed = remove(
        &world.env,
        &scope,
        &world.wiring,
        Some(Agent::Claude),
        false,
    );
    assert!(removed[0].now_empty);
    world
        .env
        .vars
        .insert("CLAUDE_CONFIG_DIR".to_owned(), "/x/conf".to_owned());
    assert_eq!(
        status(
            &world.env,
            &Scope::Account,
            &world.wiring,
            Some(Agent::Claude)
        )[0]
        .file,
        Some(PathBuf::from("/x/conf/settings.json"))
    );
}

#[test]
fn only_the_earlier_entries_of_this_daemon_leave_a_project_file() {
    let world = World::new();
    let root = world.env.home.join("repo");
    let scope = Scope::Project(root.clone());
    let file = root.join(".claude/settings.local.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let ours = json!({ "hooks": [{ "type": "http", "url": "http://127.0.0.1:47835/hooks/Stop" }] });
    let other =
        json!({ "hooks": [{ "type": "http", "url": "http://127.0.0.1:50000/hooks/Stop" }] });
    let mine = json!({ "hooks": [{ "type": "command", "command": "tuios agent-hook" }] });
    let settings =
        json!({ "model": "opus", "hooks": { "Stop": [ours, other.clone(), mine.clone()] } });
    fs::write(&file, settings.to_string()).unwrap();
    let dry = drop_earlier(&world.env, &scope, &world.wiring, true);
    assert_eq!(dry.change, Change::Removed(1));
    assert_eq!(fs::read_to_string(&file).unwrap(), settings.to_string());
    let done = drop_earlier(&world.env, &scope, &world.wiring, false);
    assert_eq!((done.change, done.other_volee), (Change::Removed(1), 1));
    let after: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(after["hooks"]["Stop"], json!([other, mine]));
    assert_eq!(after["model"], "opus");
    // Its own commands, written by `--project`, stay.
    let _ = setup(
        &world.env,
        &scope,
        &world.wiring,
        Some(Agent::Claude),
        false,
    );
    assert_eq!(
        drop_earlier(&world.env, &scope, &world.wiring, false).change,
        Change::Nothing
    );
    assert_eq!(
        status(&world.env, &scope, &world.wiring, Some(Agent::Claude))[0].hooks,
        Hooks::Current
    );
}
