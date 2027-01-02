//! The two lines the screen always has: who waits for the person on the first
//! one, the windows and their keys on the last one (ADR 0071). Both stay lit, and
//! are clicked, while a window is over the tree.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use unicode_width::UnicodeWidthStr;

use super::{NARROW, age, put, size};
use crate::act;
use crate::app::{App, Connection, Overlay, Section};
use crate::can::Do;
use crate::drawer::{Drawer, Press, Shape};
use crate::theme::{self, badge, bold, fg};

/// From this many columns on, the ages are beside the names.
const AGES: u16 = 118;
/// From this many columns on, those who would like an opinion are named.
const NAMES: u16 = 150;

/// Words on a bar, and what a click on them does.
struct Part {
    words: String,
    style: Style,
    press: Option<Press>,
}

impl Part {
    fn new(words: String, style: Style, press: Option<Press>) -> Self {
        Self {
            words,
            style,
            press,
        }
    }

    fn width(&self) -> u16 {
        size(self.words.width())
    }
}

/// The columns between two parts.
const GAP: u16 = 3;

fn wide(parts: &[Part]) -> u16 {
    parts.iter().map(|part| part.width() + GAP).sum()
}

/// Writes `part` at `x`, in `width` columns at most; returns the column after.
fn write(app: &mut App, buffer: &mut Buffer, (x, y): (u16, u16), width: u16, part: Part) -> u16 {
    let end = put(buffer, x, y, width, &part.words, part.style);
    if let Some(press) = part.press.filter(|_| end > x) {
        app.presses.push((Rect::new(x, y, end - x, 1), press));
    }
    end
}

/// The lines the top of the screen takes: a second one only while something is
/// wrong, or is asked of the person about volee itself.
pub(super) fn height(app: &App) -> u16 {
    1 + u16::from(under(app).is_some())
}

/// The screen a drawer opens over, whose first and last lines it leaves: the line
/// under the top one, when there is one, stays in sight too.
pub(super) fn around(app: &App, area: Rect) -> Rect {
    let more = (height(app) - 1).min(area.height);
    Rect::new(area.x, area.y + more, area.width, area.height - more)
}

/// The top line, and the one under it when there is one.
pub(super) fn top(app: &mut App, buffer: &mut Buffer, area: Rect) {
    who(app, buffer, Rect { height: 1, ..area });
    if let Some(parts) = under(app) {
        let mut x = area.x + 1;
        for part in parts {
            let room = area.right().saturating_sub(x);
            x = write(app, buffer, (x, area.y + 1), room, part) + 1;
        }
    }
}

