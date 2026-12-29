//! What an agent runs and does, in words a person understands (ADR 0071, point 14).
//!
//! A command can hold a secret: a token in a variable, a header, an address with a
//! password. So a name is made of what is known to be harmless, never of what is left
//! once the dangerous is taken out: the program, and its argument when that is a verb of
//! a known program or the name of a file. In doubt, the program alone.
//!
//! Every text an agent chose goes through [`one_line`] before it leaves the daemon: it
//! ends in a terminal.

use serde_json::Value;

/// The longest description, in characters.
const SAID: usize = 120;
/// The longest program or argument.
const WORD: usize = 40;
/// How much of a command is read for its name.
const READ: usize = 4_000;
/// How many shells in a shell are opened.
const DEEP: usize = 3;
/// What a command nobody can name is called.
pub(crate) const A_COMMAND: &str = "a command";

/// Whether `c` commands a terminal, hides or reorders the text instead of being read.
pub(super) fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}'
            | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e0fff}')
}

/// The first line of `text` that says something, without what a terminal would act on,
/// at most `most` characters. What is missing is marked; `None` when nothing is left.
pub(crate) fn one_line(text: &str, most: usize) -> Option<String> {
    let plain = |line: &str| {
        let line: String = line
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .filter(|c| !hides(*c))
            .collect();
        line.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let mut lines = text
        .split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .map(plain)
        .filter(|line| !line.is_empty());
    let first = lines.next()?;
    let more = lines.next().is_some();
    if first.chars().count() <= most && !more {
        return Some(first);
    }
    let kept: String = first.chars().take(most.saturating_sub(1)).collect();
    Some(format!("{}…", kept.trim_end_matches([' ', '…', '.'])))
}

/// What the agent said something is for, on one line.
pub(crate) fn said(input: &Value) -> Option<String> {
    one_line(input.get("description")?.as_str()?, SAID)
}

/// The name of a command or a monitor: what the agent said it is for, else its program.
pub(crate) fn name_of(input: &Value) -> String {
    said(input)
        .or_else(|| of_command(input.get("command")?.as_str()?))
        .unwrap_or_else(|| A_COMMAND.to_owned())
}

/// One word of a command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Word {
    text: String,
    /// A variable or another command is in it: what it really is, nobody knows.
    unsure: bool,
    /// Its quote is never closed.
    open: bool,
}

/// Puts a finished word in the last command, unless a redirection takes it.
fn end(word: &mut Option<Word>, skip: &mut bool, all: &mut [Vec<Word>]) {
    if let Some(word) = word.take()
        && !std::mem::take(skip)
        && let Some(last) = all.last_mut()
    {
        last.push(word);
    }
}

