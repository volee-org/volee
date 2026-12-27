//! The real `claude` and git behind a change ([`Hands`]).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use volee_git::Git;
use volee_mux::exec;

use super::change::{Hands, Plan, Row};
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
            runs: entry.get("pid").and_then(Value::as_u64).is_some(),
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

impl Claude {
    fn run(&self, args: &[&str], cwd: &Path) -> Result<String, String> {
        let mut command = Command::new(&self.program);
        command.args(args).current_dir(cwd);
        let output = exec::output(command, "", PATIENCE)?;
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(said);
        }
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        Err(format!("{} {}", said.trim(), error.trim())
            .trim()
            .to_owned())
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

    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, String> {
        let mut args = vec!["--bg", "--resume", plan.session.as_str()];
        args.extend(options.iter().map(String::as_str));
        // With what it saved, it is woken where it works, as volee always does.
        let from = if options.is_empty() {
            &plan.folder
        } else {
            &plan.from
        };
        let said = self.run(&args, from)?;
        started(&said)
            .ok_or_else(|| format!("claude did not say what it started: {}", said.trim()))
    }

    fn folder_is_there(&self, plan: &Plan) -> bool {
        plan.folder.is_dir()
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
        let listing = r#"[{"sessionId":"a","name":"cart","pid":7},{"sessionId":"b"},{"id":"c"}]"#;
        let rows = rows(listing).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].runs && !rows[1].runs);
        assert_eq!(rows[0].name.as_deref(), Some("cart"));
        assert!(super::rows("nothing").is_none());
    }

    #[test]
    fn what_was_started_is_read_from_what_claude_prints() {
        let said = "Starting background service…\nbackgrounded · e35d1e2e · cart-abcdef01\n";
        assert_eq!(started(said).as_deref(), Some("e35d1e2e"));
        assert_eq!(started("no"), None);
    }
}
