//! The window drawn: the list on the left and what the line does on its right,
//! or under the list on a narrow screen.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::language::{AiLanguage, ENGLISH, KEY as LANGUAGE, OWN_INSTRUCTIONS, Whence};
use volee_proto::settings::{Group, Setting, Source, find};

use super::window::{
    ANSWERS, Window, beneath_sounds, in_config, is_heard, said, under_sounds, words,
};
use crate::act::draw::honest;
use crate::app::App;
use crate::draw::windows::{keep_the_colors, keys, open_at, wrap};
use crate::draw::{put, windows};
use crate::select::map::unmarked;
use crate::theme::{self, badge, bold, fg};

/// From this many columns on, what a line does is beside the list.
const BESIDE: u16 = 110;
/// Where the values start, from the names.
const VALUES: u16 = 31;
/// The most lines under the list.
const UNDER: usize = 6;

/// The frame of a window of settings, in the middle of `area`. `tabs` are the
/// windows `tab` goes through, `on` is the one shown. Returns the whole of it,
/// frame included.
pub(crate) fn frame(
    buffer: &mut Buffer,
    area: Rect,
    (width, height): (u16, u16),
    tabs: &[&str],
    on: usize,
) -> Rect {
    let width = width.min(area.width.saturating_sub(2));
    let height = height.min(area.height.saturating_sub(2));
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    open_at(buffer, at, "");
    let mut x = at.x + 2;
    for (index, tab) in tabs.iter().enumerate() {
        let style = if index == on {
            badge(theme::MAUVE)
        } else {
            fg(theme::DIM)
        };
        let room = at.right().saturating_sub(x + 2);
        x = put(buffer, x, at.y, room, &format!(" {tab} "), style) + 1;
    }
    at
}

/// A line of a list of settings.
pub(crate) struct Line<'a> {
    pub(crate) name: &'a str,
    pub(crate) value: &'a str,
    /// Its value when it can be changed here.
    pub(crate) style: Style,
    /// What is written on the right: where the value comes from.
    pub(crate) source: (&'a str, Style),
    /// The arrows are on it.
    pub(crate) here: bool,
    /// It changes nothing as things are.
    pub(crate) dim: bool,
    /// The arrows change it.
    pub(crate) change: bool,
    /// What follows the value, as a volume does.
    pub(crate) after: &'a str,
}

/// Draws `line` over the width of `at`.
pub(crate) fn row(buffer: &mut Buffer, at: Rect, line: &Line<'_>) {
    let Rect { x, y, width, .. } = at;
    if line.here {
        put(buffer, x, y, 1, "▸", bold(theme::LAVENDER));
    }
    let name = match (line.dim, line.here) {
        (true, _) => fg(theme::FAINT),
        (_, true) => bold(theme::LAVENDER),
        _ => fg(theme::TEXT),
    };
    put(buffer, x + 2, y, VALUES.saturating_sub(5), line.name, name);
    let (text, style) = line.source;
    let long = u16::try_from(text.width()).unwrap_or(width);
    let right = (x + width).saturating_sub(long);
    put(buffer, right, y, long, text, style);
    let change = line.here && line.change;
    if change {
        put(buffer, x + VALUES - 2, y, 1, "‹", bold(theme::LAVENDER));
    }
    let style = if line.dim {
        fg(theme::FAINT)
    } else {
        line.style
    };
    let room = |from: u16| right.saturating_sub(from + 1);
    let from = x + VALUES;
    // The mark after it keeps its place.
    let mut end = put(buffer, from, y, room(from + 2), line.value, style);
    if change {
        end = put(buffer, end + 1, y, 1, "›", bold(theme::LAVENDER));
    }
    if !line.after.is_empty() {
        put(buffer, end + 2, y, room(end + 2), line.after, style);
    }
}

/// Writes `text` cut at words, `most` lines of it; returns how many it took.
pub(crate) fn paragraph(
    buffer: &mut Buffer,
    at: Rect,
    text: &str,
    most: usize,
    style: Style,
) -> u16 {
    let lines = wrap(text, usize::from(at.width));
    let most = most.min(usize::from(at.height));
    let cut = lines.len() > most;
    let mut y = at.y;
    for (index, line) in lines.iter().take(most).enumerate() {
        let line = if cut && index + 1 == most {
            format!("{}…", unmarked(line).0)
        } else {
            line.clone()
        };
        put(buffer, at.x, y, at.width, &line, style);
        y += 1;
    }
    y - at.y
}

fn heading(group: Group) -> &'static str {
    match group {
        Group::Decides => "WHO DECIDES",
        Group::Tells => "TELLING YOU",
        Group::Looks => "HOW IT LOOKS",
    }
}