/// The simple commands of a shell text, in order. No shell is written here: what is not
/// understood only makes a name shorter.
fn commands(text: &str) -> Vec<Vec<Word>> {
    let mut all: Vec<Vec<Word>> = vec![Vec::new()];
    let mut word: Option<Word> = None;
    // The next word is where a redirection goes.
    let mut skip = false;
    // What follows this line is a text given to a command, not commands.
    let mut document = false;
    let cut = text.chars().nth(READ).is_some();
    let mut chars = text.chars().take(READ).peekable();

    while let Some(c) = chars.next() {
        match c {
            '\n' if document => break,
            '\n' | ';' | '|' | '&' | '(' | ')' => {
                if c == '&' && chars.peek() == Some(&'>') {
                    continue;
                }
                end(&mut word, &mut skip, &mut all);
                skip = false;
                all.push(Vec::new());
            }
            c if c.is_whitespace() => end(&mut word, &mut skip, &mut all),
            '#' if word.is_none() => {
                while chars.peek().is_some_and(|c| *c != '\n') {
                    chars.next();
                }
            }
            '<' | '>' => {
                // `2>`: the number is no argument.
                let number = |w: &Word| w.text.chars().all(|c| c.is_ascii_digit());
                if word.as_ref().is_some_and(number) {
                    word = None;
                }
                end(&mut word, &mut skip, &mut all);
                let mut signs = String::from(c);
                while let Some(c) = chars.next_if(|c| matches!(c, '<' | '>' | '&' | '|' | '-')) {
                    signs.push(c);
                }
                document |= matches!(signs.as_str(), "<<" | "<<-");
                skip = true;
            }
            '\\' => match chars.next() {
                Some('\n') => {}
                Some(c) => word.get_or_insert_default().text.push(c),
                None => word.get_or_insert_default().open = true,
            },
            '\'' => {
                let word = word.get_or_insert_default();
                word.open = true;
                for c in chars.by_ref() {
                    if c == '\'' {
                        word.open = false;
                        break;
                    }
                    word.text.push(c);
                }
            }
            '"' => {
                let word = word.get_or_insert_default();
                word.open = true;
                while let Some(c) = chars.next() {
                    match c {
                        '"' => {
                            word.open = false;
                            break;
                        }
                        '\\' => word.text.extend(chars.next()),
                        c => {
                            word.unsure |= matches!(c, '$' | '`');
                            word.text.push(c);
                        }
                    }
                }
            }
            '$' | '`' => {
                let word = word.get_or_insert_default();
                word.unsure = true;
                word.text.push(c);
                // What runs inside is not what the command is.
                if c == '`' {
                    word.open = chars.by_ref().all(|c| c != '`');
                } else if chars.peek() == Some(&'(') {
                    let mut depth = 0_usize;
                    word.open = true;
                    for c in chars.by_ref() {
                        match c {
                            '(' => depth += 1,
                            ')' => depth = depth.saturating_sub(1),
                            _ => {}
                        }
                        if depth == 0 {
                            word.open = false;
                            break;
                        }
                    }
                }
            }
            c => word.get_or_insert_default().text.push(c),
        }
    }
    if let Some(word) = &mut word {
        word.open |= cut;
    }
    end(&mut word, &mut skip, &mut all);
    all.retain(|words| !words.is_empty());
    all
}

/// Shell words before a command that say nothing of it.
const BEFORE: &[&str] = &[
    "{", "}", "!", "if", "then", "elif", "else", "while", "until", "do",
];

/// Programs that run the command after them: the options of each that take the next
/// word, then those that take none.
const WRAPPERS: &[(&str, &[&str], &[&str])] = &[
    ("time", &[], &["-p", "-l"]),
    ("command", &[], &["-p"]),
    ("builtin", &[], &[]),
    ("exec", &["-a"], &["-c", "-l"]),
    ("nohup", &[], &[]),
    ("setsid", &[], &["-f", "-w"]),
    (
        "sudo",
        &["-u", "-g", "--user", "--group"],
        &[
            "-n",
            "-E",
            "-H",
            "-S",
            "-b",
            "--preserve-env",
            "--non-interactive",
        ],
    ),
    ("doas", &["-u"], &["-n"]),
    (
        "env",
        &["-u", "-C", "--unset", "--chdir"],
        &["-i", "-", "--ignore-environment"],
    ),
    ("nice", &["-n", "--adjustment"], &[]),
    (
        "timeout",
        &["-k", "-s", "--kill-after", "--signal"],
        &["-v", "--foreground", "--preserve-status"],
    ),
    (
        "gtimeout",
        &["-k", "-s", "--kill-after", "--signal"],
        &["-v", "--foreground", "--preserve-status"],
    ),
    ("stdbuf", &["-i", "-o", "-e"], &["-oL", "-eL", "-o0", "-e0"]),
    (
        "caffeinate",
        &["-t", "-w"],
        &["-d", "-i", "-m", "-s", "-u", "-dims"],
    ),
    ("lockf", &["-t"], &["-k", "-n", "-s"]),
    (
        "flock",
        &["-w", "-E", "--timeout"],
        &["-s", "-x", "-n", "-o", "-F"],
    ),
];

