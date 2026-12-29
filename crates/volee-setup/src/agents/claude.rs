//! Claude Code: the hooks in `~/.claude/settings.json` (or a project's
//! `.claude/settings.local.json`). Claude Code reads that file again during a
//! session, so a session takes the hooks at its next turn.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::{Agent, Change, Env, Hooks, Outcome, Report, Scope, Wiring, found, real_path};
use crate::hooks::{is_volee_entry, legacy_port};

/// The hook events volee asks Claude Code to relay.
pub const EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "PermissionDenied",
    "Notification",
    "Stop",
    "StopFailure",
    "SubagentStart",
    "SubagentStop",
    "TaskCreated",
    "TaskCompleted",
    "PreCompact",
    // What a session weighs (ADR 0079): that it was compacted, and the names of
    // the instruction files it loads.
    "PostCompact",
    "InstructionsLoaded",
];

/// Seconds Claude Code waits for the command of an event that decides nothing.
const QUICK: u64 = 5;

use crate::hooks::MARKER;

/// The file of the scope.
pub(super) fn file(env: &Env, scope: &Scope) -> PathBuf {
    match scope {
        Scope::Account => env
            .vars
            .get("CLAUDE_CONFIG_DIR")
            .filter(|dir| !dir.is_empty())
            .map_or_else(|| env.home.join(Agent::Claude.directory()), PathBuf::from)
            .join("settings.json"),
        Scope::Project(root) => root.join(".claude/settings.local.json"),
    }
}

