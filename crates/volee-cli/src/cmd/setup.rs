//! `volee setup`: what volee finds on this machine, printed, then on the
//! person's yes a Claude Code session that proposes a setup. `--detect` only
//! prints. It writes no setting itself; `--detect` starts no daemon.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::{IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use volee_config::with_tilde;
use volee_harness::SystemRunner;
use volee_mux::Vars;
use volee_setup::{Detection, Input, SettingsFile};
use volee_tui::launch::{Exit, SETUP_MODEL, SETUP_NAME, SetupSession, new_session_id};

use super::repos::home;
use crate::connect::paths;
use crate::table::align;
use crate::text::{one_line, printable};

fn look() -> Result<(Input, Detection)> {
    let paths = paths()?;
    let input = Input {
        env: volee_mux::process_env(),
        cwd: std::env::current_dir().context("cannot read the current directory")?,
        config_file: paths.config_file(),
        command: super::name(),
        state_dir: Some(paths.state_dir),
    };
    let found = volee_setup::detect(&input, &SystemRunner);
    Ok((input, found))
}

pub(crate) fn detect(json: bool) -> Result<()> {
    let (_, found) = look()?;
    if json {
        println!("{}", serde_json::to_string_pretty(&found)?);
    } else {
        print!("{}", render(&found, &home()));
    }
    Ok(())
}

/// The variables that move volee's own files.
const PLACE_VARIABLES: &[&str] = &["VOLEE_CONFIG_DIR", "VOLEE_STATE_DIR", "VOLEE_SOCKET"];

/// The program a person types to run this volee: its name when the `PATH`
/// gives this very one, else its path. A wrapper script named as the person
/// calls volee, beside the program, stands for it.
fn program_word(env: &Vars, program: &Path, name: &str) -> String {
    let beside = program.with_file_name(name);
    let ours = if beside.is_file() { &beside } else { program };
    let resolved = |path: &Path| std::fs::canonicalize(path).ok();
    match volee_mux::find_program(name, env) {
        Some(found) if resolved(&found).is_some() && resolved(&found) == resolved(ours) => {
            name.to_owned()
        }
        _ => ours.display().to_string(),
    }
}

/// The words that run the same volee on the same files from another shell: a
/// pane volee proposes a command in does not have the variables of this one.
/// `plain` is the configuration file `word` uses without any of them.
fn typed_words(env: &Vars, word: &str, config_file: &Path, plain: Option<&Path>) -> Vec<String> {
    if plain == Some(config_file) {
        return vec![word.to_owned()];
    }
    let carried: Vec<String> = PLACE_VARIABLES
        .iter()
        .chain([&"VOLEE_COMMAND"])
        .filter_map(|name| env.get(*name).map(|value| format!("{name}={value}")))
        .collect();
    let mut words = Vec::new();
    if !carried.is_empty() {
        words.push("env".to_owned());
        words.extend(carried);
    }
    words.push(word.to_owned());
    words
}

/// `<word> config path` with none of volee's variables: it reads and writes
/// nothing.
fn plain_config_file(env: &Vars, word: &str) -> Option<PathBuf> {
    let program = volee_mux::find_program(word, env).unwrap_or_else(|| PathBuf::from(word));
    let mut command = Command::new(program);
    command.args(["config", "path"]);
    for name in env.keys().filter(|name| name.starts_with("VOLEE_")) {
        command.env_remove(name);
    }
    let output = command.output().ok().filter(|o| o.status.success())?;
    let text = String::from_utf8(output.stdout).ok()?;
    Some(PathBuf::from(text.trim_end_matches('\n')))
}

fn quoted(words: &[String]) -> String {
    words
        .iter()
        .map(|word| volee_mux::shell::quote(word))
        .collect::<Vec<_>>()
        .join(" ")
}

/// How many repositories the offer names.
const NAMED: usize = 5;

