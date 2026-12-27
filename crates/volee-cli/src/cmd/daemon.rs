//! `volee daemon run | start | stop | status`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use volee_core::harness::HarnessKind;
use volee_core::time::Elapsed;
use volee_daemon::{Clock, Config, Daemon, EvidenceSources, LockHolder, SystemClock, lock_holder};
use volee_git::{GhCli, GitCli};
use volee_harness::{ClaudeCode, Harness};
use volee_proto::client::{Client, ClientError};
use volee_proto::methods::{Empty, ForgeStatus, HarnessStatus, Shutdown, Status, StatusParams};
use volee_proto::paths::Paths;
use volee_proto::ui::{UiAgent, UiSubscribe};

use crate::connect::{paths, spawn_daemon, wait_for_daemon};

/// Runs the daemon in the foreground until it is stopped.
pub(crate) async fn run() -> Result<()> {
    init_logging();
    let paths = paths()?;
    std::fs::create_dir_all(&paths.state_dir)
        .with_context(|| format!("cannot create {}", paths.state_dir.display()))?;
    // First: what follows chooses and writes the port for the hooks.
    let lock = Daemon::lock(&paths)
        .await
        .context("the daemon did not start")?;
    let (harness, status) = detect_claude_code().await;
    if harness.is_some() {
        tracing::info!(version = ?status.version, "using Claude Code");
    } else {
        tracing::warn!(detail = ?status.detail, "Claude Code is not available");
    }
    let evidence = EvidenceSources {
        git: Some(Arc::new(GitCli::new())),
        // `gh` is optional: without it (or signed out), pull requests are
        // not looked up and `volee daemon status` says why.
        forge: Some(Arc::new(GhCli::new())),
        programs: volee_mux::programs::read_machine,
        settings: settings(&paths),
        ui: ui_files(&paths),
        notifier: settings(&paths)
            .notifications
            .enabled
            .then(volee_daemon::Notifier::system),
        chime: Some(chime(&paths)),
        ..EvidenceSources::default()
    };
    let hook_server = hook_server(&paths)?;
    let poll_interval = Duration::from_secs(settings(&paths).agents.poll_interval);
    let database = paths.database();
    let config = Config {
        paths,
        clock: Arc::new(SystemClock),
        harnesses: vec![status],
        harness,
        evidence,
        hook_server: Some(hook_server),
        agents_view: Some(volee_daemon::AgentsViewConfig {
            poll_interval,
            database,
        }),
    };
    Daemon::run(config, lock)
        .await
        .context("the daemon stopped with an error")
}

/// Claude Code's transcripts and the external agent registry, both read only.
fn ui_files(paths: &Paths) -> volee_daemon::UiFiles {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let projects = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| home.map(|home| home.join(".claude")))
        .map(|dir| dir.join("projects"));
    volee_daemon::UiFiles {
        projects,
        external_registry: external_registry(&|name| std::env::var_os(name)),
        roles_file: Some(paths.state_dir.join(volee_proto::roles::FILE)),
        // Set by the daemon, which knows the port it listens on.
        hook_port: None,
    }
}

/// The registry of rex-cockpit, read and never written, that links the leads
/// and missions it launched. `VOLEE_AGENT_REGISTRY` names another file and
/// wins; else the file rex-cockpit keeps in its state directory
/// (`REX_COCKPIT_STATE`, or `REX_COCKPIT_STATE_DIR`/agents.json, or
/// `~/.local/state/rex-cockpit/agents.json`). A file that is not there links
/// nobody.
fn external_registry(var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    set("VOLEE_AGENT_REGISTRY")
        .or_else(|| set("REX_COCKPIT_STATE"))
        .or_else(|| set("REX_COCKPIT_STATE_DIR").map(|dir| dir.join("agents.json")))
        .or_else(|| set("HOME").map(|home| home.join(".local/state/rex-cockpit/agents.json")))
}

/// Where the daemon receives Claude Code's `http` hooks: the configured port
/// on the loopback interface, with the per-install token.
fn hook_server(paths: &Paths) -> Result<volee_daemon::HookServerConfig> {
    let token = crate::hook_token::read_or_create(&paths.hook_token_file())
        .with_context(|| format!("cannot read {}", paths.hook_token_file().display()))?;
    let hooks = settings(paths).hooks;
    let port = volee_config::hook_port::resolve(
        &hooks,
        &paths.state_dir,
        volee_config::hook_port::Asker::Daemon,
    )?;
    tracing::info!(port = port.port, "hook port: {}", port.why());
    // For `volee hook`, which finds the daemon of its home from this.
    let listening = paths.state_dir.join(super::hook::LISTENING_FILE);
    std::fs::write(&listening, format!("{}\n", port.port))
        .with_context(|| format!("cannot write {}", listening.display()))?;
    Ok(volee_daemon::HookServerConfig {
        addr: std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, port.port)),
        token,
        database: paths.database(),
        hold: volee_daemon::HoldSettings {
            permission_timeout: Duration::from_secs(hooks.permission_timeout),
            question_timeout: Duration::from_secs(hooks.question_timeout()),
        },
    })
}

