//! The colors of volee's own diff: those of the theme, unless the person chose
//! some for their tool, which then keeps all of its own.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use ratatui::style::Color;

use crate::act::diff::{Installed, Uncommitted};
use crate::theme::{Appearance, Look, mix};

/// How the diff is drawn: what `git` is told, and its pager when it is delta.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shades {
    /// `-c color.diff.…`, for a pager that shows git's own colors.
    pub(crate) git: Vec<String>,
    /// The whole command of delta, read by a shell; `None` without delta.
    pub(crate) delta: Option<String>,
    /// Whether every color is volee's: its ground is then the theme's.
    pub(crate) themed: bool,
}

/// How far a changed line goes from the ground toward red or green, and the words
/// that changed in it.
const LINE: f32 = 0.18;
const WORDS: f32 = 0.42;

/// The most git or delta may take to answer: the interface waits for them.
const PATIENCE: Duration = Duration::from_millis(500);

impl Shades {
    pub(crate) fn of(look: &Look, installed: &Installed) -> Self {
        let bare = "delta --paging=always";
        if !installed.delta {
            return Self {
                git: if installed.own_colors {
                    Vec::new()
                } else {
                    git(look)
                },
                delta: None,
                themed: !installed.own_colors,
            };
        }
        Self {
            git: Vec::new(),
            delta: Some(if installed.own_colors {
                bare.to_owned()
            } else {
                format!("{bare} {}", delta(look, &installed.syntaxes).join(" "))
            }),
            themed: !installed.own_colors,
        }
    }
}

/// `#rrggbb`. Every color of a theme has its three bytes.
fn hex(color: Color) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => "normal".to_owned(),
    }
}

/// The options of delta. Only words of volee's: none needs more than its quotes.
fn delta(look: &Look, syntaxes: &[String]) -> Vec<String> {
    let p = look.palette();
    let (r, g, b) = look.colours(true).ground;
    let ground = Color::Rgb(r, g, b);
    let toward = |color: Color, far: f32| hex(mix(ground, color, far));
    let (text, faint) = (hex(p.text), hex(p.faint));
    let (name, line) = (hex(p.mauve), hex(p.lavender));
    let mut options = vec![
        match p.appearance {
            Appearance::Dark => "--dark".to_owned(),
            Appearance::Light => "--light".to_owned(),
        },
        format!("--minus-style='{text} {}'", toward(p.red, LINE)),
        format!("--minus-emph-style='{text} {}'", toward(p.red, WORDS)),
        format!("--plus-style='syntax {}'", toward(p.green, LINE)),
        format!("--plus-emph-style='syntax {}'", toward(p.green, WORDS)),
        format!("--file-style='bold {name}'"),
        format!("--file-decoration-style='{faint} ul'"),
        format!("--hunk-header-decoration-style='{faint} box'"),
        format!("--hunk-header-file-style='{line}'"),
        format!("--hunk-header-line-number-style='{line}'"),
    ];
    let wanted = match look.theme.as_str() {
        "catppuccin-frappe" => "Catppuccin Frappe",
        "catppuccin-macchiato" => "Catppuccin Macchiato",
        "gruvbox-dark" => "gruvbox-dark",
        "gruvbox-light" => "gruvbox-light",
        "nord" => "Nord",
        "dracula" => "Dracula",
        _ if p.appearance == Appearance::Light => "Catppuccin Latte",
        _ => "Catppuccin Mocha",
    };
    // An older delta has fewer, and would write a warning over the diff.
    if syntaxes.iter().any(|name| name == wanted) {
        options.push(format!("--syntax-theme='{wanted}'"));
    }
    options
}

/// The colors of git's own output.
fn git(look: &Look) -> Vec<String> {
    let p = look.palette();
    [
        ("meta", format!("bold {}", hex(p.mauve))),
        ("frag", hex(p.lavender)),
        ("func", hex(p.dim)),
        ("old", hex(p.red)),
        ("new", hex(p.green)),
    ]
    .into_iter()
    .flat_map(|(slot, color)| ["-c".to_owned(), format!("color.diff.{slot}={color}")])
    .collect()
}

/// Whether a setting of delta, by its name, chooses colors. Where it is set, volee
/// adds none of its own: half of each may not be readable.
fn chooses_delta(name: &str) -> bool {
    let Some(option) = name.strip_prefix("delta.") else {
        return false;
    };
    // `delta.<feature>.<option>` counts once a feature is on, which `features` says.
    option.ends_with("-style")
        || matches!(
            option,
            "features"
                | "dark"
                | "light"
                | "syntax-theme"
                | "map-styles"
                | "detect-dark-light"
                | "diff-highlight"
                | "diff-so-fancy"
                | "color-only"
                | "raw"
        )
}

/// Whether the settings named in `set`, one per line, choose the colors of what shows
/// the diff.
fn chosen(set: &str, delta: bool) -> bool {
    set.lines().any(|name| {
        if delta {
            chooses_delta(name)
        } else {
            name.starts_with("color.diff.")
        }
    })
}

/// What the diff of `dir` may use on this machine, and what the person chose there.
pub(crate) fn installed(dir: &Path) -> Installed {
    let delta = crate::run::on_path("delta");
    // git gives the settings of the person and of the repository together.
    let mut config = Command::new("git");
    config.arg("-C").arg(dir);
    config.args(["config", "--name-only", "--get-regexp"]);
    config.arg("^(delta[.]|color[.]diff[.])");
    let set = said(config).unwrap_or_default();
    let mut syntaxes = Vec::new();
    if delta {
        let mut list = Command::new("delta");
        list.arg("--list-syntax-themes");
        let listed = said(list).unwrap_or_default();
        syntaxes.extend(listed.lines().filter_map(syntax));
    }
    let lazygit = crate::run::on_path("lazygit");
    Installed {
        lazygit,
        uncommitted: if lazygit {
            uncommitted(dir)
        } else {
            Uncommitted::Unknown
        },
        delta,
        own_colors: chosen(&set, delta)
            || delta && std::env::var_os("DELTA_FEATURES").is_some_and(|set| !set.is_empty()),
        syntaxes,
    }
}

/// Whether something of `dir` is not committed. The agent may be working there: git
/// takes no lock for it.
fn uncommitted(dir: &Path) -> Uncommitted {
    let mut status = Command::new("git");
    status.arg("--no-optional-locks").arg("-C").arg(dir);
    status.args(["status", "--porcelain"]);
    match said(status) {
        None => Uncommitted::Unknown,
        Some(lines) if lines.trim().is_empty() => Uncommitted::Nothing,
        Some(_) => Uncommitted::Something,
    }
}

/// `dark\tNord` is a theme called `Nord`.
fn syntax(line: &str) -> Option<String> {
    line.split_once('\t')
        .map(|(_, name)| name.trim().to_owned())
}

/// What a command prints, if it ends well and soon.
fn said(mut command: Command) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut text = Vec::new();
        let read = std::io::Read::read_to_end(&mut out, &mut text);
        let _ = sender.send(read.map(|_| text));
    });
    let text = receiver.recv_timeout(PATIENCE);
    if text.is_err() {
        let _ = child.kill();
    }
    let ended = child.wait().ok()?;
    let text = text.ok()?.ok()?;
    ended
        .success()
        .then(|| String::from_utf8_lossy(&text).into_owned())
}

#[cfg(test)]
mod tests;
