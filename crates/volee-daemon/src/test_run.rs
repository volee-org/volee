//! Whether a shell command runs tests, and what its exit code says of them.
//!
//! Only a plain form is believed: `cd <folder>` or variables, then a launcher of
//! the list with options of the list, and `&&` between commands. Everything else
//! that names tests (a pipe, `;`, a redirection, an option nobody listed) ran
//! tests whose result is not known: neither a pass nor a failure.

use std::path::PathBuf;

/// The tests a line runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TestRun {
    /// The line that ends well says that they passed.
    pub(crate) tells_pass: bool,
    /// The line that fails says that they failed.
    pub(crate) tells_failure: bool,
    /// Where they ran, from where the line started; `None` when that is not
    /// known.
    pub(crate) folder: Option<PathBuf>,
}

const CARGO: &str = "--workspace --all --all-features --no-default-features --features= -F= \
    --all-targets --tests --lib -p= --package= --locked --offline --frozen --release -r \
    --no-fail-fast -q --quiet -v --verbose --color= -j= --jobs= --profile= --cargo-profile= -P= \
    --no-capture -- --nocapture --test-threads=";
const SCRIPT: &str = "-s --silent -- --run --ci --coverage --workspaces -ws -r --recursive";
const PYTEST: &str = "-q -qq -v -vv -x -s -ra --tb= -n= --color= --cov --cov= tests tests/ .";
const GO: &str = "./... -race -v -cover -count= -timeout= -failfast";
const MAKE: &str = "-s -j= --silent";
const JVM: &str = "-q -B --batch-mode --no-daemon --info --stacktrace --console= -T=";
const PLAIN: &str = "-q --quiet -v --verbose";

/// What launches the tests of a project, and the options known not to change
/// that; one that ends with `=` takes a value.
const LAUNCHERS: &[(&str, &str)] = &[
    ("cargo test", CARGO),
    ("cargo t", CARGO),
    ("cargo nextest run", CARGO),
    ("npm test", SCRIPT),
    ("npm t", SCRIPT),
    ("npm run test", SCRIPT),
    ("npm run check", SCRIPT),
    ("npm run ci", SCRIPT),
    ("pnpm test", SCRIPT),
    ("pnpm run test", SCRIPT),
    ("pnpm run check", SCRIPT),
    ("pnpm -r test", SCRIPT),
    ("yarn test", SCRIPT),
    ("yarn run test", SCRIPT),
    ("bun test", SCRIPT),
    ("bun run test", SCRIPT),
    ("bun run check", SCRIPT),
    ("deno test", PLAIN),
    ("deno task test", PLAIN),
    ("npx vitest run", SCRIPT),
    ("pnpm vitest run", SCRIPT),
    ("yarn vitest run", SCRIPT),
    ("bunx vitest run", SCRIPT),
    ("vitest run", SCRIPT),
    ("npx jest", SCRIPT),
    ("yarn jest", SCRIPT),
    ("npx playwright test", ""),
    ("node --test", ""),
    ("pytest", PYTEST),
    ("python -m pytest", PYTEST),
    ("python3 -m pytest", PYTEST),
    ("uv run pytest", PYTEST),
    ("uv run -m pytest", PYTEST),
    ("uv run python -m pytest", PYTEST),
    ("poetry run pytest", PYTEST),
    ("python -m unittest", PLAIN),
    ("python3 -m unittest", PLAIN),
    ("python manage.py test", PLAIN),
    ("python3 manage.py test", PLAIN),
    ("tox", PLAIN),
    ("nox", PLAIN),
    ("go test", GO),
    ("make test", MAKE),
    ("make check", MAKE),
    ("make ci", MAKE),
    ("just test", MAKE),
    ("just check", MAKE),
    ("just ci", MAKE),
    ("task test", MAKE),
    ("mvn test", JVM),
    ("mvn verify", JVM),
    ("mvnw test", JVM),
    ("mvnw verify", JVM),
    ("gradle test", JVM),
    ("gradle check", JVM),
    ("gradlew test", JVM),
    ("gradlew check", JVM),
    ("bundle exec rspec", ""),
    ("rspec", ""),
    ("rails test", ""),
    ("rake test", ""),
    ("phpunit", ""),
    ("composer test", ""),
    ("mix test", ""),
    ("swift test", PLAIN),
    ("dotnet test", ""),
    ("zig build test", ""),
    ("ctest", "--output-on-failure -j="),
];

