//! What allowing a command does, when volee is certain of it. A command it
//! does not know, or not whole, has no effect written: the person reads it.

use serde_json::Value;
use volee_proto::ui::DecisionCard;

/// How much a mistake would cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// It only reads.
    Low,
    /// It leaves this machine, or changes a file.
    Medium,
    /// It loses something, or cannot be taken back.
    High,
}

impl Level {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// What is known of a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Effect {
    pub(crate) level: Level,
    pub(crate) words: String,
}

fn effect(level: Level, words: impl Into<String>) -> Effect {
    Effect {
        level,
        words: words.into(),
    }
}

/// What allowing `card` does; `None` when volee cannot tell.
pub(crate) fn of(card: &DecisionCard) -> Option<Effect> {
    let text = |key: &str| card.tool_input.get(key).and_then(Value::as_str);
    match card.tool_name.as_str() {
        "Bash" => command(text("command")?),
        "Read" | "Glob" | "Grep" => Some(effect(Level::Low, "It only reads.")),
        "Write" => Some(effect(
            Level::Medium,
            "It writes the whole file: what the file held is replaced.",
        )),
        "Edit" | "MultiEdit" | "NotebookEdit" => Some(effect(
            Level::Medium,
            "It changes this file, on this machine.",
        )),
        "WebFetch" => Some(effect(Level::Medium, "It asks this address for its page.")),
        _ => None,
    }
}

/// One command, or several one after the other.
fn command(text: &str) -> Option<Effect> {
    let known: Vec<Option<Effect>> = parts(text)?.iter().map(|words| one(words)).collect();
    let whole = known.iter().all(Option::is_some);
    let several = known.len() > 1;
    let worst = known
        .into_iter()
        .flatten()
        .max_by_key(|found| found.level)?;
    if whole && !several {
        return Some(worst);
    }
    // A loss is said even when the rest is not known, and never the reverse.
    match (whole, worst.level) {
        (true, _) => Some(worst),
        (false, Level::High) => Some(effect(
            Level::High,
            format!(
                "{} The rest of the command does more, which volee does not know.",
                worst.words
            ),
        )),
        (false, _) => None,
    }
}

/// The words of each command of a line; `None` for what only a shell can read:
/// a substitution, a variable, a file it writes to, a quote left open.
fn parts(text: &str) -> Option<Vec<Vec<String>>> {
    let mut parts = vec![Vec::new()];
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    for c in text.trim().chars() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some('\''), c) => word.get_or_insert_default().push(c),
            (_, '$' | '`' | '\\') => return None,
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, '<' | '>' | '(' | ')' | '{' | '}' | '*' | '?' | '[' | ']' | '#' | '~') => {
                return None;
            }
            (None, ';' | '&' | '|' | '\n') => {
                parts.last_mut()?.extend(word.take());
                if parts.last().is_some_and(|words| !words.is_empty()) {
                    parts.push(Vec::new());
                }
            }
            (None, c) if c.is_whitespace() => parts.last_mut()?.extend(word.take()),
            (_, c) => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return None;
    }
    parts.last_mut()?.extend(word);
    parts.retain(|words| !words.is_empty());
    (!parts.is_empty()).then_some(parts)
}

/// What one command does.
fn one(words: &[String]) -> Option<Effect> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (program, rest) = words.split_first()?;
    let flag = |long: &str, short: char| {
        rest.iter().any(|word| {
            *word == long
                || word.starts_with('-') && !word.starts_with("--") && word.contains(short)
        })
    };
    let named = || {
        let named: Vec<&str> = rest
            .iter()
            .copied()
            .filter(|w| !w.starts_with('-'))
            .collect();
        named.join(", ")
    };
    match *program {
        "ls" | "pwd" | "cat" | "head" | "tail" | "wc" => Some(effect(Level::Low, "It only reads.")),
        "sudo" => Some(effect(
            Level::High,
            "It runs with every right on this machine.",
        )),
        "rm" if !named().is_empty() => {
            let deep = flag("--recursive", 'r') || flag("--recursive", 'R');
            let inside = if deep {
                ", with all that is inside"
            } else {
                ""
            };
            Some(effect(
                Level::High,
                format!("It deletes {}{inside}. Nothing brings it back.", named()),
            ))
        }
        "git" => git(rest),
        "gh" => match rest {
            ["pr", "merge", ..] => {
                Some(effect(Level::High, "It merges the pull request on GitHub."))
            }
            ["release", "create", ..] => Some(effect(
                Level::High,
                "It publishes a release on GitHub: others can see it at once.",
            )),
            _ => None,
        },
        "cargo" | "npm" | "pnpm" | "yarn" | "bun"
            if rest.first() == Some(&"publish") && !rest.contains(&"--dry-run") =>
        {
            Some(effect(
                Level::High,
                "It publishes a package: a published version cannot be replaced.",
            ))
        }
        _ => None,
    }
}

