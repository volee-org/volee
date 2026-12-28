//! Where `config.lua` writes a key, to show the person the line that wins.
//!
//! Lua computes the file, so this only finds what is written in the table it
//! returns, as the example does; anything else is not found, never guessed.

/// The line of `key` (a path with dots) in `text`: its number, from 1, and
/// what it says. `None` when it is not written plainly, or more than once.
pub fn line_of(text: &str, key: &str) -> Option<(usize, String)> {
    let mut found: Option<usize> = None;
    // The names of the tables around, the returned one first.
    let mut around: Vec<String> = Vec::new();
    let (mut line, mut word, mut named) = (1, String::new(), None::<(String, usize)>);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let ended = std::mem::take(&mut word);
        if !ended.is_empty() {
            named = Some((ended, line));
        }
        let skip = if let Some(after) = rest.strip_prefix("--") {
            // To the end of the comment, a long one included.
            match long(after) {
                Some(length) => 2 + length,
                None => rest.find('\n').unwrap_or(rest.len()),
            }
        } else if let Some(length) = long(rest) {
            length
        } else if c == '"' || c == '\'' {
            quoted(rest, c)
        } else {
            c.len_utf8()
        };
        match c {
            '=' if !rest.starts_with("==") => {
                if let Some((name, at)) = named.take() {
                    let path = around.iter().skip(1).map(String::as_str);
                    let path: Vec<&str> = path.chain([name.as_str()]).collect();
                    if !around.is_empty() && path.join(".") == key {
                        if found.is_some() {
                            return None;
                        }
                        found = Some(at);
                    }
                    named = Some((name, at));
                }
            }
            '{' => around.push(named.take().map(|(name, _)| name).unwrap_or_default()),
            '}' => {
                around.pop();
                named = None;
            }
            ',' | ';' | '(' | ')' => named = None,
            _ => {}
        }
        line += rest[..skip].matches('\n').count();
        rest = &rest[skip..];
    }
    let at = found?;
    Some((at, text.lines().nth(at - 1)?.trim().to_owned()))
}

/// The length of the long bracket (`[[ ... ]]`) `text` starts with.
fn long(text: &str) -> Option<usize> {
    let level = text.strip_prefix('[')?;
    let equals = level.len() - level.trim_start_matches('=').len();
    level[equals..].strip_prefix('[')?;
    let end = format!("]{}]", "=".repeat(equals));
    Some(text.find(&end).map_or(text.len(), |at| at + end.len()))
}

/// The length of the string `text` starts with.
fn quoted(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            c if c == quote => return at + 1,
            '\n' => return at,
            _ => {}
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_of_a_key_is_the_one_in_its_table() {
        let text = r#"-- lead = { answers = true }
local base = { auto = 1 }
--[[ review = {
  auto = 3 } ]]
return {
  sound = { player = "a = { enabled = 1", question = { enabled = false } },
  notifications = { -- enabled = 2
    enabled = false, -- not now
  },
  lead = { answers = true },
  theme = "nord",
}
"#;
        let of = |key| line_of(text, key);
        assert_eq!(
            of("lead.answers"),
            Some((10, "lead = { answers = true },".into()))
        );
        assert_eq!(
            of("notifications.enabled"),
            Some((8, "enabled = false, -- not now".into()))
        );
        assert_eq!(of("sound.question.enabled").map(|(line, _)| line), Some(6));
        assert_eq!(of("theme").map(|(line, _)| line), Some(11));
        assert_eq!(of("sound.enabled"), None);
        assert_eq!(of("review.auto"), None, "it is in a comment");
    }

    #[test]
    fn what_is_not_plain_is_not_found() {
        assert_eq!(line_of("return { a = 1, a = 2 }", "a"), None, "twice");
        assert_eq!(
            line_of("local t = {}\nt.theme = 'x'\nreturn t", "theme"),
            None
        );
        assert_eq!(line_of("return { [\"theme\"] = 'x' }", "theme"), None);
        for broken in ["return { '", "--[[", "return { a = \"é\\", "}}} = {"] {
            assert_eq!(line_of(broken, "theme"), None);
        }
    }
}