/// Some names, or how many more there are.
fn named(names: &[String]) -> String {
    let mut text = names
        .iter()
        .take(NAMED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > NAMED {
        let _ = write!(text, " and {} more", names.len() - NAMED);
    }
    if text.is_empty() {
        "none seen".to_owned()
    } else {
        text
    }
}

/// What was found and what the session may do, before the question.
/// `multiplexer` is the one volee runs in, as people write its name.
fn offer(found: &Detection, multiplexer: Option<&str>, model: &str) -> String {
    let mut out = String::from("volee looked at this machine. Nothing was written.\n\n");
    let claude = &found.claude;
    let mode = claude.permission_mode.as_deref().unwrap_or("not set");
    let version = claude.version.as_deref().unwrap_or("?");
    let repositories: Vec<String> = found.repositories.iter().map(|r| cell(&r.name)).collect();
    line(
        &mut out,
        "  Claude Code",
        &format!("{version} · permission mode {mode}"),
    );
    line(&mut out, "  multiplexer", multiplexer.unwrap_or("none"));
    line(&mut out, "  projects seen", &named(&repositories));
    line(
        &mut out,
        "  sessions",
        &match found.sessions.list.len() {
            0 => "none open".to_owned(),
            count => format!("{count} open"),
        },
    );
    out.push_str(
        "\nNext, a Claude Code session looks for your projects and proposes to list them.\n\n",
    );
    line(&mut out, "  model", model);
    line(
        &mut out,
        "  where",
        &multiplexer.map_or_else(
            || "this terminal".to_owned(),
            |name| format!("a new {name} tab, \"{SETUP_NAME}\""),
        ),
    );
    line(
        &mut out,
        "  it may",
        "read, with your rights; it has no tool to edit files (--disallowedTools)",
    );
    line(
        &mut out,
        "  it asks",
        "before your commands run (--permission-mode manual);",
    );
    line(
        &mut out,
        "",
        "not to look (setup --detect, and reading your home) or to hand",
    );
    line(
        &mut out,
        "",
        "over its list (propose); your own allow rules still apply",
    );
    line(
        &mut out,
        "  it writes",
        "nothing itself: it hands over one list, you read it and say yes",
    );
    line(
        &mut out,
        "  it uses",
        "your Claude account; names and paths above are sent to it",
    );
    out
}

/// The same by hand: the commands, for the projects where a session runs.
fn by_hand(found: &Detection, typed: &str) -> String {
    let paths: Vec<String> = found
        .repositories
        .iter()
        .filter(|repo| repo.sessions > 0 && repo.exists)
        .map(|repo| volee_mux::shell::quote(&printable(&repo.path.display().to_string())))
        .collect();
    let paths = if paths.is_empty() {
        vec!["<repository>".to_owned()]
    } else {
        paths
    };
    let mut out = String::from("No AI. To set volee up by hand:\n\n");
    let _ = writeln!(out, "  {typed} agents setup");
    for path in &paths {
        let _ = writeln!(out, "  {typed} repos add {path}");
    }
    let _ = writeln!(out, "  {typed}");
    out
}

fn supported(found: &Detection) -> Result<()> {
    let claude = &found.claude;
    if claude.supported {
        return Ok(());
    }
    match &claude.version {
        None => bail!("Claude Code is needed: {}", claude.how),
        Some(version) => bail!(
            "Claude Code {version} is too old, {} or later is needed (`claude update`)",
            claude.minimum
        ),
    }
}

/// How the session runs volee, and what a command it proposes starts with.
fn typed_of(input: &Input) -> Result<(String, String)> {
    let env = &input.env;
    let program = std::env::current_exe().context("cannot find this program")?;
    let word = program_word(env, &program, &input.command);
    let typed = quoted(&typed_words(
        env,
        &word,
        &input.config_file,
        plain_config_file(env, &word).as_deref(),
    ));
    Ok((volee_mux::shell::quote(&word), typed))
}

/// The key that leaves the live view, as the person set it.
fn back_key() -> String {
    paths()
        .ok()
        .and_then(|paths| volee_config::Config::load(&paths.config_file(), &home()).ok())
        .and_then(|config| config.view.back)
        .and_then(|back| back.parse::<volee_core::chord::Chord>().ok())
        .unwrap_or_default()
        .to_string()
}

/// The folder the setup session starts in: volee's own, with nothing in it. Claude Code
/// reads the one it starts in without asking, and asks about it once, not once for each
/// place volee is typed in.
fn first_start() -> Result<PathBuf> {
    let folder = paths()?.state_dir.join("first-start");
    std::fs::create_dir_all(&folder)
        .with_context(|| format!("cannot make {}", folder.display()))?;
    Ok(folder)
}

/// The Claude Code found, by its path when it has one.
fn claude_of(input: &Input, found: &Detection) -> String {
    volee_mux::find_program(&found.claude.program, &input.env).map_or_else(
        || found.claude.program.clone(),
        |path| path.display().to_string(),
    )
}

/// The setup session, before anything happens.
fn session(input: Input, found: &Detection, model: String, exit: Exit) -> Result<SetupSession> {
    // A new session starts from nothing: what an earlier one proposed is gone.
    if let Some(state_dir) = &input.state_dir {
        volee_setup::proposal::clear(state_dir);
    }
    let (volee, typed) = typed_of(&input)?;
    let cwd = first_start()?;
    let claude = claude_of(&input, found);
    Ok(SetupSession {
        claude,
        model,
        cwd,
        brief: paths()?
            .state_dir
            .join("briefs")
            .join(format!("setup-{}.md", new_session_id())),
        home: home(),
        volee,
        typed,
        found: volee_tui::launch::inventory(found, &home()),
        env: input.env,
        exit,
    })
}

/// The setup session, asked for from the interface, which holds the terminal:
/// in Claude Code's background, for the interface to open in a terminal of its
/// own (ADRs 0024, 0037).
pub(crate) fn start() -> Result<volee_tui::Launched> {
    let (input, found) = look()?;
    supported(&found)?;
    // `VOLEE_SETUP_MODEL` picks the model of the session opened from the interface
    // (the journeys use a small one).
    let model = std::env::var("VOLEE_SETUP_MODEL")
        .ok()
        .filter(|model| !model.trim().is_empty())
        .unwrap_or_else(|| SETUP_MODEL.to_owned());
    let exit = Exit::InVolee { back: back_key() };
    let done = session(input, &found, model, exit)?.start_background();
    if !done.ok {
        bail!("{}", done.report.lines.join(" "));
    }
    Ok(volee_tui::Launched {
        lines: done.report.lines,
        attach: done.open,
    })
}

/// Claude Code in the folder of that session, for volee's own terminal: it asks there
/// what its background has no terminal to ask in, and the person answers.
pub(crate) fn ask_there() -> Result<volee_tui::Attach> {
    let (input, found) = look()?;
    supported(&found)?;
    Ok(volee_tui::claude_there(
        &claude_of(&input, &found),
        &first_start()?,
    ))
}

/// `volee setup`: shows what was found, asks, then opens the session.
pub(crate) fn open(model: String) -> Result<()> {
    let (input, found) = look()?;
    supported(&found)?;
    let env = input.env.clone();
    let adapters = volee_mux::detect(&home(), &env);
    let here = volee_mux::current(&adapters, &env);
    let multiplexer = here.map(|a| if a.name() == "rex" { "Rex" } else { a.name() });
    let typed = typed_of(&input)?.1;

    print!("{}", offer(&found, multiplexer, &model));
    print!("\nOpen it? [y] yes   [n] the same setup without AI   [q] quit: ");
    std::io::stdout().flush()?;
    if !std::io::stdin().is_terminal() {
        println!();
        bail!("nothing was opened: answer from a terminal");
    }
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    match answer.trim() {
        "y" | "yes" => {}
        "n" | "no" => {
            // The same setup on screens; only the commands where there is no
            // screen to draw them on.
            if std::io::stdout().is_terminal() {
                return super::tui::setup();
            }
            print!("\n{}", by_hand(&found, &typed));
            return Ok(());
        }
        _ => {
            println!("Nothing was opened.");
            return Ok(());
        }
    }

    // The hooks the session proposes post to the daemon, and take effect in
    // sessions already running, this one among them.
    if let Err(error) = super::launch::start_daemon() {
        eprintln!("warning: the daemon did not start: {error:#}");
    }
    let exit = multiplexer.map_or(Exit::Here, |name| Exit::Tab(name.to_owned()));
    let session = session(input, &found, model, exit)?;
    if let Some(multiplexer) = here {
        let done = session.open_tab(multiplexer);
        let text = done.report.lines.join("\n");
        if !done.ok {
            bail!("{text}");
        }
        println!("{}", printable(&text));
        println!(
            "\nvolee follows it and shows what it proposes when it ends (Ctrl+C leaves it running)."
        );
        wait_for_the_session()?;
        validate_proposal()?;
        ask_to_connect()?;
    } else {
        let status = session.run_here().context("cannot start Claude Code")?;
        if !status.success() {
            bail!("Claude Code ended with {status}");
        }
        // The list is written: volee opens by itself, the person has nothing
        // more to type.
        let written = validate_proposal()?;
        ask_to_connect()?;
        if written && std::io::stdout().is_terminal() {
            println!("\nOpening volee…");
            return super::tui::after_setup();
        }
    }
    Ok(())
}

/// Waits, a light look every few seconds, until the setup session has ended.
fn wait_for_the_session() -> Result<()> {
    let mut seen = false;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let (input, _) = look()?;
        let progress = volee_setup::follow(&input, SETUP_NAME, &SystemRunner);
        seen |= progress.session.is_some();
        // The list is shown as soon as it is handed over, as in the setup screens.
        let proposed = progress
            .proposal
            .as_ref()
            .is_some_and(|p| !p.projects.is_empty() || !p.ignore.is_empty());
        if proposed || (seen && matches!(progress.session, None | Some("ended"))) {
            return Ok(());
        }
    }
}