/// What the list is made of, from top to bottom.
enum Item<'a> {
    Blank,
    Heading(Group),
    Line(usize, &'a Setting),
    /// The person's own instructions per role, after the last setting.
    Own(usize),
}

fn items(settings: &[Setting], blanks: bool, own: bool) -> Vec<Item<'_>> {
    let mut items = Vec::new();
    let mut group = None;
    for (index, setting) in settings.iter().enumerate() {
        if group != Some(setting.group) {
            if group.is_some() && blanks {
                items.push(Item::Blank);
            }
            group = Some(setting.group);
            items.push(Item::Heading(setting.group));
        }
        items.push(Item::Line(index, setting));
    }
    if own {
        if blanks {
            items.push(Item::Blank);
        }
        items.push(Item::Own(settings.len()));
    }
    items
}

/// The window, over `area`.
pub(crate) fn draw(app: &App, window: &Window, buffer: &mut Buffer, area: Rect) {
    let settings = &app.snapshot.settings;
    let on_own = window.own.listed() && window.at >= settings.len();
    let at = window.at.min(settings.len().saturating_sub(1));
    let Some(current) = settings.get(at) else {
        return;
    };
    let at = if on_own { settings.len() } else { at };
    let beside = area.width >= BESIDE;
    let size = if !beside {
        (78, 22)
    } else if area.width < 150 {
        (108, 32)
    } else {
        (134, 34)
    };
    let practice = (app.snapshot.practice.known).then_some(super::practice::TAB);
    let tabs: Vec<&str> = (["settings of volee"].into_iter())
        .chain(practice)
        .collect();
    let whole = frame(buffer, area, size, &tabs, 0);
    // The colors are what is being chosen there.
    if current.key == "theme" && !on_own {
        keep_the_colors();
    }
    if whole.width < 24 || whole.height < 8 {
        return;
    }
    let list = Rect::new(
        whole.x + 3,
        whole.y + 2,
        match whole.width {
            _ if !beside => whole.width - 6,
            ..120 => 58,
            _ => 64,
        },
        // Under the list: a rule, what the line does, what was said, the keys.
        whole
            .height
            .saturating_sub(if beside { 6 } else { 12 })
            .max(1),
    );
    lines(app, buffer, list, at, beside, window);
    let room = if beside {
        let left = list.right() + 3;
        for y in whole.y + 1..whole.bottom() - 3 {
            put(buffer, left - 2, y, 1, "│", fg(theme::FAINT));
        }
        Rect::new(
            left,
            list.y,
            whole.right().saturating_sub(left + 3),
            whole.height.saturating_sub(5),
        )
    } else {
        let y = list.bottom() + 1;
        Rect::new(
            list.x,
            y,
            list.width,
            whole.bottom().saturating_sub(y + 3).min(6),
        )
    };
    if on_own {
        window.own.detail(buffer, room, beside);
        let mut line = vec!["↑↓ line"];
        if window.own.shown().is_some() {
            line.extend(["←→ another file", "e open it"]);
        }
        if practice.is_some() {
            line.push("tab next");
        }
        line.push("esc close");
        let inside = Rect::new(whole.x + 1, whole.y + 1, whole.width - 2, whole.height - 2);
        windows::foot(buffer, inside, &line.join("   "));
    } else if window.asks && current.key == ANSWERS {
        asks(buffer, room, current, beside);
    } else if current.key == LANGUAGE {
        let language = app.snapshot.language.as_deref();
        language_detail(buffer, room, current, language, beside);
        let keys = language_keys(window, current);
        let inside = Rect::new(whole.x + 1, whole.y + 1, whole.width - 2, whole.height - 2);
        windows::foot(buffer, inside, keys);
    } else {
        let asked = app.snapshot.still_asked();
        let asked = asked.filter(|_| current.key == ANSWERS);
        detail(buffer, room, current, asked, beside);
        foot(buffer, whole, current, practice.is_some());
    }
    if let Some((kept, text)) = &window.said {
        let color = if *kept { theme::GREEN } else { theme::YELLOW };
        let y = whole.bottom() - 3;
        put(buffer, list.x, y, whole.width - 6, text, fg(color));
    }
}