/// Who waits, by name, then the counts. The first name is always there: the
/// counts go before it.
fn who(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let mut x = put(buffer, area.x, area.y, 7, " VOLEE ", badge(theme::LAVENDER)) + 2;
    let (waiting, to_read) = app.column();
    let names: Vec<(String, Color, String, String)> = waiting
        .iter()
        .map(|agent| {
            let since = match agent.since {
                Some(at) if area.width >= AGES => format!(" {}", age(app.now - at)),
                _ => String::new(),
            };
            let name = app.title(agent);
            (name, app.color_of(agent), since, agent.session_id.clone())
        })
        .collect();
    let to_read: Vec<String> = to_read.iter().map(|a| a.session_id.clone()).collect();
    // With nobody who waits, what is to read is said first: never that nothing
    // waits while something is there.
    let read_first = names.is_empty() && app.snapshot.beside.is_empty() && !to_read.is_empty();
    let aside: &[String] = if read_first { &[] } else { &to_read };
    let mut right = counts(app, area.width, names.len(), aside);
    // A launch that waits is asked of the person, and holds no agent.
    let launches: Vec<String> = app.besides().collect();
    let ends = |one, several| if launches.len() == 1 { one } else { several };
    let asked = format!(
        "◉ {} launch{} for you",
        launches.len(),
        ends(" waits", "es wait")
    );
    if let Some(first) = launches.first().filter(|_| !names.is_empty()) {
        let press = Some(Press::Request(first.clone()));
        right.insert(0, Part::new(asked.clone(), bold(theme::PEACH), press));
    }
    let head = match names.len() {
        0 if !launches.is_empty() => asked,
        0 if read_first => format!("✓ {} to review", to_read.len()),
        0 => nobody(app),
        1 => "◉ 1 waits for you".to_owned(),
        many => format!("◉ {many} wait for you"),
    };
    let first = names.first().map(|(.., session)| session.clone());
    let first = first.or_else(|| launches.first().cloned());
    let first = first.or_else(|| to_read.first().cloned());
    let style = if names.is_empty() && !launches.is_empty() {
        bold(theme::PEACH)
    } else if names.is_empty() {
        bold(theme::GREEN)
    } else {
        bold(app.pulse(theme::RED.into(), 1_400))
    };
    // The least that is said of who waits: a name, and how many others.
    let least = names.first().map_or(0, |(name, ..)| {
        size(name.width()).min(20) + if names.len() > 1 { 6 } else { 0 }
    });
    let least = size(head.width()) + 2 + least;
    // Two counts, always: who waits, and what is to review. The other counts
    // give their place first, the last one first.
    let review = to_read.first().cloned().map(Press::Request);
    while x + least + wide(&right) > area.right() && right.len() > 1 {
        let goes = |part: &Part| review.is_none() || part.press != review;
        match right.iter().rposition(goes) {
            Some(at) => drop(right.remove(at)),
            None => break,
        }
    }
    let end = area.right().saturating_sub(wide(&right).max(1));
    let room = end.saturating_sub(x);
    let head = Part::new(head, style, first.map(Press::Request));
    x = write(app, buffer, (x, area.y), room, head) + 2;
    let many = names.len();
    for (at, (name, color, since, session)) in names.into_iter().enumerate() {
        let after = if at + 1 < many { GAP + 4 } else { 0 };
        let long = size(name.width()) + size(since.width());
        if at > 0 && x + long + after > end {
            let more = Part::new(
                format!("+{}", many - at),
                fg(theme::DIM),
                Some(Press::Drawer(Drawer::Messages)),
            );
            write(app, buffer, (x, area.y), end.saturating_sub(x), more);
            break;
        }
        let room = end.saturating_sub(x + after);
        let name = Part::new(name, bold(color), Some(Press::Request(session)));
        let room_after = room.saturating_sub(name.width());
        x = write(app, buffer, (x, area.y), room, name);
        if usize::from(room_after) >= since.width() {
            x = put(buffer, x, area.y, room_after, &since, fg(theme::DIM));
        }
        x += GAP;
    }
    let mut x = end + 1;
    for part in right {
        let room = area.right().saturating_sub(x);
        x = write(app, buffer, (x, area.y), room, part) + GAP;
    }
}

/// What the top line says when nobody waits.
fn nobody(app: &App) -> String {
    if app.connection == Connection::Connecting {
        return "connecting".to_owned();
    }
    if app.snapshot.agents.is_empty() {
        return "no session open".to_owned();
    }
    match app.to_start() {
        0 => "✓ nothing waits for you".to_owned(),
        next => format!("✓ nothing waits for you · {next} next"),
    }
}

/// The counts at the right end, the most useful first.
fn counts(app: &App, width: u16, waiting: usize, to_read: &[String]) -> Vec<Part> {
    let mut parts = Vec::new();
    let lost: Vec<String> = app.unassigned().collect();
    if let Some(first) = lost.first() {
        let ends = if lost.len() == 1 { "" } else { "s" };
        parts.push(Part::new(
            format!("◌ {} action{ends} nobody does", lost.len()),
            bold(theme::YELLOW),
            Some(Press::Request(first.clone())),
        ));
    }
    if let Some(first) = app.opinions.first() {
        let names: Vec<&str> = app.opinions.iter().map(|c| c.asked_by.as_str()).collect();
        let asked = format!("◐ {}: your opinion", names.join(", "));
        let words = if width >= NAMES && asked.width() <= usize::from(width / 4) {
            asked
        } else {
            let ends = if names.len() == 1 { "" } else { "s" };
            format!("◐ {} opinion{ends}", names.len())
        };
        let press = first.session_id.clone().map(Press::Request);
        parts.push(Part::new(words, bold(theme::YELLOW), press));
    }
    if let Some(first) = to_read.first() {
        parts.push(Part::new(
            format!("✓ {} to review", to_read.len()),
            bold(theme::GREEN),
            Some(Press::Request(first.clone())),
        ));
    }
    let from = if waiting > 2 { NAMES } else { AGES };
    if width >= from && !app.snapshot.agents.is_empty() {
        // The same number as on the filter of that name.
        let working = app.count_of(&crate::sift::Filter::Working);
        let mut words = format!("{working} at work");
        let missions = app.snapshot.agents.iter().filter(|a| app.listed(a));
        let missions = missions.filter(|a| app.section_of(a) == Some(Section::Missions));
        match missions.count() {
            0 => {}
            1 => words.push_str(" · 1 mission"),
            many => words = format!("{words} · {many} missions"),
        }
        parts.push(Part::new(words, fg(theme::DIM), None));
    }
    parts
}