/// What may stand before a launcher, or name it, in a form that is not plain.
const BEFORE: &[&str] = &[
    "env",
    "time",
    "timeout",
    "gtimeout",
    "nice",
    "nohup",
    "command",
    "exec",
    "caffeinate",
    "sh",
    "bash",
    "zsh",
    "npx",
    "bunx",
    "uv",
    "poetry",
    "rustup",
    "nix",
    "direnv",
    "docker",
    "turbo",
    "nx",
    "vitest",
    "jest",
    "mocha",
];

/// Words of the shell that may come before a command.
const SHELL: &[&str] = &[
    "!", "{", "if", "elif", "while", "until", "do", "then", "else",
];

/// The tests that `line` runs, when it runs some.
pub(crate) fn of(line: &str) -> Option<TestRun> {
    let (commands, mut plain) = split(line);
    let mut folder = PathBuf::new();
    let (mut found, mut told, mut others) = (false, false, false);
    for words in &commands {
        let mut words = words.as_slice();
        while let Some((first, rest)) = words.split_first()
            && (assigns(first) || SHELL.contains(&first.as_str()))
        {
            plain &= assigns(first);
            words = rest;
        }
        let Some((program, args)) = words.split_first() else {
            continue;
        };
        plain &= !words.iter().any(|word| word.contains('$')) || program == "export";
        match program.as_str() {
            "cd" => match args {
                [to] if !found && !to.starts_with(['-', '~']) && !to.contains(['*', '?']) => {
                    folder.push(to);
                }
                _ => plain = false,
            },
            "export" => plain &= args.iter().all(|word| assigns(word)),
            _ => {
                if let Some(known) = launches(words) {
                    found = true;
                    told |= known;
                    others |= !known;
                } else {
                    // The shell stops at another program when it fails.
                    others = true;
                    plain &= is_known(program);
                }
            }
        }
    }
    found.then(|| TestRun {
        tells_pass: plain && told,
        tells_failure: plain && told && !others,
        folder: plain.then_some(folder),
    })
}

