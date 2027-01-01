//! The colours of code (ADR 0088): which part of a line of a diff is a
//! keyword, a string, a comment, and so on.
//!
//! [`paint`] is the whole of it and touches nothing: the name of a file, the
//! hunks of its diff and, when there is one, the text of the file, in; the
//! kinds of the parts of each line, out. The theme turns a kind into a color
//! where the line is drawn.
//!
//! A diff shows some lines of a file, and a hunk may start inside a comment or
//! a string. So the new side is coloured from the first line of the file, and
//! the old side starts each hunk in the state the new side has there. Where a
//! state is not known, nothing is coloured: a wrong color is worse than none.
//!
//! [`colours`] is what the window calls while it draws. It never colours
//! there: a thread does, and the drawing takes what is ready.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use syntect::highlighting::{
    Color as Mark, HighlightState, Highlighter, RangedHighlightIterator, ScopeSelectors,
    StyleModifier, Theme, ThemeItem, ThemeSettings,
};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};
use volee_proto::change::{FileDiff, Hunk, Line, LineKind};

use crate::theme;

/// What a part of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Comment,
    Keyword,
    Text,
    /// A number, or a constant of the language.
    Number,
    Function,
    Type,
    /// A tag, a key, an attribute, a heading.
    Name,
}

impl Kind {
    pub(crate) const ALL: [Self; 7] = [
        Self::Comment,
        Self::Keyword,
        Self::Text,
        Self::Number,
        Self::Function,
        Self::Type,
        Self::Name,
    ];

    /// Its color in the theme. Never red, which is for who waits, for what
    /// failed and for the lines that were removed.
    pub(crate) fn role(self) -> theme::Role {
        match self {
            Self::Comment => theme::DIM,
            Self::Keyword => theme::MAUVE,
            Self::Text => theme::GREEN,
            Self::Number => theme::PEACH,
            Self::Function => theme::BLUE,
            Self::Type => theme::YELLOW,
            Self::Name => theme::LAVENDER,
        }
    }

    /// What the grammars call it, as a theme of theirs would select it. The
    /// more precise selector wins: signs are no keywords, a key is no string.
    fn selector(self) -> &'static str {
        match self {
            Self::Comment => "comment",
            Self::Keyword => {
                "keyword, storage, keyword.operator.word, keyword.operator.expression, \
                 keyword.operator.new, keyword.operator.logical.python"
            }
            Self::Text => "string",
            Self::Number => "constant",
            Self::Function => {
                "entity.name.function, support.function, variable.function, \
                 support.macro, entity.name.macro"
            }
            Self::Type => {
                "entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, \
                 entity.name.trait, entity.name.interface, entity.name.namespace, \
                 entity.other.inherited-class, support.type, support.class, storage.type.primitive, \
                 entity.name.impl, meta.function.parameters.annotation meta.qualified-name, \
                 meta.function.annotation.return meta.qualified-name"
            }
            Self::Name => {
                "entity.name.tag, entity.other.attribute-name, entity.name.section, \
                 markup.heading, meta.mapping.key string, meta.structure.dictionary.key string, \
                 meta.object-literal.key, support.type.property-name, variable.annotation, \
                 meta.annotation, entity.name.label"
            }
        }
    }

    fn mark(self) -> u8 {
        // Seven of them.
        #[allow(clippy::cast_possible_truncation)]
        let place = Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0) as u8;
        place + 1
    }

    fn of(mark: u8) -> Option<Self> {
        Self::ALL.get(usize::from(mark).checked_sub(1)?).copied()
    }
}

/// What the grammars call a keyword and volee leaves as it is: the signs.
const NO_KIND: &str = "keyword.operator";

/// A part of a line, in bytes of its text: `start` included, `end` not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) kind: Kind,
}

/// The kind of the byte `at` of a line whose parts are `pieces`.
pub(crate) fn kind_at(pieces: &[Piece], at: u32) -> Option<Kind> {
    let place = pieces.partition_point(|piece| piece.end <= at);
    let piece = pieces.get(place)?;
    (piece.start <= at).then_some(piece.kind)
}

/// Why a file is left plain: one word in the first line of its diff says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// No grammar for its name.
    Language,
    /// The last line shown is too far in the file.
    Large,
    /// A line is too long.
    Long,
    /// It took too long.
    Slow,
    /// The file could not be read, and the diff is not one run of lines from
    /// its first line: nobody knows what a hunk starts in.
    NoFile,
    /// The grammar gave up.
    Failed,
}