/// `text` as one shell word.
fn word(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:=@,".contains(c))
    {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// The command of an event (`decide` for the held question).
fn command(wiring: &Wiring, words: &str) -> String {
    let state = wiring
        .state_dir
        .as_ref()
        .map(|dir| format!("VOLEE_STATE_DIR={} ", word(&dir.display().to_string())))
        .unwrap_or_default();
    format!(
        "{MARKER}{state}{} hook {words}",
        word(&wiring.program.display().to_string())
    )
}

/// Every entry volee writes, by event, in the order it writes them. A
/// question is held by the `PermissionRequest` entry like a permission, while
/// Claude Code shows its dialog (ADR 0027).
fn expected(wiring: &Wiring) -> Vec<(&'static str, Value)> {
    EVENTS
        .iter()
        .map(|event| {
            let timeout = if *event == "PermissionRequest" {
                wiring.permission_timeout
            } else {
                QUICK
            };
            (
                *event,
                json!({ "hooks": [{
                    "type": "command",
                    "command": command(wiring, event),
                    "timeout": timeout,
                }] }),
            )
        })
        .collect()
}

/// The commands volee wrote before 0.20.0 and no longer writes: the
/// `PreToolUse` that held a question and showed no dialog meanwhile.
fn retired(wiring: &Wiring) -> [String; 1] {
    [command(wiring, "decide AskUserQuestion")]
}

/// Whom a hook entry belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    /// Written by this volee: its binary and its home.
    Ours,
    /// An entry of an earlier format: an `http` entry that points at this
    /// volee's port, or a command of this volee that it no longer writes.
    Earlier,
    /// Written by another volee: another binary or another home.
    OtherVolee,
    /// Not volee's.
    Foreign,
}

fn commands(entry: &Value) -> impl Iterator<Item = &str> {
    entry
        .get("hooks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|hook| hook.get("command").and_then(Value::as_str))
}

fn owner(entry: &Value, wiring: &Wiring, ours: &[String]) -> Owner {
    let mut volee = false;
    for command in commands(entry) {
        if ours.iter().any(|own| own == command) {
            return Owner::Ours;
        }
        volee |= command.starts_with(MARKER);
    }
    if volee && commands(entry).any(|command| retired(wiring).iter().any(|old| old == command)) {
        return Owner::Earlier;
    }
    if volee {
        return Owner::OtherVolee;
    }
    if is_volee_entry(entry) {
        return match (wiring.legacy_port, legacy_port(entry)) {
            (Some(ours), Some(theirs)) if ours != theirs => Owner::OtherVolee,
            _ => Owner::Earlier,
        };
    }
    Owner::Foreign
}

/// The settings file as a JSON object, `{}` when there is none. A file that
/// cannot be read or is not an object is an error that does not quote it: it
/// may hold a secret.
fn read(file: &Path) -> Result<Value, String> {
    let text = match fs::read_to_string(file) {
        Ok(text) if text.trim().is_empty() => return Ok(json!({})),
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(json!({})),
        Err(error) => return Err(format!("cannot be read: {error}")),
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(value) if value.is_object() => Ok(value),
        Ok(_) => Err("does not hold a JSON object".to_owned()),
        Err(_) => Err("is not valid JSON; fix it by hand, volee does not overwrite it".to_owned()),
    }
}

/// The lists of hook entries of `settings`, or an error when `hooks` has the
/// wrong shape.
fn lists(settings: &mut Value) -> Result<Option<&mut Map<String, Value>>, String> {
    match settings
        .as_object_mut()
        .and_then(|root| root.get_mut("hooks"))
    {
        None => Ok(None),
        Some(Value::Object(hooks)) => Ok(Some(hooks)),
        Some(_) => Err("`hooks` is not an object: not touched".to_owned()),
    }
}

pub(super) fn status(env: &Env, scope: &Scope, wiring: &Wiring) -> Report {
    let file = file(env, scope);
    let (found, found_how) = found(env, Agent::Claude);
    let mut report = Report {
        agent: Agent::Claude,
        found,
        found_how,
        file: Some(file.clone()),
        hooks: Hooks::Missing,
        earlier: 0,
        other_volee: 0,
        others: 0,
    };
    let mut settings = match read(&file) {
        Ok(settings) => settings,
        Err(problem) => {
            report.hooks = Hooks::Unreadable(problem);
            return report;
        }
    };
    let wanted = expected(wiring);
    let commands_ours: Vec<String> = wanted
        .iter()
        .flat_map(|(_, entry)| commands(entry).map(str::to_owned).collect::<Vec<_>>())
        .collect();
    let hooks = match lists(&mut settings) {
        Ok(hooks) => hooks,
        Err(problem) => {
            report.hooks = Hooks::Unreadable(problem);
            return report;
        }
    };
    let mut present = 0;
    if let Some(hooks) = &hooks {
        for (event, entries) in hooks.iter() {
            for entry in entries.as_array().into_iter().flatten() {
                match owner(entry, wiring, &commands_ours) {
                    Owner::Ours => {
                        if wanted
                            .iter()
                            .any(|(wanted_event, wanted)| wanted_event == event && wanted == entry)
                        {
                            present += 1;
                        } else {
                            report.earlier += 1; // Written as before: to repair.
                        }
                    }
                    Owner::Earlier => report.earlier += 1,
                    Owner::OtherVolee => report.other_volee += 1,
                    Owner::Foreign => report.others += 1,
                }
            }
        }
    }
    report.hooks = if present == wanted.len() && report.earlier == 0 {
        Hooks::Current
    } else if present == 0 && report.earlier == 0 {
        Hooks::Missing
    } else {
        Hooks::Outdated
    };
    report
}

/// `settings` with volee's entries as `wiring` says: those it already wrote
/// are kept where they are, the ones that differ are replaced in place, the
/// earlier `http` ones are dropped, and the missing ones are added at the end
/// of their list. Returns how many entries changed and how many belong to
/// another volee.
fn merged(settings: &mut Value, wiring: &Wiring) -> Result<(usize, usize), String> {
    let wanted = expected(wiring);
    let ours: Vec<String> = wanted
        .iter()
        .flat_map(|(_, entry)| commands(entry).map(str::to_owned).collect::<Vec<_>>())
        .collect();
    let root = settings
        .as_object_mut()
        .ok_or_else(|| "does not hold a JSON object".to_owned())?;
    if !root.contains_key("hooks") {
        root.insert("hooks".to_owned(), Value::Object(Map::new()));
    }
    let hooks = lists(settings)?.ok_or("no hooks")?;
    let mut changed = 0;
    let mut other = 0;
    for (event, entry) in &wanted {
        let list = hooks
            .entry((*event).to_owned())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or_else(|| format!("`hooks.{event}` is not a list: not touched"))?;
        let own = commands(entry).next().map(str::to_owned);
        let mut done = false;
        let mut index = 0;
        while index < list.len() {
            let belongs = commands(&list[index]).next().map(str::to_owned) == own;
            if belongs && owner(&list[index], wiring, &ours) == Owner::Ours {
                if done {
                    list.remove(index); // A duplicate of the same entry.
                    changed += 1;
                    continue;
                }
                if list[index] != *entry {
                    list[index] = entry.clone();
                    changed += 1;
                }
                done = true;
            }
            index += 1;
        }
        if !done {
            list.push(entry.clone());
            changed += 1;
        }
    }
    // The earlier format goes, in every event; another volee's stays.
    for entries in hooks.values_mut() {
        if let Some(list) = entries.as_array_mut() {
            let before = list.len();
            list.retain(|entry| owner(entry, wiring, &ours) != Owner::Earlier);
            changed += before - list.len();
            other += list
                .iter()
                .filter(|entry| owner(entry, wiring, &ours) == Owner::OtherVolee)
                .count();
        }
    }
    Ok((changed, other))
}

/// `settings` without volee's entries; returns how many were taken out and
/// how many belong to another volee.
fn without(
    settings: &mut Value,
    wiring: &Wiring,
    only_earlier: bool,
) -> Result<(usize, usize), String> {
    let ours: Vec<String> = expected(wiring)
        .iter()
        .flat_map(|(_, entry)| commands(entry).map(str::to_owned).collect::<Vec<_>>())
        .collect();
    let (mut removed, mut other) = (0, 0);
    let Some(hooks) = lists(settings)? else {
        return Ok((0, 0));
    };
    for (event, entries) in hooks.iter_mut() {
        let list = entries
            .as_array_mut()
            .ok_or_else(|| format!("`hooks.{event}` is not a list: not touched"))?;
        let before = list.len();
        list.retain(|entry| match owner(entry, wiring, &ours) {
            Owner::Earlier => false,
            Owner::Ours => only_earlier,
            _ => true,
        });
        removed += before - list.len();
        other += list
            .iter()
            .filter(|entry| owner(entry, wiring, &ours) == Owner::OtherVolee)
            .count();
    }
    // Lists and an `hooks` left empty by the removal go too; one that was
    // already empty is not volee's to tidy.
    hooks.retain(|_, entries| entries.as_array().is_none_or(|list| !list.is_empty()));
    if hooks.is_empty() && removed > 0 {
        settings.as_object_mut().map(|root| root.remove("hooks"));
    }
    Ok((removed, other))
}

pub(super) fn launch_settings(wiring: &Wiring) -> Value {
    let mut settings = json!({});
    // Merging into an empty document cannot fail.
    let _ = merged(&mut settings, wiring);
    settings
}

/// The file as `setup` would leave it, for a person to read first.
pub(super) fn preview(env: &Env, scope: &Scope, wiring: &Wiring) -> Result<String, String> {
    let file = file(env, scope);
    let mut settings = read(&file).map_err(|problem| format!("{} {problem}", file.display()))?;
    merged(&mut settings, wiring)?;
    serde_json::to_string_pretty(&settings).map_err(|error| error.to_string())
}

pub(super) fn setup(env: &Env, scope: &Scope, wiring: &Wiring, dry_run: bool) -> Outcome {
    let file = file(env, scope);
    let mut outcome = Outcome::bare(Agent::Claude, Some(file.clone()), Change::Nothing);
    let mut settings = match read(&file) {
        Ok(settings) => settings,
        Err(problem) => {
            outcome.change = Change::Skipped(format!("{} {problem}", file.display()));
            return outcome;
        }
    };
    let (changed, other) = match merged(&mut settings, wiring) {
        Ok(counts) => counts,
        Err(problem) => {
            outcome.change = Change::Skipped(format!("{} {problem}", file.display()));
            return outcome;
        }
    };
    outcome.other_volee = other;
    if changed == 0 {
        return outcome;
    }
    outcome.change = Change::Wrote(changed);
    outcome.created_file = !file.exists();
    outcome.created_directory = file.parent().is_some_and(|parent| !parent.exists());
    if !dry_run && let Err(error) = save(&file, &settings) {
        outcome.change = Change::Skipped(format!("cannot write {}: {error}", file.display()));
    }
    outcome
}

pub(super) fn remove(env: &Env, scope: &Scope, wiring: &Wiring, dry_run: bool) -> Outcome {
    take_out(env, scope, wiring, dry_run, false)
}

/// Takes out only the earlier `http` entries of this daemon.
pub(super) fn drop_earlier(env: &Env, scope: &Scope, wiring: &Wiring, dry_run: bool) -> Outcome {
    take_out(env, scope, wiring, dry_run, true)
}

fn take_out(
    env: &Env,
    scope: &Scope,
    wiring: &Wiring,
    dry_run: bool,
    only_earlier: bool,
) -> Outcome {
    let file = file(env, scope);
    let mut outcome = Outcome::bare(Agent::Claude, Some(file.clone()), Change::Nothing);
    if !file.exists() {
        return outcome;
    }
    let mut settings = match read(&file) {
        Ok(settings) => settings,
        Err(problem) => {
            outcome.change = Change::Skipped(format!("{} {problem}", file.display()));
            return outcome;
        }
    };
    let (removed, other) = match without(&mut settings, wiring, only_earlier) {
        Ok(counts) => counts,
        Err(problem) => {
            outcome.change = Change::Skipped(format!("{} {problem}", file.display()));
            return outcome;
        }
    };
    outcome.other_volee = other;
    if removed == 0 {
        return outcome;
    }
    outcome.change = Change::Removed(removed);
    outcome.now_empty = settings.as_object().is_some_and(Map::is_empty);
    if !dry_run && let Err(error) = save(&file, &settings) {
        outcome.change = Change::Skipped(format!("cannot write {}: {error}", file.display()));
    }
    outcome
}

/// Writes `settings` beside `file` and renames it over: a crash never leaves
/// half a settings file. The file's permissions are kept, and a link (Stow)
/// is followed, so that the link stays.
fn save(file: &Path, settings: &Value) -> io::Result<()> {
    let target = real_path(file);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(settings)?;
    text.push('\n');
    let mode = fs::metadata(&target).map_or(0o600, |meta| meta.permissions().mode() & 0o777);
    let temporary = target.with_extension("json.volee-tmp");
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(mode)
        .open(&temporary)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()?;
    drop(out);
    fs::set_permissions(&temporary, fs::Permissions::from_mode(mode))?;
    fs::rename(&temporary, &target)
}
