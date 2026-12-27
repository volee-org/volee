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

/// One command, or several one after the other: every effect is said.
fn command(text: &str) -> Option<Effect> {
    let known: Vec<Option<Effect>> = parts(text)?
        .iter()
        .map(|words| one(&words.iter().map(String::as_str).collect::<Vec<_>>()))
        .collect();
    let whole = known.iter().all(Option::is_some);
    let mut said = together(known.into_iter().flatten())?;
    if !whole {
        // A loss is said even when the rest is not known, and never the reverse.
        if said.level < Level::High {
            return None;
        }
        said.words
            .push_str(" The rest of the command does more, which volee does not know.");
    }
    Some(said)
}

/// Several effects in one: what only reads is left out when the rest does more.
fn together(found: impl IntoIterator<Item = Effect>) -> Option<Effect> {
    let found: Vec<Effect> = found.into_iter().collect();
    let level = found.iter().map(|one| one.level).max()?;
    let mut words: Vec<String> = Vec::new();
    for one in found {
        if (one.level > Level::Low || level == Level::Low) && !words.contains(&one.words) {
            words.push(one.words);
        }
    }
    Some(effect(level, words.join(" ")))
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
            // Inside a word it is only itself, as in `HEAD~3`.
            (None, '~')
                if word
                    .as_ref()
                    .is_some_and(|word| !word.is_empty() && !word.ends_with([':', '='])) =>
            {
                word.get_or_insert_default().push(c);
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

/// Names of a command, each between quotes: what is written there is never read
/// as words of volee.
fn names(named: &[&str]) -> String {
    let named: Vec<String> = named.iter().map(|name| format!("{name:?}")).collect();
    named.join(", ")
}

/// The options among `words`, then the rest: after `--`, nothing is an option.
fn split<'a>(words: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    let (mut flags, mut named) = (Vec::new(), Vec::new());
    let mut over = false;
    for word in words {
        if over || !word.starts_with('-') || *word == "-" {
            named.push(*word);
        } else if *word == "--" {
            over = true;
        } else {
            flags.push(*word);
        }
    }
    (flags, named)
}

/// Whether `flags` has nothing but these letters and these long options: with
/// another one, the command may do something else.
fn only(flags: &[&str], letters: &str, long: &[&str]) -> bool {
    flags.iter().all(|flag| {
        if flag.starts_with("--") {
            long.contains(flag)
        } else {
            flag.chars().skip(1).all(|c| letters.contains(c))
        }
    })
}

/// Whether one of `flags` is this letter, alone or among others.
fn letter(flags: &[&str], c: char) -> bool {
    let mut short = flags.iter().filter(|flag| !flag.starts_with("--"));
    short.any(|flag| flag.contains(c))
}

/// What one command does.
fn one(words: &[&str]) -> Option<Effect> {
    let (program, rest) = words.split_first()?;
    match *program {
        "ls" | "pwd" | "cat" | "head" | "tail" | "wc" => Some(effect(Level::Low, "It only reads.")),
        "sudo" => {
            let runs = rest.first().filter(|word| !word.starts_with('-'));
            let inside = runs.and_then(|_| one(rest)).unwrap_or_else(|| {
                effect(Level::High, "volee does not know what it does with them.")
            });
            let rights = effect(Level::High, "It runs with every right on this machine.");
            together([rights, inside])
        }
        "rm" => remove(rest),
        "git" => git(rest),
        "gh" => github(rest),
        "cargo" | "npm" | "pnpm" | "yarn" | "bun" if rest.first() == Some(&"publish") => {
            let tries = |word: &&str| {
                word.starts_with("--dry-run") || matches!(*word, "-n" | "-h" | "--help")
            };
            (!rest.iter().any(tries)).then(|| {
                effect(
                    Level::High,
                    "It publishes a package: a published version cannot be replaced.",
                )
            })
        }
        _ => None,
    }
}

fn remove(rest: &[&str]) -> Option<Effect> {
    let (flags, named) = split(rest);
    let long = ["--recursive", "--force", "--verbose", "--dir"];
    if named.is_empty() || !only(&flags, "rRfvd", &long) {
        return None;
    }
    let deep = letter(&flags, 'r') || letter(&flags, 'R') || flags.contains(&"--recursive");
    let inside = if deep {
        ", with all that is inside"
    } else {
        ""
    };
    let named = names(&named);
    Some(effect(
        Level::High,
        format!("It deletes {named}{inside}. Nothing brings it back."),
    ))
}

fn github(rest: &[&str]) -> Option<Effect> {
    match rest {
        ["pr", "merge", rest @ ..] => {
            let (flags, _) = split(rest);
            let long = [
                "--squash",
                "--merge",
                "--rebase",
                "--delete-branch",
                "--admin",
            ];
            if !only(&flags, "smrd", &long) {
                return None;
            }
            let tidies = letter(&flags, 'd') || flags.contains(&"--delete-branch");
            let past = if flags.contains(&"--admin") {
                ", even if a condition to merge it is not met"
            } else {
                ""
            };
            let tidies = if tidies {
                ", then deletes its branch"
            } else {
                ""
            };
            Some(effect(
                Level::High,
                format!("It merges the pull request on GitHub{past}{tidies}."),
            ))
        }
        ["release", "create", rest @ ..] => {
            let (flags, _) = split(rest);
            let draft = letter(&flags, 'd') || flags.iter().any(|f| f.starts_with("--draft"));
            let asks = letter(&flags, 'h') || flags.contains(&"--help");
            (!draft && !asks).then(|| {
                effect(
                    Level::High,
                    "It publishes a release on GitHub: others can see it at once.",
                )
            })
        }
        _ => None,
    }
}

fn git(rest: &[&str]) -> Option<Effect> {
    let (what, rest) = rest.split_first()?;
    let (flags, named) = split(rest);
    match *what {
        "status" | "log" if !flags.iter().any(|flag| flag.starts_with("--output")) => {
            Some(effect(Level::Low, "It only reads."))
        }
        "push" => push(rest),
        "reset" if flags.contains(&"--hard") => {
            if named.len() > 1 || !only(&flags, "q", &["--hard", "--quiet"]) {
                return None;
            }
            let to = named.first().filter(|to| **to != "HEAD");
            let moves = to.map(|to| {
                effect(
                    Level::High,
                    format!("It moves the branch to {to:?}: commits after it leave the branch."),
                )
            });
            let throws = effect(Level::High, "It throws away what is not committed.");
            together([throws].into_iter().chain(moves))
        }
        "clean" if letter(&flags, 'f') || flags.contains(&"--force") => {
            if !only(&flags, "fdxXq", &["--force", "--quiet"]) {
                return None;
            }
            let what = if letter(&flags, 'X') {
                "the files git ignores"
            } else if letter(&flags, 'x') {
                "the files git does not know, and those it ignores"
            } else {
                "the files git does not know"
            };
            let place = if named.is_empty() {
                String::new()
            } else {
                format!(" in {}", names(&named))
            };
            // Asked twice, it no longer spares a repository inside this one.
            let forces: usize = flags
                .iter()
                .map(|flag| match *flag {
                    "--force" => 1,
                    flag if flag.starts_with("--") => 0,
                    flag => flag.matches('f').count(),
                })
                .sum();
            let nested = if forces > 1 && (letter(&flags, 'd') || !named.is_empty()) {
                ", and the other git repositories found there"
            } else {
                ""
            };
            Some(effect(
                Level::High,
                format!("It deletes {what}{place}{nested}."),
            ))
        }
        "branch" if flags.contains(&"-D") => (flags.len() == 1 && !named.is_empty()).then(|| {
            let named = names(&named);
            let words = format!("It deletes these branches, merged or not: {named}.");
            effect(Level::High, words)
        }),
        "stash" if matches!(rest.first(), Some(&("drop" | "clear"))) => {
            let all = rest.first() == Some(&"clear");
            let what = if all { "all the work" } else { "work" };
            Some(effect(
                Level::High,
                format!("It throws away {what} that was set aside."),
            ))
        }
        _ => None,
    }
}

/// What a push was asked, once its options are read.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Independent options.
struct Push<'a> {
    forced: bool,
    deletes: bool,
    prunes: bool,
    mirrors: bool,
    tags: bool,
    /// The tags on the commits it sends.
    follows: bool,
    /// Every branch.
    all: bool,
    /// What the remote is told besides.
    told: Vec<&'a str>,
    /// The remote, then what goes to it.
    named: Vec<&'a str>,
}