/// The line under the top one: what is wrong with volee or with the machine, and
/// what volee itself asks. `None` when there is nothing of the kind.
fn under(app: &App) -> Option<Vec<Part>> {
    let said = |words: String, style| Part::new(words, style, None);
    match &app.connection {
        Connection::Offline(since) => {
            let words = format!(
                "daemon unreachable since {} ago · shown: the last picture · reconnecting",
                age(app.now - since)
            );
            return Some(vec![said(words, bold(theme::RED))]);
        }
        Connection::Connecting => return None,
        Connection::Online => {}
    }
    // An old window is told, whatever else the line would say (ADR 0029).
    if let Some(stale) = &app.stale {
        let words = stale.line(app.width.saturating_sub(10));
        return Some(vec![
            said(" STALE ".to_owned(), badge(theme::YELLOW)),
            said(words, bold(theme::YELLOW)),
        ]);
    }
    if app.setup.as_ref().is_some_and(|s| s.nothing_written()) {
        let words = "setup · nothing has been written".to_owned();
        return Some(vec![said(words, fg(theme::DIM))]);
    }
    if app.demo.is_some() {
        let words = "DEMO · invented agents · no daemon, no Claude, no quota · q leaves";
        return Some(vec![said(words.to_owned(), bold(theme::YELLOW))]);
    }
    if let Some(error) = &app.snapshot.error {
        return Some(vec![said(error.clone(), fg(theme::PEACH))]);
    }
    let mut parts = Vec::new();
    let add = |parts: &mut Vec<Part>, words: String, style, press| {
        if !parts.is_empty() {
            parts.push(said("·".to_owned(), fg(theme::FAINT)));
        }
        parts.push(Part::new(words, style, press));
    };
    // What is wrong on this machine, said as long as it is.
    if let Some(free) = app.snapshot.disk_low {
        add(
            &mut parts,
            format!("only {free} GB free"),
            bold(theme::YELLOW),
            None,
        );
    }
    // What agents share on this machine, from two whole runs (ADR 0079, 5.16),
    // and the next action that waits for it, with the key that lets it go.
    if let Some(words) = app.runs_line() {
        add(&mut parts, words, fg(theme::DIM), None);
    }
    if let Some(words) = app.held_line() {
        let press = (app.overlay.is_none()).then_some(Press::Key(KeyCode::Char(crate::held::KEY)));
        add(&mut parts, words, bold(theme::YELLOW), press);
    }
    if let Some(words) = &app.snapshot.unreadable {
        add(&mut parts, words.clone(), bold(theme::YELLOW), None);
    }
    // A right of the person's, which nothing proves that they gave (ADR 0066): said
    // as long as it is on, with the key that takes it back.
    if app.snapshot.lead_answers {
        let row = volee_proto::settings::find(&app.snapshot.settings, "lead.answers");
        let theirs = row.is_some_and(|r| r.source == volee_proto::settings::Source::ConfigLua);
        let settings = crate::gestures::SETTINGS;
        let from = if theirs { "in config.lua: " } else { "" };
        let how = format!("{from}{} changes it", settings.label());
        let press = (app.overlay.is_none()).then_some(Press::Key(KeyCode::Char(',')));
        let words = format!("the lead answers for you ({how})");
        add(&mut parts, words, fg(theme::PEACH), press);
    }
    // Outside the first start, the sessions nobody ranked are counted.
    let without = if app.newcomer() {
        0
    } else {
        app.without_role().len()
    };
    let again = app.to_resume();
    // What the counts after the advice take, at most.
    let counts = if again > 0 { 24 } else { 0 } + if without > 0 { 38 } else { 0 };
    // One advice at most, chosen by the daemon (ADR 0079), before the counts: what
    // was seen and its number are always there, the why as far as the row has
    // room once the counts are written.
    if let Some(advice) = &app.snapshot.practice.advice {
        let room = usize::from(app.width.saturating_sub(wide(&parts) + GAP + 4 + counts));
        let words = crate::settings::practice::advice::line(advice, room);
        let key = crate::settings::practice::advice::KEY;
        let press = (app.overlay.is_none()).then_some(Press::Key(KeyCode::Char(key)));
        add(&mut parts, words, fg(theme::LAVENDER), press);
    }
    if again > 0 {
        let mut words = format!("↺ {again} to resume");
        let key = app.can_press(Do::Again).is_ok();
        if key {
            words.push_str(" · A");
        }
        let press = key.then_some(Press::Key(KeyCode::Char('A')));
        add(&mut parts, words, bold(theme::PEACH), press);
    }
    // Outside the first start, the sessions nobody ranked are counted, with the
    // key that ranks them.
    if without > 0 {
        let mut words = format!("◇ {without} without a role");
        if app.can_press(Do::Link).is_ok() {
            words = format!("{words} · {} links them", crate::gestures::LINK.label());
        }
        add(&mut parts, words, fg(theme::MAUVE), None);
    }
    (!parts.is_empty()).then_some(parts)
}

