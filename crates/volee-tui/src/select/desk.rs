//! What happens to a selection outside volee: it goes to the clipboard of
//! the machine the person sits at, and a web address to their browser.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use volee_config::{MouseSettings, split_command};

/// How long a program may take to accept a text or an address.
const PATIENCE: Duration = Duration::from_secs(3);

type Env = BTreeMap<String, String>;

/// How a text reaches the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// A program that reads it on its standard input.
    Program(Vec<String>),
    /// tmux, which gives it to the terminal it is shown in: it ignores the
    /// sequence itself when a program in a pane writes it.
    Tmux,
    /// An OSC 52 sequence to the terminal volee runs in.
    Terminal,
}

/// What became of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Done {
    /// To say in the bottom line.
    Said(String),
    /// To write to the terminal, by the thread that draws, and what to say.
    Write(String, String),
}

fn set(env: &Env, name: &str) -> bool {
    env.get(name).is_some_and(|value| !value.is_empty())
}

/// Whether the person is on another machine than volee. `tmux` is what tmux
/// says of its last client: a pane keeps the variables it was born with.
pub(super) fn remote(env: &Env, tmux: Option<bool>) -> bool {
    tmux.unwrap_or_else(|| {
        ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"]
            .iter()
            .any(|name| set(env, name))
    })
}

/// The way to the clipboard, given which programs there are.
pub(super) fn way(
    chosen: Option<&str>,
    env: &Env,
    remote: bool,
    there: &dyn Fn(&str) -> bool,
) -> Result<Way, String> {
    let terminal = if set(env, "TMUX") {
        Way::Tmux
    } else {
        Way::Terminal
    };
    match chosen {
        Some("terminal") => return Ok(terminal),
        Some(command) => return words(command, "mouse.copy").map(Way::Program),
        None if remote => return Ok(terminal),
        None => {}
    }
    let (wayland, x11) = (set(env, "WAYLAND_DISPLAY"), set(env, "DISPLAY"));
    let known: [(bool, &[&str]); 5] = [
        (true, &["pbcopy"]),
        (wayland, &["wl-copy"]),
        (x11, &["xclip", "-selection", "clipboard"]),
        (x11, &["xsel", "--clipboard", "--input"]),
        // Windows' own, from a Linux inside it.
        (set(env, "WSL_DISTRO_NAME"), &["clip.exe"]),
    ];
    let found = known
        .iter()
        .find(|(applies, argv)| *applies && there(argv[0]));
    Ok(found.map_or(terminal, |(_, argv)| {
        Way::Program(argv.iter().map(|word| (*word).to_owned()).collect())
    }))
}

fn words(command: &str, setting: &str) -> Result<Vec<String>, String> {
    let words = split_command(command).map_err(|why| format!("{setting}: {why}"))?;
    if words.is_empty() {
        return Err(format!("{setting} is empty"));
    }
    Ok(words)
}

/// Runs `argv` with `input`, no shell and none of what it prints. A program
/// that stays behind to serve the clipboard, as `xclip` does, is not waited
/// for: only the one started is.
fn run(argv: &[String], input: &str) -> Result<(), String> {
    let program = &argv[0];
    let mut child = Command::new(program)
        .args(&argv[1..])
        // Without it `pbcopy` reads anything but UTF-8 in a bare environment.
        .env("LC_CTYPE", "UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    let stdin = child.stdin.take();
    let input = input.to_owned();
    // Aside: a program that reads nothing would hold a long text for ever.
    thread::spawn(move || stdin.map(|mut stdin| stdin.write_all(input.as_bytes())));
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("{program} failed ({status})")),
            Ok(None) if started.elapsed() < PATIENCE => thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} did not answer"));
            }
            Err(error) => return Err(format!("{program}: {error}")),
        }
    }
}

/// The OSC 52 sequence that gives `text` to the terminal's clipboard.
pub(super) fn sequence(text: &str) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut coded = String::with_capacity(text.len().div_ceil(3) * 4);
    for chunk in text.as_bytes().chunks(3) {
        let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let three = byte(0) << 16 | byte(1) << 8 | byte(2);
        for digit in 0..4 {
            coded.push(if digit <= chunk.len() {
                char::from(DIGITS[(three >> (18 - 6 * digit)) as usize & 63])
            } else {
                '='
            });
        }
    }
    format!("\x1b]52;c;{coded}\x07")
}

/// Whether tmux's last client came over SSH; `None` when tmux does not say.
fn tmux_is_remote(env: &Env) -> Option<bool> {
    if !set(env, "TMUX") {
        return None;
    }
    let mut ask = Command::new("tmux");
    ask.args(["show-environment", "SSH_CONNECTION"]);
    let said = volee_mux::exec::run(ask, "", PATIENCE).ok()?;
    Some(said.starts_with("SSH_CONNECTION="))
}

/// Copies `text`. Takes a moment: not on the thread that draws.
pub(crate) fn copy(settings: &MouseSettings, env: &Env, text: &str) -> Done {
    let remote = remote(env, tmux_is_remote(env));
    let through = || Done::Write(sequence(text), "copied (by the terminal)".to_owned());
    let done = match way(settings.copy.as_deref(), env, remote, &crate::run::on_path) {
        Ok(Way::Program(argv)) => run(&argv, text),
        Ok(Way::Terminal) => return through(),
        Ok(Way::Tmux) => {
            let argv = ["tmux", "load-buffer", "-w", "-"].map(str::to_owned);
            match run(&argv, text) {
                Ok(()) => return Done::Said("copied (by tmux)".to_owned()),
                // Before 3.2 it has no `-w`.
                Err(_) => return through(),
            }
        }
        Err(why) => Err(why),
    };
    Done::Said(match done {
        Ok(()) => "copied".to_owned(),
        Err(why) => format!("not copied: {why}"),
    })
}

/// Opens `address`, already checked, in the browser. Far from it, there is
/// none to open: the address is copied.
pub(crate) fn open(settings: &MouseSettings, env: &Env, address: &str) -> Done {
    if settings.open.is_none() && remote(env, tmux_is_remote(env)) {
        let told = |said: String| {
            if said.starts_with("not ") {
                said
            } else {
                format!("volee is on another machine: address {said}, open it yourself")
            }
        };
        return match copy(settings, env, address) {
            Done::Said(said) => Done::Said(told(said)),
            Done::Write(bytes, said) => Done::Write(bytes, told(said)),
        };
    }
    let system = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let opened =
        words(settings.open.as_deref().unwrap_or(system), "mouse.open").and_then(|mut argv| {
            // One argument, that starts with `http`: never read as an option.
            argv.push(address.to_owned());
            run(&argv, "")
        });
    Done::Said(match opened {
        Ok(()) => format!("opened {address}"),
        Err(why) => format!("not opened: {why}"),
    })
}
