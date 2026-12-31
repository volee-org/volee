//! The tab drawn: the practices on the left and what the line does on its
//! right, or under the list on a narrow screen; and the question, asked once.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use volee_core::practice::{Class, Position, Scope, Source, Stance, Verdict, Why};
use volee_proto::practice::{Silenced, Subject, View};

use super::super::draw::{Line as Row, frame, paragraph, row};
use super::{Line, Question, Window, always, lines, place, stance, words};
use crate::app::App;
use crate::draw::put;
use crate::draw::windows::{self, keys, open_at};
use crate::theme::{self, bold, fg};

/// From this many columns on, what a line does is beside the list.
const BESIDE: u16 = 110;
/// The most lines under the list.
const UNDER: usize = 6;

/// The name of the tab, among those of the settings.
pub(crate) const TAB: &str = "good practice";

/// The scope in a few words, for a heading and for where a line comes from.
fn scope_said(scope: &Scope) -> String {
    match scope {
        Scope::All => "everything".to_owned(),
        Scope::Project(name) => format!("the project {name}"),
        Scope::Mission(name) => format!("the mission {name}"),
    }
}

/// Where the answer for a line comes from, on its right.
fn from(stance: &Stance) -> (String, Style) {
    match &stance.why {
        Why::Forced => ("protects the work".to_owned(), fg(theme::FAINT)),
        Why::Fact => ("a fact".to_owned(), fg(theme::FAINT)),
        Why::NotChosen => ("not chosen".to_owned(), fg(theme::FAINT)),
        Why::Unreadable(_) => ("! see here".to_owned(), fg(theme::YELLOW)),
        Why::Newer(_) => ("new: proposed".to_owned(), fg(theme::YELLOW)),
        Why::Silenced => ("silenced".to_owned(), fg(theme::FAINT)),
        Why::Says(entry) => {
            let scope = match &entry.scope {
                Scope::All => "everything",
                Scope::Project(_) => "project",
                Scope::Mission(_) => "mission",
            };
            let apart = if entry.practice.is_some() {
                "apart, "
            } else {
                ""
            };
            match entry.source {
                Source::ConfigLua => ("config.lua".to_owned(), fg(theme::PEACH)),
                Source::RulesLua => ("rules.lua".to_owned(), fg(theme::PEACH)),
                Source::Chosen => (format!("{apart}{scope}"), fg(theme::LAVENDER)),
            }
        }
    }
}

/// Who or what an advice was about, as the person reads it.
fn about(silenced: &Silenced) -> String {
    let name = silenced.name.clone();
    match &silenced.subject {
        Subject::Agent(id) => name.unwrap_or_else(|| id.chars().take(8).collect()),
        Subject::Project(project) => format!("project {project}"),
        Subject::Mission(mission) => format!("mission {mission}"),
    }
}

/// What the list is made of, from top to bottom.
enum Item {
    Blank,
    Heading(String),
    Line(usize),
}

fn items(view: &View, scope: &Scope, blanks: bool) -> Vec<Item> {
    let mut items = vec![
        Item::Heading(format!("FOR {}", scope_said(scope).to_uppercase())),
        Item::Line(0),
    ];
    if blanks {
        items.push(Item::Blank);
    }
    items.push(Item::Heading("THE PRACTICES".to_owned()));
    let practices = volee_core::practice::shown().count();
    items.extend((1..=practices).map(Item::Line));
    if !view.silenced.is_empty() {
        if blanks {
            items.push(Item::Blank);
        }
        items.push(Item::Heading("NO LONGER SAID".to_owned()));
        items.extend((0..view.silenced.len()).map(|at| Item::Line(practices + 1 + at)));
    }
    items
}

fn rule(buffer: &mut Buffer, x: u16, y: u16, width: u16) {
    let line = "─".repeat(usize::from(width));
    put(buffer, x, y, width, &line, fg(theme::FAINT));
}

/// The position of `scope` itself, when one is said for it.
fn of_scope<'a>(view: &'a View, scope: &Scope) -> Option<&'a volee_core::practice::Entry> {
    (view.said.entries.iter()).find(|entry| entry.scope == *scope && entry.practice.is_none())
}