/// A key of the bottom line: the key, what it does, how many it is about.
struct Hint {
    key: String,
    does: String,
    count: String,
    press: Option<Press>,
}

impl Hint {
    fn new(key: &str, does: &str, press: Press) -> Self {
        Self {
            key: key.to_owned(),
            does: format!(" {does}"),
            count: String::new(),
            press: Some(press),
        }
    }

    fn width(&self) -> u16 {
        size(self.key.width() + self.does.width() + self.count.width())
    }
}

/// The columns of `groups`, each apart from the others.
fn across(groups: &[Vec<Hint>]) -> u16 {
    let shown = groups.iter().filter(|group| !group.is_empty());
    shown
        .map(|group| 2 + group.iter().map(|hint| hint.width() + 2).sum::<u16>())
        .sum()
}

/// The keys of the tree and of the list, and those that go back to them.
fn hints(app: &App) -> [Vec<Hint>; 3] {
    let key = |c: char| Press::Key(KeyCode::Char(c));
    let open = app.drawer();
    let mut here = Vec::new();
    if open.is_some() {
        here.push(Hint::new("esc", "back to the tree", Press::Close));
    } else if app.snapshot.agents.is_empty() {
        for (act, what, word) in [
            (crate::leader::Act::NewWorker, Do::New, "new"),
            (crate::leader::Act::Setup, Do::Setup, "setup"),
        ] {
            if app.can(what).is_ok() {
                here.push(Hint {
                    press: None,
                    ..Hint::new(&crate::leader::sequence(act), word, Press::Nothing)
                });
            }
        }
    } else {
        if app.can_press(Do::View).is_ok() {
            here.push(Hint::new("↵", "open", Press::Key(KeyCode::Enter)));
        }
        // Only where the tree has a tab per lead.
        if app.can(Do::Tab).is_ok() {
            let next = crate::gestures::NEXT_TAB.label();
            here.push(Hint::new(&next, "lead", key(']')));
        }
        let other = match app.shape {
            Shape::Tree => "list",
            Shape::List => "tree",
        };
        here.push(Hint::new("v", other, key('v')));
        here.push(Hint::new("/", "filter", key('/')));
        if let Some(there) = app.there() {
            here.push(Hint::new("p", &format!("view in {there}"), key('p')));
        }
    }
    let queue = app.queue();
    let windows = Drawer::ALL
        .into_iter()
        .filter(|drawer| Some(*drawer) != open);
    let windows = windows.map(|drawer| {
        let mut hint = Hint::new(
            &drawer.key().to_string(),
            drawer.name(),
            Press::Drawer(drawer),
        );
        let count = match drawer {
            Drawer::Messages => queue.len(),
            Drawer::ToReview => app.to_review().len(),
            _ => 0,
        };
        if count > 0 {
            hint.count = format!(" {count}");
        }
        hint
    });
    let mut ends = Vec::new();
    if open.is_none() {
        let settings = crate::gestures::SETTINGS.label();
        ends.push(Hint::new(&settings, "settings", key(',')));
        let menu = crate::gestures::MENU.label();
        ends.push(Hint::new(&menu, "menu", key(' ')));
    }
    ends.push(Hint::new("?", "keys", key('?')));
    if open.is_none() {
        let leaves = if app.demo.is_some() { "leave" } else { "quit" };
        ends.push(Hint::new("q", leaves, key('q')));
    }
    [here, windows.collect(), ends]
}