/// Commands that only prepare the next one.
const PREPARE: &[&str] = &[
    "cd", "pushd", "popd", "export", "unset", "set", "source", ".", "alias", "shopt", "umask",
    "trap", "ulimit", "local", "declare", "readonly", "for", "case", "esac", "select", "function",
    "fi", "done", "exit", "return", "break", "continue",
];

/// Commands so small that another one of the same text says more.
const SMALL: &[&str] = &[
    "echo", "printf", "sleep", "wait", "true", "false", ":", "mkdir", "test", "[", "[[", "read",
];

const SHELLS: &[&str] = &["sh", "bash", "zsh", "fish", "dash", "ksh"];

/// Programs whose first argument is a file to run.
const RUNNERS: &[&str] = &[
    "node", "ruby", "perl", "php", "lua", "tsx", "ts-node", "Rscript", "python", "python2",
    "python3",
];

/// The options of Python that take nothing. For another one, or another program, an
/// option ends what is read: a value may follow it.
const PYTHON_BARE: &[&str] = &["-u", "-B", "-O", "-I", "-E", "-s", "-q"];

/// Programs whose first argument is a verb, each with its options that take the next
/// word when they come before it.
const VERBS: &[(&str, &[&str])] = &[
    ("brew", &[]),
    ("bun", &["--cwd", "--filter"]),
    ("bundle", &[]),
    ("bunx", &[]),
    ("cargo", &["-C", "--manifest-path", "--config"]),
    ("composer", &["-d"]),
    ("deno", &[]),
    ("docker", &["-c", "--context", "-H", "--host"]),
    ("dotnet", &[]),
    ("gh", &["-R", "--repo"]),
    ("git", &["-C", "-c", "--git-dir", "--work-tree"]),
    ("glab", &["-R", "--repo"]),
    ("go", &["-C"]),
    ("gradle", &["-p"]),
    ("gradlew", &["-p"]),
    ("helm", &["-n", "--namespace"]),
    ("just", &["-f", "-d"]),
    ("kubectl", &["-n", "--namespace", "--context"]),
    ("launchctl", &[]),
    ("make", &["-C", "-f"]),
    ("mdbook", &[]),
    ("mix", &[]),
    ("mvn", &["-f"]),
    ("npm", &["--prefix"]),
    ("npx", &[]),
    ("nx", &[]),
    ("pip", &[]),
    ("pip3", &[]),
    ("pnpm", &["-C", "--dir", "-F", "--filter"]),
    ("podman", &["-c"]),
    ("poetry", &["-C", "--directory"]),
    ("rake", &["-f"]),
    ("rustup", &[]),
    ("swift", &[]),
    ("systemctl", &[]),
    ("terraform", &[]),
    ("tmux", &["-L", "-S", "-f"]),
    ("turbo", &[]),
    ("uv", &["--directory", "--project"]),
    ("uvx", &[]),
    ("vercel", &["--cwd"]),
    ("volee", &[]),
    ("yarn", &["--cwd"]),
    ("zig", &[]),
];

/// Options before a verb that take nothing in any program of [`VERBS`].
const BARE: &[&str] = &["-y", "--yes", "-q", "--quiet", "--verbose"];

/// The verbs that say little without the word after them, by program. That word is a
/// script, a file or a verb there, not an argument the program is given.
const RUN: &[(&str, &[&str])] = &[
    ("bun", &["run", "x"]),
    ("bundle", &["exec"]),
    ("cargo", &["nextest"]),
    ("deno", &["run", "task"]),
    ("docker", &["compose"]),
    ("go", &["run"]),
    ("npm", &["run", "exec"]),
    ("npx", &["nx"]),
    ("pnpm", &["run", "exec", "dlx"]),
    ("podman", &["compose"]),
    ("poetry", &["run"]),
    ("turbo", &["run"]),
    ("uv", &["run", "tool"]),
    ("yarn", &["run", "dlx"]),
];