/// The tab, over `area`.
#[allow(clippy::too_many_lines)] // one window, drawn from top to bottom
pub(crate) fn draw(app: &App, window: &Window, buffer: &mut Buffer, area: Rect) {
    let view = &app.snapshot.practice;
    let scopes = app.practice_scopes();
    let scope = &scopes[window.scope.min(scopes.len() - 1)];
    let project = app.practice_project();
    let here = place(scope, project.as_deref());
    let all = lines(view);
    let at = window.at.min(all.len() - 1);
    let beside = area.width >= BESIDE;
    let size = if !beside {
        (78, 22)
    } else if area.width < 150 {
        (108, 32)
    } else {
        (134, 34)
    };
    let agent = (app.acted_on())
        .map(|agent| format!("settings of {}", volee_proto::mission::display_name(agent)));
    let tabs: Vec<&str> = (["settings of volee", TAB].into_iter())
        .chain(agent.as_deref())
        .collect();
    let whole = frame(buffer, area, size, &tabs, 1);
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
        (whole.height)
            .saturating_sub(if beside { 6 } else { 12 })
            .max(1),
    );
    let items = items(view, scope, beside);
    let room = usize::from(list.height);
    let on = (items.iter())
        .position(|item| matches!(item, Item::Line(index) if *index == at))
        .unwrap_or_default();
    let top = (on.saturating_sub(room / 2)).min(items.len().saturating_sub(room));
    for (item, y) in items.iter().skip(top).take(room).zip(list.y..) {
        let line = Rect::new(list.x, y, list.width, 1);
        match item {
            Item::Blank => {}
            Item::Heading(heading) => {
                let end = put(buffer, line.x, y, line.width, heading, bold(theme::MAUVE));
                rule(buffer, end + 1, y, line.right().saturating_sub(end + 1));
            }
            Item::Line(index) => {
                let Some(what) = all.get(*index) else {
                    continue;
                };
                one(buffer, line, view, what, scope, &here, *index == at);
            }
        }
    }
    if !beside {
        let y = list.bottom();
        rule(buffer, list.x - 2, y, list.width + 4);
        let hidden = items.iter().skip(top + room);
        let below = hidden.filter(|item| matches!(item, Item::Line(_))).count();
        let more = match (top > 0, below) {
            (false, 0) => String::new(),
            (true, 0) => " ▴ ".to_owned(),
            (false, below) => format!(" ▾ {below} more "),
            (true, below) => format!(" ▴ ▾ {below} more "),
        };
        let long = u16::try_from(more.chars().count()).unwrap_or(0);
        let x = list.right().saturating_sub(long);
        put(buffer, x, y, long, &more, fg(theme::DIM));
    }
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
        let height = whole.bottom().saturating_sub(y + 3).min(6);
        Rect::new(list.x, y, list.width, height)
    };
    detail(buffer, room, view, &all[at], scope, &here, beside);
    let mut foot = vec!["↑↓ line"];
    match &all[at] {
        Line::Silenced(_) => foot.push("g give it back"),
        Line::Practice(practice) if !practice.is_chosen() => {}
        _ => foot.extend(["←→ change", "r take away"]),
    }
    if scopes.len() > 1 {
        foot.push("s scope");
    }
    foot.extend(["tab next", "esc close"]);
    let inside = Rect::new(whole.x + 1, whole.y + 1, whole.width - 2, whole.height - 2);
    windows::foot(buffer, inside, &foot.join("   "));
    if let Some((kept, text)) = &window.said {
        let color = if *kept { theme::GREEN } else { theme::YELLOW };
        let y = whole.bottom() - 3;
        put(buffer, list.x, y, whole.width - 6, text, fg(color));
    }
}

