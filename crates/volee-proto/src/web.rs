//! The web addresses an agent gives: the one check of those the daemon keeps and
//! those the interface hands to a browser (ADRs 0048, 0072). Whoever asks says no in
//! its own words.

use std::fmt::Write as _;

/// The longest address, in bytes, once it is written as a browser gets it.
pub const MAX_ADDRESS: usize = 4_096;

/// Why a text is no address to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotOpened {
    /// It is neither `http` nor `https`.
    #[error("not a web address")]
    Scheme,
    /// What stands before its host could pass for the host.
    #[error("this address hides a name before its host")]
    User,
    /// Its host is empty, or has a letter that looks like another.
    #[error("the host of this address is not plain letters")]
    Host,
    /// It is longer than [`MAX_ADDRESS`].
    #[error("this address is too long")]
    Long,
}

/// `text` as an address safe to hand to a browser: a plain host, and nothing that
/// hides where it leads. What is unusual after the host is percent-encoded.
///
/// # Errors
///
/// Why it is not one.
pub fn address(text: &str) -> Result<String, NotOpened> {
    let (scheme, rest) = text.split_once("://").ok_or(NotOpened::Scheme)?;
    if !["http", "https"]
        .iter()
        .any(|known| scheme.eq_ignore_ascii_case(known))
    {
        return Err(NotOpened::Scheme);
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    if host.contains('@') {
        return Err(NotOpened::User);
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._:[]".contains(c);
    if !host.chars().any(|c| c.is_ascii_alphanumeric()) || !host.chars().all(plain) {
        return Err(NotOpened::Host);
    }
    let safe = format!("{}://{host}{}", scheme.to_ascii_lowercase(), encoded(path));
    if safe.len() > MAX_ADDRESS {
        return Err(NotOpened::Long);
    }
    Ok(safe)
}

/// `text` with everything that is not a plain character written as its bytes:
/// nothing in it can pass for something else.
#[must_use]
pub fn encoded(text: &str) -> String {
    let mut safe = String::new();
    for c in text.chars() {
        if c.is_ascii_graphic() {
            safe.push(c);
        } else {
            let mut bytes = [0; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                // Writing to a `String` never fails.
                let _ = write!(safe, "%{byte:02X}");
            }
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_says_why() {
        for (text, why) in [
            ("example.org", NotOpened::Scheme),
            ("ftp://a.fr/x", NotOpened::Scheme),
            ("javascript://a.fr/%0Aalert(1)", NotOpened::Scheme),
            ("https://user@a.fr/", NotOpened::User),
            ("https://user:secret@a.fr", NotOpened::User),
            ("https://a.fr\\@b.fr/", NotOpened::User),
            ("https://", NotOpened::Host),
            ("https:///x", NotOpened::Host),
            ("https://[]/", NotOpened::Host),
            ("https://a b.fr", NotOpened::Host),
            ("https://ex\u{430}mple.org/", NotOpened::Host),
            ("https://a.fr\u{202e}/", NotOpened::Host),
        ] {
            assert_eq!(address(text), Err(why), "{text}");
        }
    }

    #[test]
    fn what_is_unusual_after_the_host_is_written_as_bytes() {
        for (text, safe) in [
            ("HTTPS://A.fr", "https://A.fr"),
            ("http://[::1]:80/a@b", "http://[::1]:80/a@b"),
            (
                "http://a.fr/caf\u{e9}?q=a b",
                "http://a.fr/caf%C3%A9?q=a%20b",
            ),
            ("http://a.fr/\u{202e}\n", "http://a.fr/%E2%80%AE%0A"),
            // What is encoded already is not twice.
            ("http://a.fr/%C3%A9", "http://a.fr/%C3%A9"),
        ] {
            assert_eq!(address(text).as_deref(), Ok(safe));
        }
    }

    #[test]
    fn its_length_is_the_one_the_browser_gets() {
        let of = |last: &str| format!("http://a.fr/{}{last}", "x".repeat(MAX_ADDRESS - 13));
        assert_eq!(address(&of("x")).map(|safe| safe.len()), Ok(MAX_ADDRESS));
        assert_eq!(address(&of("\u{e9}")), Err(NotOpened::Long));
    }
}