fn base(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

/// Whether `text` is a short word: no sign that a value, an address or an assignment has.
fn is_word(text: &str) -> bool {
    text.chars().count() <= WORD
        && text.starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_'))
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
        && !text.chars().any(hides)
        && !is_a_value(text)
}

/// Whether `text` looks drawn at random: long, with letters and digits mixed, as keys,
/// tokens and commit ids are.
fn is_a_value(text: &str) -> bool {
    let stem = text.split('.').next().unwrap_or(text);
    let digits = stem.chars().filter(char::is_ascii_digit).count();
    let letters = stem.chars().filter(char::is_ascii_alphabetic).count();
    stem.chars().count() >= 16 && digits >= 3 && letters >= 3
}

/// A verb: `test`, `test:unit`, never something with a digit apart from its letters.
fn is_verb(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.chars().count() <= 24
        && text.split(':').all(is_word)
}

/// The name of the file `text` is the path of, when it can only be one.
fn file(text: &str) -> Option<&str> {
    let name = base(text);
    let (stem, end) = name.rsplit_once('.')?;
    let named = !stem.is_empty()
        && (1..=5).contains(&end.len())
        && end.starts_with(|c: char| c.is_ascii_alphabetic())
        && end.chars().all(|c| c.is_ascii_alphanumeric());
    (named && is_word(name) && !text.contains(['=', '@', ':'])).then_some(name)
}

/// How much a simple command says of the text it is in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Says {
    All,
    Little,
    Nothing,
}

/// The command a text of words runs, after variables, `sudo` or `env X=y`. `Err` with
/// the program that introduces it when what follows it is not known for sure.
fn unwrapped(mut words: &[Word]) -> Result<&[Word], &'static str> {
    let assigns = |word: &Word| {
        word.text.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    };
    while let Some((first, rest)) = words.split_first() {
        let program = base(&first.text);
        if assigns(first) || BEFORE.contains(&program) {
            words = rest;
            continue;
        }
        let wrapper = WRAPPERS.iter().copied().find(|(name, ..)| *name == program);
        let Some((name, valued, bare)) = wrapper.filter(|_| !first.unsure && !first.open) else {
            break;
        };
        words = rest;
        while let Some(option) = words.first().filter(|w| w.text.starts_with('-')) {
            let text = option.text.as_str();
            let attached = text
                .split_once('=')
                .is_some_and(|(o, _)| valued.contains(&o));
            let taken = if attached || bare.contains(&text) {
                1
            } else if valued.contains(&text) {
                2
            } else {
                return Err(name);
            };
            words = words.get(taken..).unwrap_or_default();
        }
        if name.ends_with("timeout") || name.ends_with("lockf") || name == "flock" {
            // How long, or the lock.
            words = words.get(1..).unwrap_or_default();
        }
        if words.is_empty() {
            return Err(name);
        }
    }
    Ok(words)
}

/// Where the text of `sh -c text` is among the words after the shell. An option after
/// the script is the script's own.
fn inline(args: &[Word]) -> Option<usize> {
    let mut at = 0;
    loop {
        let text = args.get(at)?.text.as_str();
        match text {
            "-o" | "+o" => at += 2,
            _ if !text.starts_with('-') || text.starts_with("--") => return None,
            _ if text.ends_with('c') => return Some(at + 1),
            _ => at += 1,
        }
    }
}

/// The name of one simple command, and how much it says.
fn simple(words: &[Word], deep: usize) -> Option<(Says, String)> {
    let words = match unwrapped(words) {
        Ok(words) => words,
        Err(wrapper) => return Some((Says::Little, wrapper.to_owned())),
    };
    let (first, args) = words.split_first()?;
    let program = base(&first.text);
    if first.open {
        return None;
    }
    if first.unsure {
        return script_somewhere(&first.text).map(|script| (Says::All, script.to_owned()));
    }
    if PREPARE.contains(&program) {
        return Some((Says::Nothing, program.to_owned()));
    }
    if SMALL.contains(&program) {
        return Some((Says::Little, program.to_owned()));
    }
    if !is_word(program) {
        return None;
    }
    if SHELLS.contains(&program)
        && let Some(at) = inline(args)
    {
        let inside = args.get(at).filter(|w| !w.open && deep > 0);
        let name = inside.and_then(|w| within(&w.text, deep - 1));
        return Some((Says::All, name.unwrap_or_else(|| program.to_owned())));
    }
    let name = match argument(program, args) {
        Some(argument) => format!("{program} {argument}"),
        None => program.to_owned(),
    };
    Some((Says::All, name))
}