fn assigns(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn file_name(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

/// Whether `program` is one volee knows, which does nothing to the shell.
fn is_known(program: &str) -> bool {
    let name = file_name(program);
    let of = |(launcher, _): &(&str, &str)| launcher.split(' ').next() == Some(name);
    matches!(name, "git" | "echo") || LAUNCHERS.iter().any(of)
}

/// Whether a command runs tests: `Some(true)` in a form that is known, and
/// `Some(false)` when it only names some.
fn launches(words: &[String]) -> Option<bool> {
    let program = file_name(&words[0]);
    let spoken = |at: usize| if at == 0 { program } else { words[at].as_str() };
    let rest = LAUNCHERS.iter().filter_map(|(launcher, options)| {
        let named: Vec<&str> = launcher.split(' ').collect();
        let same = words.len() >= named.len() && (0..named.len()).all(|at| spoken(at) == named[at]);
        same.then(|| (&words[named.len()..], *options))
    });
    let mut known = false;
    let mut found = false;
    for (args, options) in rest {
        found = true;
        known |= all_known(args, options);
    }
    if found {
        return Some(known);
    }
    // `git` and `echo` are known, and run none.
    let may = BEFORE.contains(&program) || is_known(program) && !matches!(program, "git" | "echo");
    let mut spoken = words[1..].iter().flat_map(|word| word.split([' ', '/']));
    (may && spoken.any(names_tests)).then_some(false)
}

/// Whether every word of `args` is an option of `options`, or its value.
fn all_known(args: &[String], options: &str) -> bool {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let takes = |option: &str| option.strip_suffix('=').map(str::to_owned);
        let plain = options.split_whitespace().any(|option| option == arg);
        let with_value = options
            .split_whitespace()
            .filter_map(takes)
            .find(|option| arg == option || arg.starts_with(&format!("{option}=")));
        match with_value {
            Some(option) if *arg == option => {
                if args.next().is_none_or(|value| value.starts_with('-')) {
                    return false;
                }
            }
            Some(_) => {}
            None if plain && !arg.ends_with('=') => {}
            None => return false,
        }
    }
    true
}

/// `test`, `tests`, `test:unit`, `:app:test`, `pytest`: what tests are called.
fn names_tests(word: &str) -> bool {
    let runners = ["pytest", "vitest", "jest", "nextest", "rspec", "phpunit"];
    runners.contains(&word)
        || !word.starts_with('-')
            && word
                .split([':', '-', '_'])
                .any(|part| matches!(part, "test" | "tests"))
}

/// The commands of a line in their words, and whether only `&&` is between them,
/// with nothing the shell reads as more than words.
fn split(line: &str) -> (Vec<Vec<String>>, bool) {
    let mut found: Vec<Vec<String>> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut plain = true;
    // The here-documents that start on the next line, by the word that ends them.
    let mut documents: Vec<String> = Vec::new();
    let mut chars = line.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' | '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next() {
                        Some(end) if end == c => break,
                        Some('\\') if c == '"' => word.extend(chars.next()),
                        Some(inside) => {
                            plain &= c == '\'' || inside != '`';
                            word.push(inside);
                        }
                        None => {
                            plain = false;
                            break;
                        }
                    }
                }
            }
            '\\' => match chars.next() {
                Some('\n') | None => {}
                Some(c) => word.get_or_insert_default().push(c),
            },
            '#' if word.is_none() => while chars.next_if(|c| *c != '\n').is_some() {},
            ' ' | '\t' | '\r' => words.extend(word.take()),
            '<' if chars.next_if_eq(&'<').is_some() => {
                plain = false;
                let rest = |c: &char| !matches!(c, '\n' | ';' | '|' | '&' | ')');
                let named: String = std::iter::from_fn(|| chars.next_if(rest)).collect();
                let named = named.trim_start_matches(['-', ' ']);
                let last = named.split(' ').next().unwrap_or_default();
                documents.push(last.replace(['\'', '"', '\\'], ""));
            }
            '&' | '\n' | ';' | '|' | '(' | ')' | '`' | '<' | '>' => {
                plain &= c == '&' && chars.next_if_eq(&'&').is_some();
                words.extend(word.take());
                found.push(std::mem::take(&mut words));
                if c == '\n' {
                    for last in documents.drain(..) {
                        while chars.peek().is_some() {
                            let line: String = chars.by_ref().take_while(|c| *c != '\n').collect();
                            if line.trim() == last {
                                break;
                            }
                        }
                    }
                }
            }
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    found.push(words);
    plain &= found.iter().all(|words| !words.is_empty());
    (found, plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the line that ends well, and the one that fails, say it.
    fn told_of(line: &str) -> Option<(bool, bool)> {
        of(line).map(|run| (run.tells_pass, run.tells_failure))
    }

    #[test]
    fn a_plain_line_tells_how_its_tests_ended() {
        for line in [
            "cargo test",
            "cargo test --workspace --all-features --locked",
            "cargo test -p volee-daemon -- --nocapture",
            "cargo test --features=a,b --jobs 4",
            "RUST_LOG=debug cargo nextest run -p volee-daemon",
            "PATH=/opt/x/bin:$PATH /opt/bin/cargo t",
            "export PATH=/opt/x/bin:$PATH && cargo nextest run",
            "cd web && npm test",
            "cd \"/w/my shop\" && cargo test",
            "cargo test # all of them",
            "cargo test \\\n  --workspace",
            "npm t",
            "npm run check",
            "just check",
            "just ci",
            "make check",
            "make test -j 8",
            "bun test",
            "npx vitest run",
            "uv run pytest -q",
            ".venv/bin/pytest -q tests/",
            "go test -race ./...",
            "./gradlew check",
            "cargo test && npm test",
        ] {
            assert_eq!(told_of(line), Some((true, true)), "{line}");
        }
        // They passed; or something else of the line failed.
        for line in [
            "cargo fmt --check && cargo clippy && cargo test",
            "cargo test && git push",
            "cargo nextest run && cargo test --doc",
        ] {
            assert_eq!(told_of(line), Some((true, false)), "{line}");
        }
    }

    #[test]
    fn any_other_form_says_that_their_result_is_not_known() {
        for line in [
            // The exit code is not theirs.
            "cargo test 2>&1 | tail -5",
            "cargo test; echo done",
            "cargo test\ngit status",
            "cargo test || true",
            "cargo test &",
            "(cargo test)",
            "! cargo test",
            "if cargo test; then echo yes; fi",
            "for p in a b; do cargo test -p $p; done",
            "set -e; cargo test && echo passed; git status",
            "set -o pipefail; set +o pipefail; cargo test | tail",
            "cargo test > out.txt",
            "exit 0 && cargo test",
            "alias cargo=true && cargo test",
            "cat > a <<EOF\nmake\nEOF\ncargo test",
            // No test may run, or fail.
            "cargo test --no-run",
            "cargo test -h",
            "cargo test total",
            "cargo test --test",
            "cargo test -- --list",
            "cargo nextest list tests",
            "go test -c ./...",
            "go test -list . ./...",
            "pytest --collect-only",
            "pytest --markers",
            "npm test -- --passWithNoTests",
            "npm run test --if-present",
            "npm run test:clean",
            "mvn test -DskipTests",
            "mvn -Dmaven.test.skip=true test",
            "mvn test -Dmaven.test.failure.ignore=true",
            "make -n test",
            "make -i test",
            // Launched by something else.
            "timeout 600 cargo test",
            "bash -lc 'cargo test'",
            "cargo +1.90 test",
            // Where, nobody knows.
            "cd $ROOT && cargo test",
            "cd ~/shop && cargo test",
            "cd - && cargo test",
            "cd \"$(git rev-parse --show-toplevel)\" && cargo test",
            "cargo test --manifest-path ../b/Cargo.toml",
            "npm --prefix web test",
            "cargo test && cd web && npm test",
        ] {
            assert_eq!(told_of(line), Some((false, false)), "{line}");
        }
    }

    #[test]
    fn a_line_that_only_says_the_word_ran_none() {
        for line in [
            r#"git add tests/total.rs && git commit -m "Fix: cargo test""#,
            "git commit -F - <<'EOF'\nfix: total\n\ncargo test\nEOF\ngit status",
            "git checkout test",
            "cat tests/total.rs",
            "ls test",
            "grep -rn test src | head",
            "echo cargo test",
            "cargo build --tests",
            "cargo clippy --all-targets",
            "vim test.py",
            "",
        ] {
            assert_eq!(told_of(line), None, "{line}");
        }
    }

    #[test]
    fn the_folder_is_the_one_the_line_goes_to() {
        let at = |line: &str| of(line).unwrap().folder;
        for (line, folder) in [
            ("cargo test", ""),
            ("cd web && npm test", "web"),
            ("cd /a && cd b && npm test", "/a/b"),
        ] {
            assert_eq!(at(line), Some(PathBuf::from(folder)), "{line}");
        }
        assert_eq!(at("cd web && npm test | tail"), None);
    }
}