impl Why {
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::Language => "plain: unknown language",
            Self::Large => "plain: large file",
            Self::Long => "plain: long line",
            Self::Slow => "plain: slow to color",
            Self::NoFile => "plain: file not at hand",
            Self::Failed => "plain: not understood",
        }
    }
}

/// Which file a line is read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Old,
    New,
}

/// The colours of the lines a diff shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Painted {
    /// By the number of the line in the new file.
    new: HashMap<u32, Vec<Piece>>,
    /// By the number of the line in the old file.
    old: HashMap<u32, Vec<Piece>>,
    /// Why there are none.
    pub(crate) why: Option<Why>,
}

impl Painted {
    fn plain(why: Why) -> Self {
        Self {
            why: Some(why),
            ..Self::default()
        }
    }

    /// The parts of `line`, read on `side`; none when it is plain.
    pub(crate) fn pieces(&self, line: &Line, side: Side) -> &[Piece] {
        let found = match side {
            Side::Old => line.old.and_then(|number| self.old.get(&number)),
            Side::New => line.new.and_then(|number| self.new.get(&number)),
        };
        found.map_or(&[], Vec::as_slice)
    }

    /// The same where old and new lines follow each other in one column.
    pub(crate) fn pieces_in_one_column(&self, line: &Line) -> &[Piece] {
        let side = if line.kind == LineKind::Removed {
            Side::Old
        } else {
            Side::New
        };
        self.pieces(line, side)
    }
}

/// Above what a file stays plain (ADR 0088, from its measures).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    /// The last line of the file that is coloured.
    pub(crate) lines: u32,
    /// The longest line, in bytes.
    pub(crate) bytes: usize,
    /// The longest colouring.
    pub(crate) time: Duration,
}

/// 5,000 lines of TypeScript take 1.2 s on a loaded machine; a line costs by
/// its bytes, 8 ms for 1,000 of them; two seconds is above the slowest file
/// the two others let in.
pub(crate) const LIMITS: Limits = Limits {
    lines: 5_000,
    bytes: 1_000,
    time: Duration::from_secs(2),
};

/// The grammars, and the "theme" that tells the kinds apart: its colors are
/// only marks, one per kind.
struct Engine {
    set: SyntaxSet,
    theme: Theme,
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let item = |selector: &str, mark: u8| {
            Some(ThemeItem {
                scope: ScopeSelectors::from_str(selector).ok()?,
                style: StyleModifier {
                    foreground: Some(Mark {
                        r: mark,
                        g: 0,
                        b: 0,
                        a: 0xff,
                    }),
                    background: None,
                    font_style: None,
                },
            })
        };
        let mut scopes: Vec<ThemeItem> = Kind::ALL
            .into_iter()
            .filter_map(|kind| item(kind.selector(), kind.mark()))
            .collect();
        scopes.extend(item(NO_KIND, 0));
        Engine {
            set: two_face::syntax::extra_newlines(),
            theme: Theme {
                name: None,
                author: None,
                settings: ThemeSettings::default(),
                scopes,
            },
        }
    })
}

/// The grammar of a file, by its whole name (`Dockerfile`), by what follows
/// its last dot, or by its first line when it is at hand (`#!/bin/sh`).
fn language<'a>(
    engine: &'a Engine,
    path: &str,
    first: Option<&str>,
) -> Option<&'a SyntaxReference> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let by = |token: &str| engine.set.find_syntax_by_extension(token);
    by(name)
        .or_else(|| name.rsplit_once('.').and_then(|(_, end)| by(end)))
        .or_else(|| first.and_then(|line| engine.set.find_syntax_by_first_line(line)))
}

/// Where the grammar is after some lines of a file.
#[derive(Clone, PartialEq, Eq)]
struct Pen {
    parse: ParseState,
    high: HighlightState,
    /// Whether a name written as the types of the language are is one.
    names: bool,
}

/// The grammar of Rust names a type only where it is declared: anywhere else
/// a type of the project is a plain word for it. By the rule of the language
/// a name that begins with a capital and has a small letter is a type (or a
/// case of one), so volee gives it the ink of a type in what the grammar left
/// plain. A constant, all in capitals, is none.
const NAMES_ARE_TYPES: &str = "Rust";

