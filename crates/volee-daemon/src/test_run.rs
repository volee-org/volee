//! Whether a shell command runs tests, and what its exit code says of them.
//!
//! A program that runs tests has to be named: a command with `test` in a path or
//! a message is none. The exit code of a line is the one of its last command:
//! behind a pipe, before a `;` or in a background job, that of the tests is not
//! known, and is never taken for a pass. What this reader does not follow (a
//! loop, a subshell) makes it say that it does not know.

use std::path::{Path, PathBuf};

/// Where a command ran, from where its line started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Folder {
    /// There, or in this folder of it.
    At(PathBuf),
    /// Somewhere volee cannot tell.
    Unknown,
}

/// The tests a line runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TestRun {
    /// The line that ends well says that they passed.
    pub(crate) tells_pass: bool,
    /// The line that fails says that they failed.
    pub(crate) tells_failure: bool,
    pub(crate) folder: Folder,
}

/// The tests that `line` runs, when it runs some.
pub(crate) fn of(line: &str) -> Option<TestRun> {
    read(line, 0)
}

/// How deep `sh -c "sh -c ..."` is followed.
const DEEPEST: usize = 3;

/// What stands between two commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Join {
    /// `;`, a new line, or the end of the line.
    Next,
    /// `&`.
    Aside,
    And,
    Or,
    Pipe,
}

/// A command, and what comes after it.
#[derive(Debug)]
struct Simple {
    words: Vec<String>,
    then: Join,
}

/// A line in its commands; whether something in it was not followed.
#[allow(clippy::too_many_lines)] // One case per character, read top to bottom.
fn split(line: &str) -> (Vec<Simple>, bool) {
    let mut found: Vec<Simple> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut odd = false;
    // The next word is the file of a redirection.
    let mut skips = false;
    // The here-documents that start on the next line, by the word that ends them.
    let mut documents: Vec<String> = Vec::new();
    let mut chars = line.chars().peekable();
    let end_word = |word: &mut Option<String>, words: &mut Vec<String>, skips: &mut bool| {
        if let Some(word) = word.take()
            && !std::mem::take(skips)
        {
            words.push(word);
        }
    };
    let mut end = |words: &mut Vec<String>, then: Join| {
        if !words.is_empty() {
            let words = std::mem::take(words);
            found.push(Simple { words, then });
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => {
                            odd = true;
                            break;
                        }
                    }
                }
            }
            '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => word.extend(chars.next()),
                        Some(c) => {
                            odd |= c == '`' || c == '$' && chars.peek() == Some(&'(');
                            word.push(c);
                        }
                        None => {
                            odd = true;
                            break;
                        }
                    }
                }
            }
            '\\' => match chars.next() {
                Some('\n') | None => {}
                Some(c) => word.get_or_insert_default().push(c),
            },
            '#' if word.is_none() => {
                while chars.peek().is_some_and(|c| *c != '\n') {
                    chars.next();
                }
            }
            ' ' | '\t' | '\r' => end_word(&mut word, &mut words, &mut skips),
            '\n' | ';' => {
                end_word(&mut word, &mut words, &mut skips);
                end(&mut words, Join::Next);
                if c == '\n' {
                    for last in documents.drain(..) {
                        while let Some(line) = next_line(&mut chars) {
                            if line.trim() == last {
                                break;
                            }
                        }
                    }
                }
            }
            '<' if chars.next_if_eq(&'<').is_some() => {
                end_word(&mut word, &mut words, &mut skips);
                if chars.next_if_eq(&'<').is_some() {
                    skips = true;
                    continue;
                }
                let mut last = String::new();
                while let Some(c) = chars.next_if(|c| !matches!(c, '\n' | ';' | '|' | '&' | ')')) {
                    if c == ' ' && !last.is_empty() {
                        break;
                    }
                    if !matches!(c, '\'' | '"' | '\\' | ' ' | '-') {
                        last.push(c);
                    }
                }
                documents.push(last);
            }
            '(' | ')' | '`' => {
                odd = true;
                end_word(&mut word, &mut words, &mut skips);
                end(&mut words, Join::Next);
            }
            '<' | '>' => {
                // The number before it is a file descriptor, not a word.
                if word
                    .as_ref()
                    .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()))
                {
                    word = None;
                }
                end_word(&mut word, &mut words, &mut skips);
                odd |= chars.peek() == Some(&'(');
                while chars
                    .next_if(|c| matches!(c, '<' | '>' | '&' | '|'))
                    .is_some()
                {}
                skips = true;
            }
            '&' if chars.next_if_eq(&'&').is_some() => {
                end_word(&mut word, &mut words, &mut skips);
                end(&mut words, Join::And);
            }
            // `&>file`.
            '&' if chars.peek() == Some(&'>') => {}
            '&' => {
                end_word(&mut word, &mut words, &mut skips);
                end(&mut words, Join::Aside);
            }
            '|' => {
                let or = chars.next_if_eq(&'|').is_some();
                let _ = !or && chars.next_if_eq(&'&').is_some();
                end_word(&mut word, &mut words, &mut skips);
                end(&mut words, if or { Join::Or } else { Join::Pipe });
            }
            c => word.get_or_insert_default().push(c),
        }
    }
    end_word(&mut word, &mut words, &mut skips);
    end(&mut words, Join::Next);
    (found, odd)
}

