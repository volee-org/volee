//! What of a text may reach the terminal.

/// Whether `c` hides, reorders or commands instead of being read.
pub(super) fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00ad}' | '\u{034f}' | '\u{061c}' | '\u{115f}' | '\u{1160}'
            | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

fn pictures(c: char) -> bool {
    matches!(c, '\u{2190}'..='\u{2bff}' | '\u{fe0f}' | '\u{1f000}'..='\u{1faff}')
}

/// How `c`, between `before` and `after`, is written when it cannot be shown.
pub(super) fn written(before: Option<char>, c: char, after: Option<char>) -> Option<String> {
    if c == '\t' {
        return Some("    ".to_owned());
    }
    // The joint of a family or of a flag makes one picture.
    let joins = c == '\u{200d}' && before.is_some_and(pictures) && after.is_some_and(pictures);
    if joins || !hides(c) {
        None
    } else if u32::from(c) < 0x100 {
        Some(format!("\\x{:02x}", u32::from(c)))
    } else {
        Some(format!("\\u{{{:04x}}}", u32::from(c)))
    }
}

/// Splits `text` in runs that are shown as they are and characters that are
/// written out, each with its place in `text`.
pub(super) fn runs(text: &str, mut each: impl FnMut(std::ops::Range<usize>, Option<String>)) {
    let mut from = 0;
    let mut before = None;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let after = chars.peek().map(|(_, c)| *c);
        if !(' '..='~').contains(&c)
            && let Some(said) = written(before, c, after)
        {
            if from < at {
                each(from..at, None);
            }
            from = at + c.len_utf8();
            each(at..from, Some(said));
        }
        before = Some(c);
    }
    if from < text.len() {
        each(from..text.len(), None);
    }
}

/// `text` with its line breaks and tabs, and what hides written out.
pub(super) fn safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    runs(text, |at, said| match (&text[at.clone()], said) {
        (own @ ("\n" | "\t"), _) => out.push_str(own),
        ("\r", _) if text[at.end..].starts_with('\n') => {}
        (_, Some(said)) => out.push_str(&said),
        (own, None) => out.push_str(own),
    });
    out
}