/// The names of `text` that `pieces` left plain and that are written as a type.
fn type_names(text: &str, pieces: &[Piece]) -> Vec<Piece> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = text[at..].find(word).map(|from| at + from) {
        let end = text[start..]
            .find(|c: char| !word(c))
            .map_or(text.len(), |len| start + len);
        let name = &text[start..end];
        at = end;
        let written = name.starts_with(|c: char| c.is_ascii_uppercase())
            && name.contains(|c: char| c.is_lowercase());
        let (Ok(from), Ok(to)) = (u32::try_from(start), u32::try_from(end)) else {
            continue;
        };
        if written && kind_at(pieces, from).is_none() {
            found.push(Piece {
                start: from,
                end: to,
                kind: Kind::Type,
            });
        }
    }
    found
}

impl Pen {
    fn new(syntax: &SyntaxReference, highlighter: &Highlighter<'_>) -> Self {
        Self {
            parse: ParseState::new(syntax),
            high: HighlightState::new(highlighter, ScopeStack::new()),
            names: syntax.name == NAMES_ARE_TYPES,
        }
    }

    /// Reads one more line, and says what its parts are; `None` when the
    /// grammar gives up.
    fn line(
        &mut self,
        text: &str,
        engine: &Engine,
        highlighter: &Highlighter<'_>,
    ) -> Option<Vec<Piece>> {
        let mut whole = String::with_capacity(text.len() + 1);
        whole.push_str(text);
        whole.push('\n');
        let ops = self.parse.parse_line(&whole, &engine.set).ok()?;
        let mut pieces: Vec<Piece> = Vec::new();
        for (style, _, range) in
            RangedHighlightIterator::new(&mut self.high, &ops, &whole, highlighter)
        {
            let Some(kind) = Kind::of(style.foreground.r) else {
                continue;
            };
            let end = range.end.min(text.len());
            let (Ok(start), Ok(end)) = (u32::try_from(range.start), u32::try_from(end)) else {
                continue;
            };
            if start >= end {
                continue;
            }
            match pieces.last_mut() {
                Some(last) if last.kind == kind && last.end == start => last.end = end,
                _ => pieces.push(Piece { start, end, kind }),
            }
        }
        if self.names {
            let names = type_names(text, &pieces);
            if !names.is_empty() {
                pieces.extend(names);
                pieces.sort_by_key(|piece| piece.start);
            }
        }
        Some(pieces)
    }
}

/// How many lines of the new file are before a hunk, and before what follows
/// it.
fn place(hunk: &Hunk) -> (u32, u32) {
    let first = hunk.lines.iter().find_map(|line| line.new);
    // A hunk with no new line says the line it comes after.
    let before = first.map_or(hunk.new_start, |number| number.saturating_sub(1));
    let count = hunk.lines.iter().filter(|line| line.new.is_some()).count();
    (
        before,
        before.saturating_add(u32::try_from(count).unwrap_or(u32::MAX)),
    )
}

/// Whether every line the diff shows of the new file is in `lines`, at its
/// number: the file is then the one the diff was made of.
fn agrees(lines: &[&str], hunks: &[Hunk]) -> bool {
    let mut shown = hunks.iter().flat_map(|hunk| &hunk.lines);
    shown.all(|line| {
        line.new.is_none_or(|number| {
            let there = usize::try_from(number)
                .ok()
                .and_then(|number| lines.get(number.checked_sub(1)?));
            there.is_some_and(|there| *there == line.text.trim_end_matches('\r'))
        })
    })
}

/// Says when a colouring has taken too long, without asking the time at
/// every line.
struct Clock {
    end: Instant,
    lines: u32,
}

impl Clock {
    fn late(&mut self) -> bool {
        self.lines += 1;
        self.lines.is_multiple_of(32) && Instant::now() > self.end
    }
}

