//! The diff: which one is opened, and its command. It opens in a popup (ADR
//! 0039). volee's own (git and its pager) shows the whole change; lazygit, when
//! it is installed, is offered beside it and shows something else, which the
//! choice says: it cannot be started on a comparison with a branch. A tool the
//! person set in `diff` is opened with no question.
//!
//! Branch names come from a repository, so
//! they are only ever whole words of an argument list, never read by a shell.

use std::path::{Path, PathBuf};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use crate::act::shades::Shades;
use crate::app::{App, Effect, Overlay};
use crate::draw::{put, windows};
use crate::popup::Tool;
use crate::theme::{self, bold, fg};

/// The two diffs of the choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shown {
    /// The whole change against the base.
    #[default]
    Volee,
    /// lazygit, on the worktree.
    Lazygit,
}

impl Shown {
    /// As `tui.json` writes it, and as the choice shows it.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Volee => "volee",
            Self::Lazygit => "lazygit",
        }
    }

    /// What `tui.json` says; anything unknown is volee's.
    pub(crate) fn read(word: Option<&str>) -> Self {
        match word {
            Some("lazygit") => Self::Lazygit,
            _ => Self::Volee,
        }
    }

    fn other(self) -> Self {
        match self {
            Self::Volee => Self::Lazygit,
            Self::Lazygit => Self::Volee,
        }
    }
}

/// The programs of this machine a diff may use, and the colors the person chose.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Installed {
    pub(crate) lazygit: bool,
    /// What lazygit would show, when it is there.
    pub(crate) uncommitted: Uncommitted,
    pub(crate) delta: bool,
    /// Whether the person chose colors for what shows volee's own diff: delta, or
    /// git without it.
    pub(crate) own_colors: bool,
    /// The syntax themes delta has.
    pub(crate) syntaxes: Vec<String>,
}

/// Whether a worktree has changes that are not committed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Uncommitted {
    /// git did not answer, or was not asked.
    #[default]
    Unknown,
    Nothing,
    Something,
}

/// Said while volee's own diff is open in the place of lazygit.
const NOT_LAZYGIT: &str = "nothing uncommitted for lazygit: this is the whole change";

/// What is compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Compared {
    pub(crate) dir: PathBuf,
    pub(crate) base: String,
    pub(crate) branch: Option<String>,
    pub(crate) name: String,
}

/// The window that asks which diff to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    at: Shown,
    compared: Compared,
    installed: Installed,
}

impl App {
    /// `d`: the tool the person set, else the choice when there is one to
    /// make, else volee's.
    pub(crate) fn diff_asked(
        &mut self,
        compared: Compared,
        installed: Installed,
    ) -> Option<Effect> {
        let settings = &self.act.settings;
        let set = settings.diff_set || !matches!(settings.diff.as_str(), "" | "delta");
        let words: Vec<String> = settings
            .diff
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        if set && !words.is_empty() {
            return self.open_diff(&words, &compared, &installed);
        }
        if installed.lazygit {
            self.overlay = Some(Overlay::Diff(Box::new(Choice {
                at: self.act.shown,
                compared,
                installed,
            })));
            return None;
        }
        self.open_diff(&[], &compared, &installed)
    }