/// What the session proposed, said whole, and written on one yes.
/// Whether it wrote anything.
fn validate_proposal() -> Result<bool> {
    use volee_tui::SetupHost as _;
    let (input, _) = look()?;
    let Some(state_dir) = &input.state_dir else {
        return Ok(false);
    };
    let Some(proposal) = volee_setup::proposal::read(state_dir) else {
        println!("\nThe session proposed no list: nothing was written.");
        return Ok(false);
    };
    let home = home();
    println!("\nThe session proposes:");
    for project in &proposal.projects {
        println!(
            "  list    {}  {}",
            with_tilde(&project.path, &home),
            printable(&project.note)
        );
    }
    for project in &proposal.ignore {
        println!(
            "  ignore  {}  {}",
            with_tilde(&project.path, &home),
            printable(&project.note)
        );
    }
    for line in &proposal.roles {
        println!(
            "  role    {}  {}  {}",
            line.session,
            role_words(line),
            printable(&line.note)
        );
    }
    if proposal.projects.is_empty() && proposal.ignore.is_empty() {
        // Roles are recorded on volee's own screen, one Enter there: nothing
        // is written here.
        println!("\nThe roles are validated next, on volee's screen: nothing is written yet.");
        return Ok(true);
    }
    print!("\nWrite this? [Enter] yes   [n] nothing: ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if !matches!(answer.trim(), "" | "y" | "yes") {
        println!("Nothing was written.");
        return Ok(false);
    }
    let host = super::setup_host::Host::new(paths()?, super::name());
    for project in &proposal.projects {
        match host.add_repository(&project.path) {
            Ok(said) => println!("{said}"),
            Err(why) => println!("not listed: {why}"),
        }
    }
    for project in &proposal.ignore {
        match host.ignore_project(&project.path, &project.note) {
            Ok(said) => println!("{said}"),
            Err(why) => println!("not ignored: {why}"),
        }
    }
    // The roles are validated on the interface's own screen, next: they stay
    // in the file until then.
    if proposal.roles.is_empty() {
        volee_setup::proposal::clear(state_dir);
    } else {
        println!(
            "\n{} role(s) proposed for your sessions: volee shows them next, one Enter validates.",
            proposal.roles.len()
        );
        let roles_only = volee_setup::proposal::Proposal {
            roles: proposal.roles,
            ..Default::default()
        };
        if let Err(why) = volee_setup::proposal::write(state_dir, &roles_only) {
            println!("cannot keep the roles: {why}");
        }
    }
    Ok(true)
}