/// What is left of a line.
fn next_line(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    chars.peek()?;
    Some(chars.by_ref().take_while(|c| *c != '\n').collect())
}

/// What one command is, for the exit code of its line.
#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Tests(TestRun),
    /// It cannot be what made the line fail, for all that matters.
    Trivial,
    Other,
}

fn read(line: &str, depth: usize) -> Option<TestRun> {
    let (commands, mut odd) = split(line);
    let (mut stops, mut pipes_fail) = (false, false);
    let mut here = Folder::At(PathBuf::new());
    let mut kinds: Vec<(Kind, Join)> = Vec::new();
    for Simple { words, then } in commands {
        let mut words = words.as_slice();
        // The words of a loop or a condition: the command after them may run or
        // not, once or many times.
        while let Some((first, rest)) = words.split_first() {
            let word = first.as_str();
            if [
                "for", "while", "until", "if", "elif", "case", "do", "then", "else", "{", "}", "!",
            ]
            .contains(&word)
            {
                odd = true;
                words = rest;
            } else {
                break;
            }
        }
        let Some(first) = words.first() else { continue };
        let kind = match first.as_str() {
            "set" => {
                let on = |letter: char, name: &str| {
                    words.iter().any(|w| {
                        w == name
                            || w.starts_with('-') && !w.starts_with("--") && w.contains(letter)
                    })
                };
                stops |= on('e', "errexit");
                pipes_fail |= words.iter().any(|w| w == "pipefail");
                Kind::Trivial
            }
            "cd" | "pushd" => {
                here = moved(&here, words.get(1).map(String::as_str));
                Kind::Trivial
            }
            "popd" => {
                here = Folder::Unknown;
                Kind::Trivial
            }
            "export" | "source" | "." | "echo" | "printf" | "true" | ":" | "unset" => Kind::Trivial,
            _ => match tests(words, depth) {
                Some(run) => Kind::Tests(TestRun {
                    folder: within(&here, &run.folder),
                    ..run
                }),
                None => Kind::Other,
            },
        };
        kinds.push((kind, then));
    }
    let mut all: Option<TestRun> = None;
    for (at, (kind, _)) in kinds.iter().enumerate() {
        let Kind::Tests(run) = kind else { continue };
        let (pass, failure) = told(&kinds, at, stops, pipes_fail);
        let run = TestRun {
            tells_pass: run.tells_pass && pass && !odd,
            tells_failure: run.tells_failure && failure && !odd,
            folder: if odd {
                Folder::Unknown
            } else {
                run.folder.clone()
            },
        };
        all = Some(match all {
            None => run,
            Some(before) => TestRun {
                tells_pass: before.tells_pass && run.tells_pass,
                tells_failure: before.tells_failure && run.tells_failure,
                folder: if before.folder == run.folder {
                    run.folder
                } else {
                    Folder::Unknown
                },
            },
        });
    }
    all
}