fn lines(app: &App, buffer: &mut Buffer, list: Rect, at: usize, beside: bool, window: &Window) {
    let own = &window.own;
    let settings = &app.snapshot.settings;
    let items = items(settings, beside, own.listed());
    let room = usize::from(list.height);
    let here = (items.iter())
        .position(|item| matches!(item, Item::Line(index, _) | Item::Own(index) if *index == at))
        .unwrap_or_default();
    let top = (here.saturating_sub(room / 2)).min(items.len().saturating_sub(room));
    let sounds = find(settings, "sound.enabled").is_none_or(Setting::on);
    for (item, y) in items.iter().skip(top).take(room).zip(list.y..) {
        let line = Rect::new(list.x, y, list.width, 1);
        match item {
            Item::Blank => {}
            Item::Heading(group) => {
                let end = put(
                    buffer,
                    line.x,
                    y,
                    line.width,
                    heading(*group),
                    bold(theme::MAUVE),
                );
                let rest = line.right().saturating_sub(end + 1);
                rule(buffer, end + 1, y, rest);
            }
            Item::Line(index, setting) if setting.key == LANGUAGE => {
                let typing = window.typing.as_deref().filter(|_| *index == at);
                let language = app.snapshot.language.as_deref();
                language_row(buffer, line, setting, language, typing, *index == at);
            }
            Item::Line(index, setting) => {
                one(buffer, line, setting, *index == at, sounds, beside);
            }
            Item::Own(index) => own.draw_row(buffer, line, *index == at),
        }
    }
    if !beside {
        let y = list.bottom();
        rule(buffer, list.x - 2, y, list.width + 4);
        let hidden = items.iter().skip(top + room);
        let below = hidden
            .filter(|item| matches!(item, Item::Line(..) | Item::Own(_)))
            .count();
        let more = match (top > 0, below) {
            (false, 0) => String::new(),
            (true, 0) => " ▴ ".to_owned(),
            (false, below) => format!(" ▾ {below} more "),
            (true, below) => format!(" ▴ ▾ {below} more "),
        };
        let long = u16::try_from(more.width()).unwrap_or(0);
        put(
            buffer,
            list.right().saturating_sub(long),
            y,
            long,
            &more,
            fg(theme::DIM),
        );
    }
}

fn rule(buffer: &mut Buffer, x: u16, y: u16, width: u16) {
    put(
        buffer,
        x,
        y,
        width,
        &"─".repeat(usize::from(width)),
        fg(theme::FAINT),
    );
}

fn one(buffer: &mut Buffer, at: Rect, setting: &Setting, here: bool, sounds: bool, beside: bool) {
    let name = words(&setting.key).map_or(setting.key.as_str(), |words| words.name);
    let under = under_sounds(&setting.key);
    let name = if beneath_sounds(&setting.key) {
        format!("  {name}")
    } else {
        name.to_owned()
    };
    let value = said(&setting.key, &setting.value);
    let after = match (setting.up_to, setting.value.as_u64()) {
        (Some(100), Some(volume)) if beside => {
            // It stays in place from 5% to 100%.
            format!(
                "{}{}",
                " ".repeat("100%".len() - value.len().min(4)),
                bar(volume)
            )
        }
        _ => String::new(),
    };
    let style = match setting.value.as_bool() {
        Some(true) => bold(theme::GREEN),
        Some(false) => bold(theme::DIM),
        None => bold(theme::TEXT),
    };
    row(
        buffer,
        at,
        &Line {
            name: &name,
            value: &value,
            style,
            source: match (&setting.problem, setting.source) {
                (Some(_), _) => ("! see here", fg(theme::YELLOW)),
                (_, Source::ConfigLua) => ("config.lua", fg(theme::PEACH)),
                (_, Source::Chosen) => (
                    setting.read_from.as_deref().unwrap_or("chosen here"),
                    fg(theme::LAVENDER),
                ),
                (_, Source::Default) => ("default", fg(theme::FAINT)),
            },
            here,
            dim: under && !sounds,
            change: setting.refused.is_none(),
            after: &after,
        },
    );
}

/// The keys of the line of the language: it is typed, and the arrows change
/// nothing.
fn language_keys(window: &Window, current: &Setting) -> &'static str {
    if window.typing.is_some() {
        return "↵ keep   type the language   ⌫ erase   esc leave it as it was";
    }
    match (current.refused.is_some(), current.source) {
        (true, _) => "↑↓ line   esc close",
        (_, Source::Chosen) if current.config.is_some() => {
            "↑↓ line   ↵ type the language   r config.lua   e open it   esc close"
        }
        (_, Source::Chosen) => "↑↓ line   ↵ type the language   r back to the guess   esc close",
        (_, Source::ConfigLua) => "↑↓ line   ↵ type the language   e open it   esc close",
        (_, Source::Default) => "↑↓ line   ↵ type the language   esc close",
    }
}