/// Finds Claude Code and checks that its version has what volee needs.
async fn detect_claude_code() -> (Option<Arc<dyn Harness>>, HarnessStatus) {
    let claude = ClaudeCode::default();
    let probed = tokio::task::spawn_blocking(move || {
        let capabilities = claude.capabilities();
        (claude, capabilities)
    })
    .await;
    let mut status = HarnessStatus {
        kind: HarnessKind::ClaudeCode,
        available: false,
        version: None,
        detail: None,
    };
    match probed {
        Ok((claude, Ok(capabilities))) => {
            status.available = true;
            status.version = Some(capabilities.version.to_string());
            (Some(Arc::new(claude)), status)
        }
        Ok((_, Err(error))) => {
            status.detail = Some(error.to_string());
            (None, status)
        }
        Err(error) => {
            status.detail = Some(format!("checking Claude Code failed: {error}"));
            (None, status)
        }
    }
}

/// Starts the daemon in the background unless it already runs.
pub(crate) async fn start() -> Result<()> {
    let paths = paths()?;
    if Client::connect(&paths.socket).await.is_ok() {
        println!("The volee daemon is already running.");
        return Ok(());
    }
    spawn_daemon(&paths)?;
    wait_for_daemon(&paths).await?;
    println!("Started the volee daemon.");
    Ok(())
}

/// Asks the running daemon to stop.
pub(crate) async fn stop() -> Result<()> {
    let paths = paths()?;
    let Some(client) = listening(&paths).await? else {
        return Ok(());
    };
    // The daemon of volee 0.18 speaks protocol 1 and takes the same request
    // to stop: ask what listens first. Protocol 0 asks without comparing.
    let status = client
        .call::<Status>(StatusParams { protocol: 0 })
        .await
        .context("the daemon did not say what it is, so it was not stopped")?;
    if status.protocol < 2 {
        bail!(
            "a volee {} daemon listens on {} (pid {}): it was not stopped. Unset VOLEE_SOCKET so \
             that volee uses its own socket, or stop that daemon with the volee that started it",
            status.version,
            paths.socket.display(),
            status.pid
        );
    }
    match client.call::<Shutdown>(Empty {}).await {
        // Told to stop, a daemon may close before its answer leaves: 0.25 and earlier
        // do. Only the end of its process says that it stopped.
        Ok(Empty {}) | Err(ClientError::Closed) => {}
        Err(error) => return Err(error.into()),
    }
    gone(status.pid).await?;
    println!("Stopped the volee daemon.");
    if followed(&paths).await {
        println!("Another one runs already: a command of volee, such as an agent's, starts it.");
    }
    Ok(())
}

/// How long `daemon stop` waits for the daemon to be gone.
const GONE_WITHIN: Duration = Duration::from_secs(120);

