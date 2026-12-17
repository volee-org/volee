//! The command of the diff tool. Branch names come from a repository, so
//! they are only ever whole words of an argument list, never read by a shell.

use std::path::Path;

/// What the pager's bottom line says: the diff takes the whole terminal.
const BACK: &str = "q returns to volee";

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
    has_delta: bool,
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
            let pager = if has_delta {
                "GIT_PAGER=delta --paging=always"
            } else {
                "GIT_PAGER=less -R"
            };
            // git would give less `-F`: a diff that fits on one screen
            // would leave before it is read.
            // The pager's own bottom line says how to come back to volee
            // (`$` ends the prompt text).
            let less = format!("LESS=R -Ps{BACK}$ -Pm{BACK}$ -PM{BACK}$");
            let mut argv = words(&["/usr/bin/env", &less, pager, "git", "-C", &dir, "diff"]);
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

    fn run(tool: &[&str], branch: Option<&str>) -> Vec<String> {
        let tool: Vec<String> = tool.iter().map(|w| (*w).to_owned()).collect();
        command(&tool, Path::new("/w/a b"), "main", branch, true).unwrap()
    }

    #[test]
    fn delta_shows_the_range_and_uncommitted_work_without_one() {
        let finished = run(&["delta"], Some("feat/x"));
        assert_eq!(
            finished[1..],
            [
                "LESS=R -Psq returns to volee$ -Pmq returns to volee$ -PMq returns to volee$",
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
        assert!(command(&nvim, Path::new("/w"), "main", Some("x|!rm"), true).is_err());
        assert!(command(&[], Path::new("/w"), "--output=/tmp/x", None, true).is_err());
        let held = run(&["tool", "{branch}"], Some("{dir}"));
        assert_eq!(held, ["tool", "{dir}"]);
    }
}