/// One line of the list.
fn one(
    buffer: &mut Buffer,
    at: Rect,
    view: &View,
    line: &Line<'_>,
    scope: &Scope,
    here: &volee_core::practice::Place<'_>,
    on: bool,
) {
    let (name, value, style, source, change) = match line {
        Line::Scope => {
            let entry = of_scope(view, scope);
            let value = entry.map_or("not chosen", |entry| words::brief(entry.position));
            let style = match entry.map(|entry| entry.position) {
                Some(Position::LookAfter) => bold(theme::GREEN),
                Some(Position::Propose) => bold(theme::TEXT),
                Some(Position::Never) | None => bold(theme::DIM),
            };
            let source = match entry.map(|entry| entry.source) {
                Some(Source::ConfigLua) => ("config.lua".to_owned(), fg(theme::PEACH)),
                Some(_) => ("chosen here".to_owned(), fg(theme::LAVENDER)),
                None if *scope == Scope::All => ("asked once".to_owned(), fg(theme::FAINT)),
                None => ("as everything".to_owned(), fg(theme::FAINT)),
            };
            (
                "what volee does".to_owned(),
                value.to_owned(),
                style,
                source,
                true,
            )
        }
        Line::Practice(practice) => {
            let stance = stance(view, practice, here);
            let style = match (practice.class, stance.verdict) {
                (Class::Forced | Class::Fact, _) => fg(theme::DIM),
                (_, Verdict::Do) => bold(theme::GREEN),
                (_, Verdict::Propose) => bold(theme::TEXT),
                (_, Verdict::Nothing) => bold(theme::DIM),
            };
            (
                words::name(practice.name).to_owned(),
                words::short(practice, stance.verdict).to_owned(),
                style,
                from(&stance),
                practice.is_chosen(),
            )
        }
        Line::Silenced(silenced) => (
            words::name(&silenced.practice).to_owned(),
            about(silenced),
            fg(theme::DIM),
            ("refused twice".to_owned(), fg(theme::FAINT)),
            false,
        ),
    };
    row(
        buffer,
        at,
        &Row {
            name: &name,
            value: &value,
            style,
            source: (&source.0, source.1),
            here: on,
            dim: false,
            change,
            after: "",
        },
    );
}

/// Writes one paragraph after another, with air between them when there is.
struct Column<'a> {
    buffer: &'a mut Buffer,
    room: Rect,
    air: bool,
}

impl Column<'_> {
    fn say(&mut self, text: &str, most: usize, style: Style) {
        if text.is_empty() {
            return;
        }
        let took = paragraph(self.buffer, self.room, text, most, style);
        let lines = (took + u16::from(self.air)).min(self.room.height);
        self.room.y += lines;
        self.room.height -= lines;
    }
}

/// What the line does here, with an example, and where that comes from.
fn detail(
    buffer: &mut Buffer,
    room: Rect,
    view: &View,
    line: &Line<'_>,
    scope: &Scope,
    here: &volee_core::practice::Place<'_>,
    beside: bool,
) {
    let most = if beside { usize::MAX } else { UNDER };
    let mut column = Column {
        buffer,
        room,
        air: beside,
    };
    if let Some(why) = &view.said.unreadable {
        column.say(why, most, fg(theme::YELLOW));
    }
    match line {
        Line::Scope => {
            if beside {
                let title = format!("what volee does by itself, for {}", scope_said(scope));
                column.say(&title, 1, bold(theme::LAVENDER));
            }
            match of_scope(view, scope) {
                Some(entry) => {
                    let (does, example) = words::position(entry.position);
                    column.say(does, most, fg(theme::TEXT));
                    column.say(&format!("Example: {example}"), most, fg(theme::DIM));
                    if let Some(line) = entry.config {
                        let text = format!(
                            "Chosen in volee; config.lua says \"{}\": r to go back to it.",
                            line.says()
                        );
                        column.say(&text, most, fg(theme::PEACH));
                    } else if entry.source == Source::ConfigLua {
                        let text = "Written in config.lua. What you choose here wins over it.";
                        column.say(text, most, fg(theme::PEACH));
                    }
                }
                None if *scope == Scope::All => {
                    let text = "Not chosen yet: volee does and says nothing new until you choose.";
                    column.say(text, most, fg(theme::YELLOW));
                }
                None => {
                    let text = "Nothing is chosen for it: what holds for everything holds here.";
                    column.say(text, most, fg(theme::TEXT));
                }
            }
            if beside {
                column.say(words::NEVER_AUTOMATIC, most, fg(theme::DIM));
                let text = "The narrowest wins: a mission, then its project, then everything. A \
                            practice you set apart on its line wins over all three.";
                column.say(text, most, fg(theme::DIM));
            }
            for problem in &view.said.problems {
                column.say(problem, most, fg(theme::YELLOW));
            }
        }
        Line::Practice(practice) => {
            let Some(said) = words::of(practice.name) else {
                return;
            };
            let stance = stance(view, practice, here);
            if beside {
                column.say(said.name, 1, bold(theme::LAVENDER));
                column.say(said.about, most, fg(theme::TEXT));
            }
            let happens = match (practice.class, stance.verdict) {
                // What this version does not do at all is said as nothing.
                _ if words::only_by_the_command(practice.name).is_some() => said.nothing,
                // What asks first whatever the position is said as proposed.
                (_, Verdict::Do) if words::asks_first(practice.name).is_some() => said.proposes,
                (Class::Forced | Class::Fact, _) | (_, Verdict::Do) => said.does,
                (_, Verdict::Propose) => said.proposes,
                (_, Verdict::Nothing) => said.nothing,
            };
            column.say(&format!("Here: {happens}"), most, bold(theme::TEXT));
            if always(view, practice, here) && practice.class != Class::Advised {
                let text = "Set apart as always: its advice is done without asking.";
                column.say(text, most, fg(theme::TEXT));
            }
            column.say(&format!("Why: {}.", stance.because()), most, fg(theme::DIM));
            if let Why::Says(entry) = &stance.why
                && let Some(line) = entry.config
            {
                let text = format!("config.lua says \"{}\": r to go back to it.", line.says());
                column.say(&text, most, fg(theme::PEACH));
            }
            if let Some(why) = words::only_by_the_command(practice.name) {
                column.say(why, most, fg(theme::PEACH));
            }
            if let Some(why) = words::asks_first(practice.name) {
                column.say(why, most, fg(theme::PEACH));
            }
            if let Some(limit) = said.limit {
                column.say(limit, most, fg(theme::DIM));
            }
        }
        Line::Silenced(silenced) => {
            if beside {
                column.say(words::name(&silenced.practice), 1, bold(theme::LAVENDER));
            }
            let text = format!(
                "You answered \"not now\" twice for {}: it is no longer said. g gives it back: \
                 it is said again when it is true again.",
                about(silenced)
            );
            column.say(&text, most, fg(theme::TEXT));
        }
    }
}

