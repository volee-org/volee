//! Writing a command as a line for a shell, when a multiplexer can only type
//! it. The quoting reads the same in sh, bash, zsh and fish.

use crate::MuxError;

fn is_safe(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c)
}

/// One argument, quoted when it needs to be. Single quotes and backslashes
/// stay outside the quoted runs: inside them, fish would read them.
pub fn quote(argument: &str) -> String {
    if argument.is_empty() {
        return "''".to_owned();
    }
    if argument.chars().all(is_safe) {
        return argument.to_owned();
    }
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        if !run.is_empty() {
            out.push('\'');
            out.push_str(run);
            out.push('\'');
            run.clear();
        }
    };
    for c in argument.chars() {
        if c == '\'' || c == '\\' {
            flush(&mut run, &mut out);
            out.push('\\');
            out.push(c);
        } else {
            run.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// The line that runs `argv`. One word is a command line written by the
/// caller and is kept; several are quoted so that the shell gets them back.
/// Control characters are refused: a newline typed in a terminal runs the
/// line, and the others edit it.
pub fn line(argv: &[String]) -> Result<String, MuxError> {
    let line = match argv {
        [] => return Err(MuxError::Program("nothing to run".to_owned())),
        [only] => only.clone(),
        many => many.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" "),
    };
    if line.chars().any(char::is_control) {
        return Err(MuxError::Program(
            "a command with a line break or a control character cannot be typed".to_owned(),
        ));
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn arguments_come_back_as_they_were() {
        let argv = words(&["printf", "%s\n", "a b", "$HOME", "x;y", "it's", r"a\b", ""]);
        let quoted = argv.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ");
        let out = std::process::Command::new("/bin/sh")
            .args([
                "-c",
                &format!("for a in {quoted}; do printf '<%s>' \"$a\"; done"),
            ])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            "<printf><%s\n><a b><$HOME><x;y><it's><a\\b><>"
        );
    }

    #[test]
    fn a_line_break_is_never_typed() {
        assert!(line(&words(&["touch a\n"])).is_err());
        assert!(line(&words(&["echo", "a\rb"])).is_err());
        assert_eq!(
            line(&words(&["git push -u origin x"])).unwrap(),
            "git push -u origin x"
        );
        assert_eq!(
            line(&words(&["git", "commit", "-m", "a b"])).unwrap(),
            "git commit -m 'a b'"
        );
    }
}
