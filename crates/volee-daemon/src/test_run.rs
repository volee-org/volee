//! Whether a shell command runs tests, and what its exit code says of them.
//!
//! Only a plain form is believed: `cd <folder>` or variables of a short list, then
//! a launcher of the list with options of the list, and `&&` between commands.
//! Everything else that names tests (a pipe, `;`, a redirection, an option nobody
//! listed) ran tests whose result is not known: neither a pass nor a failure.
//! A part of the tests that passes says nothing of the others.

use std::path::PathBuf;

/// The tests a line runs.
#[allow(clippy::struct_excessive_bools)] // Each says one thing of the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TestRun {
    /// The line that ends well says that they passed.
    pub(crate) tells_pass: bool,
    /// The line that fails says that they failed.
    pub(crate) tells_failure: bool,
    /// The command that runs all of them, where these ran, when they are all of
    /// them or a part.
    pub(crate) all: Option<String>,
    /// They are all of them.
    pub(crate) whole: bool,
    /// The line names a launcher of all of them, whatever else it does: a pipe
    /// or a redirection hides their result, not that they run.
    pub(crate) every: bool,
    /// Cargo was not told to test every package: where the root of a workspace is
    /// a package, it tests that one alone.
    pub(crate) one_package: bool,
    /// Where they ran, from where the line started; `None` when that is not
    /// known.
    pub(crate) folder: Option<PathBuf>,
}

/// What launches the tests of a project.
struct Launcher {
    /// Its words, in one of its forms.
    names: &'static [&'static str],
    /// What it needs to run all of them.
    all: &'static str,
    /// The options with which it still runs all of them; one that ends with `=`
    /// takes a value.
    whole: &'static str,
    /// Those that leave a part of them; `*` is any word that is no option.
    part: &'static str,
}

const PLAIN: &str = "-q --quiet -v --verbose";
const SCRIPT: &str = "-s --silent -- --run --ci --coverage --workspaces -ws -r --recursive";
const CARGO: &str = "--workspace --all --all-features --features= -F= --all-targets --locked \
    --offline --frozen --release -r --no-fail-fast -q --quiet -v --verbose --color= -j= --jobs= \
    --no-capture -- --nocapture --test-threads= --cargo-profile=";
const CARGO_PART: &str = "-p= --package= --lib --bins --tests --doc --test= --bin= \
    --no-default-features --profile= -P= *";

const LAUNCHERS: &[Launcher] = &[
    Launcher {
        names: &["cargo test", "cargo t", "cargo nextest run"],
        all: " --workspace",
        whole: CARGO,
        part: CARGO_PART,
    },
    // A script of the project may be named anything: only `test` is believed.
    Launcher {
        names: &[
            "npm test",
            "npm t",
            "npm run test",
            "pnpm test",
            "pnpm run test",
            "pnpm -r test",
            "yarn test",
            "yarn run test",
            "bun run test",
        ],
        all: "",
        whole: SCRIPT,
        part: "",
    },
    Launcher {
        names: &[
            "bun test",
            "npx vitest run",
            "pnpm vitest run",
            "yarn vitest run",
            "bunx vitest run",
            "vitest run",
            "npx jest",
            "yarn jest",
        ],
        all: "",
        whole: SCRIPT,
        part: "*",
    },
    Launcher {
        names: &[
            "pytest",
            "python -m pytest",
            "python3 -m pytest",
            "uv run pytest",
            "uv run -m pytest",
            "uv run python -m pytest",
            "poetry run pytest",
        ],
        all: "",
        whole: "-q -qq -v -vv -x -s -ra --tb= -n= --color= --cov --cov= .",
        part: "-k= -m= --lf --last-failed *",
    },
    Launcher {
        names: &["go test"],
        all: " ./...",
        whole: "./... -race -v -cover -count= -timeout= -failfast",
        part: "-run= -short *",
    },
    Launcher {
        names: &["make test"],
        all: "",
        whole: "-s -j= --silent",
        part: "",
    },
    Launcher {
        names: &["just test", "task test"],
        all: "",
        whole: "",
        part: "",
    },
    Launcher {
        names: &[
            "mvn test",
            "mvn verify",
            "mvnw test",
            "mvnw verify",
            "gradle test",
            "gradle check",
            "gradlew test",
            "gradlew check",
        ],
        all: "",
        whole: "-q -B --batch-mode --no-daemon --info --stacktrace --console= -T=",
        part: "",
    },
    Launcher {
        names: &[
            "deno test",
            "deno task test",
            "python -m unittest",
            "python3 -m unittest",
            "python manage.py test",
            "python3 manage.py test",
            "tox",
            "nox",
            "swift test",
        ],
        all: "",
        whole: PLAIN,
        part: "",
    },
    Launcher {
        names: &[
            "npx playwright test",
            "node --test",
            "bundle exec rspec",
            "rspec",
            "phpunit",
        ],
        all: "",
        whole: "",
        part: "*",
    },
    Launcher {
        names: &[
            "rails test",
            "rake test",
            "composer test",
            "mix test",
            "dotnet test",
            "zig build test",
        ],
        all: "",
        whole: "",
        part: "",
    },
    Launcher {
        names: &["ctest"],
        all: "",
        whole: "--output-on-failure -j=",
        part: "",
    },
];

