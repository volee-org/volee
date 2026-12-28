//! The web address under a click, or why none opens (ADR 0048): what opens is
//! what is seen, whole. A program may break an address over two rows itself,
//! and nothing on the screen says so: the first row alone would lead
//! elsewhere. Two rows are one address only when the program says where they
//! lead (OSC 8) and that is what they read together. When a text reads
//! anything else than where it leads, nothing opens and volee says where. When
//! the program says nothing, the only way the rows can read together is shown,
//! and the person decides ([`Picture::joined`]).

use std::borrow::Cow;

use ratatui::layout::Position;
use unicode_width::UnicodeWidthStr;

use super::text::{Glyph, Picture, Region, address, in_address};

/// What is said when nothing opens.
pub(super) type Why = Cow<'static, str>;

const NONE: &str = "no web address here";
const CUT: &str = "this address may be cut at the edge: not opened";
pub(super) const SPLIT: &str = "this address may go on on another row: not opened";
const BARE: &str = "no http:// or https:// before it: not opened";
const ODD: &str = "this address has a character that ends it early: not opened";

/// How far from the edge a program may break its lines: its margin.
const MARGIN: u16 = 8;
/// The most rows one address is looked for on.
const ROWS: u16 = 40;

/// The place on a row where one text can be: between two borders, or two
/// columns of a table.
#[derive(Clone, Copy)]
struct Slot {
    y: u16,
    left: u16,
    right: u16,
}

/// An address read over several rows, on the word of nobody.
pub(super) struct Join {
    pub(super) address: String,
    /// Where it is read.
    pub(super) cells: Vec<Position>,
}

/// What may be the rest of a text, on the row under it.
enum Rest {
    Nothing,
    One(Token),
    /// Two texts could be it.
    Several,
}

/// A piece of a row with no blank in it.
#[derive(Clone, Copy)]
struct Token {
    y: u16,
    first: u16,
    /// The column after its last cell.
    end: u16,
}

fn border(text: &str) -> bool {
    text.starts_with(|c| ('\u{2500}'..='\u{259f}').contains(&c))
}

