//! The real `claude` and git behind a change ([`Hands`]).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use volee_git::Git;
use volee_mux::{exec, process};
use volee_proto::records::LAUNCH_VARIABLE;

use super::change::{Hands, NotStarted, Plan, Row};
use crate::actions::fix::PATIENCE;

pub(crate) struct Claude {
    pub(crate) program: String,
    pub(crate) git: Option<Arc<dyn Git>>,
}

/// The start of a session id, as `claude stop` and `claude rm` take it.
fn short(session: &str) -> &str {
    session.get(..8).unwrap_or(session)
}

/// The sessions of `claude agents --json --all`.
fn rows(listing: &str) -> Option<Vec<Row>> {
    let value: Value = serde_json::from_str(listing).ok()?;
    let agents = value.as_array().or_else(|| value.get("agents")?.as_array());
    let row = |entry: &Value| {
        let said = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Row {
            session: said("sessionId")?,
            name: said("name"),
            cwd: said("cwd").map(PathBuf::from),
            pid: entry
                .get("pid")
                .and_then(Value::as_u64)
                .and_then(|pid| u32::try_from(pid).ok()),
        })
    };
    Some(agents?.iter().filter_map(row).collect())
}

/// The short id in `backgrounded · 28ea197e · name`.
fn started(output: &str) -> Option<String> {
    let line = output.lines().find(|line| line.contains("backgrounded"))?;
    line.split(|c: char| !c.is_ascii_hexdigit())
        .find(|word| word.len() == 8)
        .map(str::to_owned)
}

/// Whether a program started by `command`, with `launch` in its environment,
/// goes on with the conversation of `plan`: it was given its id to resume, or it
/// carries its launch, in its environment or in the name of its settings file.
fn proves(command: &str, launch: Option<&str>, plan: &Plan) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    let given = |name: &str, is: &dyn Fn(&str) -> bool| {
        words.windows(2).any(|two| two[0] == name && is(two[1]))
    };
    let settings = format!("-{}.json", plan.launch);
    given("--resume", &|id| id == plan.session)
        || !plan.launch.is_empty()
            && (launch == Some(&*plan.launch)
                || given("--settings", &|file| file.ends_with(&settings)))
}

impl Claude {
    /// `Err` holds whether `claude` answered, and what it said.
    fn answer(&self, args: &[&str], cwd: &Path) -> Result<String, (bool, String)> {
        let mut command = Command::new(&self.program);
        command.args(args).current_dir(cwd);
        let output = exec::output(command, "", PATIENCE).map_err(|why| (false, why))?;
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(said);
        }
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        let error = format!("{} {}", said.trim(), error.trim());
        Err((true, error.trim().to_owned()))
    }

    fn run(&self, args: &[&str], cwd: &Path) -> Result<String, String> {
        self.answer(args, cwd).map_err(|(_, why)| why)
    }
}

impl Hands for Claude {
    fn missing(&self, plan: &Plan) -> Option<String> {
        for folder in [&plan.folder, &plan.from] {
            if !folder.is_dir() {
                return Some(format!("its folder {} is gone", folder.display()));
            }
        }
        if let Some(file) = plan.files.iter().find(|file| !file.is_file()) {
            return Some(format!("the file {} is gone", file.display()));
        }
        if let (Some(branch), Some(git)) = (&plan.branch, &self.git) {
            let now = match git.repo_info(&plan.folder) {
                Ok(info) => info.and_then(|info| info.branch),
                Err(error) => return Some(error.to_string()),
            };
            if now.as_ref() != Some(branch) {
                return Some(format!(
                    "{} is on {}, not on {branch}",
                    plan.folder.display(),
                    now.as_deref().unwrap_or("no branch")
                ));
            }
        }
        self.run(&["--version"], Path::new("/"))
            .err()
            .map(|why| format!("{} does not run: {why}", self.program))
    }

    fn listed(&self) -> Result<Vec<Row>, String> {
        let said = self.run(&["agents", "--json", "--all"], Path::new("/"))?;
        rows(&said).ok_or_else(|| "Claude Code did not say which sessions run".to_owned())
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        self.run(&["stop", short(session)], Path::new("/"))
            .map(|_| ())
    }

    fn forget(&self, session: &str) -> Result<(), String> {
        self.run(&["rm", short(session)], Path::new("/"))
            .map(|_| ())
    }

    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, NotStarted> {
        let mut args = vec!["--bg", "--resume", plan.session.as_str()];
        args.extend(options.iter().map(String::as_str));
        // With what it saved, it is woken where it works, as volee always does.
        let from = if options.is_empty() {
            &plan.folder
        } else {
            &plan.from
        };
        let said = self.answer(&args, from).map_err(|(answered, why)| {
            if answered {
                NotStarted::Refused(why)
            } else {
                NotStarted::NoAnswer(why)
            }
        })?;
        started(&said).ok_or_else(|| {
            let why = format!("claude did not say what it started: {}", said.trim());
            NotStarted::NoAnswer(why)
        })
    }

    fn folder_is_there(&self, plan: &Plan) -> bool {
        plan.folder.is_dir()
    }

    fn works_there(&self, row: &Row, plan: &Plan) -> bool {
        let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
        // Not said, it can be there.
        row.cwd
            .as_deref()
            .is_none_or(|cwd| real(cwd) == real(&plan.folder))
    }

    fn goes_on_from(&self, row: &Row, plan: &Plan) -> bool {
        let Some(pid) = row.pid else { return false };
        let read = process::details(&[pid], LAUNCH_VARIABLE);
        read.get(&pid)
            .is_some_and(|its| proves(&its.command, its.variable.as_deref(), plan))
    }

    fn lives(&self, pid: u32) -> Option<bool> {
        let command = process::commands()?.remove(&pid);
        Some(command.is_some_and(|command| command.contains("claude")))
    }

    fn pause(&self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listing_says_who_runs() {
        let listing =
            r#"[{"sessionId":"a","name":"cart","pid":7,"cwd":"/w"},{"sessionId":"b"},{"id":"c"}]"#;
        let rows = rows(listing).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].pid, rows[1].pid), (Some(7), None));
        assert_eq!(rows[0].cwd.as_deref(), Some(Path::new("/w")));
        assert_eq!(rows[0].name.as_deref(), Some("cart"));
        assert!(super::rows("nothing").is_none());
    }

    #[test]
    fn a_process_proves_whose_conversation_it_goes_on_with() {
        let plan = Plan {
            session: "s1".to_owned(),
            launch: "l1".to_owned(),
            ..Plan::default()
        };
        assert!(proves("claude --bg --resume s1 --name cart", None, &plan));
        assert!(proves("claude --name cart", Some("l1"), &plan));
        assert!(proves("claude --settings /b/cart-l1.json", None, &plan));
        for (command, launch) in [
            ("claude --name cart", None),
            ("claude --resume s2 --name cart", Some("l2")),
            ("claude --name s1", None),
        ] {
            assert!(!proves(command, launch, &plan), "{command}");
        }
        let none = Plan::default();
        assert!(!proves("claude --name cart", Some(""), &none));
    }

    #[test]
    fn what_was_started_is_read_from_what_claude_prints() {
        let said = "Starting background service…\nbackgrounded · e35d1e2e · cart-abcdef01\n";
        assert_eq!(started(said).as_deref(), Some("e35d1e2e"));
        assert_eq!(started("no"), None);
    }
}
