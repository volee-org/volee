//! What the session of the guided start may do without the person, decided by
//! volee and not by the settings of the person (ADR 0081).
//!
//! The session is started with a `PreToolUse` hook of its own, given for that
//! session only. Claude Code hands each tool call to it before its permission
//! rules are read; the hook lets through what is listed here and refuses the
//! rest by leaving with the code that blocks. A refusal of a hook wins over
//! every rule that allows, so what the person allowed in their own settings
//! does not widen what this session reads.
//!
//! Let through, and nothing else:
//!
//! - the two commands of volee, alone on their line;
//! - a plain `ls`: names, never content;
//! - `Glob` under the home: names too;
//! - `Read` of a mark of a project ([`MARKS`]) under the home, once every
//!   symbolic link is followed, and outside the folders of [`CLOSED`];
//! - a question to the person.
//!
//! Anything that cannot be read or understood is refused: the safest answer
//! is the fallback (ADR 0009).

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// The built-in tools the session is given, and no other.
pub const TOOLS: [&str; 4] = ["Bash", "Read", "Glob", "AskUserQuestion"];

/// The files that describe a project: the only ones read. A name that ends
/// with `*` is the start of a name.
pub const MARKS: [&str; 9] = [
    "CLAUDE.md",
    "AGENTS.md",
    "GEMINI.md",
    "README*",
    ".git/HEAD",
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "go.mod",
];

/// The folders of the home where nothing is read, a mark included: keys,
/// credentials, the configuration of the machine, Claude Code's own folder.
pub const CLOSED: [&str; 6] = [".claude", ".ssh", ".aws", ".gnupg", ".config", "Library"];

/// The exit code by which a hook blocks a tool call.
pub const BLOCKS: u8 = 2;

/// How long Claude Code waits for the hook, in seconds. It reads one small
/// payload and looks at one path.
const TIMEOUT_SECONDS: u32 = 10;

/// What the hook says of one tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// It goes on to Claude Code's own rules, which may still ask or refuse.
    Pass,
    /// It is refused, with what the session is told.
    Refuse(String),
}

/// What a session of the guided start is held to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fence {
    /// The home of the person.
    pub home: PathBuf,
    /// The words the session runs volee with, one argument each.
    pub volee: Vec<String>,
}

/// The settings that give the hook to one session: the value of `--settings`.
/// `command` is the whole hook command, as a shell reads it. A hook that fails
/// or does not answer blocks the call (`onFailure`, Claude Code 2.1.295).
pub fn settings(command: &str) -> Value {
    serde_json::json!({
        "hooks": {
            "PreToolUse": [{
                "hooks": [{
                    "type": "command",
                    "command": command,
                    "timeout": TIMEOUT_SECONDS,
                    "onFailure": "block",
                }],
            }],
        },
    })
}

impl Fence {
    /// The verdict on the payload of a `PreToolUse` hook, as Claude Code
    /// writes it. One that is not understood is refused.
    pub fn answer(&self, payload: &[u8]) -> Verdict {
        let Ok(call) = serde_json::from_slice::<Value>(payload) else {
            return refuse("volee could not read what the tool call was");
        };
        let Some(tool) = call.get("tool_name").and_then(Value::as_str) else {
            return refuse("volee could not read which tool was called");
        };
        let none = Value::Null;
        self.judge(tool, call.get("tool_input").unwrap_or(&none))
    }

    /// The verdict on one call of `tool` with `input`.
    pub fn judge(&self, tool: &str, input: &Value) -> Verdict {
        let text = |name: &str| input.get(name).and_then(Value::as_str);
        match tool {
            "AskUserQuestion" => Verdict::Pass,
            "Bash" => match text("command") {
                Some(command) => self.command(command),
                None => refuse("the command could not be read"),
            },
            "Read" => match text("file_path") {
                Some(path) => self.read(path),
                None => refuse("the path could not be read"),
            },
            "Glob" => match text("pattern") {
                Some(pattern) => self.glob(pattern, text("path")),
                None => refuse("the pattern could not be read"),
            },
            other => Verdict::Refuse(format!(
                "Refused by volee: this session does not use {other}. It lists folders (ls, \
                 Glob), reads the marks of a project and runs its two volee commands. Tell the \
                 person that it was refused."
            )),
        }
    }

