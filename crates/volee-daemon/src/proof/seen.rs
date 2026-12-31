//! Whether a line of shell runs the check a project declared, and what its
//! exit code then says (ADR 0079, 5.4). Nothing is guessed: the words of the
//! declared command, as they are, in a plain line. Anything else that names
//! it says nothing sure.

use std::path::PathBuf;

use crate::test_run::{assigns, harmless, split};

/// What a line is to the declared check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    /// It does not run it.
    Not,
    /// It runs it in a form whose exit code is not the check's: a pipe, `;`,
    /// a redirection, another program that launches it, a variable that may
    /// change it, options added to it.
    Hidden,
    /// It runs it, plainly: exit code 0 says that it passed.
    Plain {
        /// Where it runs, from where the line starts.
        folder: PathBuf,
        /// Nothing else of the line can fail: another exit code is its own.
        alone: bool,
    },
}

/// The programs that run the command they are given as one word.
const RUNS_ITS_WORDS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "env",
    "eval",
    "exec",
    "time",
    "timeout",
    "gtimeout",
    "nice",
    "nohup",
    "xargs",
    "watch",
    "script",
    "docker",
    "ssh",
    "su",
    "sudo",
    "caffeinate",
];

/// The programs that only say or look for the words they are given.
const ONLY_SAYS: &[&str] = &["echo", "printf", "git", "grep", "rg", "gh"];

