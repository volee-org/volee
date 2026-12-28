//! What a key, a paste or a turn of the wheel becomes as bytes for a program
//! on a terminal of ours, given the modes that program asked for: application
//! cursor keys, bracketed paste, the kitty keyboard protocol, the mouse.

use alacritty_terminal::term::TermMode;

use crate::{Code, Input, Key};

/// The bytes of `input` for a program in `mode`; empty when it goes nowhere
/// (a wheel turn for a program that does not read the mouse).
pub(crate) fn bytes(input: &Input, mode: TermMode) -> Vec<u8> {
    match input {
        Input::Key(key) => key_bytes(*key, mode),
        Input::Paste(text) => paste_bytes(text, mode),
        Input::Wheel { up, column, row } => wheel_bytes(*up, *column, *row, mode),
        Input::Scroll { .. } | Input::Follow => Vec::new(),
    }
}

fn paste_bytes(text: &str, mode: TermMode) -> Vec<u8> {
    if mode.contains(TermMode::BRACKETED_PASTE) {
        // The end mark inside the text would end the paste early.
        let text = text.replace("\x1b[201~", "");
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.replace('\n', "\r").into_bytes()
    }
}

fn wheel_bytes(up: bool, column: u16, row: u16, mode: TermMode) -> Vec<u8> {
    if !mode.intersects(TermMode::MOUSE_MODE) {
        return Vec::new();
    }
    let button: u8 = if up { 64 } else { 65 };
    let (column, row) = (u32::from(column) + 1, u32::from(row) + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        return format!("\x1b[<{button};{column};{row}M").into_bytes();
    }
    // The old encoding: one byte each, from 32, and no further than 223.
    let byte = |n: u32| u8::try_from((n + 32).min(255)).unwrap_or(255);
    vec![0x1b, b'[', b'M', button + 32, byte(column), byte(row)]
}

/// The xterm modifier parameter: 1 plus shift, alt, ctrl.
fn modifier(key: Key) -> u8 {
    1 + u8::from(key.shift) + 2 * u8::from(key.alt) + 4 * u8::from(key.ctrl)
}

fn key_bytes(key: Key, mode: TermMode) -> Vec<u8> {
    if mode.intersects(TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALL_KEYS_AS_ESC)
        && let Some(bytes) = kitty(key, mode)
    {
        return bytes;
    }
    legacy(key, mode)
}

/// A cursor-like key: `CSI X`, or `SS3 X` with application cursor keys, or
/// `CSI 1;m X` once modified.
fn cursor(letter: char, key: Key, mode: TermMode) -> Vec<u8> {
    let m = modifier(key);
    if m > 1 {
        format!("\x1b[1;{m}{letter}").into_bytes()
    } else if mode.contains(TermMode::APP_CURSOR) {
        format!("\x1bO{letter}").into_bytes()
    } else {
        format!("\x1b[{letter}").into_bytes()
    }
}

/// A key written `CSI n ~`, with its modifier when there is one.
fn tilde(n: u8, key: Key) -> Vec<u8> {
    let m = modifier(key);
    if m > 1 {
        format!("\x1b[{n};{m}~").into_bytes()
    } else {
        format!("\x1b[{n}~").into_bytes()
    }
}

fn function(n: u8, key: Key) -> Vec<u8> {
    let m = modifier(key);
    let letter = match n {
        1 => 'P',
        2 => 'Q',
        3 => 'R',
        4 => 'S',
        _ => {
            let code = match n {
                5 => 15,
                6 => 17,
                7 => 18,
                8 => 19,
                9 => 20,
                10 => 21,
                11 => 23,
                _ => 24,
            };
            return tilde(code, key);
        }
    };
    if m > 1 {
        format!("\x1b[1;{m}{letter}").into_bytes()
    } else {
        format!("\x1bO{letter}").into_bytes()
    }
}

fn legacy(key: Key, mode: TermMode) -> Vec<u8> {
    let mut out = match key.code {
        Code::Char(c) => return legacy_char(c, key),
        Code::Enter => vec![b'\r'],
        Code::Esc => vec![0x1b],
        Code::Backspace => vec![if key.ctrl { 0x08 } else { 0x7f }],
        Code::Tab if key.shift => b"\x1b[Z".to_vec(),
        Code::Tab => vec![b'\t'],
        Code::Up => return cursor('A', key, mode),
        Code::Down => return cursor('B', key, mode),
        Code::Right => return cursor('C', key, mode),
        Code::Left => return cursor('D', key, mode),
        Code::Home => return cursor('H', key, mode),
        Code::End => return cursor('F', key, mode),
        Code::PageUp => return tilde(5, key),
        Code::PageDown => return tilde(6, key),
        Code::Delete => return tilde(3, key),
        Code::Insert => return tilde(2, key),
        Code::F(n) => return function(n, key),
    };
    if key.alt {
        out.insert(0, 0x1b);
    }
    out
}

fn legacy_char(c: char, key: Key) -> Vec<u8> {
    let mut out = Vec::new();
    if key.alt {
        out.push(0x1b);
    }
    let control = key.ctrl.then(|| match c {
        'a'..='z' | 'A'..='Z' => Some((c.to_ascii_lowercase() as u8) - b'a' + 1),
        ' ' | '@' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '_' | '7' | '/' => Some(0x1f),
        '8' | '?' => Some(0x7f),
        _ => None,
    });
    if let Some(byte) = control.flatten() {
        out.push(byte);
    } else {
        let mut buffer = [0u8; 4];
        out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
    }
    out
}