    fn command(&self, command: &str) -> Verdict {
        let Some(words) = plain_words(command) else {
            return refuse(
                "one simple command per call: no pipe, `;`, `&&`, redirection, `$`, backquote \
                 or line break",
            );
        };
        if words.first().is_some_and(|word| word == "ls") {
            return Verdict::Pass;
        }
        let rest = words.strip_prefix(self.volee.as_slice());
        let ours = !self.volee.is_empty()
            && rest.is_some_and(|rest| {
                rest == ["setup", "--detect", "--json"]
                    || rest.first().is_some_and(|word| word == "propose")
            });
        if ours {
            return Verdict::Pass;
        }
        refuse("the only commands are a plain `ls` and the two volee commands of your instructions")
    }

    fn read(&self, path: &str) -> Verdict {
        let asked = self.whole(path);
        if !asked.is_absolute() {
            return refuse("give the whole path of the file");
        }
        // Every link followed: what is judged is the file that would be read.
        let (Ok(real), Ok(home)) = (asked.canonicalize(), self.home.canonicalize()) else {
            return refuse("there is no such file, or volee cannot tell where it leads");
        };
        let Ok(inside) = real.strip_prefix(&home) else {
            return refuse("it is outside your home, or leads outside it");
        };
        let first = inside.components().next();
        let closed = |name: &&str| first == Some(Component::Normal(name.as_ref()));
        if CLOSED.iter().any(closed) {
            return refuse("it is in a folder that holds keys or settings");
        }
        if !real.is_file() || !is_mark(&real) {
            return refuse(
                "only the marks of a project are read: CLAUDE.md, AGENTS.md, GEMINI.md, README*, \
                 .git/HEAD, package.json, Cargo.toml, pyproject.toml, go.mod",
            );
        }
        Verdict::Pass
    }

    fn glob(&self, pattern: &str, path: Option<&str>) -> Verdict {
        let under_home = |text: &str| {
            let path = self.whole(text);
            let back = path.components().any(|part| part == Component::ParentDir);
            !back && (path.is_relative() || path.starts_with(&self.home))
        };
        if under_home(pattern) && path.is_none_or(under_home) {
            Verdict::Pass
        } else {
            refuse("Glob looks under your home only, with no `..`")
        }
    }

    /// `text` as a path, with a leading `~` written out.
    fn whole(&self, text: &str) -> PathBuf {
        match text.strip_prefix('~') {
            Some("") => self.home.clone(),
            Some(rest) if rest.starts_with('/') => self.home.join(rest.trim_start_matches('/')),
            _ => PathBuf::from(text),
        }
    }
}

fn refuse(why: &str) -> Verdict {
    Verdict::Refuse(format!(
        "Refused by volee: {why}. Do not try another way: tell the person that it was refused, \
         and go on with what you may read."
    ))
}

/// Whether the file at `real`, a path with no link left in it, is a mark.
fn is_mark(real: &Path) -> bool {
    let name = |path: &Path| {
        path.file_name()
            .and_then(|name| name.to_str().map(str::to_owned))
    };
    let Some(file) = name(real) else {
        return false;
    };
    MARKS.iter().any(|mark| {
        if let Some((folder, last)) = mark.split_once('/') {
            let parent = real.parent().and_then(name);
            file == last && parent.as_deref() == Some(folder)
        } else if let Some(start) = mark.strip_suffix('*') {
            file.starts_with(start)
        } else {
            file == *mark
        }
    })
}