/// Takes out of `groups` what has no room, the least useful first: how the tree is shown
/// and the settings, which the menu has too, then what acts on the selection. Messages
/// and To review never leave, nor the first `kept` of what comes before the windows.
fn trim(groups: &mut [Vec<Hint>; 3], room: u16, kept: usize) {
    let one_of = |hint: &Hint, keys: &str| match hint.press {
        Some(Press::Key(KeyCode::Char(key))) => keys.contains(key),
        _ => false,
    };
    // The first that is enough.
    let enough = |groups: &[Vec<Hint>; 3], sets: &[&'static str]| {
        let wide = across(groups);
        sets.iter().copied().find(|keys| {
            let hints = groups.iter().flatten().filter(|hint| one_of(hint, keys));
            wide <= room + hints.map(|hint| hint.width() + 2).sum::<u16>()
        })
    };
    // History is the window the least opened: it gives its place before the
    // settings do. The menu has it, and `H` opens it.
    let goes = enough(groups, &["", "/", "/v"]).or_else(|| {
        groups[1].retain(|hint| hint.press != Some(Press::Drawer(Drawer::History)));
        enough(groups, &["", "/", "/v", ",", "/,"])
    });
    let goes = goes.unwrap_or("/v,");
    for group in groups.iter_mut() {
        group.retain(|hint| !one_of(hint, goes));
    }
    // The two windows that count something never leave. Worktrees then the
    // Journal do, before the menu, the keys and `q`: the menu has them.
    let quiet = |hint: &Hint| {
        let window = Some(Press::Drawer(Drawer::Worktrees));
        hint.press == window || hint.press == Some(Press::Drawer(Drawer::Journal))
    };
    while across(groups) > room {
        let [here, windows, ends] = &mut *groups;
        let gone = if here.len() > kept {
            here.pop()
        } else if let Some(at) = windows.iter().rposition(quiet) {
            Some(windows.remove(at))
        } else if ends.len() + kept > 1 {
            ends.pop()
        } else {
            None
        };
        if gone.is_none() {
            break;
        }
    }
}

/// While Messages is closed, the answer that did not leave yet.
fn leaving(app: &App, room: u16) -> Option<Hint> {
    if app.inbox_drawn() {
        return None;
    }
    Some(Hint {
        key: "◷".to_owned(),
        does: leaving_words(app, room)?,
        count: String::new(),
        press: Some(Press::Key(KeyCode::Char('u'))),
    })
}

/// The answer that did not leave yet: `u` takes back that one, by its name where
/// there is room. In `room` columns, `u undo` is the last thing that goes.
pub(crate) fn leaving_words(app: &App, room: u16) -> Option<String> {
    let (name, left) = app.leaving()?;
    let room = usize::from(room);
    let says = match app.on_their_way() {
        0 | 1 => [
            format!(" answer to {name} leaves in {left} s · u undo"),
            format!(" answer leaves in {left} s · u undo"),
            format!(" leaves in {left} s · u undo"),
        ],
        // `u` takes back the last one, whose seconds they are.
        many => {
            let least = format!(" {many} ·  {left} s · u undo").width() + 1;
            let short = super::fit(&name, room.saturating_sub(least).max(1));
            [
                format!(" {many} answers leave, the last to {name} in {left} s · u undo"),
                format!(" {many} answers · {name} {left} s · u undo"),
                format!(" {many} · {short} {left} s · u undo"),
            ]
        }
    };
    let fits = says.iter().position(|words| words.width() < room);
    let [.., least] = &says;
    Some(fits.map_or(least, |at| &says[at]).clone())
}