/// Whether the exit code of the line says that the command `at` ended well, and
/// that it failed.
fn told(kinds: &[(Kind, Join)], at: usize, stops: bool, pipes_fail: bool) -> (bool, bool) {
    // Its and-or list: what `;`, a new line and `&` do not separate.
    let ends = |(_, then): &(Kind, Join)| matches!(then, Join::Next | Join::Aside);
    let start = kinds[..at].iter().rposition(ends).map_or(0, |i| i + 1);
    let end = at + kinds[at..].iter().position(ends).unwrap_or(0);
    let group = &kinds[start..=end];
    let last = end + 1 == kinds.len();
    let aside = group.last().is_some_and(|(_, then)| *then == Join::Aside);
    let either = group.iter().any(|(_, then)| *then == Join::Or);
    let piped = kinds[at].1 == Join::Pipe;
    let pass = !aside && !either && (last || stops) && (!piped || pipes_fail);
    // Another command of the list may be what failed.
    let mut others = group.iter().enumerate().filter(|(i, _)| start + i != at);
    let only = others.all(|(i, (kind, _))| {
        let after_a_pipe = i > 0 && group[i - 1].1 == Join::Pipe;
        *kind != Kind::Other || after_a_pipe
    });
    (pass, pass && last && only)
}

/// Where `cd` leads.
fn moved(here: &Folder, to: Option<&str>) -> Folder {
    let plain = |to: &&str| {
        !to.is_empty() && !to.starts_with('-') && !to.contains(['$', '~', '*', '?', '`'])
    };
    match to.filter(plain) {
        Some(to) => within(here, &Folder::At(PathBuf::from(to))),
        None => Folder::Unknown,
    }
}

fn within(here: &Folder, folder: &Folder) -> Folder {
    match (here, folder) {
        (_, Folder::At(to)) if to.is_absolute() => folder.clone(),
        (Folder::At(here), Folder::At(to)) => Folder::At(here.join(to)),
        _ => Folder::Unknown,
    }
}

/// What runs another program, which comes after its own options, and those of
/// them that take a value.
const WRAPPERS: &[(&str, &[&str])] = &[
    ("env", &["-u", "-C"]),
    ("time", &[]),
    ("nice", &["-n"]),
    ("nohup", &[]),
    ("command", &[]),
    ("exec", &[]),
    ("caffeinate", &["-t", "-w"]),
    ("stdbuf", &[]),
    ("xvfb-run", &[]),
    ("npx", &["-p", "--package"]),
    ("bunx", &[]),
];

/// Those whose first word says that another program comes after it.
const RUNNERS: &[(&str, &[&str])] = &[
    ("uv", &["run"]),
    ("poetry", &["run"]),
    ("pipenv", &["run"]),
    ("pdm", &["run"]),
    ("hatch", &["run"]),
    ("rye", &["run"]),
    ("bundle", &["exec"]),
    ("npm", &["exec", "x"]),
    ("pnpm", &["exec", "dlx"]),
    ("yarn", &["exec", "dlx"]),
    ("bun", &["x"]),
    ("mise", &["exec"]),
];

/// Options after which no test runs.
const NONE_RUNS: &[&str] = &[
    "--no-run",
    "--list",
    "--listTests",
    "--list-tests",
    "--help",
    "--version",
    "--collect-only",
    "--co",
    "--dry-run",
    "--just-print",
    "-DskipTests",
];

/// Options that name the folder, or the project, the tests are in.
const ELSEWHERE: &[&str] = &[
    "--manifest-path",
    "--dir",
    "--cwd",
    "--prefix",
    "--directory",
    "--project-dir",
    "--rootdir",
    "--root",
    "--config-path",
    "--project-directory",
    "-C",
];