/// Whether an answer to "Enter yes, n no" is a yes: only an empty line,
/// `y` or `yes`. Anything else, a typo included, writes nothing.
fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes")
}

/// The question that comes before any write into the account's Claude Code
/// settings, same rule as the tick of the guided start: no yes, nothing written.
fn connect_question(file: Option<&Path>, home: &Path) -> String {
    format!(
        "\nConnect Claude Code to volee?\n  volee adds its own hooks to {}: sessions you already run take them at\n  their next turn, and `volee agents remove` takes them out.\n",
        file.map_or_else(|| "its settings".to_owned(), |file| with_tilde(file, home))
    )
}

/// Asks to connect Claude Code, and writes only on a yes.
fn ask_to_connect() -> Result<()> {
    use volee_tui::SetupHost as _;
    let host = super::setup_host::Host::new(paths()?, super::name());
    let links = match host.agents_status() {
        Ok(links) if !links.is_empty() => links,
        // Nothing to connect, or no way to tell: nothing is written.
        _ => return Ok(()),
    };
    if links.iter().all(|link| link.connected) {
        println!("\nClaude Code is connected to volee already.");
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        println!("\nNothing was written to Claude Code's settings: answer from a terminal.");
        return Ok(());
    }
    let home = home();
    print!("{}", connect_question(links[0].file.as_deref(), &home));
    print!("[Enter] yes   [n] no: ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if !is_yes(&answer) {
        println!(
            "Nothing was written to Claude Code's settings. `{} agents setup` does it later.",
            super::name()
        );
        return Ok(());
    }
    match host.agents_setup() {
        Ok(said) => println!("{said}"),
        Err(why) => println!("not connected: {why}"),
    }
    Ok(())
}