/// What `line` is to `check`.
pub(crate) fn seen(check: &str, line: &str) -> Seen {
    let (check, line) = (check.trim(), line.trim());
    if check.is_empty() {
        return Seen::Not;
    }
    // The very line the person declared: its exit code is what they chose.
    if line == check {
        return Seen::Plain {
            folder: PathBuf::new(),
            alone: true,
        };
    }
    let (wanted, wanted_plain) = split(check);
    let (commands, plain) = split(line);
    if !wanted_plain {
        return if line.contains(check) {
            Seen::Hidden
        } else {
            Seen::Not
        };
    }
    // It may still run inside another command: its words among those of a
    // command, or the whole of it as one quoted word given to a program that
    // runs what it is given. In a message or after `grep`, it runs nothing.
    let named = || {
        let first = &wanted[0];
        let inside = commands.iter().any(|words| {
            let Some((program, rest)) = words.split_first() else {
                return false;
            };
            let program = program.rsplit('/').next().unwrap_or(program);
            if ONLY_SAYS.contains(&program) {
                return false;
            }
            words
                .windows(first.len())
                .any(|part| part == first.as_slice())
                || RUNS_ITS_WORDS.contains(&program) && rest.iter().any(|word| word.contains(check))
        });
        if inside { Seen::Hidden } else { Seen::Not }
    };
    // Each command without the variables set before it, and whether one of
    // them may change what runs.
    let mut changed = false;
    let bare: Vec<&[String]> = commands
        .iter()
        .map(|words| {
            let before = words.iter().take_while(|word| assigns(word)).count();
            changed |= words[..before].iter().any(|word| !harmless(word));
            &words[before..]
        })
        .collect();
    let at = (0..bare.len()).find(|at| {
        wanted
            .iter()
            .enumerate()
            .all(|(more, words)| bare.get(at + more) == Some(&words.as_slice()))
    });
    let Some(at) = at else {
        return named();
    };
    if !plain || changed {
        return Seen::Hidden;
    }
    let mut folder = PathBuf::new();
    for words in &bare[..at] {
        match words {
            [cd, to]
                if cd == "cd" && !to.starts_with(['-', '~']) && !to.contains(['*', '?', '$']) =>
            {
                folder.push(to);
            }
            [export, set @ ..] if export == "export" && set.iter().all(|word| harmless(word)) => {}
            // Anything else before it may change what it runs on.
            _ => return Seen::Hidden,
        }
    }
    let after = &bare[at + wanted.len()..];
    // Run again in the same line: which one failed, nobody knows; a `cd`
    // after it is harmless and cannot fail the check.
    Seen::Plain {
        folder,
        alone: after.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(folder: &str, alone: bool) -> Seen {
        Seen::Plain {
            folder: PathBuf::from(folder),
            alone,
        }
    }

    #[test]
    fn the_declared_words_in_a_plain_line_are_the_check() {
        let check = "cargo test --workspace";
        for (line, folder, alone) in [
            ("cargo test --workspace", "", true),
            ("  cargo test   --workspace  ", "", true),
            ("cd crates && cargo test --workspace", "crates", true),
            ("cd /w/shop && cargo test --workspace", "/w/shop", true),
            ("RUST_BACKTRACE=1 cargo test --workspace", "", true),
            ("export CI=1 && cargo test --workspace", "", true),
            ("cargo test --workspace # all of them", "", true),
            ("cargo test \\\n  --workspace", "", true),
            ("cargo test --workspace && git status", "", false),
            (
                "cargo test --workspace && cargo test --workspace",
                "",
                false,
            ),
        ] {
            assert_eq!(seen(check, line), plain(folder, alone), "{line}");
        }
        // A check of several commands is one check.
        let both = "cargo fmt --check && cargo test";
        assert_eq!(
            seen(both, "cargo fmt --check && cargo test"),
            plain("", true)
        );
        assert_eq!(
            seen(both, "cd a && cargo fmt --check && cargo test && echo ok"),
            plain("a", false)
        );
        assert_eq!(seen(both, "cargo test"), Seen::Not);
        // What the person declared with a pipe is theirs, as the very line only.
        let piped = "make test | tee log";
        assert_eq!(seen(piped, "make test | tee log"), plain("", true));
        assert_eq!(seen(piped, "cd a && make test | tee log"), Seen::Hidden);
        assert_eq!(seen(piped, "make test"), Seen::Not);
    }

    #[test]
    fn a_line_that_hides_how_it_ended_is_never_a_pass() {
        let check = "cargo test --workspace";
        for line in [
            "cargo test --workspace | tail -5",
            "cargo test --workspace 2>&1 | tail",
            "cargo test --workspace; echo done",
            "cargo test --workspace || true",
            "cargo test --workspace > out.txt",
            "cargo test --workspace &",
            "(cargo test --workspace)",
            "! cargo test --workspace",
            "if cargo test --workspace; then echo ok; fi",
            "cargo test --workspace\ngit status",
            // Launched by something else, or with more than was declared.
            "timeout 600 cargo test --workspace",
            "bash -lc 'cargo test --workspace'",
            "cargo test --workspace -p volee-core",
            "cargo test --workspace -- --list",
            // A variable, or a command before it, may change what runs.
            "RUSTC=/usr/bin/true cargo test --workspace",
            "export RUSTFLAGS=-Awarnings && cargo test --workspace",
            "git stash && cargo test --workspace",
            "git checkout main && cargo test --workspace",
            "cd $ROOT && cargo test --workspace",
            "cd ~/shop && cargo test --workspace",
            "cd - && cargo test --workspace",
        ] {
            assert_eq!(seen(check, line), Seen::Hidden, "{line}");
        }
    }

    #[test]
    fn a_line_that_does_not_run_it_says_nothing() {
        let check = "cargo test --workspace";
        for line in [
            "cargo test",
            "cargo test -p volee-core",
            "cargo build --workspace",
            "cargo test --workspace-only",
            "git status",
            "ls",
            "",
        ] {
            let said = seen(check, line);
            assert!(matches!(said, Seen::Not | Seen::Hidden), "{line}: {said:?}");
            assert!(!matches!(said, Seen::Plain { .. }), "{line}");
        }
        assert_eq!(seen(check, "cargo test"), Seen::Not);
        assert_eq!(seen(check, "git status"), Seen::Not);
        assert_eq!(seen("", "cargo test"), Seen::Not);
        // The words in a message, or looked for, run nothing.
        for line in [
            "git commit -m 'run just check'",
            "git commit -m 'fix' -m \"just check passes\"",
            "grep -rn 'just check' docs",
            "echo 'just check'",
        ] {
            assert_eq!(seen("just check", line), Seen::Not, "{line}");
        }
        assert_eq!(seen("just check", "echo just check"), Seen::Not);
        assert_eq!(seen("just check", "nice just check"), Seen::Hidden);
    }
}