/// The tests one command runs.
fn tests(words: &[String], depth: usize) -> Option<TestRun> {
    let assigns = |word: &str| {
        word.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    };
    let start = words.iter().position(|word| !assigns(word))?;
    let words = &words[start..];
    let (program, args) = words.split_first()?;
    let program = Path::new(program).file_name()?.to_str()?;
    let elsewhere = |word: &str| {
        ELSEWHERE.iter().any(|option| {
            word == *option || option.len() > 2 && word.starts_with(&format!("{option}="))
        })
    };
    if let Some((_, valued)) = WRAPPERS.iter().find(|(name, _)| *name == program) {
        let rest = after_options(args, valued);
        let run = tests(rest, depth)?;
        let moves = args[..args.len() - rest.len()].iter().any(|w| elsewhere(w));
        return Some(if moves { lost(run) } else { run });
    }
    if matches!(program, "timeout" | "gtimeout") {
        let args = after_options(args, &["-s", "-k", "--signal", "--kill-after"]);
        return tests(args.get(1..)?, depth);
    }
    if matches!(program, "sh" | "bash" | "zsh" | "dash") {
        let script = args
            .iter()
            .position(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('c'))?;
        return (depth < DEEPEST)
            .then(|| read(args.get(script + 1)?, depth + 1))
            .flatten();
    }
    if let Some((_, verbs)) = RUNNERS.iter().find(|(name, _)| *name == program)
        && let Some(at) = args.iter().position(|word| !word.starts_with('-'))
        && verbs.contains(&args[at].as_str())
    {
        let folder = args[..at].iter().any(|w| elsewhere(w));
        let run = tests(after_options(&args[at + 1..], &[]), depth)?;
        return Some(if folder { lost(run) } else { run });
    }
    if args.iter().any(|word| NONE_RUNS.contains(&word.as_str())) || !is_a_test(program, args) {
        return None;
    }
    let run = TestRun {
        tells_pass: true,
        tells_failure: true,
        folder: Folder::At(PathBuf::new()),
    };
    Some(if args.iter().any(|w| elsewhere(w)) {
        lost(run)
    } else {
        run
    })
}

fn lost(mut run: TestRun) -> TestRun {
    run.folder = Folder::Unknown;
    run
}

/// The words after the options of a wrapper, and what it sets.
fn after_options<'a>(mut args: &'a [String], valued: &[&str]) -> &'a [String] {
    while let Some((word, rest)) = args.split_first() {
        if !word.starts_with('-') {
            break;
        }
        args = if valued.contains(&word.as_str()) {
            rest.get(1..).unwrap_or_default()
        } else {
            rest
        };
        if word == "--" {
            break;
        }
    }
    args
}

/// Programs that only run tests.
const TESTERS: &[&str] = &[
    "pytest",
    "py.test",
    "vitest",
    "jest",
    "mocha",
    "ava",
    "rspec",
    "phpunit",
    "pest",
    "ctest",
    "tox",
    "nox",
    "bats",
    "nextest",
    "cargo-nextest",
];

/// Programs whose first word says what they do.
const VERBS: &[&str] = &[
    "go", "swift", "dotnet", "mix", "deno", "flutter", "dart", "zig", "bazel", "bazelisk", "sbt",
    "stack", "cabal", "lein", "rails", "composer", "crystal", "nim", "gleam", "forge", "anchor",
];

/// Those that run what a project names: a script, a target, a task.
const TASKS: &[&str] = &[
    "npm", "pnpm", "yarn", "bun", "make", "gmake", "just", "task", "rake", "mise", "nx", "turbo",
    "poe", "moon", "gradle", "gradlew", "mvn", "mvnw",
];

/// What runs a file.
const INTERPRETERS: &[&str] = &["bun", "node", "deno", "tsx", "ts-node", "python", "ruby"];