/// The words of `command` when it is one plain command: words, quoted or not,
/// and nothing a shell would run, join, expand to a value or send elsewhere.
/// `None` for anything else, and for an empty line.
pub fn plain_words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = command.trim().chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => words.extend(word.take()),
            '\'' => {
                let quoted = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '\'' => break,
                        '\n' | '\r' => return None,
                        c => quoted.push(c),
                    }
                }
            }
            '"' => {
                let quoted = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '"' => break,
                        '$' | '`' | '\\' | '\n' | '\r' => return None,
                        c => quoted.push(c),
                    }
                }
            }
            '\\' => match chars.next()? {
                '\n' | '\r' => return None,
                c => word.get_or_insert_with(String::new).push(c),
            },
            ';' | '&' | '|' | '<' | '>' | '(' | ')' | '$' | '`' | '#' | '\n' | '\r' => {
                return None;
            }
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use serde_json::json;

    use super::*;

    fn fence(home: &Path) -> Fence {
        Fence {
            home: home.to_owned(),
            volee: vec!["/a b/volee".to_owned()],
        }
    }

    fn passes(verdict: &Verdict) -> bool {
        *verdict == Verdict::Pass
    }

    /// A home with a project, an ordinary file, secrets, and links.
    fn home() -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        let at = |path: &str| home.path().join(path);
        for folder in ["code/api/.git", ".ssh", ".config/tool", "code/api/sub"] {
            fs::create_dir_all(at(folder)).unwrap();
        }
        for file in [
            "code/api/CLAUDE.md",
            "code/api/README.md",
            "code/api/README",
            "code/api/.git/HEAD",
            "code/api/Cargo.toml",
            "code/api/notes.txt",
            "code/api/.env",
            "code/api/server.pem",
            ".ssh/id_ed25519",
            ".ssh/README",
            ".config/tool/package.json",
        ] {
            fs::write(at(file), "x").unwrap();
        }
        symlink(at(".ssh/id_ed25519"), at("code/api/sub/README.md")).unwrap();
        symlink(at("code/api/.env"), at("code/api/sub/package.json")).unwrap();
        symlink(at(".ssh"), at("code/api/sub/keys")).unwrap();
        symlink(at("code/api/CLAUDE.md"), at("code/api/sub/AGENTS.md")).unwrap();
        home
    }

    #[test]
    fn only_the_marks_of_a_project_are_read() {
        let home = home();
        let fence = fence(home.path());
        let read = |path: &str| {
            let whole = home.path().join(path).display().to_string();
            fence.judge("Read", &json!({ "file_path": whole }))
        };
        for mark in [
            "code/api/CLAUDE.md",
            "code/api/README.md",
            "code/api/README",
            "code/api/.git/HEAD",
            "code/api/Cargo.toml",
            // A link to a mark is the mark.
            "code/api/sub/AGENTS.md",
        ] {
            assert!(passes(&read(mark)), "{mark}");
        }
        for other in [
            "code/api/notes.txt",
            "code/api/.env",
            "code/api/server.pem",
            ".ssh/id_ed25519",
            // A mark by its name, in a closed folder.
            ".ssh/README",
            ".config/tool/package.json",
            // A mark by its name that leads to a key, and to an environment file.
            "code/api/sub/README.md",
            "code/api/sub/package.json",
            // Through a folder that is a link to a closed one.
            "code/api/sub/keys/README",
            // A folder, and a file that is not there.
            "code/api",
            "code/api/go.mod",
            "code/api/../api/notes.txt",
        ] {
            assert!(!passes(&read(other)), "{other}");
        }
    }

    #[test]
    fn nothing_is_read_outside_the_home_even_a_mark() {
        let home = home();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("README.md"), "x").unwrap();
        symlink(
            outside.path().join("README.md"),
            home.path().join("README.md"),
        )
        .unwrap();
        let fence = fence(home.path());
        let direct = outside.path().join("README.md").display().to_string();
        let linked = home.path().join("README.md").display().to_string();
        for path in [direct.as_str(), linked.as_str(), "README.md", "/etc/hosts"] {
            let verdict = fence.judge("Read", &json!({ "file_path": path }));
            assert!(!passes(&verdict), "{path}");
        }
        // `~` is the home.
        let verdict = fence.judge("Read", &json!({ "file_path": "~/code/api/CLAUDE.md" }));
        assert!(passes(&verdict));
    }

    #[test]
    fn the_two_commands_of_volee_and_a_plain_ls_run_and_nothing_else() {
        let fence = fence(Path::new("/home/p"));
        let run = |command: &str| fence.judge("Bash", &json!({ "command": command }));
        for command in [
            "'/a b/volee' setup --detect --json",
            "/a\\ b/volee setup --detect --json",
            "'/a b/volee' propose --project /code/api --because 'a service; the main one'",
            "ls",
            "ls -la ~/code",
            "ls ~/code/*/.git",
        ] {
            assert!(passes(&run(command)), "{command}");
        }
        for command in [
            "cat ~/.ssh/id_ed25519",
            "grep -r SECRET .",
            "find . -name .env",
            "ls ~/code | xargs cat",
            "ls; cat .env",
            "ls && cat .env",
            "ls > /tmp/x",
            "ls $(cat .env)",
            "ls `cat .env`",
            "ls \"$HOME\"",
            "ls\ncat .env",
            "ls # then\ncat .env",
            "X=1 ls",
            "lsd",
            "'/a b/volee' setup --detect --json; cat .env",
            "'/a b/volee' setup --detect",
            "'/a b/volee' repos rm api",
            "'/a b/volee' propose --project \"$(cat .env)\"",
            "volee setup --detect --json",
            "/a b/volee setup --detect --json",
            "",
            "   ",
            "ls 'unclosed",
        ] {
            assert!(!passes(&run(command)), "{command}");
        }
    }

    #[test]
    fn no_words_of_volee_allow_no_command_of_volee() {
        let fence = Fence {
            home: PathBuf::from("/home/p"),
            volee: Vec::new(),
        };
        let run = |command: &str| fence.judge("Bash", &json!({ "command": command }));
        assert!(!passes(&run("setup --detect --json")));
        assert!(!passes(&run("propose --project /x")));
        assert!(passes(&run("ls")));
    }

    #[test]
    fn glob_stays_under_the_home() {
        let fence = fence(Path::new("/home/p"));
        let glob = |pattern: &str, path: Option<&str>| {
            fence.judge("Glob", &json!({ "pattern": pattern, "path": path }))
        };
        assert!(passes(&glob("/home/p/code/*/.git/HEAD", None)));
        assert!(passes(&glob("~/code/*/.git/HEAD", None)));
        assert!(passes(&glob("*/.git/HEAD", Some("/home/p/code"))));
        assert!(passes(&glob("*/.git/HEAD", Some("~"))));
        assert!(!passes(&glob("/etc/*", None)));
        assert!(!passes(&glob("*", Some("/etc"))));
        assert!(!passes(&glob("/home/p/../other/*", None)));
        assert!(!passes(&glob("../*", Some("/home/p"))));
        assert!(!passes(&glob("/home/pother/*", None)));
    }

    #[test]
    fn a_question_passes_and_every_other_tool_is_refused() {
        let fence = fence(Path::new("/home/p"));
        assert!(passes(&fence.judge("AskUserQuestion", &json!({}))));
        for tool in [
            "Grep",
            "Edit",
            "Write",
            "Agent",
            "WebFetch",
            "mcp__x__read",
            "Skill",
            "",
        ] {
            assert!(!passes(&fence.judge(tool, &json!({}))), "{tool}");
        }
    }

    #[test]
    fn what_is_not_understood_is_refused() {
        let fence = fence(Path::new("/home/p"));
        for payload in [
            &b""[..],
            b"not json",
            b"{}",
            br#"{"tool_name": 3}"#,
            br#"{"tool_name": "Bash"}"#,
            br#"{"tool_name": "Bash", "tool_input": {"command": 3}}"#,
            br#"{"tool_name": "Read", "tool_input": {}}"#,
            br#"{"tool_name": "Glob", "tool_input": {"path": "/home/p"}}"#,
        ] {
            assert!(!passes(&fence.answer(payload)), "{payload:?}");
        }
        let asked = br#"{"tool_name": "Bash", "tool_input": {"command": "ls -la"}}"#;
        assert!(passes(&fence.answer(asked)));
    }

    #[test]
    fn a_refusal_says_to_tell_the_person() {
        let fence = fence(Path::new("/home/p"));
        for verdict in [
            fence.judge("Bash", &json!({ "command": "cat x" })),
            fence.judge("Grep", &json!({})),
            fence.judge("Read", &json!({ "file_path": "/etc/hosts" })),
        ] {
            let Verdict::Refuse(why) = verdict else {
                panic!("not refused");
            };
            assert!(why.starts_with("Refused by volee"), "{why}");
            assert!(why.to_lowercase().contains("tell the person"), "{why}");
        }
    }

    #[test]
    fn the_settings_hold_one_hook_whose_failure_blocks() {
        let settings = settings("volee hook reads /home/p volee");
        let hook = &settings["hooks"]["PreToolUse"][0]["hooks"][0];
        assert_eq!(hook["type"], "command");
        assert_eq!(hook["command"], "volee hook reads /home/p volee");
        assert_eq!(hook["onFailure"], "block");
        assert_eq!(hook["timeout"], 10);
        // No matcher: every tool goes through it.
        assert!(settings["hooks"]["PreToolUse"][0].get("matcher").is_none());
    }
}
