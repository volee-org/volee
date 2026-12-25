use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use volee_proto::again::Again;
use volee_proto::records::LaunchRecord;

use super::*;

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

const SESSION: &str = "0a1b2c3d-0000-4000-8000-000000000001";

/// A `claude` that lists `listed` and says it started `short`; what it is
/// given is in `calls`.
struct Claude {
    dir: tempfile::TempDir,
    setup: Setup,
}

impl Claude {
    fn new(listed: &str, short: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("listing"), listed).unwrap();
        let program = root.join("claude");
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{0}/calls'\n\
             [ \"$1\" = agents ] && {{ cat '{0}/listing'; exit 0; }}\n\
             [ \"$1\" = stop ] && exit 0\n\
             [ -e '{0}/after' ] && cp '{0}/after' '{0}/listing'\n\
             echo 'backgrounded · {short} · api'\n",
            root.display()
        );
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = root.join("hooks.json");
        std::fs::write(&settings, "{}").unwrap();
        let setup = Setup {
            claude: program.display().to_string(),
            settings: Some(settings),
            briefs: root.join("briefs"),
            ..Setup::default()
        };
        Self { dir, setup }
    }

    fn calls(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.dir.path().join("calls")).unwrap();
        text.lines().map(str::to_owned).collect()
    }

    fn start(&self, options: &str) -> Start {
        Start {
            agent: Again {
                session_id: SESSION.to_owned(),
                name: "api".to_owned(),
                cwd: self.dir.path().to_owned(),
                ..Again::default()
            },
            effort: Some("high".to_owned()),
            record: Some(LaunchRecord {
                id: "l1".to_owned(),
                kind: Place::Lead,
                name: "api".to_owned(),
                options: words(options),
                ..LaunchRecord::default()
            }),
        }
    }
}

#[test]
fn a_launch_keeps_the_options_its_conversation_does_not() {
    let argv = words(
        "claude -w api --name api --session-id s --model sonnet --effort low --settings /h.json \
         --append-system-prompt-file /b.md --add-dir=/web --disallowedTools=Edit",
    );
    assert_eq!(
        options(&argv).join(" "),
        "--effort low --append-system-prompt-file /b.md --add-dir=/web --disallowedTools=Edit"
    );
}

#[test]
fn a_terminal_session_gets_what_its_conversation_does_not_keep() {
    let claude = Claude::new("[]", "0a1b2c3d");
    let start = claude.start("--effort low --append-system-prompt-file /b.md");
    begin(&start, &claude.setup, &[]).unwrap();
    let calls = claude.calls();
    let own = claude.dir.path().join("briefs/api-l1.json");
    assert_eq!(
        calls[1],
        format!(
            "--bg --resume {SESSION} --name api --effort high --settings {} \
             --append-system-prompt-file /b.md",
            own.display()
        )
    );
    // Its settings carry its own launch.
    assert!(std::fs::read_to_string(own).unwrap().contains("\"l1\""));
}

#[test]
fn an_old_launch_finds_its_instructions_and_limits_again() {
    let claude = Claude::new("[]", "0a1b2c3d");
    let mut start = claude.start("");
    start.record.as_mut().unwrap().options.clear();
    let brief = claude.dir.path().join("briefs/api-l1.md");
    std::fs::create_dir_all(brief.parent().unwrap()).unwrap();
    std::fs::write(&brief, "You are the lead").unwrap();
    let argv = plan(&start, &claude.setup, false).argv.join(" ");
    let end = format!(
        "--append-system-prompt-file {} --disallowedTools=Edit,Write,NotebookEdit",
        brief.display()
    );
    assert!(argv.ends_with(&end), "{argv}");
}

/// volee knows neither the settings nor the options it was started with.
#[test]
fn a_session_started_by_hand_gets_its_name_and_its_effort() {
    let claude = Claude::new("[]", "0a1b2c3d");
    let start = Start {
        record: None,
        ..claude.start("--effort low")
    };
    begin(&start, &claude.setup, &[]).unwrap();
    let expected = format!("--bg --resume {SESSION} --name api --effort high");
    assert_eq!(claude.calls()[1], expected);
}