/// The colours of the lines `hunks` show of the file `path`. `file` is its
/// text now, when it could be read: it is used only if the diff agrees with
/// it.
pub(crate) fn paint(path: &str, hunks: &[Hunk], file: Option<&str>, limits: &Limits) -> Painted {
    let engine = engine();
    let first = file.and_then(|file| file.lines().next());
    let Some(syntax) = language(engine, path, first) else {
        return Painted::plain(Why::Language);
    };
    if syntax.name == "Plain Text" {
        return Painted::default();
    }
    let mut shown = hunks.iter().flat_map(|hunk| &hunk.lines);
    if shown.any(|line| line.clipped > 0 || line.text.len() > limits.bytes) {
        return Painted::plain(Why::Long);
    }
    let lines: Option<Vec<&str>> = file
        .map(|file| {
            file.split('\n')
                .map(|line| line.strip_suffix('\r').unwrap_or(line))
                .collect()
        })
        .filter(|lines: &Vec<&str>| agrees(lines, hunks));
    let places: Vec<(u32, u32)> = hunks.iter().map(place).collect();
    let highlighter = Highlighter::new(&engine.theme);
    let mut clock = Clock {
        end: Instant::now() + limits.time,
        lines: 0,
    };
    let mut painted = Painted::default();
    // Where the grammar is after so many lines of the new file.
    let mut states: HashMap<u32, Pen> = HashMap::new();
    let mut pen = Pen::new(syntax, &highlighter);
    states.insert(0, pen.clone());
    if let Some(lines) = lines {
        let last = places.iter().map(|place| place.1).max().unwrap_or(0);
        if last > limits.lines {
            return Painted::plain(Why::Large);
        }
        let wanted: HashSet<u32> = places.iter().flat_map(|place| [place.0, place.1]).collect();
        let shown: HashSet<u32> = hunks
            .iter()
            .flat_map(|hunk| hunk.lines.iter().filter_map(|line| line.new))
            .collect();
        for (number, text) in (1..=last).zip(lines) {
            if text.len() > limits.bytes {
                return Painted::plain(Why::Long);
            }
            if clock.late() {
                return Painted::plain(Why::Slow);
            }
            let Some(pieces) = pen.line(text, engine, &highlighter) else {
                return Painted::plain(Why::Failed);
            };
            if shown.contains(&number) {
                painted.new.insert(number, pieces);
            }
            if wanted.contains(&number) {
                states.insert(number, pen.clone());
            }
        }
    } else {
        // Without the file, only one run of lines from the first is known.
        let mut at = 0;
        for (hunk, (before, after)) in hunks.iter().zip(&places) {
            if *before != at {
                return Painted::plain(Why::NoFile);
            }
            for line in &hunk.lines {
                let Some(number) = line.new else {
                    continue;
                };
                if clock.late() {
                    return Painted::plain(Why::Slow);
                }
                let Some(pieces) = pen.line(&line.text, engine, &highlighter) else {
                    return Painted::plain(Why::Failed);
                };
                painted.new.insert(number, pieces);
            }
            at = *after;
            states.insert(at, pen.clone());
        }
    }
    // The old side: the lines before a hunk are the same in both files, so
    // it starts where the new side is, as long as both left the hunk before
    // in the same state.
    let mut in_step = true;
    for (hunk, (before, after)) in hunks.iter().zip(&places) {
        let start = states.get(before).filter(|_| in_step);
        let Some(mut pen) = start.cloned() else {
            in_step = false;
            continue;
        };
        for line in &hunk.lines {
            let Some(number) = line.old else {
                continue;
            };
            if clock.late() {
                return Painted::plain(Why::Slow);
            }
            let Some(pieces) = pen.line(&line.text, engine, &highlighter) else {
                return Painted::plain(Why::Failed);
            };
            painted.old.insert(number, pieces);
        }
        in_step = states.get(after) == Some(&pen);
    }
    painted
}