/// The kitty keyboard protocol, as far as the flags the program set: with
/// "disambiguate", what legacy encodings confuse (Escape, a control or alt
/// character, Enter with a modifier) is `CSI code ; modifiers u`; with "all
/// keys as escape codes", every key. `None` leaves the key to the legacy
/// encoding.
fn kitty(key: Key, mode: TermMode) -> Option<Vec<u8>> {
    let all = mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
    let m = modifier(key);
    let code = match key.code {
        Code::Esc => 27,
        Code::Enter if all || m > 1 => 13,
        Code::Tab if all || m > 1 => 9,
        Code::Backspace if all || m > 1 => 127,
        Code::Char(c) if all || key.ctrl || key.alt => {
            // Text with only shift is just text, unless every key is reported.
            if !all && !key.ctrl && !key.alt {
                return None;
            }
            u32::from(c.to_lowercase().next().unwrap_or(c))
        }
        _ => return None,
    };
    Some(if m > 1 {
        format!("\x1b[{code};{m}u").into_bytes()
    } else {
        format!("\x1b[{code}u").into_bytes()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: Code) -> Key {
        Key {
            code,
            shift: false,
            ctrl: false,
            alt: false,
        }
    }

    fn text(input: &Input, mode: TermMode) -> String {
        String::from_utf8(bytes(input, mode)).unwrap()
    }

    fn pressed(code: Code, mode: TermMode) -> String {
        text(&Input::Key(key(code)), mode)
    }

    #[test]
    fn plain_keys_are_what_a_terminal_sends() {
        let none = TermMode::NONE;
        assert_eq!(pressed(Code::Char('a'), none), "a");
        assert_eq!(pressed(Code::Char('é'), none), "é");
        assert_eq!(pressed(Code::Enter, none), "\r");
        assert_eq!(pressed(Code::Esc, none), "\x1b");
        assert_eq!(pressed(Code::Backspace, none), "\x7f");
        assert_eq!(pressed(Code::Up, none), "\x1b[A");
        assert_eq!(pressed(Code::Delete, none), "\x1b[3~");
        assert_eq!(pressed(Code::F(1), none), "\x1bOP");
        assert_eq!(pressed(Code::F(5), none), "\x1b[15~");
    }

    #[test]
    fn modifiers_make_control_bytes_escapes_and_parameters() {
        let none = TermMode::NONE;
        let ctrl_c = Key {
            ctrl: true,
            ..key(Code::Char('c'))
        };
        assert_eq!(bytes(&Input::Key(ctrl_c), none), [3]);
        let alt_x = Key {
            alt: true,
            ..key(Code::Char('x'))
        };
        assert_eq!(bytes(&Input::Key(alt_x), none), b"\x1bx");
        let shift_tab = Key {
            shift: true,
            ..key(Code::Tab)
        };
        assert_eq!(bytes(&Input::Key(shift_tab), none), b"\x1b[Z");
        let ctrl_up = Key {
            ctrl: true,
            ..key(Code::Up)
        };
        assert_eq!(bytes(&Input::Key(ctrl_up), none), b"\x1b[1;5A");
    }

    #[test]
    fn application_cursor_keys_use_ss3() {
        assert_eq!(pressed(Code::Up, TermMode::APP_CURSOR), "\x1bOA");
        assert_eq!(pressed(Code::Home, TermMode::APP_CURSOR), "\x1bOH");
    }

    #[test]
    fn the_kitty_protocol_disambiguates_only_what_it_was_asked_to() {
        let kitty = TermMode::DISAMBIGUATE_ESC_CODES;
        assert_eq!(pressed(Code::Esc, kitty), "\x1b[27u");
        assert_eq!(pressed(Code::Enter, kitty), "\r");
        assert_eq!(pressed(Code::Char('a'), kitty), "a");
        let shift_enter = Key {
            shift: true,
            ..key(Code::Enter)
        };
        assert_eq!(text(&Input::Key(shift_enter), kitty), "\x1b[13;2u");
        let ctrl_i = Key {
            ctrl: true,
            ..key(Code::Char('i'))
        };
        assert_eq!(text(&Input::Key(ctrl_i), kitty), "\x1b[105;5u");
        let all = TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALL_KEYS_AS_ESC;
        assert_eq!(pressed(Code::Char('a'), all), "\x1b[97u");
        assert_eq!(pressed(Code::Enter, all), "\x1b[13u");
    }

    #[test]
    fn a_paste_is_bracketed_only_when_asked_and_cannot_end_itself() {
        let paste = Input::Paste("a\nb".to_owned());
        assert_eq!(text(&paste, TermMode::NONE), "a\rb");
        assert_eq!(
            text(&paste, TermMode::BRACKETED_PASTE),
            "\x1b[200~a\nb\x1b[201~"
        );
        let hostile = Input::Paste("x\x1b[201~rm".to_owned());
        assert_eq!(
            text(&hostile, TermMode::BRACKETED_PASTE),
            "\x1b[200~xrm\x1b[201~"
        );
    }

    #[test]
    fn the_wheel_goes_only_to_a_program_that_reads_the_mouse() {
        let wheel = Input::Wheel {
            up: true,
            column: 4,
            row: 2,
        };
        assert_eq!(bytes(&wheel, TermMode::NONE), Vec::<u8>::new());
        let sgr = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(text(&wheel, sgr), "\x1b[<64;5;3M");
        assert_eq!(
            bytes(&wheel, TermMode::MOUSE_REPORT_CLICK),
            [0x1b, b'[', b'M', 96, 37, 35]
        );
    }
}