/// A name or a path as a table cell: they come from the machine.
fn cell(text: &str) -> String {
    one_line(text).into_owned()
}

/// One line of the head: its label, then what was found.
fn line(out: &mut String, label: &str, text: &str) {
    // Writing to a `String` cannot fail.
    let _ = writeln!(out, "{label:<14} {}", printable(text));
}

fn render(found: &Detection, home: &Path) -> String {
    let mut out = String::from("Read only: nothing was written, no AI was used.\n\n");
    machine(&mut out, found, home);
    ais(&mut out, found);
    sessions(&mut out, found, home);
    repositories(&mut out, found, home);
    if !found.problems.is_empty() {
        let _ = writeln!(out, "\nNOT READ");
        for problem in &found.problems {
            let _ = writeln!(out, "  {}", printable(problem));
        }
    }
    out
}

/// Claude Code, the multiplexer, the tools and volee's configuration.
fn machine(out: &mut String, found: &Detection, home: &Path) {
    let claude = &found.claude;
    match &claude.version {
        None => line(out, "Claude Code", &format!("MISSING: {}", claude.how)),
        Some(version) if !claude.supported => line(
            out,
            "Claude Code",
            &format!(
                "{version}  ({}): too old, {} or later is needed (`claude update`)",
                claude.how, claude.minimum
            ),
        ),
        Some(version) => line(out, "Claude Code", &format!("{version}  ({})", claude.how)),
    }
    let mode = claude.permission_mode.as_deref().map_or_else(
        || "not set".to_owned(),
        |mode| {
            if mode == "auto" {
                "auto, so permission requests are rare".to_owned()
            } else {
                mode.to_owned()
            }
        },
    );
    line(
        out,
        "",
        &format!("permission mode: {mode}  (permissions.defaultMode in ~/.claude/settings.json)"),
    );
    let multiplexers: Vec<_> = found
        .multiplexers
        .iter()
        .filter(|m| m.runs_in || m.installed)
        .collect();
    if multiplexers.is_empty() {
        line(out, "multiplexer", "none found");
    }
    for (index, m) in multiplexers.iter().enumerate() {
        let label = if index == 0 { "multiplexer" } else { "" };
        let here = if m.runs_in { ", volee runs in it" } else { "" };
        line(out, label, &format!("{}{here}  ({})", m.name, m.how));
    }
    let tools: Vec<String> = found
        .tools
        .iter()
        .map(|tool| match (&tool.version, tool.found) {
            (Some(version), _) => format!("{} {version}", tool.name),
            (None, true) => tool.name.clone(),
            (None, false) => format!("{} not found", tool.name),
        })
        .collect();
    line(out, "tools", &format!("{}  (PATH)", tools.join(" · ")));
    let editors: Vec<String> = found
        .editors
        .iter()
        .map(|editor| {
            if editor.found {
                editor.name.clone()
            } else {
                format!("{} not found", editor.name)
            }
        })
        .collect();
    let editors = if editors.is_empty() {
        "none found".to_owned()
    } else {
        editors.join(" · ")
    };
    line(out, "editors", &editors);
    let configuration = &found.configuration;
    let file = with_tilde(Path::new(&configuration.file), home);
    line(
        out,
        "configuration",
        &if configuration.exists {
            file
        } else {
            format!("{file}: not there, defaults are used")
        },
    );
    line(
        out,
        "your hooks",
        &format!(
            "{}  (~/.claude/settings.json)",
            hooks_summary(std::slice::from_ref(&found.user_settings))
        ),
    );
}