/// Whether `program` with `args` runs tests.
fn is_a_test(program: &str, args: &[String]) -> bool {
    let mut plain = args.iter().map(String::as_str);
    let mut plain = plain.by_ref().filter(|word| !word.starts_with(['-', '+']));
    let first = plain.next().unwrap_or_default();
    let has = |wanted: &str| args.iter().any(|word| word == wanted);
    if TESTERS.contains(&program) {
        return !matches!(first, "list" | "init" | "show-config" | "archive");
    }
    if program == "cargo" {
        // `--manifest-path x test`: the option takes the word after it.
        let mut words = args.iter().map(String::as_str);
        let verb = words.find(|w| matches!(*w, "test" | "t" | "nextest" | "llvm-cov"));
        let known = |w: &str| {
            !w.starts_with(['-', '+'])
                && matches!(
                    w,
                    "build"
                        | "b"
                        | "check"
                        | "c"
                        | "clippy"
                        | "run"
                        | "r"
                        | "doc"
                        | "bench"
                        | "add"
                        | "install"
                        | "fmt"
                        | "clean"
                        | "update"
                        | "fetch"
                        | "tree"
                )
        };
        let before = args.iter().take_while(|w| Some(w.as_str()) != verb);
        return match verb {
            Some("nextest") => words.any(|w| matches!(w, "run" | "r")),
            Some(_) => !before.into_iter().any(|w| known(w)),
            None => false,
        };
    }
    let python = program.starts_with("python");
    if python && let Some(at) = args.iter().position(|w| w == "-m") {
        let module = args.get(at + 1).map(String::as_str);
        return matches!(module, Some("pytest" | "unittest" | "nose2" | "tox"));
    }
    if program == "node" && has("--test") {
        return true;
    }
    if matches!(program, "playwright" | "cypress") {
        return matches!(first, "test" | "run");
    }
    if python && first.ends_with("manage.py") || program == "php" && first.ends_with("artisan") {
        return plain.next() == Some("test");
    }
    if VERBS.contains(&program) && first == "test" {
        return true;
    }
    if program == "zig" && first == "build" {
        return plain.next() == Some("test");
    }
    if TASKS.contains(&program) {
        let skipped = program.starts_with("gradle") && has("-x");
        let mut named = args.iter().map(String::as_str);
        let dry = matches!(program, "make" | "gmake" | "just") && has("-n");
        let changes = matches!(
            first,
            "install" | "i" | "add" | "remove" | "uninstall" | "link" | "view" | "info" | "why"
        );
        if !skipped && !dry && !changes && named.any(is_named_test) {
            return true;
        }
    }
    let interprets = python || INTERPRETERS.contains(&program);
    interprets && is_test_file(first)
}

/// `test`, `tests`, `test:unit`, `test-all`, `:app:test`, `unit:test`: what a
/// project calls its tests.
fn is_named_test(word: &str) -> bool {
    let mut parts = word.split([':', '-', '_']).filter(|part| !part.is_empty());
    let first = parts.next();
    let last = parts.next_back();
    let is = |part: Option<&str>| matches!(part, Some("test" | "tests"));
    !word.starts_with('-') && !word.contains(['/', '.', '=']) && (is(first) || is(last))
}