/// What names the colours of a diff: its file and its lines, not its commits,
/// so that the same lines are never coloured twice.
pub(crate) fn key(diff: &FileDiff) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    diff.file.path.hash(&mut hasher);
    for hunk in &diff.hunks {
        (hunk.old_start, hunk.new_start, hunk.lines.len()).hash(&mut hasher);
        for line in &hunk.lines {
            (line.kind, line.old, line.new, &line.text, line.clipped).hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// The text of a file of a worktree, to know what its lines start in: only a
/// path inside the worktree, and no more than [`MOST`] bytes.
fn read(cwd: &Path, path: &str) -> Option<String> {
    let inside = Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if !inside || cwd.as_os_str().is_empty() {
        return None;
    }
    let file = cwd.join(path);
    let size = std::fs::metadata(&file).ok()?.len();
    if size > MOST {
        return None;
    }
    std::fs::read_to_string(file).ok()
}

/// The largest file read: 5,000 lines of 1,000 bytes would be 5 MB, and no
/// file that long is coloured.
const MOST: u64 = 5_000_000;

/// How many files keep their colours.
const KEPT: usize = 48;
/// How many files wait to be coloured at most: the person turns the pages
/// faster than the thread colours, and only the last ones matter.
const WAITING: usize = 6;

struct Job {
    key: u64,
    path: String,
    hunks: Vec<Hunk>,
    cwd: PathBuf,
    /// The text of the file, when the change is the invented one.
    made_up: Option<String>,
}

impl Job {
    fn of(key: u64, diff: &FileDiff, cwd: &Path) -> Self {
        Self {
            key,
            path: diff.file.path.clone(),
            hunks: diff.hunks.clone(),
            cwd: cwd.to_owned(),
            made_up: super::sample::whole(diff),
        }
    }

    fn done(&self, limits: &Limits) -> Painted {
        let file = self.made_up.clone().or_else(|| read(&self.cwd, &self.path));
        paint(&self.path, &self.hunks, file.as_deref(), limits)
    }
}

#[derive(Default)]
struct Store {
    done: HashMap<u64, Arc<Painted>>,
    /// The keys of `done`, the oldest first.
    order: VecDeque<u64>,
    /// What waits, the newest last.
    jobs: Vec<Job>,
    /// What waits or is being coloured.
    asked: HashSet<u64>,
    started: bool,
}

impl Store {
    fn keep(&mut self, key: u64, painted: Painted) -> Arc<Painted> {
        let painted = Arc::new(painted);
        self.asked.remove(&key);
        if self.done.insert(key, Arc::clone(&painted)).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > KEPT {
            if let Some(oldest) = self.order.pop_front() {
                self.done.remove(&oldest);
            }
        }
        painted
    }
}

fn store() -> &'static (Mutex<Store>, Condvar) {
    static STORE: OnceLock<(Mutex<Store>, Condvar)> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

// A colouring that panicked leaves the store as it was: nothing of it is
// half written.
fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The thread that colours, as long as the program lives: the newest file
/// first.
fn work() {
    let (store, wake) = store();
    loop {
        let job = {
            let mut store = lock(store);
            loop {
                if let Some(job) = store.jobs.pop() {
                    break job;
                }
                store = wake.wait(store).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let painted = job.done(&LIMITS);
        lock(store).keep(job.key, painted);
    }
}

/// The colours of `diff`, whose [`key`] is `key`, when they are ready. When
/// they are not, they are asked of the thread and `None` says to draw the
/// lines plain for now: the drawing never waits.
pub(crate) fn colours(key: u64, diff: &FileDiff, cwd: &Path) -> Option<Arc<Painted>> {
    let (store, wake) = store();
    let mut store = lock(store);
    if let Some(painted) = store.done.get(&key) {
        return Some(Arc::clone(painted));
    }
    // A test draws one frame and reads it: its colours are there at once,
    // however slow the machine and the build of the tests are.
    if cfg!(test) {
        let patient = Limits {
            time: Duration::from_secs(600),
            ..LIMITS
        };
        let painted = Job::of(key, diff, cwd).done(&patient);
        return Some(store.keep(key, painted));
    }
    if !store.asked.insert(key) {
        return None;
    }
    store.jobs.push(Job::of(key, diff, cwd));
    if store.jobs.len() > WAITING {
        let left = store.jobs.remove(0);
        store.asked.remove(&left.key);
    }
    if !store.started {
        let thread = std::thread::Builder::new().name("colours".to_owned());
        store.started = thread.spawn(work).is_ok();
    }
    if !store.started {
        // Without a thread the file stays plain, as before there were colours.
        store.jobs.clear();
        return Some(store.keep(key, Painted::default()));
    }
    wake.notify_one();
    None
}

#[cfg(test)]
mod tests {
    use volee_proto::change::Hunk;

    use super::{Kind, LIMITS, Limits, Line, LineKind, Painted, Side, Why, kind_at, paint};

    fn line(kind: LineKind, old: Option<u32>, new: Option<u32>, text: &str) -> Line {
        Line {
            kind,
            old,
            new,
            text: text.to_owned(),
            ..Line::default()
        }
    }

    fn same(old: u32, new: u32, text: &str) -> Line {
        line(LineKind::Context, Some(old), Some(new), text)
    }

    fn added(new: u32, text: &str) -> Line {
        line(LineKind::Added, None, Some(new), text)
    }

    fn removed(old: u32, text: &str) -> Line {
        line(LineKind::Removed, Some(old), None, text)
    }

    fn hunk(lines: Vec<Line>) -> Hunk {
        let first = |side: fn(&Line) -> Option<u32>| lines.iter().find_map(side).unwrap_or(0);
        Hunk {
            old_start: first(|line| line.old),
            new_start: first(|line| line.new),
            lines,
            ..Hunk::default()
        }
    }

    /// The kind of the part of `line` that is `word`, on `side`.
    fn kind_of(painted: &Painted, line: &Line, side: Side, word: &str) -> Option<Kind> {
        let at = u32::try_from(line.text.find(word).expect("the word is in the line")).unwrap();
        kind_at(painted.pieces(line, side), at)
    }

    #[test]
    fn a_line_of_rust_is_cut_in_its_kinds() {
        let code = "    pub fn total(lines: &[Line]) -> u32 { count(\"all\", 42) } // sum";
        let hunks = [hunk(vec![added(1, code)])];
        let painted = paint("src/cart.rs", &hunks, None, &LIMITS);
        assert_eq!(painted.why, None);
        let line = &hunks[0].lines[0];
        let kind = |word: &str| kind_of(&painted, line, Side::New, word);
        assert_eq!(kind("pub"), Some(Kind::Keyword));
        assert_eq!(kind("fn"), Some(Kind::Keyword));
        assert_eq!(kind("total"), Some(Kind::Function));
        // The grammar of Rust files a type of the language with its keywords.
        assert_eq!(kind("u32"), Some(Kind::Keyword));
        assert_eq!(kind("\"all\""), Some(Kind::Text));
        assert_eq!(kind("42"), Some(Kind::Number));
        assert_eq!(kind("// sum"), Some(Kind::Comment));
        let named = [hunk(vec![added(1, "pub struct Cart { total: Money }")])];
        let painted = paint("src/cart.rs", &named, None, &LIMITS);
        let line = &named[0].lines[0];
        assert_eq!(kind_of(&painted, line, Side::New, "Cart"), Some(Kind::Type));
        let kind = |word: &str| kind_of(&painted, line, Side::New, word);
        // What is nothing in particular keeps the color of the line.
        assert_eq!(kind("total"), None);
        assert_eq!(kind("{"), None);
    }

    #[test]
    fn the_usual_languages_are_known_and_an_unknown_one_is_plain() {
        for path in [
            "a.rs",
            "a.ts",
            "a.tsx",
            "a.py",
            "a.go",
            "a.toml",
            "a.json",
            "a.yaml",
            "a.md",
            "a.sh",
            "a.sql",
            "a.css",
            "a.html",
            "a.kt",
            "a.swift",
            "Dockerfile",
            "Makefile",
        ] {
            let painted = paint(path, &[hunk(vec![added(1, "x")])], None, &LIMITS);
            assert_eq!(painted.why, None, "{path}");
        }
        let hunks = [hunk(vec![added(1, "model Refund {")])];
        let painted = paint("db/schema.prisma", &hunks, None, &LIMITS);
        assert_eq!(painted.why, Some(Why::Language));
        assert_eq!(painted.pieces(&hunks[0].lines[0], Side::New), []);
        assert_eq!(Why::Language.words(), "plain: unknown language");
        // Plain text has nothing to colour, and nothing to say.
        let painted = paint("notes.txt", &hunks, None, &LIMITS);
        assert_eq!(painted, Painted::default());
    }

    /// A file whose lines 2 to 4 are one comment.
    const FILE: &str = "fn a() {}\n/* one\n   two\n   three */\nfn b() -> u32 { 1 }\nfn c() {}\n";

    #[test]
    fn a_hunk_that_starts_inside_a_comment_is_coloured_from_the_file() {
        let hunks = [hunk(vec![
            same(3, 3, "   two"),
            same(4, 4, "   three */"),
            removed(5, "fn b() -> u8 { 1 }"),
            added(5, "fn b() -> u32 { 1 }"),
            same(6, 6, "fn c() {}"),
        ])];
        let painted = paint("a.rs", &hunks, Some(FILE), &LIMITS);
        assert_eq!(painted.why, None);
        let lines = &hunks[0].lines;
        for side in [Side::New, Side::Old] {
            assert_eq!(
                kind_of(&painted, &lines[0], side, "two"),
                Some(Kind::Comment)
            );
            assert_eq!(
                kind_of(&painted, &lines[1], side, "three"),
                Some(Kind::Comment)
            );
            assert_eq!(
                kind_of(&painted, &lines[4], side, "fn"),
                Some(Kind::Keyword)
            );
        }
        assert_eq!(
            kind_of(&painted, &lines[2], Side::Old, "u8"),
            Some(Kind::Keyword)
        );
        assert_eq!(
            kind_of(&painted, &lines[3], Side::New, "u32"),
            Some(Kind::Keyword)
        );
        assert_eq!(
            painted.pieces_in_one_column(&lines[2]),
            painted.pieces(&lines[2], Side::Old)
        );
    }

    #[test]
    fn without_the_file_a_hunk_that_starts_anywhere_is_plain_and_says_so() {
        let hunks = [hunk(vec![same(3, 3, "   two"), added(4, "   three */")])];
        // No file, and a file that is not the one of the diff.
        for file in [None, Some("fn other() {}\n")] {
            let painted = paint("a.rs", &hunks, file, &LIMITS);
            assert_eq!(painted.why, Some(Why::NoFile), "{file:?}");
            assert_eq!(painted.pieces(&hunks[0].lines[0], Side::New), []);
        }
        assert_eq!(Why::NoFile.words(), "plain: file not at hand");
    }

    #[test]
    fn without_the_file_a_whole_added_or_deleted_file_is_coloured() {
        let new = [hunk(vec![
            added(1, "/* one"),
            added(2, "   two */ fn a() {}"),
        ])];
        let painted = paint("a.rs", &new, None, &LIMITS);
        assert_eq!(painted.why, None);
        let second = &new[0].lines[1];
        assert_eq!(
            kind_of(&painted, second, Side::New, "two"),
            Some(Kind::Comment)
        );
        assert_eq!(
            kind_of(&painted, second, Side::New, "fn"),
            Some(Kind::Keyword)
        );
        let gone = [hunk(vec![
            removed(1, "/* one"),
            removed(2, "   two */ fn a() {}"),
        ])];
        let painted = paint("a.rs", &gone, None, &LIMITS);
        assert_eq!(painted.why, None);
        let second = &gone[0].lines[1];
        assert_eq!(
            kind_of(&painted, second, Side::Old, "two"),
            Some(Kind::Comment)
        );
        assert_eq!(
            kind_of(&painted, second, Side::Old, "fn"),
            Some(Kind::Keyword)
        );
    }

    #[test]
    fn the_old_side_is_plain_once_it_is_out_of_step_with_the_new_one() {
        // The change closes on line 2 a comment that went on to line 5 before.
        let file = "/* one\n   two */\nfn a() {}\nfn b() {}\n   five */\nfn c() {}\n";
        let hunks = [
            hunk(vec![
                same(1, 1, "/* one"),
                removed(2, "   two"),
                added(2, "   two */"),
            ]),
            hunk(vec![
                same(4, 4, "fn b() {}"),
                removed(5, "   five */ fn gone() {}"),
                added(5, "   five */"),
                same(6, 6, "fn c() {}"),
            ]),
        ];
        let painted = paint("a.rs", &hunks, Some(file), &LIMITS);
        assert_eq!(painted.why, None);
        let first = &hunks[0].lines;
        assert_eq!(
            kind_of(&painted, &first[1], Side::Old, "two"),
            Some(Kind::Comment)
        );
        let second = &hunks[1].lines;
        // The new side is known from the file.
        assert_eq!(
            kind_of(&painted, &second[0], Side::New, "fn"),
            Some(Kind::Keyword)
        );
        // The old side was still in the comment there: nobody followed it.
        assert_eq!(painted.pieces(&second[0], Side::Old), []);
        assert_eq!(painted.pieces(&second[1], Side::Old), []);
        assert_eq!(painted.pieces_in_one_column(&second[1]), []);
    }

    #[test]
    fn a_large_file_a_long_line_and_a_slow_colouring_stay_plain() {
        let lines: Vec<String> = (0..200).map(|at| format!("let v{at} = {at};")).collect();
        let file = lines.join("\n");
        let far = [hunk(vec![same(150, 150, &lines[149])])];
        let short = Limits {
            lines: 100,
            ..LIMITS
        };
        assert_eq!(
            paint("a.rs", &far, Some(&file), &short).why,
            Some(Why::Large)
        );
        assert_eq!(paint("a.rs", &far, Some(&file), &LIMITS).why, None);

        let long = format!("let a = \"{}\";", "x".repeat(LIMITS.bytes));
        let shown = [hunk(vec![added(1, &long)])];
        assert_eq!(paint("a.rs", &shown, None, &LIMITS).why, Some(Why::Long));
        // A long line above the lines shown costs as much.
        let file = format!("{long}\nlet b = 1;\n");
        let under = [hunk(vec![same(2, 2, "let b = 1;")])];
        assert_eq!(
            paint("a.rs", &under, Some(&file), &LIMITS).why,
            Some(Why::Long)
        );
        // A line the daemon cut is not whole.
        let mut cut = added(1, "let a = 1;");
        cut.clipped = 10;
        assert_eq!(
            paint("a.rs", &[hunk(vec![cut])], None, &LIMITS).why,
            Some(Why::Long)
        );

        let none = Limits {
            time: std::time::Duration::ZERO,
            ..LIMITS
        };
        let file = lines.join("\n");
        assert_eq!(paint("a.rs", &far, Some(&file), &none).why, Some(Why::Slow));
    }

    #[test]
    fn the_same_lines_have_the_same_key_whatever_the_commits() {
        use volee_proto::change::FileDiff;
        let diff = |text: &str, to: &str| FileDiff {
            to: to.to_owned(),
            hunks: vec![hunk(vec![added(1, text)])],
            ..FileDiff::default()
        };
        assert_eq!(super::key(&diff("a", "1")), super::key(&diff("a", "2")));
        assert_ne!(super::key(&diff("a", "1")), super::key(&diff("b", "1")));
    }

    #[test]
    fn only_a_file_inside_the_worktree_is_read() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("a.rs"), "fn a() {}\n").unwrap();
        assert_eq!(
            super::read(folder.path(), "a.rs").as_deref(),
            Some("fn a() {}\n")
        );
        assert_eq!(super::read(folder.path(), "../a.rs"), None);
        let whole = folder.path().join("a.rs");
        assert_eq!(super::read(folder.path(), whole.to_str().unwrap()), None);
        assert_eq!(super::read(folder.path(), "none.rs"), None);
        assert_eq!(super::read(std::path::Path::new(""), "a.rs"), None);
    }

    #[test]
    fn a_type_that_is_not_of_the_language_has_the_ink_of_a_type() {
        // Rust: its grammar says nothing of such a name, the rule of volee does.
        let code = "fn total(id: OrderId, all: Vec<Money>) -> Kind { MAX_SIZE } // Money";
        let hunks = [hunk(vec![added(1, code)])];
        let painted = paint("src/cart.rs", &hunks, None, &LIMITS);
        let line = &hunks[0].lines[0];
        let kind = |word: &str| kind_of(&painted, line, Side::New, word);
        assert_eq!(kind("OrderId"), Some(Kind::Type));
        assert_eq!(kind("Money"), Some(Kind::Type));
        assert_eq!(kind("Kind"), Some(Kind::Type));
        assert_eq!(kind("id"), None);
        // A constant is no type, and a comment stays one.
        assert_eq!(kind("MAX_SIZE"), Some(Kind::Number));
        assert_eq!(kind("// Money"), Some(Kind::Comment));
        // Python: its grammar names what annotates a parameter or a result.
        let code = "def pay(order: OrderId, amount: Money) -> Kind:";
        let hunks = [hunk(vec![added(1, code)])];
        let painted = paint("app/pay.py", &hunks, None, &LIMITS);
        let line = &hunks[0].lines[0];
        let kind = |word: &str| kind_of(&painted, line, Side::New, word);
        assert_eq!(kind("OrderId"), Some(Kind::Type));
        assert_eq!(kind("Money"), Some(Kind::Type));
        assert_eq!(kind("Kind"), Some(Kind::Type));
        assert_eq!(kind("order"), None);
        // TypeScript: its grammar names them all.
        let code = "function pay(id: OrderId): Promise<RefundReason> {";
        let hunks = [hunk(vec![added(1, code)])];
        let painted = paint("src/pay.ts", &hunks, None, &LIMITS);
        let line = &hunks[0].lines[0];
        let kind = |word: &str| kind_of(&painted, line, Side::New, word);
        assert_eq!(kind("OrderId"), Some(Kind::Type));
        assert_eq!(kind("RefundReason"), Some(Kind::Type));
    }
}