/// Any option would make Claude Code start a copy.
#[test]
fn a_session_the_background_service_knows_gets_no_option() {
    let listed = format!(r#"[{{"sessionId":"{SESSION}","kind":"background","state":"stopped"}}]"#);
    let claude = Claude::new(&listed, "0a1b2c3d");
    begin(&claude.start("--effort low"), &claude.setup, &[]).unwrap();
    assert_eq!(claude.calls()[1], format!("--bg --resume {SESSION}"));
}

#[test]
fn one_that_runs_is_left_alone() {
    let listed = format!(r#"[{{"sessionId":"{SESSION}","kind":"interactive","pid":42}}]"#);
    let claude = Claude::new(&listed, "0a1b2c3d");
    let why = begin(&claude.start("--effort low"), &claude.setup, &[]).unwrap_err();
    assert_eq!(why, "it runs already");
    assert_eq!(claude.calls().len(), 1, "nothing was started");
    let claude = Claude::new("not json", "0a1b2c3d");
    begin(&claude.start("--effort low"), &claude.setup, &[]).unwrap_err();
    assert_eq!(claude.calls().len(), 1, "nor when nothing says it is not");
}

#[test]
fn a_second_process_on_the_conversation_is_stopped() {
    // Claude Code made a copy: another id.
    let claude = Claude::new("[]", "ffffffff");
    begin(&claude.start("--effort low"), &claude.setup, &[]).unwrap_err();
    assert_eq!(claude.calls().last().unwrap(), "stop ffffffff");
    // Somebody opened it at the same moment.
    let claude = Claude::new("[]", "0a1b2c3d");
    let row = format!(r#"{{"sessionId":"{SESSION}","kind":"interactive","pid":42}}"#);
    std::fs::write(claude.dir.path().join("after"), format!("[{row},{row}]")).unwrap();
    begin(&claude.start("--effort low"), &claude.setup, &[]).unwrap_err();
    assert_eq!(claude.calls().last().unwrap(), "stop 0a1b2c3d");
}

#[test]
fn a_directory_that_is_gone_starts_nothing() {
    let claude = Claude::new("[]", "0a1b2c3d");
    let mut start = claude.start("--effort low");
    start.agent.cwd = PathBuf::from("/nowhere/api");
    let why = begin(&start, &claude.setup, &[]).unwrap_err();
    assert_eq!(why, "its directory /nowhere/api no longer exists");
    assert!(!claude.dir.path().join("calls").exists());
}

/// Right after a cut, the background service still takes the session for
/// running and starts a copy.
#[test]
fn a_session_just_cut_is_asked_for_again() {
    let row = |more: &str| format!(r#"[{{"sessionId":"{SESSION}","kind":"background"{more}}}]"#);
    let pauses = [Duration::ZERO; 2];
    let bg = format!("--bg --resume {SESSION}");
    // It never lets go: every copy is stopped, and it ends.
    let claude = Claude::new(&row(""), "ffffffff");
    let why = begin(&claude.start("--effort low"), &claude.setup, &pauses).unwrap_err();
    assert!(why.contains("Try again in a moment"), "{why}");
    let count = |what: &str| claude.calls().iter().filter(|call| *call == what).count();
    assert_eq!((count(&bg), count("stop ffffffff")), (3, 3));
    // It brought the session back itself meanwhile.
    let claude = Claude::new(&row(""), "ffffffff");
    std::fs::write(claude.dir.path().join("after"), row(r#","pid":42"#)).unwrap();
    begin(&claude.start("--effort low"), &claude.setup, &pauses).unwrap();
    assert_eq!(
        claude.calls()[1..],
        [bg.as_str(), "stop ffffffff", "agents --json --all"]
    );
}

#[test]
fn only_a_session_just_cut_is_waited_for() {
    assert_eq!(settling(10_000, 11_000), Duration::from_secs(4));
    assert_eq!(settling(10_000, 15_000), Duration::ZERO);
    assert_eq!(settling(0, 90_000_000), Duration::ZERO);
    // A clock that went back.
    assert_eq!(settling(90_000_000, 0), Duration::from_secs(5));
}