/// The mode, and its color.
fn mode(app: &App) -> (String, Color) {
    // A popup is over everything, and has every key.
    if let Some(popup) = &app.popup {
        return (popup.mode(), theme::YELLOW.into());
    }
    let acting = act::draw::status(app).filter(|_| app.overlay.is_none());
    let (mode, color) = match (&app.connection, &app.overlay) {
        (Connection::Offline(_), _) => ("OFFLINE", theme::RED),
        (_, Some(Overlay::Help)) => ("KEYS", theme::YELLOW),
        (_, Some(Overlay::Card)) => ("DETAIL", theme::YELLOW),
        (_, Some(Overlay::Told(_))) => ("SEE", theme::YELLOW),
        (_, Some(Overlay::New(_))) => ("NEW", theme::YELLOW),
        (_, Some(Overlay::Themes(_))) => ("THEME", theme::YELLOW),
        (_, Some(Overlay::Wait(_))) => ("BIRDS", theme::YELLOW),
        (
            _,
            Some(
                Overlay::Settings(_)
                | Overlay::AgentSettings(_)
                | Overlay::Practice(_)
                | Overlay::PracticeQuestion(_),
            ),
        ) => ("SETTINGS", theme::YELLOW),
        (_, Some(Overlay::LanguageQuestion(_))) => ("ASKED ONCE", theme::YELLOW),
        (_, Some(Overlay::Advice(_))) => ("ADVICE", theme::YELLOW),
        (_, Some(Overlay::Sound(_))) => ("SOUND", theme::YELLOW),
        (_, Some(Overlay::Leader(_))) => ("MENU", theme::YELLOW),
        (_, Some(Overlay::Link(_))) => ("LINK", theme::YELLOW),
        (_, Some(Overlay::Diff(_))) => ("DIFF", theme::YELLOW),
        (_, Some(Overlay::Update(_))) => ("UPDATE", theme::YELLOW),
        (_, Some(Overlay::Output)) => ("OUTPUT", theme::YELLOW),
        (_, Some(Overlay::Review)) if app.review.explaining() => ("EXPLANATION", theme::MAUVE),
        (_, Some(Overlay::Review)) => ("REVIEW", theme::MAUVE),
        _ if app.filtering => ("FILTER", theme::YELLOW),
        _ => {
            if let Some((mode, color, _)) = acting {
                return (mode.to_owned(), color);
            }
            if app.drawer().is_some() {
                return (app.named().to_uppercase(), theme::MAUVE.into());
            }
            if app.demo.is_some() {
                ("DEMO", theme::YELLOW)
            } else {
                return (app.named().to_uppercase(), theme::LAVENDER.into());
            }
        }
    };
    (mode.to_owned(), color.into())
}

/// The keys of what is over the screen, when something is.
fn over(app: &App) -> Option<&'static str> {
    if let Some(overlay) = &app.overlay {
        return Some(match overlay {
            Overlay::Leader(path) if path.is_empty() => "esc close",
            Overlay::Leader(_) => "esc close   ⌫ back",
            Overlay::Output => "esc back",
            Overlay::Themes(_) | Overlay::Sound(_) | Overlay::Wait(_) => "↵ keep   esc back",
            // Its keys are said once, in the window: `esc` does not only close it.
            Overlay::LanguageQuestion(_) => "",
            _ => "esc close",
        });
    }
    if app.filtering {
        return Some("↵ keep   esc as it was");
    }
    act::draw::status(app).map(|(_, _, keys)| keys)
}