/// The script of `$DIR/gate.sh`: where it is, nobody knows, but its name is written.
fn script_somewhere(text: &str) -> Option<&str> {
    let plain = !text.contains(['`', '(', ' ', '\n', '\t']);
    let below = text.starts_with('$') && text.contains('/');
    file(text).filter(|_| plain && below)
}

/// The file `sed`, `head`, `tail` or `wc` reads, their last word.
fn read_last<'a>(program: &str, args: &'a [Word]) -> Option<&'a str> {
    if !matches!(program, "sed" | "head" | "tail" | "wc") {
        return None;
    }
    let is_option = |word: &Word| word.text.starts_with('-');
    let (last, before) = args.split_last()?;
    // What `sed` writes may be a secret: its last word is a file only after a script.
    let script = before
        .last()
        .is_some_and(|w| !is_option(w) && !w.text.is_empty());
    if last.unsure || last.open || is_option(last) || program == "sed" && !script {
        return None;
    }
    file(&last.text)
}

/// The argument of `program` that tells what it does, when it can be shown.
fn argument(program: &str, args: &[Word]) -> Option<String> {
    if let Some(read) = read_last(program, args) {
        return Some(read.to_owned());
    }
    let mut args = args.iter();
    // One that nobody can tell ends what is read.
    let mut next = || args.next().filter(|w| !w.unsure && !w.open);
    if let Some((_, valued)) = VERBS.iter().find(|(name, _)| *name == program) {
        let verb = loop {
            let text = next()?.text.as_str();
            if valued.contains(&text) {
                next()?;
            } else if !(BARE.contains(&text) || program == "cargo" && text.starts_with('+')) {
                break text;
            }
        };
        if !is_verb(verb) {
            return file(verb).map(str::to_owned);
        }
        let more = RUN.iter().find(|(name, _)| *name == program);
        if more.is_some_and(|(_, verbs)| verbs.contains(&verb))
            && let Some(word) = next()
            && let Some(what) =
                file(&word.text).or(is_verb(&word.text).then_some(word.text.as_str()))
        {
            return Some(format!("{verb} {what}"));
        }
        return Some(verb.to_owned());
    }
    let mut first = next()?.text.as_str();
    let python = program.starts_with("python");
    if !(RUNNERS.contains(&program) || SHELLS.contains(&program) || python) {
        return file(first).map(str::to_owned);
    }
    while python && PYTHON_BARE.contains(&first) {
        first = next()?.text.as_str();
    }
    if python && first == "-m" {
        let module = next()?.text.as_str();
        return is_word(module).then(|| format!("-m {module}"));
    }
    // It can only be a script.
    let script = base(first);
    (!first.starts_with('-') && !first.contains(['=', '@', ':']) && is_word(script))
        .then(|| script.to_owned())
}

fn within(text: &str, deep: usize) -> Option<String> {
    let names = commands(text);
    let names = names.iter().filter_map(|words| simple(words, deep));
    // The first of those that say the most.
    names.min_by_key(|(says, _)| *says).map(|(_, name)| name)
}

/// The name of a command: its program and its own argument, such as `cargo test` or
/// `python3 import.py`. Neither a path, a variable nor a value; `None` when no program
/// can be told.
pub(crate) fn of_command(command: &str) -> Option<String> {
    within(command, DEEP)
}