/// The variables that change nothing of what the tests are.
const HARMLESS: &[&str] = &[
    "CI",
    "RUST_BACKTRACE",
    "RUST_LOG",
    "FORCE_COLOR",
    "NO_COLOR",
    "CARGO_TERM_COLOR",
    "TERM",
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
    let (mut found, mut told, mut others, mut whole) = (false, false, false, true);
    let (mut all, mut one_package) = (None, false);
    for words in &commands {
        let mut words = words.as_slice();
        while let Some((first, rest)) = words.split_first()
            && (assigns(first) || SHELL.contains(&first.as_str()))
        {
            plain &= harmless(first);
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
            "export" => plain &= args.iter().all(|word| harmless(word)),
            _ => {
                match launches(words) {
                    Some(Run::Known(each, command)) => {
                        (found, told) = (true, true);
                        whole &= each;
                        one_package |= command.starts_with("cargo ") && !every_package(words);
                        all = Some(command);
                    }
                    Some(Run::Named) => (found, others) = (true, true),
                    // The shell stops at another program when it fails, and git
                    // may change what is tested.
                    None => {
                        others = true;
                        plain &= is_known(program) && (found || program != "git");
                    }
                }
            }
        }
    }
    found.then(|| TestRun {
        tells_pass: plain && told,
        // `make` ends the same when it has no such target.
        tells_failure: plain && told && !others && all.as_deref() != Some("make test"),
        whole: plain && told && whole,
        every: told && whole,
        one_package,
        all,
        folder: plain.then_some(folder),
    })
}

/// Whether cargo is told to take every package of the workspace.
fn every_package(words: &[String]) -> bool {
    let mut options = words.iter().take_while(|word| *word != "--");
    options.any(|word| matches!(word.as_str(), "--workspace" | "--all"))
}