/// The bottom line.
pub(super) fn bottom(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let (mode, color) = mode(app);
    let y = area.y;
    let mode = format!(" {mode} ");
    let mut x = put(buffer, area.x, y, 13, &mode, badge(color)) + 2;
    let end = area.right().saturating_sub(1);
    // An answer takes the line until the next key, and what volee is doing until
    // it is done, unless a window already says it.
    let doing = app
        .act
        .busy
        .filter(|_| matches!(app.act.mode, act::Mode::None) && !app.drawn(Drawer::Worktrees));
    if let Some(note) = app.note.as_deref().or(doing) {
        put(buffer, x, y, end.saturating_sub(x), note, fg(theme::YELLOW));
        return;
    }
    if let Some((words, style)) = crate::popup::sentence(app) {
        put(buffer, x, y, end.saturating_sub(x), &words, style);
        return;
    }
    if let act::Mode::Write { session, .. } = &app.act.mode {
        // Not always the agent selected: a message can be answered.
        let name = app.agent(session).map(|agent| app.title(agent));
        x = put(
            buffer,
            x,
            y,
            area.width / 3,
            &name.unwrap_or_default(),
            fg(theme::TEXT),
        ) + 2;
    }
    if app.overlay == Some(Overlay::Review) {
        // Its keys depend on the width of the screen and on where the cursor is.
        let keys = crate::review::keys(app);
        super::windows::keys(buffer, x, y, end.saturating_sub(x), &keys);
        return;
    }
    if let Some(keys) = over(app) {
        super::windows::keys(buffer, x, y, end.saturating_sub(x), keys);
        return;
    }
    let mut groups = hints(app);
    // History is the window the least opened: where the line is short it gives its
    // place first. The menu has it, and `H` opens it.
    if area.width < NARROW {
        groups[1].retain(|hint| hint.press != Some(Press::Drawer(Drawer::History)));
    }
    // What can still be taken back comes first, and the windows stay.
    // Its room is what Messages and To review leave: the other windows give theirs.
    let stays = |press: &Option<Press>| {
        let counts = [Drawer::Messages, Drawer::ToReview].map(Press::Drawer);
        press.as_ref().is_some_and(|press| counts.contains(press))
    };
    let staying = groups[1].iter().filter(|hint| stays(&hint.press));
    let staying = 2 + staying.map(|hint| hint.width() + 2).sum::<u16>();
    let room = (end + 4).saturating_sub(x + staying + 4);
    let leaving = leaving(app, room);
    let kept = usize::from(leaving.is_some());
    // Without the rail, where the last message is is said here.
    let news = app
        .selected_agent()
        .filter(|_| kept == 0 && app.drawer().is_none() && area.width < NARROW)
        .and_then(|agent| crate::write::news(agent, app.now));
    let news = news.map(|letter| (format!("✉ {}", letter.words()), crate::write::color(letter)));
    if news.is_some() {
        // The two windows that count something stay, whatever is said.
        groups[0].clear();
        groups[2].clear();
        groups[1].retain(|hint| stays(&hint.press));
    }
    if let Some(hint) = leaving {
        groups[0].insert(0, hint);
    }
    trim(&mut groups, (end + 4).saturating_sub(x), kept);
    let mut first = true;
    for group in groups {
        if group.is_empty() {
            continue;
        }
        if !std::mem::take(&mut first) {
            x = put(buffer, x, y, end.saturating_sub(x), "│", fg(theme::FAINT)) + 1;
        }
        for hint in group {
            let long = hint.width();
            if x + long > end {
                return;
            }
            let from = x;
            x = put(buffer, x, y, long, &hint.key, bold(theme::LAVENDER));
            x = put(buffer, x, y, long, &hint.does, fg(theme::TEXT));
            x = put(buffer, x, y, long, &hint.count, bold(theme::RED));
            if let Some(press) = hint.press {
                app.presses.push((Rect::new(from, y, long, 1), press));
            }
            x += 2;
        }
    }
    if let Some((words, color)) = news {
        put(buffer, x, y, end.saturating_sub(x), &words, fg(color));
    }
}

/// The bottom line while the setup is open.
pub(super) fn setup(wizard: &crate::setup::Wizard, buffer: &mut Buffer, area: Rect) {
    let mode = badge(theme::YELLOW);
    let x = put(buffer, area.x, area.y, 12, " SETUP ", mode) + 2;
    let (subject, keys) = crate::setup::view::status(wizard);
    let x = put(buffer, x, area.y, area.width / 2, &subject, fg(theme::TEXT)) + 2;
    let at = area.right().saturating_sub(size(keys.width()) + 2).max(x);
    let room = area.right().saturating_sub(at);
    put(buffer, at, area.y, room, keys, fg(theme::DIM));
}

#[cfg(test)]
mod tests;