/// The line of the language of the AI: the choice, or the guess said to be
/// one, or the field while it is typed.
fn language_row(
    buffer: &mut Buffer,
    at: Rect,
    setting: &Setting,
    language: Option<&AiLanguage>,
    typing: Option<&crate::language::Field>,
    here: bool,
) {
    let name = words(LANGUAGE).map_or(LANGUAGE, |words| words.name);
    let known = language.and_then(AiLanguage::told).map(honest);
    let value = match (typing, known) {
        (Some(field), _) => field.shown(),
        (None, Some(name)) => name,
        (None, None) if language.is_some() => ENGLISH.to_owned(),
        (None, None) => "not known".to_owned(),
    };
    let chosen = language.is_some_and(|language| language.chosen);
    let source = match (&setting.problem, typing, setting.source) {
        (Some(_), _, _) => ("! see here", fg(theme::YELLOW)),
        (_, Some(_), _) => ("↵ keep", fg(theme::LAVENDER)),
        (_, _, Source::ConfigLua) => ("config.lua", fg(theme::PEACH)),
        _ if chosen => ("chosen by you", fg(theme::LAVENDER)),
        _ if here => ("a guess · ↵ to choose", fg(theme::YELLOW)),
        _ => ("a guess", fg(theme::YELLOW)),
    };
    row(
        buffer,
        at,
        &Line {
            name,
            value: &value,
            style: bold(theme::TEXT),
            source,
            here,
            dim: false,
            // The arrows change nothing here: it is typed.
            change: false,
            after: "",
        },
    );
}

/// What the language of the AI is for, how it is known, and where a guess
/// comes from.
fn language_detail(
    buffer: &mut Buffer,
    room: Rect,
    setting: &Setting,
    language: Option<&AiLanguage>,
    beside: bool,
) {
    let most = if beside { usize::MAX } else { UNDER };
    let mut column = Column {
        buffer,
        room,
        air: beside,
    };
    if beside {
        column.say("language of the AI", 1, bold(theme::LAVENDER));
    }
    if let Some(problem) = &setting.problem {
        column.say(problem, most, fg(theme::YELLOW));
    }
    if beside {
        column.say(crate::language::ABOUT, most, fg(theme::TEXT));
    }
    let Some(language) = language else {
        column.say(
            "This daemon does not say which language it is: restart it.",
            most,
            fg(theme::YELLOW),
        );
        return;
    };
    let name = language.told().map_or_else(|| ENGLISH.to_owned(), honest);
    column.say(
        &format!("{name}   {}", honest(&language.known())),
        2,
        bold(theme::TEXT),
    );
    if let Some(refused) = &setting.refused {
        column.say(refused, most, fg(theme::PEACH));
    }
    if language.chosen {
        let wins = match (language.from, &setting.config) {
            (Whence::ConfigLua, _) => "Written in config.lua. What you type here (↵) wins over it.",
            (_, Some(_)) => "Typed here; config.lua says another: r to go back to it.",
            _ => "Changed here (↵, then type); config.lua wins only while nothing is chosen here.",
        };
        column.say(wins, most, fg(theme::PEACH));
        column.say(
            "It applies to what is written afterwards: an agent at work keeps the language of \
             its launch, and an explanation already written stays, and says its language.",
            most,
            fg(theme::DIM),
        );
    } else {
        if beside {
            column.say(
                "Where the guess comes from, the first that answers:",
                1,
                fg(theme::TEXT),
            );
            let claude = language
                .guess
                .as_ref()
                .filter(|guess| guess.from == Whence::ClaudeCode);
            let first = claude.map_or_else(
                || "  1 the language setting of Claude Code   says nothing".to_owned(),
                |guess| {
                    format!(
                        "▸ 1 the language setting of Claude Code   says “{}”",
                        honest(&guess.value)
                    )
                },
            );
            let air = std::mem::replace(&mut column.air, false);
            column.say(&first, 1, fg(theme::TEXT));
            column.air = air;
            let mark = if claude.is_some() { " " } else { "▸" };
            column.say(&format!("{mark} 2 {ENGLISH}"), 1, fg(theme::TEXT));
        }
        column.say(crate::language::asked(language), most, fg(theme::DIM));
    }
    for note in &language.notes {
        column.say(&honest(note), most, fg(theme::YELLOW));
    }
    if beside {
        let own = format!("Y{}.", &OWN_INSTRUCTIONS[1..]);
        column.say(&own, most, fg(theme::DIM));
    }
}

/// Ten cells, filled in proportion.
fn bar(volume: u64) -> String {
    let full = usize::try_from(volume.div_ceil(10).min(10)).unwrap_or(10);
    format!("{}{}", "▮".repeat(full), "▯".repeat(10 - full))
}