    fn open_diff(
        &mut self,
        tool: &[String],
        what: &Compared,
        installed: &Installed,
    ) -> Option<Effect> {
        // It shows only what is not committed: with nothing, its screen says nothing of
        // the work. A command line of the person's is run as they wrote it.
        let empty = matches!(tool, [one] if one == "lazygit")
            && installed.uncommitted == Uncommitted::Nothing;
        let tool = if empty { &[] } else { tool };
        let shades = Shades::of(&self.look, installed);
        let built = command(tool, &what.dir, &what.base, what.branch.as_deref(), &shades);
        let argv = match built {
            Ok(argv) => argv,
            Err(why) => {
                self.say(why);
                return None;
            }
        };
        let own = matches!(tool.first().map(String::as_str), None | Some("delta"));
        let program = argv.first().map_or("the diff", String::as_str);
        let program = program.rsplit('/').next().unwrap_or(program);
        let (name, quit) = match program {
            _ if own => ("the diff", "q closes it".to_owned()),
            "lazygit" => (program, "q closes it".to_owned()),
            "nvim" | "vim" => (program, ":qa closes it".to_owned()),
            _ => (program, format!("quit {program} to come back")),
        };
        let title = if own {
            format!("diff · {} · against {}", what.name, what.base)
        } else {
            format!("diff · {} · {name}", what.name)
        };
        let tool = Tool {
            title,
            name: name.to_owned(),
            quit,
            themed: own && shades.themed,
            why: empty.then_some(NOT_LAZYGIT),
            program: volee_live::Program {
                colours: self.look.colours(own && shades.themed),
                argv,
                cwd: what.dir.clone(),
                at_once: true,
                ..volee_live::Program::default()
            },
        };
        Some(self.open_tool(tool))
    }

    /// A key of the choice.
    pub(crate) fn diff_key(&mut self, mut choice: Choice, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Up | KeyCode::Down | KeyCode::Tab | KeyCode::Char('j' | 'k') => {
                choice.at = choice.at.other();
                self.overlay = Some(Overlay::Diff(Box::new(choice)));
                None
            }
            KeyCode::Enter => {
                self.overlay = None;
                self.act.shown = choice.at;
                let tool: &[String] = match choice.at {
                    Shown::Volee => &[],
                    Shown::Lazygit => &["lazygit".to_owned()],
                };
                self.open_diff(tool, &choice.compared, &choice.installed)
            }
            KeyCode::Esc | KeyCode::Char('q' | 'd') => {
                self.overlay = None;
                None
            }
            _ => None,
        }
    }
}