fn git(rest: &[&str]) -> Option<Effect> {
    let (what, rest) = rest.split_first()?;
    let has = |flags: &[&str]| rest.iter().any(|word| flags.contains(word));
    let short = |c: char| {
        let mut flags = rest.iter().filter(|w| w.starts_with('-'));
        flags.any(|w| !w.starts_with("--") && w.contains(c))
    };
    let mut named = rest.iter().filter(|word| !word.starts_with('-'));
    match *what {
        "status" | "log" if !rest.iter().any(|w| w.starts_with("--output")) => {
            Some(effect(Level::Low, "It only reads."))
        }
        "push" => {
            let remote = named.next().map_or_else(
                || "the remote of this branch".to_owned(),
                |name| format!("\"{name}\""),
            );
            let branch = named.next();
            let forced = has(&["--force", "--force-with-lease", "--mirror"])
                || short('f')
                || rest.iter().any(|w| w.starts_with("--force-with-lease="))
                || branch.is_some_and(|name| name.starts_with('+'));
            let deleted =
                has(&["--delete"]) || short('d') || branch.is_some_and(|b| b.starts_with(':'));
            Some(if deleted {
                effect(Level::High, format!("It deletes a branch on {remote}."))
            } else if forced {
                effect(
                    Level::High,
                    format!(
                        "It replaces what is on {remote}: commits that are only there are lost."
                    ),
                )
            } else {
                effect(
                    Level::Medium,
                    format!("It sends commits to {remote}: whoever can read it will see them."),
                )
            })
        }
        "reset" if has(&["--hard"]) => {
            Some(effect(Level::High, "It throws away what is not committed."))
        }
        "clean" if short('f') || has(&["--force"]) => Some(effect(
            Level::High,
            "It deletes the files git does not know.",
        )),
        "branch" if has(&["-D"]) => Some(effect(
            Level::High,
            "It deletes a branch, whether it was merged or not.",
        )),
        "stash" if matches!(rest.first(), Some(&("drop" | "clear"))) => Some(effect(
            Level::High,
            "It throws away work that was set aside.",
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Option<(Level, String)> {
        command(text).map(|found| (found.level, found.words))
    }

    #[test]
    fn what_is_certain_is_said() {
        assert_eq!(said("git status").unwrap().0, Level::Low);
        let (level, words) = said("git push origin mission/x").unwrap();
        assert_eq!(level, Level::Medium);
        assert!(words.contains("\"origin\""), "{words}");
        for text in [
            "git push --force origin main",
            "git push origin +main",
            "git push -uf origin main",
            "git push origin :old",
            "git reset --hard HEAD",
            "rm -rf target/old",
            "sudo ls",
            "cargo publish -p volee",
        ] {
            assert_eq!(said(text).unwrap().0, Level::High, "{text}");
        }
        let (_, words) = said("rm -rf target/old").unwrap();
        assert!(words.contains("target/old, with all"), "{words}");
    }

    #[test]
    fn what_is_not_certain_promises_nothing() {
        for text in [
            "",
            "make deploy",
            "cat $(which ls)",
            "ls > out",
            "rm -rf $DIR",
            "rm *",
            "ls && make deploy",
            "echo 'open",
            "git diff",
            "git log --output=here",
            "cargo publish --dry-run",
        ] {
            assert_eq!(said(text), None, "{text}");
        }
    }

    #[test]
    fn a_loss_is_said_among_what_is_not_known() {
        let (level, words) = said("make deploy && rm -r build").unwrap();
        assert_eq!(level, Level::High);
        assert!(words.contains("does not know"), "{words}");
        assert_eq!(said("git status; ls").unwrap().0, Level::Low);
        // Quoted, it is a word and no command.
        assert_eq!(said("cat 'a; rm -r b'").unwrap().0, Level::Low);
    }
}