fn sessions(out: &mut String, found: &Detection, home: &Path) {
    let sessions = &found.sessions;
    let _ = writeln!(out, "\nSESSIONS ALREADY OPEN  ({})", sessions.how);
    if let Some(problem) = &sessions.problem {
        let _ = writeln!(out, "  not listed: {}", printable(problem));
    } else if sessions.list.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        let mut rows = vec![["NAME", "DIRECTORY", "STATUS", "VOLEE'S HOOKS"].map(str::to_owned)];
        for session in &sessions.list {
            rows.push([
                cell(session.name.as_deref().unwrap_or("-")),
                cell(&with_tilde(Path::new(&session.directory), home)),
                session.status.to_owned(),
                session.hooks.to_owned(),
            ]);
        }
        out.push_str(&align(&rows));
    }
}

fn repositories(out: &mut String, found: &Detection, home: &Path) {
    let _ = writeln!(out, "\nPROJECTS");
    if found.repositories.is_empty() {
        let _ = writeln!(out, "  none seen");
    } else {
        let mut rows =
            vec![["NAME", "PATH", "LISTED IN", "AIS", "SEEN BECAUSE"].map(str::to_owned)];
        for repo in &found.repositories {
            rows.push([
                cell(&repo.name),
                cell(&with_tilde(&repo.path, home)),
                repo.listed_in.unwrap_or("-").to_owned(),
                if repo.ais.is_empty() {
                    "-".to_owned()
                } else {
                    repo.ais.join(", ")
                },
                cell(&repo.seen.join(", ")),
            ]);
        }
        out.push_str(&align(&rows));
    }
}

/// The coding AIs seen, with what volee does with each.
fn ais(out: &mut String, found: &Detection) {
    let _ = writeln!(out, "\nAIS");
    let mut rows = vec![["NAME", "INSTALLED", "VOLEE", "MARKS IN", "WORKED IN"].map(str::to_owned)];
    for ai in &found.ais {
        rows.push([
            ai.name.to_owned(),
            if ai.installed { "yes" } else { "no" }.to_owned(),
            ai.why_not
                .clone()
                .unwrap_or_else(|| "works with it".to_owned()),
            format!("{} projects", ai.projects),
            format!("{} places", ai.history),
        ]);
    }
    out.push_str(&align(&rows));
}

/// `volee's (port 47835), 2 others`.
fn hooks_summary(files: &[SettingsFile]) -> String {
    let mut parts = Vec::new();
    let posted: BTreeSet<u16> = files
        .iter()
        .flat_map(|file| file.volee_ports.iter().copied())
        .collect();
    if files.iter().any(|file| file.volee > 0) {
        let listed: Vec<String> = posted.iter().map(u16::to_string).collect();
        parts.push(format!("volee's (port {})", listed.join(", ")));
    }
    let others: usize = files.iter().map(|file| file.others).sum();
    if others > 0 {
        parts.push(format!(
            "{others} other{}",
            if others == 1 { "" } else { "s" }
        ));
    }
    if files.iter().any(|file| file.problem.is_some()) {
        parts.push("unreadable".to_owned());
    }
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join(", ")
    }
}