/// The daemon to stop. When none listens, one may still finish what it was
/// doing after an earlier stop: this waits until it is gone and says so.
async fn listening(paths: &Paths) -> Result<Option<Client>> {
    let asked = tokio::time::Instant::now();
    let mut said = false;
    loop {
        if let Ok(client) = Client::connect(&paths.socket).await {
            return Ok(Some(client));
        }
        let LockHolder::Daemon(pid) = lock_holder(paths) else {
            if said {
                println!("Stopped the volee daemon.");
            } else {
                println!("The volee daemon is not running.");
            }
            return Ok(None);
        };
        let who = pid.map_or("pid unknown".to_owned(), |pid| format!("pid {pid}"));
        if asked.elapsed() >= GONE_WITHIN {
            bail!("the daemon takes no request, but still runs ({who}): {FINISHES}");
        }
        if !said {
            said = true;
            println!(
                "The daemon takes no request any more and finishes what it was doing ({who})..."
            );
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Whether another daemon takes over: one that waited has the lock within
/// moments.
async fn followed(paths: &Paths) -> bool {
    for _ in 0..10 {
        if lock_holder(paths) != LockHolder::Nobody {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

const FINISHES: &str = "it finishes something, such as a merge. Do not install or copy anything \
    before it is gone";

/// Waits until the daemon that was told to stop is gone: it takes no request
/// any more, but may still finish something, such as a merge.
async fn gone(pid: u32) -> Result<()> {
    let asked = tokio::time::Instant::now();
    let mut said = false;
    while alive(pid) {
        if asked.elapsed() >= GONE_WITHIN {
            bail!(
                "the daemon was told to stop and takes no request any more, but pid {pid} still \
                 runs after {} s: {FINISHES}",
                GONE_WITHIN.as_secs()
            );
        }
        if !said && asked.elapsed() >= Duration::from_secs(2) {
            said = true;
            println!("It finishes what it was doing (pid {pid})...");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(())
}

/// Whether a process is still there: a dead one not yet waited for is not.
/// When `ps` does not answer, nothing says that it is gone.
fn alive(pid: u32) -> bool {
    let asked = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output();
    asked.map_or(true, |out| {
        let stat = String::from_utf8_lossy(&out.stdout);
        let stat = stat.trim();
        if stat.is_empty() {
            out.status.code() != Some(1)
        } else {
            !stat.starts_with('Z')
        }
    })
}

/// Prints whether the daemon runs, without starting it.
pub(crate) async fn status() -> Result<()> {
    let paths = paths()?;
    let Ok(client) = Client::connect(&paths.socket).await else {
        println!(
            "The volee daemon is not running. Start it with `{} daemon start`.",
            super::name()
        );
        return Ok(());
    };
    let status = client
        .call::<Status>(StatusParams {
            protocol: volee_proto::PROTOCOL_VERSION,
        })
        .await?;
    let uptime = Elapsed::between(status.started_at, SystemClock.now());
    println!(
        "{} daemon {} (pid {}), up {uptime}",
        super::name(),
        status.version,
        status.pid
    );
    println!("  agents   {}", agents_line(listed_agents(client).await));
    println!(
        "  events   {}",
        events_line(stored_events(&paths.database()))
    );
    println!("  socket   {}", paths.socket.display());
    println!("  database {}", paths.database().display());
    if let Some(why) = &status.config_unread {
        println!(
            "  config   not used: {}",
            crate::text::printable(&why.replace('\n', "\n           "))
        );
        println!(
            "           The defaults apply, but no history is erased. Fix it (`{0} config \
             check`), then `{0} daemon stop` and `{0} daemon start`.",
            super::name()
        );
    }
    for harness in &status.harnesses {
        if harness.available {
            let version = harness.version.as_deref().unwrap_or("unknown version");
            println!("  harness  {} {version}, available", harness.kind);
        } else {
            // The interface sends people here when it cannot use Claude
            // Code: say why, such as not found or too old.
            let reason = harness.detail.as_deref().unwrap_or("unknown reason");
            println!("  harness  {} unavailable: {reason}", harness.kind);
        }
    }
    println!("  forge    {}", forge_line(status.forge.as_ref()));
    Ok(())
}

/// The agents `volee ls` lists: what the daemon sees now.
async fn listed_agents(client: Client) -> Result<Vec<UiAgent>> {
    let snapshot = client.call::<UiSubscribe>(Empty {}).await?;
    Ok(volee_tui::list::listed(&snapshot))
}

/// The hook events in the database, read as `volee events` reads them.
fn stored_events(database: &Path) -> Result<u64> {
    if !database.exists() {
        return Ok(0);
    }
    Ok(volee_store::Store::open(database)?.hook_event_count()?)
}

fn agents_line(agents: Result<Vec<UiAgent>>) -> String {
    match agents {
        Ok(agents) if agents.is_empty() => "none".to_owned(),
        Ok(agents) => {
            let ended = agents.iter().filter(|agent| !agent.alive).count();
            let running = agents.len() - ended;
            if ended == 0 {
                format!("{running} running")
            } else {
                format!("{running} running, {ended} ended")
            }
        }
        Err(error) => format!("not listed: {error}"),
    }
}

fn events_line(events: Result<u64>) -> String {
    match events {
        Ok(0) => "no hook event stored".to_owned(),
        Ok(1) => "1 hook event stored".to_owned(),
        Ok(count) => format!("{count} hook events stored"),
        Err(error) => format!("not counted: {error:#}"),
    }
}

/// What the `forge` line of `volee daemon status` says.
///
/// The daemon checks `gh` in the background once it starts, and reports
/// nothing until then: say so, so that a status asked right after
/// `volee daemon start` does not read as "no forge". The daemon that
/// `volee daemon start` runs always has `gh` as its forge.
fn forge_line(forge: Option<&ForgeStatus>) -> String {
    let Some(forge) = forge else {
        return "gh not checked yet, ask again in a few seconds".to_owned();
    };
    if forge.available {
        let version = forge.version.as_deref().unwrap_or("unknown version");
        format!("{} {version}, available", forge.program)
    } else {
        let reason = forge.detail.as_deref().unwrap_or("unknown reason");
        format!("{} unavailable: {reason}", forge.program)
    }
}

/// The person's configuration (repository names and base branches), or the
/// defaults when it cannot be read: the daemon must start even when the file
/// has a mistake, which `volee config check` explains. It then erases no
/// history, and `volee daemon status` says so.
fn settings(paths: &Paths) -> volee_config::Config {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    if let Some(legacy) = volee_config::legacy_file(&paths.config_dir) {
        tracing::warn!("{}", volee_config::legacy_warning(&legacy, &super::name()));
    }
    volee_config::Config::load(&paths.config_file(), &home).unwrap_or_else(|error| {
        tracing::warn!(%error, "ignoring the configuration file");
        volee_config::Config::instead_of(&paths.config_file(), &home, &error)
    })
}

/// The daemon's sound: it reads `config.lua` and `sound.json` at each sound,
/// so that a change made with `volee sound set` or in the interface applies
/// without a restart.
fn chime(paths: &Paths) -> volee_daemon::Chime {
    let config_file = paths.config_file();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let read_home = home.clone();
    volee_daemon::Chime::system(
        move || volee_sound::Settings::load(&config_file, &read_home),
        home,
    )
}

fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_env("VOLEE_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gh(available: bool, version: Option<&str>, detail: Option<&str>) -> ForgeStatus {
        ForgeStatus {
            program: "gh".to_owned(),
            available,
            version: version.map(str::to_owned),
            detail: detail.map(str::to_owned),
        }
    }

    #[test]
    fn the_registry_of_rex_cockpit_is_found_by_itself_and_the_variable_overrides_it() {
        let with = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect();
            external_registry(&|name| {
                pairs
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| OsString::from(v))
            })
        };
        assert_eq!(with(&[]), None);
        assert_eq!(
            with(&[("HOME", "/h")]),
            Some(PathBuf::from("/h/.local/state/rex-cockpit/agents.json"))
        );
        assert_eq!(
            with(&[("HOME", "/h"), ("REX_COCKPIT_STATE_DIR", "/s")]),
            Some(PathBuf::from("/s/agents.json"))
        );
        assert_eq!(
            with(&[
                ("REX_COCKPIT_STATE_DIR", "/s"),
                ("REX_COCKPIT_STATE", "/f.json")
            ]),
            Some(PathBuf::from("/f.json"))
        );
        assert_eq!(
            with(&[("HOME", "/h"), ("VOLEE_AGENT_REGISTRY", "/x/agents.json")]),
            Some(PathBuf::from("/x/agents.json"))
        );
        assert_eq!(with(&[("VOLEE_AGENT_REGISTRY", "")]), None);
    }

    #[test]
    fn a_forge_not_checked_yet_says_so() {
        assert_eq!(
            forge_line(None),
            "gh not checked yet, ask again in a few seconds"
        );
    }

    #[test]
    fn status_counts_the_listed_agents_and_the_stored_events() {
        let agent = |alive| UiAgent {
            alive,
            ..UiAgent::default()
        };
        assert_eq!(agents_line(Ok(Vec::new())), "none");
        assert_eq!(agents_line(Ok(vec![agent(true)])), "1 running");
        assert_eq!(
            agents_line(Ok(vec![agent(true), agent(false), agent(true)])),
            "2 running, 1 ended"
        );
        assert_eq!(
            agents_line(Err(anyhow::anyhow!("no Claude Code"))),
            "not listed: no Claude Code"
        );
        assert_eq!(events_line(Ok(0)), "no hook event stored");
        assert_eq!(events_line(Ok(1)), "1 hook event stored");
        assert_eq!(events_line(Ok(71)), "71 hook events stored");
    }

    #[test]
    fn an_available_forge_shows_its_version() {
        let forge = gh(true, Some("2.103.3"), None);
        assert_eq!(forge_line(Some(&forge)), "gh 2.103.3, available");
    }

    #[test]
    fn an_unavailable_forge_says_why() {
        let forge = gh(false, None, Some("gh is not installed"));
        assert_eq!(
            forge_line(Some(&forge)),
            "gh unavailable: gh is not installed"
        );
    }
}