/// The choice on screen: each line says what that diff shows.
pub(crate) fn draw(choice: &Choice, buffer: &mut Buffer, area: Rect) {
    let title = format!("diff · {}", choice.compared.name);
    let inside = windows::window(buffer, area, 74, 4, &title);
    // Work still going on is shown with what is not committed.
    let too = match choice.compared.branch {
        None => ", committed or not",
        Some(_) => "",
    };
    let whole = format!("the whole change against {}{too}", choice.compared.base);
    let lines = [
        (Shown::Volee, whole.as_str()),
        (Shown::Lazygit, "only what is not committed"),
    ];
    for ((shown, says), y) in lines.into_iter().zip(inside.y..) {
        let here = shown == choice.at;
        let style = if here {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        let mark = if here { "▸" } else { " " };
        let x = put(
            buffer,
            inside.x + 2,
            y,
            12,
            &format!("{mark} {}", shown.word()),
            style,
        );
        let from = (inside.x + 15).max(x);
        let room = inside.right().saturating_sub(from + 1);
        put(buffer, from, y, room, says, fg(theme::DIM));
    }
    windows::foot(buffer, inside, "↵ open   ↑↓ choose   esc close");
}

/// What the pager's bottom line says, in the words of `less`: the frame around it
/// gives the key that closes it.
const PLACE: &str = "?eend of the diff:more below.";

/// The arguments that show the changes of `dir` against `base`: `base...branch`
/// for finished work, and with what is not committed when `branch` is `None`.
///
/// `tool` is `delta`, `lazygit`, `nvim` or a command line already split into
/// words, with `{base}`, `{branch}` and `{dir}` in them.
pub(crate) fn command(
    tool: &[String],
    dir: &Path,
    base: &str,
    branch: Option<&str>,
    shades: &Shades,
) -> Result<Vec<String>, String> {
    let dir = dir.to_string_lossy().into_owned();
    // A name git would read as an option is refused.
    for name in std::iter::once(base).chain(branch) {
        if name.starts_with('-') {
            return Err(format!("{name:?} is not a branch name"));
        }
    }
    let range = branch.map(|branch| format!("{base}...{branch}"));
    let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    match tool.first().map(String::as_str) {
        None | Some("delta") if tool.len() <= 1 => {
            let pager = shades.delta.as_deref().unwrap_or("less -R");
            let pager = format!("GIT_PAGER={pager}");
            // git would give less `-F`: a diff that fits on one screen
            // would leave before it is read. `c` and `~`: a short one starts at
            // the top, with nothing under it.
            // `$` ends the text of the pager's own bottom line.
            let less = format!("LESS=Rc~ -Ps{PLACE}$ -Pm{PLACE}$ -PM{PLACE}$");
            let mut argv = words(&["/usr/bin/env", &less, &pager, "git", "-C", &dir]);
            argv.extend(shades.git.iter().cloned());
            argv.push("diff".to_owned());
            match &range {
                Some(range) => argv.push(range.clone()),
                None => argv.extend(words(&["--merge-base", base])),
            }
            argv.push("--".to_owned());
            Ok(argv)
        }
        Some("lazygit") if tool.len() == 1 => Ok(words(&["lazygit", "-p", &dir])),
        Some("nvim") if tool.len() == 1 => {
            // A vim command line reads `|` as the next command.
            let range = range.unwrap_or_else(|| base.to_owned());
            if !range
                .chars()
                .all(|c| c.is_alphanumeric() || "._/-+@".contains(c))
            {
                return Err("this branch name cannot be given to Diffview".to_owned());
            }
            Ok(words(&["nvim", "-c", &format!("DiffviewOpen {range}")]))
        }
        _ => Ok(tool
            .iter()
            .map(|word| {
                // Filled in one pass, so that a name holding `{dir}` is kept.
                let mut out = String::new();
                let mut rest = word.as_str();
                'next: while !rest.is_empty() {
                    for (hole, value) in [
                        ("{base}", base),
                        ("{branch}", branch.unwrap_or("HEAD")),
                        ("{dir}", dir.as_str()),
                    ] {
                        if let Some(tail) = rest.strip_prefix(hole) {
                            out.push_str(value);
                            rest = tail;
                            continue 'next;
                        }
                    }
                    let mut chars = rest.chars();
                    out.extend(chars.next());
                    rest = chars.as_str();
                }
                out
            })
            .collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shades() -> Shades {
        Shades {
            delta: Some("delta --paging=always".to_owned()),
            ..Shades::default()
        }
    }

    fn run(tool: &[&str], branch: Option<&str>) -> Vec<String> {
        let tool: Vec<String> = tool.iter().map(|w| (*w).to_owned()).collect();
        command(&tool, Path::new("/w/a b"), "main", branch, &shades()).unwrap()
    }

    #[test]
    fn delta_shows_the_range_and_uncommitted_work_without_one() {
        let finished = run(&["delta"], Some("feat/x"));
        assert_eq!(
            finished[1..],
            [
                &format!("LESS=Rc~ -Ps{PLACE}$ -Pm{PLACE}$ -PM{PLACE}$"),
                "GIT_PAGER=delta --paging=always",
                "git",
                "-C",
                "/w/a b",
                "diff",
                "main...feat/x",
                "--"
            ]
        );
        assert!(run(&[], None).ends_with(&["--merge-base".into(), "main".into(), "--".into()]));
    }

    #[test]
    fn the_other_tools() {
        assert_eq!(run(&["lazygit"], Some("x")), ["lazygit", "-p", "/w/a b"]);
        assert_eq!(
            run(&["nvim"], Some("x")),
            ["nvim", "-c", "DiffviewOpen main...x"]
        );
        assert_eq!(
            run(&["tig", "-C", "{dir}", "{base}..{branch}"], Some("x")),
            ["tig", "-C", "/w/a b", "main..x"]
        );
    }

    #[test]
    fn a_branch_name_is_never_a_second_command() {
        let nvim = ["nvim".to_owned()];
        assert!(command(&nvim, Path::new("/w"), "main", Some("x|!rm"), &shades()).is_err());
        assert!(command(&[], Path::new("/w"), "--output=/tmp/x", None, &shades()).is_err());
        let held = run(&["tool", "{branch}"], Some("{dir}"));
        assert_eq!(held, ["tool", "{dir}"]);
    }
}