/// Writes one paragraph after another, with air between them when there is.
struct Column<'a> {
    buffer: &'a mut Buffer,
    room: Rect,
    air: bool,
}

impl Column<'_> {
    fn say(&mut self, text: &str, most: usize, style: Style) {
        let took = paragraph(self.buffer, self.room, text, most, style);
        self.down(took);
    }

    fn down(&mut self, lines: u16) {
        let lines = (lines + u16::from(self.air)).min(self.room.height);
        self.room.y += lines;
        self.room.height -= lines;
    }
}

/// What the line does, what `config.lua` says of it, and why it does not change here
/// when it does not. `asked`: what Claude Code still asks the person.
fn detail(buffer: &mut Buffer, room: Rect, setting: &Setting, asked: Option<&str>, beside: bool) {
    let words = words(&setting.key);
    let most = if beside { usize::MAX } else { UNDER };
    let mut column = Column {
        buffer,
        room,
        air: beside,
    };
    let name = words
        .as_ref()
        .map_or(setting.key.as_str(), |words| words.name);
    if beside {
        column.say(name, 1, bold(theme::LAVENDER));
    }
    let config = in_config(setting);
    // On a small screen, what config.lua says matters more than what the line does.
    if let Some(problem) = &setting.problem {
        column.say(problem, most, fg(theme::YELLOW));
    }
    if beside || !(config || setting.problem.is_some() || asked.is_some()) {
        let about = words.as_ref().map_or("", |words| words.about);
        let limits = words.as_ref().is_some_and(|words| !words.limits.is_empty());
        let most = if beside || !limits { most } else { 2 };
        column.say(about, most, fg(theme::TEXT));
    }
    if let Some(asked) = asked {
        column.say(asked, most, fg(theme::YELLOW));
    }
    if let Some(refused) = &setting.refused {
        column.say(refused, most, fg(theme::PEACH));
    }
    if config {
        let why = match &setting.config {
            Some(line) => format!(
                "Chosen in volee; config.lua says \"{}\": r to go back to it.",
                said(&setting.key, line)
            ),
            None => "Written in config.lua. What you choose here wins over it:".to_owned(),
        };
        column.say(&why, most, fg(theme::PEACH));
        // On a small screen, `e` shows it: no limit of the lead goes for it.
        let lines = setting.lines.iter().filter(|_| beside || asked.is_none());
        for line in lines {
            let text = format!("  {}  {}", line.number, line.text);
            column.say(&text, 1, bold(theme::TEXT));
        }
    }
    for limit in words.map_or(&[][..], |words| words.limits) {
        column.say(limit, most, fg(theme::DIM));
    }
    if let Some(file) = &setting.read_from {
        let text = format!("Read from {file}. What you choose here is kept in settings.json.");
        column.say(&text, most, fg(theme::PEACH));
    } else if beside && !config && setting.source == Source::Chosen {
        let usual = said(&setting.key, &setting.default);
        let text = format!("Chosen here. The default is \"{usual}\": r to go back to it.");
        column.say(&text, most, fg(theme::DIM));
    }
}

/// The question before the lead may answer.
fn asks(buffer: &mut Buffer, room: Rect, setting: &Setting, beside: bool) {
    let mut column = Column {
        buffer,
        room,
        air: beside,
    };
    let words = words(&setting.key);
    if beside {
        let name = words.as_ref().map_or("", |words| words.name);
        column.say(name, 1, bold(theme::LAVENDER));
    }
    let question = "Let the lead answer in your place, even to publish or to install?";
    column.say(question, usize::MAX, bold(theme::YELLOW));
    // All of them: a yes is given to what was read.
    for limit in words.map_or(&[][..], |words| words.limits) {
        column.say(limit, usize::MAX, fg(theme::DIM));
    }
    let Rect { x, y, width, .. } = column.room;
    keys(buffer, x, y, width, "y yes, I let it   esc no");
}

/// The keys that do something on this line.
fn foot(buffer: &mut Buffer, whole: Rect, setting: &Setting, practice: bool) {
    let mut line = vec!["↑↓ line"];
    if setting.refused.is_none() {
        line.push("←→ change");
    }
    if setting.source == Source::Chosen {
        line.push(if setting.config.is_some() {
            "r config.lua"
        } else {
            "r default"
        });
    }
    if in_config(setting) {
        line.push("e open it");
    }
    if is_heard(&setting.key) {
        line.push("p hear it");
    }
    if practice {
        line.push("tab next");
    }
    line.push("esc close");
    let room = Rect::new(whole.x + 1, whole.y + 1, whole.width - 2, whole.height - 2);
    windows::foot(buffer, room, &line.join("   "));
}
