//! Reads the end of the file a command writes to, then what is new in it.
//!
//! The file is opened for reading only, without following a link at the end of its
//! path and without waiting on a pipe. What was opened is then looked at, not the
//! path: a plain file of the user volee runs as, or nothing is read (ADR 0074, point
//! 9). Only a bounded part is ever in memory, and nothing is kept between two calls.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::UNIX_EPOCH;

use rustix::fs::{Mode, OFlags};
use rustix::io::Errno;
use volee_proto::output::{FIRST_BYTES, Line, NoOutput, Output, Place, Reading, TAIL_BYTES};

use super::clean::{self, Limits, Start};

/// The most bytes read for one answer.
const STEP: u64 = FIRST_BYTES;

/// The characters kept of a line under a card.
const CARD_COLUMNS: usize = 240;

/// Opens `path` to read it, and refuses what is not a plain file of this user.
fn open(path: &Path) -> Result<File, NoOutput> {
    let flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
    let opened = rustix::fs::open(path, flags, Mode::empty()).map_err(|why| match why {
        Errno::NOENT | Errno::NOTDIR => NoOutput::Gone,
        // What opening a link without following it answers.
        Errno::LOOP | Errno::MLINK => NoOutput::Refused,
        _ => NoOutput::Unreadable,
    })?;
    let file = File::from(opened);
    let about = file.metadata().map_err(|_| NoOutput::Unreadable)?;
    if !about.is_file() || about.uid() != rustix::process::getuid().as_raw() {
        return Err(NoOutput::Refused);
    }
    Ok(file)
}

/// What is known of an open file: how long it is, which one it is, when it was last
/// written.
fn about(file: &File) -> Result<(u64, String, Option<i64>), NoOutput> {
    let about = file.metadata().map_err(|_| NoOutput::Unreadable)?;
    let wrote = about.modified().ok().and_then(|at| {
        let since = at.duration_since(UNIX_EPOCH).ok()?;
        i64::try_from(since.as_millis()).ok()
    });
    let which = format!("{}:{}", about.dev(), about.ino());
    Ok((about.len(), which, wrote))
}

/// At most `most` bytes of `file` from `start`.
fn part(file: &mut File, start: u64, most: u64) -> Result<Vec<u8>, NoOutput> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(start))
        .and_then(|_| file.take(most).read_to_end(&mut bytes))
        .map_err(|_| NoOutput::Unreadable)?;
    Ok(bytes)
}

fn line(line: clean::Line) -> Line {
    Line {
        text: line.text,
        cut: line.cut,
    }
}

/// Takes away the line Claude Code adds after what a command in the background wrote,
/// `[exited with code N]`, and gives `N`: it is not a line of the command. Only the
/// last line read counts, and only when nothing follows it.
pub(super) fn exited(lines: &mut Vec<Line>, more: bool) -> Option<i32> {
    let last = lines.last().filter(|line| !more && !line.cut)?;
    let code = last.text.strip_prefix("[exited with code ")?;
    let code = code.strip_suffix(']')?.parse().ok()?;
    lines.pop();
    Some(code)
}

/// Reads what `path` holds after `from`, or its end when `from` is absent or is not
/// about this file as it is now: another file, or one that got shorter.
pub(super) fn follow(path: &Path, from: Option<&Place>) -> Result<Output, NoOutput> {
    let mut file = open(path)?;
    let (length, which, wrote_at) = about(&file)?;
    let known = from.filter(|place| place.file == which && place.at <= length);
    let mut output = Output {
        wrote_at,
        again: from.is_some() && known.is_none(),
        ..Output::default()
    };
    let place = |at: u64, in_line: bool| {
        Some(Place {
            at,
            file: which.clone(),
            in_line,
        })
    };
    let limits = Limits::default();
    let (mut start, state) = match known {
        Some(place) if place.in_line => (place.at, Start::InLine),
        Some(place) => (place.at, Start::Line),
        None => (length.saturating_sub(FIRST_BYTES), Start::Line),
    };
    let bytes = part(&mut file, start, STEP)?;
    let mut rest = bytes.as_slice();
    if known.is_none() {
        if !clean::is_text(rest) {
            output.reading = Reading::NotText;
            output.next = place(length, false);
            return Ok(output);
        }
        let over = clean::pass_over(rest, start == 0, limits);
        start += over as u64;
        rest = &rest[over..];
        output.left_out = start;
    }
    let read = rest.len() as u64;
    let cleaned = clean::clean(rest, state, limits);
    let taken = start + cleaned.taken as u64;
    output.more = cleaned.more || (read == STEP && start + read < length);
    output.next = place(taken, cleaned.next == Start::InLine);
    output.lines = cleaned.lines.into_iter().map(line).collect();
    output.open = cleaned.open.map(line);
    Ok(output)
}

/// The last `lines` lines of `path` that say something, from its last bytes only, and
/// when it was last written.
pub(super) fn tail(path: &Path, lines: usize) -> Result<(Vec<Line>, Option<i64>), NoOutput> {
    let mut file = open(path)?;
    let (length, _, wrote_at) = about(&file)?;
    let start = length.saturating_sub(TAIL_BYTES);
    let bytes = part(&mut file, start, TAIL_BYTES)?;
    if !clean::is_text(&bytes) {
        return Ok((Vec::new(), wrote_at));
    }
    let limits = Limits {
        columns: CARD_COLUMNS,
        ..Limits::default()
    };
    let over = clean::pass_over(&bytes, start == 0, limits);
    let cleaned = clean::clean(&bytes[over..], Start::Line, limits);
    let mut said: Vec<Line> = cleaned
        .lines
        .into_iter()
        .chain(cleaned.open)
        .filter(|line| !line.text.trim().is_empty())
        .map(line)
        .collect();
    said.drain(..said.len().saturating_sub(lines));
    Ok((said, wrote_at))
}

#[cfg(test)]
mod tests;