fn text_of(glyphs: &[Glyph<'_>]) -> String {
    glyphs.iter().map(|glyph| glyph.text).collect()
}

/// Whether a program may also break a line after this character.
fn breaks(text: &str) -> bool {
    text.ends_with(['-', '/', '?', '&', '=', '.', '_', '%', '#', ',', ';', ':'])
}

impl Picture {
    /// The address to open for a click on `at`, or why there is none.
    pub(super) fn address_at(&self, region: Region, at: Position) -> Result<String, Why> {
        let at = self.whole(region, at);
        if let Some(target) = self.map.link(region.panel, at) {
            return self.linked(region, at, target).ok_or_else(|| {
                format!(
                    "it leads to {}: not opened",
                    volee_proto::web::encoded(target)
                )
                .into()
            });
        }
        self.plain(region, at).map_err(Cow::Borrowed)
    }

    /// The column after the last one a line can reach.
    fn edge(&self, region: Region) -> u16 {
        let right = region.area.right();
        self.map
            .edge(region.panel)
            .map_or(right, |edge| edge.min(right))
    }

    /// Whether a program drew this, and may have broken its lines itself: volee
    /// says so of its own ([`super::map::Joint`]).
    fn foreign(&self, region: Region) -> bool {
        self.map.edge(region.panel).is_some()
    }

    /// The address written under `at`, of which the program says nothing.
    fn plain(&self, region: Region, at: Position) -> Result<String, &'static str> {
        let line = self.line(region, at.y);
        let here = line.iter().position(|glyph| glyph.at == Some(at));
        let here = here.ok_or(NONE)?;
        let Some(found) = address(&line, here) else {
            return Err(if self.foreign(region) && self.is_a_tail(region, at) {
                SPLIT
            } else if bare(&word(&line, here)) {
                BARE
            } else {
                NONE
            });
        };
        let last = &line[found.reach];
        let end = last.at.ok_or(CUT)?;
        let wide = u16::try_from(last.text.width()).unwrap_or(1);
        let next = Position::new(end.x + wide, end.y);
        let edge = self.edge(region);
        match line.get(found.reach + 1).map(|glyph| glyph.text) {
            Some("…") => Err(CUT),
            Some("{") => Err(ODD),
            None if next.x >= edge || self.map.marked(next) => Err(CUT),
            _ if self.foreign(region) && self.may_go_on(region, end, next.x) => Err(SPLIT),
            _ => Ok(text_of(&line[found.start..=found.end])),
        }
    }

    /// The address read around `at` by a text that leads to `target`, on as
    /// many rows as it takes, when it is that target.
    fn linked(&self, region: Region, at: Position, target: &str) -> Option<String> {
        let area = region.area;
        let leads = |x: u16, y: u16| {
            self.map
                .link(region.panel, Position::new(x, y))
                .is_some_and(|link| &**link == target)
        };
        // The runs of a row that lead there, from left to right.
        let runs = |y: u16| {
            let mut runs: Vec<(u16, u16)> = Vec::new();
            for x in (area.x..area.right()).filter(|x| leads(*x, y)) {
                match runs.last_mut() {
                    Some((_, last)) if *last + 1 == x => *last = x,
                    _ => runs.push((x, x)),
                }
            }
            runs
        };
        let read = |y: u16, (first, last): (u16, u16)| -> String {
            (first..=last)
                .map(|x| Position::new(x, y))
                .filter(|at| !self.half(area, *at))
                .map(|at| self.own(region, at).unwrap_or(" "))
                .collect()
        };
        let run = runs(at.y)
            .into_iter()
            .find(|(first, last)| (*first..=*last).contains(&at.x))?;
        // The scheme alone may be missing from what is read.
        let (scheme, rest) = target.split_once("://")?;
        let whole = |text: &str| {
            let (said, text) = text.split_once("://").unwrap_or((scheme, text));
            let same = text == rest || rest.strip_suffix('/') == Some(text);
            (same && said.eq_ignore_ascii_case(scheme)).then(|| format!("{scheme}://{text}"))
        };
        // The rows above that can be a part of it: each leads there up to its
        // last run, and is all of it but for the first.
        let mut head = read(at.y, run);
        let mut y = at.y;
        for _ in 0..ROWS {
            let mut text = head.clone();
            let mut below = at.y;
            for _ in 0..ROWS {
                if let Some(address) = whole(&text) {
                    return Some(address);
                }
                below += 1;
                match runs(below).first() {
                    Some(run) if below < area.bottom() && text.len() < target.len() => {
                        text.push_str(&read(below, *run));
                    }
                    _ => break,
                }
            }
            if y == area.y || head.len() >= target.len() {
                break;
            }
            y -= 1;
            head.insert_str(0, &read(y, *runs(y).last()?));
        }
        None
    }

    /// The text of a cell, a blank for what is not the panel's.
    fn said(&self, region: Region, x: u16, y: u16) -> &str {
        self.own(region, Position::new(x, y)).unwrap_or(" ")
    }

    fn blank(&self, region: Region, x: u16, y: u16) -> bool {
        let at = Position::new(x, y);
        !self.half(region.area, at) && self.said(region, x, y).trim().is_empty()
    }

    /// The token over the column `x`, which is not blank, inside `slot`.
    fn token(&self, region: Region, x: u16, slot: Slot) -> Token {
        let y = slot.y;
        let part = |x: &u16| !self.blank(region, *x, y) && !border(self.said(region, *x, y));
        let first = (slot.left..=x).rev().take_while(part).last().unwrap_or(x);
        let end = (x..slot.right).take_while(part).last().unwrap_or(x) + 1;
        Token { y, first, end }
    }

    /// Where the text that ends before the column `after` of the row `y` could
    /// have gone on; `None` when something follows it on its own line.
    fn slot(&self, region: Region, y: u16, first: u16, after: u16) -> Option<Slot> {
        let edge = self.edge(region);
        let follows = (after..edge).find(|x| !self.blank(region, *x, y));
        let right = match follows {
            None => edge,
            Some(x) if border(self.said(region, x, y)) => x,
            // Two blanks at least: another column.
            Some(x) if x >= after + 2 => x,
            Some(_) => return None,
        };
        let left = (region.area.x..first)
            .rev()
            .find(|x| border(self.said(region, *x, y)))
            .map_or(region.area.x, |x| x + 1);
        Some(Slot { y, left, right })
    }

    /// Whether the token that ends at `end` stops where a program may have
    /// broken it, the next one being `next` cells wide.
    fn broken(&self, region: Region, slot: Slot, end: u16, next: Option<u16>) -> bool {
        let room = slot.right.saturating_sub(end);
        room <= MARGIN
            || (breaks(self.said(region, end - 1, slot.y))
                && next.is_some_and(|next| room <= next.saturating_add(MARGIN)))
    }

    /// Whether the address whose last cell is `last` may go on under itself.
    fn may_go_on(&self, region: Region, last: Position, after: u16) -> bool {
        let y = last.y;
        let Some(slot) = self.slot(region, y, last.x, after) else {
            return false;
        };
        if y + 1 >= region.area.bottom() {
            // What is under it is out of sight.
            return self.broken(region, slot, after, None);
        }
        let under = Slot { y: y + 1, ..slot };
        let start = self.token(region, last.x, slot).first;
        self.first_under(region, under, start)
            .is_some_and(|token| self.broken(region, slot, after, Some(token.end - token.first)))
    }

    /// What may be the rest, on the row of `under`, of a text that starts at
    /// the column `start`: right under it, or the first of the row.
    fn first_under(&self, region: Region, under: Slot, start: u16) -> Option<Token> {
        match self.rest(region, under, start) {
            Rest::Nothing => None,
            Rest::One(token) => Some(token),
            Rest::Several => Some(self.token(region, start, under)),
        }
    }

    /// The same, when there may be two.
    fn rest(&self, region: Region, under: Slot, start: u16) -> Rest {
        let y = under.y;
        let starts = |x: u16| {
            !self.blank(region, x, y)
                && in_address(self.said(region, x, y))
                && (x == under.left || self.blank(region, x - 1, y))
        };
        let first = (under.left..under.right).find(|x| !self.blank(region, *x, y));
        let can = |x: &u16| (under.left..under.right).contains(x) && starts(*x);
        match (Some(start).filter(can), first.filter(can)) {
            (Some(start), Some(first)) if start != first => Rest::Several,
            (Some(x), _) | (None, Some(x)) => Rest::One(self.token(region, x, under)),
            (None, None) => Rest::Nothing,
        }
    }

    /// The address broken over rows that `at` is on, when there is one way to
    /// read it and nobody says where it leads.
    pub(super) fn joined(&self, region: Region, at: Position) -> Option<Join> {
        let at = self.whole(region, at);
        let area = region.area;
        let rows =
            at.y.saturating_sub(ROWS).max(area.y)..at.y.saturating_add(ROWS).min(area.bottom());
        let mut all: Vec<Join> = rows.flat_map(|y| self.joins(region, y)).collect();
        let on = |join: &Join| join.cells.contains(&at);
        let mine = all.swap_remove(all.iter().position(on)?);
        // Another address could go on with the same text.
        let shared = |other: &Join| other.cells.iter().any(|cell| mine.cells.contains(cell));
        let told = |cell: &Position| self.map.link(region.panel, *cell).is_some();
        (!all.iter().any(shared) && !mine.cells.iter().any(told)).then_some(mine)
    }

    /// The addresses that start on the row `y` and go on under it.
    fn joins(&self, region: Region, y: u16) -> Vec<Join> {
        let line = self.line(region, y);
        let mut joins = Vec::new();
        let mut from = 0;
        while from < line.len() {
            let Some(found) = address(&line[from..], 0) else {
                from += 1;
                continue;
            };
            let head = &line[from..=from + found.reach];
            // A line volee knows to be one is read from its first row.
            if head[0].at.is_some_and(|at| at.y == y) {
                joins.extend(self.go_on(region, head));
            }
            from += found.reach + 1;
        }
        joins
    }

    /// The address that starts with `head` and ends on a row under it. `None`
    /// when it does not go on, and when there is more than one way to read on.
    fn go_on(&self, region: Region, head: &[Glyph<'_>]) -> Option<Join> {
        let last = head.last()?;
        let end = last.at?;
        let wide = u16::try_from(last.text.width()).unwrap_or(1);
        let mut y = end.y;
        let mut after = end.x + wide;
        let cut = |x: u16, y: u16| x >= self.edge(region) || self.map.marked(Position::new(x, y));
        if cut(after, y) || !self.may_go_on(region, end, after) {
            return None;
        }
        // Where the program breaks its lines, if it breaks them anywhere.
        let full = after;
        let slot = self.slot(region, y, end.x, after)?;
        let mut first = self.token(region, end.x, slot).first;
        let mut glyphs: Vec<Glyph<'_>> = head
            .iter()
            .map(|glyph| Glyph {
                text: glyph.text,
                at: glyph.at,
            })
            .collect();
        for _ in 0..ROWS {
            let slot = self.slot(region, y, first, after)?;
            if y + 1 >= region.area.bottom() {
                return None;
            }
            let rest = match self.rest(region, Slot { y: y + 1, ..slot }, first) {
                Rest::Nothing => break,
                Rest::One(token) => token,
                Rest::Several => return None,
            };
            (y, first, after) = (rest.y, rest.first, rest.end);
            let from = glyphs.len();
            glyphs.extend(
                (first..after)
                    .map(|x| Position::new(x, y))
                    .filter(|at| !self.half(region.area, *at))
                    .map(|at| Glyph {
                        text: self.own(region, at).unwrap_or(" "),
                        at: Some(at),
                    }),
            );
            // It is an address of its own.
            if address(&glyphs[from..], 0).is_some() || cut(after, y) {
                return None;
            }
            if after != full {
                // It may end here or go on: two ways to read it.
                if self.may_go_on(region, Position::new(after - 1, y), after) {
                    return None;
                }
                break;
            }
        }
        let found = address(&glyphs, 0)?;
        // All of its rows are a part of it, the last one too.
        let ends = glyphs[found.end].at.is_some_and(|at| at.y == y) && y > end.y;
        let odd = matches!(
            glyphs.get(found.reach + 1).map(|glyph| glyph.text),
            Some("…" | "{")
        );
        (ends && !odd).then(|| Join {
            address: text_of(&glyphs[..=found.end]),
            cells: glyphs[..=found.end]
                .iter()
                .filter_map(|glyph| glyph.at)
                .collect(),
        })
    }

    /// Whether `at` is on what may be the rest of an address broken above.
    fn is_a_tail(&self, region: Region, at: Position) -> bool {
        if self.blank(region, at.x, at.y) || !in_address(self.said(region, at.x, at.y)) {
            return false;
        }
        let all = |y: u16| Slot {
            y,
            left: region.area.x,
            right: region.area.right(),
        };
        let mut below = self.token(region, at.x, all(at.y));
        for _ in 0..ROWS {
            if below.y == region.area.y {
                return false;
            }
            let y = below.y - 1;
            // The rows above whose rest this may be: what ends over it, or on
            // its right.
            let mut ends = (below.first..region.area.right())
                .filter(|x| !self.blank(region, *x, y) && !border(self.said(region, *x, y)))
                .map(|x| self.token(region, x, all(y)));
            let Some(above) = ends.find(|token| {
                self.slot(region, y, token.first, token.end)
                    .is_some_and(|slot| {
                        let under = Slot { y: below.y, ..slot };
                        self.first_under(region, under, token.first)
                            .is_some_and(|rest| rest.first == below.first)
                            && self.broken(region, slot, token.end, Some(below.end - below.first))
                    })
            }) else {
                return false;
            };
            let line = self.line(region, y);
            let last = Position::new(above.end - 1, y);
            let here = line.iter().position(|glyph| glyph.at == Some(last));
            if here.is_some_and(|here| {
                (0..=here)
                    .rev()
                    .any(|from| address(&line, from).is_some_and(|found| found.reach == here))
            }) {
                return true;
            }
            below = above;
        }
        false
    }
}

/// The word around `here`, as it is written.
fn word(line: &[Glyph<'_>], here: usize) -> String {
    let part = |glyph: &&Glyph<'_>| in_address(glyph.text);
    let before = line[..here].iter().rev().take_while(part).count();
    let after = line[here..].iter().take_while(part).count();
    text_of(&line[here - before..here + after])
}

/// Whether `text` looks like an address that lacks its `http://`: a host with
/// a path, `www.`, or a port of this machine.
fn bare(text: &str) -> bool {
    let text = text.trim_start_matches(['(', '[', '\'']);
    let (host, path) = text
        .split_once('/')
        .map_or((text, false), |(h, _)| (h, true));
    let (name, port) = host.split_once(':').map_or((host, false), |(name, port)| {
        (name, port.starts_with(|c: char| c.is_ascii_digit()))
    });
    let here = name.eq_ignore_ascii_case("localhost")
        || name.split('.').count() == 4 && name.split('.').all(|part| part.parse::<u8>().is_ok());
    if here {
        return path || port;
    }
    let labels: Vec<&str> = name.trim_end_matches('.').split('.').collect();
    let plain = |label: &&str| {
        !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    labels.len() > 1
        && labels.iter().all(plain)
        && labels
            .last()
            .is_some_and(|last| last.len() > 1 && last.chars().all(|c| c.is_ascii_alphabetic()))
        && (path || labels[0].eq_ignore_ascii_case("www"))
}