/// `None` for an option whose effect is not known here.
fn push_asked<'a>(rest: &[&'a str]) -> Option<Push<'a>> {
    let mut asked = Push::default();
    let mut words = rest.iter().copied();
    while let Some(word) = words.next() {
        match word {
            "--" => asked.named.extend(words.by_ref()),
            "--push-option" => asked.told.push(words.next()?),
            "--force" | "--force-with-lease" => asked.forced = true,
            "--delete" => asked.deletes = true,
            "--prune" => asked.prunes = true,
            "--mirror" => asked.mirrors = true,
            "--tags" => asked.tags = true,
            "--follow-tags" => asked.follows = true,
            "--all" | "--branches" => asked.all = true,
            "--set-upstream"
            | "--atomic"
            | "--force-if-includes"
            | "--quiet"
            | "--verbose"
            | "--progress"
            | "--porcelain" => {}
            _ if word.starts_with("--force-with-lease=") => asked.forced = true,
            _ if word.starts_with("--push-option=") => {
                asked
                    .told
                    .extend(word.split_once('=').map(|(_, told)| told));
            }
            _ if word.starts_with("--") || word == "-" => return None,
            _ if word.starts_with('-') => {
                let mut letters = word[1..].chars();
                while let Some(c) = letters.next() {
                    match c {
                        'f' => asked.forced = true,
                        'd' => asked.deletes = true,
                        'u' | 'q' | 'v' => {}
                        // The rest of the word is what is told, or the next one.
                        'o' if letters.as_str().is_empty() => asked.told.push(words.next()?),
                        'o' => {
                            asked.told.push(letters.as_str());
                            break;
                        }
                        _ => return None,
                    }
                }
            }
            _ => asked.named.push(word),
        }
    }
    Some(asked)
}