/// The three positions, each with what volee does; the one the cursor is on
/// has its example. Returns the lines it took.
pub(crate) fn positions(buffer: &mut Buffer, room: Rect, at: usize, roomy: bool) -> u16 {
    let mut y = room.y;
    let left = |y: u16| room.bottom().saturating_sub(y);
    for (index, position) in Position::ALL.into_iter().enumerate() {
        if left(y) == 0 {
            break;
        }
        let on = index == at;
        let (does, example) = words::position(position);
        let style = if on {
            bold(theme::LAVENDER)
        } else {
            bold(theme::TEXT)
        };
        put(buffer, room.x, y, 2, if on { "▸" } else { " " }, style);
        put(
            buffer,
            room.x + 2,
            y,
            room.width - 2,
            position.says(),
            style,
        );
        y += 1;
        let text = Rect::new(room.x + 4, y, room.width.saturating_sub(4), left(y));
        y += paragraph(buffer, text, does, 2, fg(theme::TEXT));
        if on || roomy {
            let text = Rect::new(room.x + 4, y, room.width.saturating_sub(4), left(y));
            let example = format!("e.g. {example}");
            y += paragraph(buffer, text, &example, 2, fg(theme::DIM));
        }
        if roomy && left(y) > 0 {
            y += 1;
        }
    }
    y - room.y
}

/// The question, asked once of somebody who updated, over `area`.
pub(crate) fn draw_question(question: Question, buffer: &mut Buffer, area: Rect) {
    let roomy = area.height >= 36;
    let width = 78.min(area.width.saturating_sub(2));
    let height = (if roomy { 30 } else { 20 }).min(area.height.saturating_sub(2));
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let inside = open_at(buffer, at, " good practice ");
    if inside.width < 24 || inside.height < 8 {
        return;
    }
    let mut room = Rect::new(
        inside.x + 2,
        inside.y + 1,
        inside.width - 4,
        inside.height.saturating_sub(3),
    );
    let down = |room: &mut Rect, lines: u16| {
        let lines = lines.min(room.height);
        room.y += lines;
        room.height -= lines;
    };
    let took = paragraph(buffer, room, words::QUESTION, 2, bold(theme::LAVENDER));
    down(&mut room, took);
    let took = paragraph(buffer, room, words::UPDATED, 2, fg(theme::YELLOW));
    down(&mut room, took + 1);
    let took = positions(buffer, room, question.at, roomy);
    down(&mut room, took + u16::from(!roomy));
    let took = paragraph(buffer, room, words::NEVER_AUTOMATIC, 2, fg(theme::DIM));
    down(&mut room, took);
    paragraph(buffer, room, words::LATER, 2, fg(theme::DIM));
    let y = inside.bottom() - 1;
    let words = "↑↓ choose   ↵ keep   esc not now";
    keys(buffer, inside.x + 2, y, inside.width - 4, words);
}