/// `tests/total.test.ts`, `total_test.py`, `test_total.py`, `total.spec.js`.
fn is_test_file(path: &str) -> bool {
    let name = Path::new(path).file_name().and_then(|name| name.to_str());
    let Some((stem, _)) = name.and_then(|name| name.rsplit_once('.')) else {
        return false;
    };
    stem.starts_with("test_")
        || [".test", "_test", ".spec", "_spec"]
            .iter()
            .any(|e| stem.ends_with(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told_of(line: &str) -> Option<(bool, bool)> {
        of(line).map(|run| (run.tells_pass, run.tells_failure))
    }

    #[test]
    fn only_a_program_that_runs_tests_is_a_test_run() {
        for line in [
            "cargo test",
            "cargo +1.90 test --workspace -- --nocapture",
            "RUST_LOG=debug cargo nextest run -p volee-daemon",
            "/opt/bin/cargo t",
            "env -u HOME CI=1 timeout -k 5 600 cargo test",
            "time npm test",
            "npm run test:unit",
            "pnpm --filter web test",
            "yarn test",
            "bun test",
            "bun tests/math.test.ts",
            "npx vitest run",
            "npx playwright test",
            "pnpm exec jest",
            "uv run pytest -q",
            "python3 -m pytest tests",
            "python manage.py test",
            "node --test",
            "go test ./...",
            "./gradlew :app:test",
            "mvn -q test",
            "make test",
            "just test",
            "bundle exec rspec",
            "bash -lc 'cargo test'",
            "zig build test",
        ] {
            assert_eq!(told_of(line), Some((true, true)), "{line}");
        }
        for line in [
            r#"git add tests/total.rs && git commit -m "Fix the test""#,
            "cat tests/total.rs",
            "ls test",
            "grep -rn test src",
            "echo cargo test",
            "cargo build --tests",
            "cargo test --no-run",
            "cargo nextest list",
            "cargo clippy --all-targets",
            "cargo run -- test",
            "pytest --collect-only",
            "npm install jest",
            "make -n test",
            "vim test.py",
            "git checkout test",
            "npm install test",
            "git commit -F - <<'EOF'\nfix: total\n\ncargo test\nEOF\ngit status",
            "",
        ] {
            assert_eq!(told_of(line), None, "{line}");
        }
    }

    #[test]
    fn an_exit_code_that_is_not_theirs_says_nothing() {
        for (line, wanted) in [
            // A pipe, what follows, a job in the background.
            ("cargo test 2>&1 | tail -5", (false, false)),
            ("cargo test; echo done", (false, false)),
            ("cargo test\ngit status", (false, false)),
            ("cargo test || true", (false, false)),
            ("make || cargo test", (false, false)),
            ("cargo test &", (false, false)),
            ("(cargo test)", (false, false)),
            ("if cargo test; then echo yes; fi", (false, false)),
            ("for p in a b; do cargo test -p $p; done", (false, false)),
            ("! cargo test", (false, false)),
            ("cargo test; cargo test -p b", (false, false)),
            // What tells it.
            ("cargo test > out.txt 2>&1", (true, true)),
            ("cd web && npm test", (true, true)),
            ("export CI=1; cargo test", (true, true)),
            ("cargo test && cargo test --doc", (true, true)),
            ("set -o pipefail; cargo test | tail", (true, true)),
            (
                "set -euo pipefail\ncargo test | tail\necho ok",
                (true, false),
            ),
            ("cat > a <<EOF\nmake\nEOF\ncargo test", (true, true)),
            ("cargo test # then the rest", (true, true)),
            ("cargo test \\\n  --workspace", (true, true)),
            // It passed, or something else failed.
            ("cargo fmt --check && cargo test", (true, false)),
            ("cargo test && git push", (true, false)),
        ] {
            assert_eq!(told_of(line), Some(wanted), "{line}");
        }
    }

    #[test]
    fn the_folder_is_the_one_the_line_goes_to() {
        let at = |line: &str| of(line).unwrap().folder;
        let folder = |path: &str| Folder::At(PathBuf::from(path));
        assert_eq!(at("cargo test"), folder(""));
        assert_eq!(at("cd web && npm test"), folder("web"));
        assert_eq!(at("cd /a && cd b && npm test"), folder("/a/b"));
        for unknown in [
            "cd $ROOT && cargo test",
            "cd ~/shop && cargo test",
            "cd - && cargo test",
            "cargo test --manifest-path ../b/Cargo.toml",
            "npm --prefix web test",
            "env -C web npm test",
            "pnpm -C web test",
            "(cd web && npm test)",
            "cargo test && cd web && npm test",
        ] {
            assert_eq!(at(unknown), Folder::Unknown, "{unknown}");
        }
    }
}