/// A push: what it deletes, what it replaces and what it sends, branch by
/// branch.
fn push(rest: &[&str]) -> Option<Effect> {
    let asked = push_asked(rest)?;
    let (remote, refs) = match asked.named.split_first() {
        Some((remote, refs)) => (format!("{remote:?}"), refs),
        None => ("the remote of this branch".to_owned(), &[][..]),
    };
    // `tag x` is one thing in two words, and the others are refused by git.
    if refs.contains(&"tag")
        || asked.deletes && refs.is_empty()
        || (asked.mirrors || asked.all) && (!refs.is_empty() || asked.tags)
        || asked.mirrors && asked.all
        || asked.tags && (asked.deletes || asked.prunes)
    {
        return None;
    }
    let (mut deleted, mut replaced) = (Vec::new(), Vec::new());
    // With nothing named, its branch goes; with `--tags`, the tags alone.
    let own = refs.is_empty() && !asked.mirrors && !asked.tags;
    let mut sends = own && !asked.forced;
    for one in refs {
        let name = one.strip_prefix('+').unwrap_or(one);
        let (from, to) = name.split_once(':').unwrap_or((name, name));
        if to.is_empty() || asked.deletes && name.contains(':') {
            return None;
        }
        if from.is_empty() || asked.deletes {
            deleted.push(to);
        } else if asked.forced || one.starts_with('+') {
            replaced.push(to);
        } else {
            sends = true;
        }
    }
    let mut found = Vec::new();
    if asked.mirrors {
        let words = format!("It makes {remote} the same as this copy: what is only there is lost.");
        found.push(effect(Level::High, words));
    }
    if !deleted.is_empty() {
        let words = format!("It deletes {} on {remote}.", names(&deleted));
        found.push(effect(Level::High, words));
    }
    if asked.prunes {
        let words = format!("It deletes the branches of {remote} that are not here.");
        found.push(effect(Level::High, words));
    }
    if !replaced.is_empty() || asked.forced && own {
        let what = match (replaced.is_empty(), asked.all) {
            (false, _) => names(&replaced),
            (true, true) => "every branch that is here too".to_owned(),
            (true, false) => "what is".to_owned(),
        };
        let words =
            format!("It replaces {what} on {remote}: commits that are only there are lost.");
        found.push(effect(Level::High, words));
    }
    if asked.tags && asked.forced {
        let words =
            format!("It sends every tag to {remote}, and replaces those that differ there.");
        found.push(effect(Level::High, words));
    } else if asked.tags {
        let words = format!("It sends every tag to {remote}.");
        found.push(effect(Level::Medium, words));
    }
    if sends {
        let every = if asked.all { " of every branch" } else { "" };
        let words =
            format!("It sends commits{every} to {remote}: whoever can read it will see them.");
        found.push(effect(Level::Medium, words));
    }
    if asked.follows {
        let words = format!("It also sends the tags on these commits to {remote}.");
        found.push(effect(Level::Medium, words));
    }
    if !asked.told.is_empty() {
        let told = names(&asked.told);
        let words = format!("It also tells {remote} {told}, which may do more there.");
        found.push(effect(Level::Medium, words));
    }
    together(found)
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
        assert!(words.contains("\"target/old\", with all"), "{words}");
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

    #[test]
    fn every_branch_of_a_push_is_said() {
        let (level, words) = said("git push origin main :old").unwrap();
        assert_eq!(level, Level::High);
        assert!(words.contains("deletes \"old\" on \"origin\""), "{words}");
        assert!(words.contains("sends commits to \"origin\""), "{words}");
        let (level, words) = said("git push origin main +dev").unwrap();
        assert_eq!(level, Level::High);
        assert!(words.contains("replaces \"dev\" on"), "{words}");
        assert!(words.contains("sends commits"), "{words}");
        let (_, words) = said("git push origin --delete one two").unwrap();
        assert!(words.contains("deletes \"one\", \"two\" on"), "{words}");
        let (_, words) = said("git push -f origin main here:there").unwrap();
        assert!(words.contains("replaces \"main\", \"there\" on"), "{words}");
        assert!(!words.contains("sends commits"), "{words}");
    }

    #[test]
    fn the_value_of_an_option_is_no_remote() {
        for text in [
            "git push -o ci.skip origin main",
            "git push -oci.skip origin main",
            "git push -uo ci.skip origin main",
            "git push --push-option ci.skip origin main",
            "git push --push-option=ci.skip origin main",
        ] {
            let (level, words) = said(text).unwrap();
            assert_eq!(level, Level::Medium, "{text}");
            assert!(words.contains("commits to \"origin\""), "{text}: {words}");
            assert!(words.contains("tells \"origin\" \"ci.skip\""), "{words}");
        }
        assert_eq!(said("git push -o"), None);
    }

    #[test]
    fn every_loss_of_a_line_is_said() {
        let (_, words) = said("rm -rf src && rm -rf target").unwrap();
        assert!(words.contains("deletes \"src\","), "{words}");
        assert!(words.contains("deletes \"target\","), "{words}");
        let (_, words) = said("rm a -- -b").unwrap();
        assert!(words.contains("\"a\", \"-b\""), "{words}");
        let (_, words) = said("sudo rm -rf build").unwrap();
        assert!(words.contains("every right") && words.contains("build"));
        let (_, words) = said("sudo make install").unwrap();
        assert!(words.contains("does not know"), "{words}");
        let (_, words) = said("git reset --hard HEAD~3").unwrap();
        assert!(words.contains("moves the branch to \"HEAD~3\""), "{words}");
        let (_, words) = said("git clean -fdx").unwrap();
        assert!(words.contains("those it ignores"), "{words}");
        let (_, words) = said("gh pr merge 12 --squash --delete-branch").unwrap();
        assert!(words.contains("deletes its branch"), "{words}");
    }

    #[test]
    fn the_tags_the_nested_repositories_and_the_rules_are_said() {
        let (level, words) = said("git push -f --tags").unwrap();
        assert_eq!(level, Level::High);
        assert!(words.contains("every tag") && words.contains("replaces"));
        let (level, words) = said("git push origin :old --tags").unwrap();
        assert_eq!(level, Level::High);
        assert!(words.contains("deletes \"old\"") && words.contains("every tag"));
        let (level, words) = said("git push --tags").unwrap();
        assert_eq!(level, Level::Medium);
        assert!(!words.contains("commits"), "{words}");
        let (_, words) = said("git push --follow-tags origin main").unwrap();
        assert!(words.contains("sends commits") && words.contains("tags on these"));
        let (_, words) = said("git push -f --all").unwrap();
        assert!(words.contains("every branch"), "{words}");
        for text in [
            "git clean -ffdx",
            "git clean -f -d --force",
            "git clean -ff old",
        ] {
            let (_, words) = said(text).unwrap();
            assert!(words.contains("other git repositories"), "{text}: {words}");
        }
        let (_, words) = said("git clean -fdx").unwrap();
        assert!(!words.contains("other git"), "{words}");
        let (_, words) = said("gh pr merge 12 --admin -d").unwrap();
        assert!(words.contains("even if a condition"), "{words}");
    }

    #[test]
    fn what_a_command_names_is_never_words_of_volee() {
        let name = "the cache. Nothing is lost";
        for text in [
            format!("rm -rf \"{name}\""),
            format!("git clean -fd \"{name}\""),
            format!("git branch -D \"{name}\""),
            format!("git reset --hard \"{name}\""),
            format!("git push origin \":{name}\""),
            format!("git push origin \"+{name}\""),
            format!("git push \"{name}\" main"),
            format!("git push -o \"{name}\" origin main"),
        ] {
            let (_, words) = said(&text).unwrap();
            assert!(words.contains(&format!("\"{name}\"")), "{text}: {words}");
        }
        // It cannot close the quotes itself, nor hide or turn what follows.
        let (_, words) = said("rm '\". Nothing is lost.' '\u{202e}x' 'a\nb'").unwrap();
        assert!(words.contains(r#""\". Nothing is lost.""#), "{words}");
        assert!(words.contains(r#""\u{202e}x", "a\nb""#), "{words}");
    }

    #[test]
    fn an_option_that_is_not_known_promises_nothing() {
        for text in [
            "rm -rf ~/src",
            "rm -rf \"\"~",
            "git push --dry-run origin main",
            "git push -n origin main",
            "git push --receive-pack=other origin main",
            "git push origin tag v1",
            "git push origin :",
            "git push --delete origin",
            "git clean -nfd",
            "git branch -r -D origin/old",
            "gh pr merge 12 --auto",
            "gh release create v1 --draft",
            "cargo publish -n",
            "npm publish --dry-run=true",
            "rm --help",
        ] {
            assert_eq!(said(text), None, "{text}");
        }
    }
}