/// A proposed role in a few words: `worker of shop`.
fn role_words(line: &volee_setup::roles::RoleLine) -> String {
    match &line.under {
        Some(mission) => format!("{} of {mission}", line.role.word()),
        None => line.role.word().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_proposed_role_is_said_in_a_few_words() {
        use volee_setup::roles::{Role, RoleLine, Source};
        let line = |role, under: Option<&str>| RoleLine {
            session: "x".to_owned(),
            id: None,
            unsure: false,
            harness: String::new(),
            role,
            under: under.map(str::to_owned),
            source: Source::Ai,
            note: String::new(),
        };
        assert_eq!(
            role_words(&line(Role::Worker, Some("shop"))),
            "worker of shop"
        );
        assert_eq!(role_words(&line(Role::Alone, None)), "on its own");
    }

    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    fn executable(path: &Path) {
        fs::write(path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn only_an_enter_or_a_yes_connects() {
        for yes in ["", "\n", "y", "Yes", " yes "] {
            assert!(is_yes(yes), "{yes:?}");
        }
        for no in ["n", "no", "q", "yep", "x"] {
            assert!(!is_yes(no), "{no:?}");
        }
    }

    #[test]
    fn the_question_names_the_file_and_the_way_back() {
        let text = connect_question(Some(Path::new("/h/.claude/settings.json")), Path::new("/h"));
        assert!(text.contains("Connect Claude Code to volee?"));
        assert!(text.contains("~/.claude/settings.json"));
        assert!(text.contains("agents remove"));
    }

    #[test]
    fn the_typed_program_is_this_one_or_its_wrapper() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, other) = (dir.path().join("mine"), dir.path().join("other"));
        fs::create_dir_all(&mine).unwrap();
        fs::create_dir_all(&other).unwrap();
        let program = mine.join("volee");
        executable(&program);
        executable(&other.join("volee"));
        let path = |dir: &Path| Vars::from([("PATH".to_owned(), dir.display().to_string())]);
        assert_eq!(program_word(&path(&mine), &program, "volee"), "volee");
        // Another volee is first on the PATH: the name would run it.
        assert_eq!(
            program_word(&path(&other), &program, "volee"),
            program.display().to_string()
        );
        let wrapper = mine.join("tower");
        executable(&wrapper);
        assert_eq!(program_word(&path(&mine), &program, "tower"), "tower");
        assert_eq!(
            program_word(&path(&other), &program, "tower"),
            wrapper.display().to_string()
        );
    }

    #[test]
    fn a_proposed_command_keeps_the_directories_of_this_shell() {
        let env = Vars::from([
            ("VOLEE_CONFIG_DIR".to_owned(), "/trial/config".to_owned()),
            ("VOLEE_STATE_DIR".to_owned(), "/trial/state".to_owned()),
            ("VOLEE_LOG".to_owned(), "debug".to_owned()),
        ]);
        let file = Path::new("/trial/config/config.lua");
        let usual = Path::new("/home/ada/.config/volee/config.lua");
        assert_eq!(
            typed_words(&env, "volee", file, Some(usual)),
            [
                "env",
                "VOLEE_CONFIG_DIR=/trial/config",
                "VOLEE_STATE_DIR=/trial/state",
                "volee"
            ]
        );
        // A wrapper that finds the same files needs none of them.
        assert_eq!(typed_words(&env, "volee", file, Some(file)), ["volee"]);
    }

    fn found() -> Detection {
        let dir = tempfile::tempdir().unwrap();
        let input = Input {
            env: Vars::from([("HOME".to_owned(), dir.path().display().to_string())]),
            cwd: dir.path().to_owned(),
            config_file: dir.path().join("config.lua"),
            command: "volee".to_owned(),
            state_dir: None,
        };
        volee_setup::detect(&input, &SystemRunner)
    }

    #[test]
    fn the_offer_says_where_the_session_opens_and_what_it_may_do() {
        let found = found();
        let tab = offer(&found, Some("Rex"), "sonnet");
        assert!(tab.contains("a new Rex tab, \"volee setup\""), "{tab}");
        assert!(tab.contains("one list, you read it and say yes"), "{tab}");
        assert!(tab.contains("it has no tool to edit files"), "{tab}");
        let alone = offer(&found, None, "haiku");
        assert!(alone.contains("this terminal"), "{alone}");
        assert!(alone.contains("one list"), "{alone}");
        assert!(alone.contains("haiku"), "{alone}");
    }

    #[test]
    fn without_ai_the_commands_are_printed() {
        let text = by_hand(&found(), "volee");
        assert!(text.contains("volee agents setup"), "{text}");
        assert!(text.contains("volee repos add <repository>"), "{text}");
        assert!(!text.contains("doctor"), "{text}");
    }

    #[test]
    fn many_repositories_are_counted() {
        let names: Vec<String> = (0..7).map(|n| format!("r{n}")).collect();
        assert_eq!(named(&names), "r0, r1, r2, r3, r4 and 2 more");
        assert_eq!(named(&[]), "none seen");
    }
}