pub(crate) fn assigns(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Whether an assignment changes nothing of the tests: the variables of the list,
/// and a folder more to find programs in.
pub(crate) fn harmless(word: &str) -> bool {
    assigns(word)
        && word.split_once('=').is_some_and(|(name, value)| {
            HARMLESS.contains(&name) || name == "PATH" && value.ends_with(":$PATH")
        })
}

fn file_name(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

/// Whether `program` is one volee knows, which does nothing to the shell.
fn is_known(program: &str) -> bool {
    let name = file_name(program);
    let mut names = LAUNCHERS.iter().flat_map(|launcher| launcher.names);
    matches!(name, "git" | "echo") || names.any(|named| named.split(' ').next() == Some(name))
}

/// The tests of one command.
enum Run {
    /// In a form that is known: whether they are all of them, and the command that
    /// runs them all.
    Known(bool, String),
    /// It names some.
    Named,
}

/// Whether a command runs tests.
fn launches(words: &[String]) -> Option<Run> {
    let program = file_name(&words[0]);
    let spoken = |at: usize| if at == 0 { program } else { words[at].as_str() };
    let mut found = false;
    for launcher in LAUNCHERS {
        for name in launcher.names {
            let named: Vec<&str> = name.split(' ').collect();
            if words.len() < named.len() || (0..named.len()).any(|at| spoken(at) != named[at]) {
                continue;
            }
            found = true;
            let args = &words[named.len()..];
            let all = format!("{name}{}", launcher.all);
            // Alone, `go test` tests one folder.
            let whole = all_known(args, launcher.whole, false)
                && (*name != "go test" || args.iter().any(|arg| arg == "./..."));
            if whole || all_known(args, &format!("{} {}", launcher.whole, launcher.part), true) {
                return Some(Run::Known(whole, all));
            }
        }
    }
    if found {
        return Some(Run::Named);
    }
    // `git` and `echo` are known, and run none.
    let may = BEFORE.contains(&program) || is_known(program) && !matches!(program, "git" | "echo");
    let mut spoken = words[1..].iter().flat_map(|word| word.split([' ', '/']));
    (may && spoken.any(names_tests)).then_some(Run::Named)
}

/// Whether every word of `args` is an option of `options`, or its value, or when
/// `words` is set and `options` has a `*`, a word that is no option.
fn all_known(args: &[String], options: &str, words: bool) -> bool {
    let words = words && options.split_whitespace().any(|option| option == "*");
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
            None if words && !arg.starts_with('-') => {}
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
pub(crate) fn split(line: &str) -> (Vec<Vec<String>>, bool) {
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
            "cargo test --workspace -- --nocapture",
            "cargo test --features=a,b --jobs 4",
            "RUST_LOG=debug cargo nextest run --no-fail-fast",
            "PATH=/opt/x/bin:$PATH /opt/bin/cargo t",
            "export PATH=/opt/x/bin:$PATH && cargo nextest run",
            "cd web && npm test",
            "cd \"/w/my shop\" && cargo test",
            "cargo test # all of them",
            "cargo test \\\n  --workspace",
            "npm t",
            "just test",
            "CI=1 npm run test",
            "bun test",
            "npx vitest run",
            "uv run pytest -q",
            ".venv/bin/pytest -q",
            "go test -race ./...",
            "./gradlew check",
            "cargo test && npm test",
        ] {
            assert_eq!(told_of(line), Some((true, true)), "{line}");
            assert!(of(line).unwrap().whole, "{line}");
        }
        // They passed; or something else of the line failed.
        for line in [
            "cargo fmt --check && cargo clippy && cargo test",
            "cargo test && git push",
            // `make` ends the same with no such target.
            "make test -j 8",
        ] {
            assert_eq!(told_of(line), Some((true, false)), "{line}");
            assert!(of(line).unwrap().whole, "{line}");
        }
    }

    #[test]
    fn cargo_tests_every_package_only_when_it_is_told_to() {
        for (line, one) in [
            ("cargo test", true),
            ("cargo nextest run --locked", true),
            ("cargo test -- --all", true),
            ("cargo test --all", false),
            ("cargo nextest run --workspace", false),
            ("npm test", false),
        ] {
            assert_eq!(of(line).unwrap().one_package, one, "{line}");
        }
    }

    #[test]
    fn a_part_of_the_tests_says_nothing_of_the_others() {
        for (line, all) in [
            ("cargo test -p volee-core", "cargo test --workspace"),
            ("cargo test --lib", "cargo test --workspace"),
            ("cargo test --doc", "cargo test --workspace"),
            ("cargo test total", "cargo test --workspace"),
            ("cargo nextest run -p a", "cargo nextest run --workspace"),
            (
                "cargo nextest run && cargo test --doc",
                "cargo test --workspace",
            ),
            ("go test", "go test ./..."),
            ("go test ./total", "go test ./..."),
            ("pytest tests/total.py -k tax", "pytest"),
            ("bun test src/total", "bun test"),
        ] {
            let run = of(line).unwrap();
            assert!(!run.whole && run.tells_failure, "{line}: {run:?}");
            assert_eq!(run.all.as_deref(), Some(all), "{line}");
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
            "cargo test --test",
            "cargo test -- --list",
            "git stash && cargo test",
            "git checkout main && cargo test && git checkout -",
            // A variable may change what runs.
            "MAKEFLAGS=-n make test",
            "PYTEST_ADDOPTS=--co pytest",
            "GOFLAGS=-run=xxx go test ./...",
            "RUSTC=/usr/bin/true cargo test",
            "PATH=/opt/none cargo test",
            "export PYTEST_ADDOPTS=--co && pytest",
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
            // What a script of that name does, only the project knows.
            "npm run check",
            "just check",
            "make ci",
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