/// The same, for a program as the process table writes it: its words, without their
/// quotes.
pub(crate) fn of_process(command: &str) -> String {
    let plain = |text: &str| Word {
        text: text.to_owned(),
        ..Word::default()
    };
    let words: Vec<Word> = command.split_whitespace().map(plain).collect();
    let shell = words
        .first()
        .is_some_and(|w| SHELLS.contains(&base(&w.text)));
    let text = shell.then(|| inline(&words[1..])).flatten();
    let name = match text {
        Some(at) => {
            let rest: Vec<&str> = command.split_whitespace().skip(1 + at).collect();
            of_command(rest.join(" ").trim_matches(['"', '\'']))
        }
        None => simple(&words, 0).map(|(_, name)| name),
    };
    name.unwrap_or_else(|| "a program".to_owned())
}

/// The host of an address, without the name and the password it may have.
fn host(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let place = rest.split(['/', '?', '#', '\\']).next()?;
    let host = place.rsplit('@').next()?;
    let host = host.split(':').next()?;
    let fits = (1..=60).contains(&host.len())
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    fits.then_some(host)
}

/// What a tool call does, in words, after the name of the agent: `changes query.rs`. For
/// a command, what the agent said it is for, as it wrote it.
pub(crate) fn did(tool: &str, input: Option<&Value>) -> String {
    let given = |key: &str| input.and_then(|input| input.get(key)?.as_str());
    let of_file = |verb: &str, else_: &str| {
        let path = given("file_path").or_else(|| given("notebook_path"));
        let name = path.and_then(|path| path.rsplit(['/', '\\']).next());
        match name.and_then(|name| one_line(name, WORD)) {
            Some(name) => format!("{verb} {name}"),
            None => format!("{verb} {else_}"),
        }
    };
    let say = |words: &str| words.to_owned();
    match tool {
        "Bash" | "PowerShell" => input.and_then(said).unwrap_or_else(|| {
            let name = given("command").and_then(of_command);
            format!("runs {}", name.as_deref().unwrap_or(A_COMMAND))
        }),
        "Edit" | "MultiEdit" | "NotebookEdit" => of_file("changes", "a file"),
        "Write" => of_file("writes", "a file"),
        "Read" => of_file("reads", "a file"),
        "Grep" | "Glob" | "LS" | "LSP" => say("searches the files"),
        "WebSearch" => say("searches the web"),
        "WebFetch" => match given("url").and_then(host) {
            Some(host) => format!("opens {host}"),
            None => say("opens a web page"),
        },
        "Agent" | "Task" => match input.and_then(said) {
            Some(task) => format!("starts a subagent: {task}"),
            None => say("starts a subagent"),
        },
        "Monitor" => match input.and_then(said) {
            Some(what) => format!("watches: {what}"),
            None => say("starts a monitor"),
        },
        "SendMessage" => {
            // The address of a session says nothing to a person.
            let to = given("to").filter(|to| !to.contains(['/', ':']));
            match to.and_then(|to| one_line(to, WORD)) {
                Some(to) => format!("writes to {to}"),
                None => say("writes to another agent"),
            }
        }
        "TodoWrite" | "TaskCreate" | "TaskUpdate" => say("updates its list of tasks"),
        "TaskGet" | "TaskList" => say("reads its list of tasks"),
        "TaskOutput" | "BashOutput" => say("reads what a task wrote"),
        "TaskStop" | "KillShell" => say("stops a task"),
        "AskUserQuestion" => say("asks a question"),
        "ExitPlanMode" => say("proposes a plan"),
        "ToolSearch" => say("looks for a tool"),
        "Skill" => match given("skill").and_then(|name| one_line(name, WORD)) {
            Some(name) => format!("uses the skill {name}"),
            None => say("uses a skill"),
        },
        _ => {
            let of_server = tool.strip_prefix("mcp__").and_then(|t| t.split_once("__"));
            let name = |text: &str| one_line(text, WORD).unwrap_or_else(|| say("a tool"));
            match of_server {
                Some((server, tool)) => format!("uses {} of {}", name(tool), name(server)),
                None => format!("uses {}", name(tool)),
            }
        }
    }
}

#[cfg(test)]
mod tests;
