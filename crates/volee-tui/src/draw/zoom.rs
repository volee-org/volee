//! An agent of the Tree on one line, for the overview, and as a larger card,
//! for the zoom: what it is for, what it does or said, and what runs.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Drone, DroneSource, ENDED, How, Place, UiAgent};

use super::cards::coat::coat;
use super::cards::face::{does_or_asks, purpose};
use super::cards::role::Role;
use super::cards::{Window, border, leads_what, offer, subagent_mark};
use super::{Frame, age, aside, color, glyph, place_of, put, sentences, since};
use crate::act::draw::wrapped;
use crate::app::{App, Status};
use crate::launched;
use crate::layout::Node;
use crate::select::map;
use crate::theme::{self, bold, fg};
use crate::tree;

/// How many things it launched still run.
pub(crate) fn running(agent: &UiAgent) -> usize {
    agent.drones.iter().filter(|d| d.ended_at.is_none()).count()
}

/// The columns of ` ◐` at the end of a line. They are always there: nothing moves
/// when an agent asks for an opinion.
pub(crate) const ASKS: usize = 2;

/// `▣ mission  ●` or `● worker ▷2 ◐`: a mark, a name, what runs, and that it would
/// like an opinion. The name of one that waits for the person is in red too.
pub(super) fn line(app: &App, window: &Window, buffer: &mut Buffer, node: &Node) {
    let agent = node.agent;
    let status = app.status(agent);
    let shown = app.at_work(agent).map_or(status, |_| Status::Working);
    let state = app.call_of(agent, status).unwrap_or_else(|| color(shown));
    let state = (glyph(app, shown), fg(state));
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    let mut after = Vec::new();
    let mark = if let Some(sign) = Role::of(app, agent).sign() {
        after.push((format!("  {}", state.0), state.1));
        (sign, fg(theme::MAUVE))
    } else {
        state
    };
    let runs = running(agent);
    if runs > 0 {
        after.push((format!(" ▷{runs}"), fg(theme::BLUE)));
    }
    if let Some(next) = app.next_of(agent) {
        after.push((format!(" {next}"), fg(theme::DIM)));
    }
    let asks = app.opinion_of(agent).map_or("  ", |_| " ◐");
    after.push((asks.to_owned(), bold(theme::YELLOW)));
    let width = u16::try_from(node.width).unwrap_or(0);
    let kept: usize = after.iter().map(|(text, _)| text.width()).sum();
    let kept = u16::try_from(kept).unwrap_or(0);
    // The mark of the selection is before it.
    let mut own = Buffer::empty(Rect::new(0, 0, width + 1, 1));
    if selected {
        put(&mut own, 0, 0, 1, "▸", bold(theme::LAVENDER));
    }
    // On the overview a name has the color of its agent, but for one that waits
    // (ADR 0055).
    let overview = app.zoom.on.is_empty();
    let name = match (status.waits_for_you(), selected) {
        (true, false) => bold(color(status)),
        (true, true) if overview => bold(color(status)),
        (_, true) if overview => bold(coat(agent)),
        (_, true) => bold(theme::LAVENDER),
        (false, false) if overview => fg(coat(agent)),
        (false, false) => fg(theme::TEXT),
    };
    put(&mut own, 1, 0, 1, mark.0, mark.1);
    let room = width.saturating_sub(2 + kept);
    let mut x = put(&mut own, 3, 0, room, &app.title(agent), name);
    for (text, style) in after {
        x = put(&mut own, x, 0, (width + 1).saturating_sub(x), &text, style);
    }
    window.blit(buffer, &own, node.x - 1, node.y);
}

/// One line of a larger card: what is at the left, and at the right edge.
struct Said {
    /// The columns left free before it.
    inset: u16,
    left: (String, Style),
    /// The mark before it.
    mark: Option<(&'static str, Style)>,
    right: Option<(String, Style)>,
    /// What the agent launched that this line is about: a click opens what it writes.
    of: Option<String>,
}

impl Said {
    fn of(text: impl Into<String>, style: Style) -> Self {
        Self {
            inset: 0,
            left: (text.into(), style),
            mark: None,
            right: None,
            of: None,
        }
    }
}

/// Adds a sentence, whole, on as many lines of `room` columns as it takes.
fn tell(lines: &mut Vec<Said>, sentence: Option<String>, room: usize, style: Style) {
    let mut cut = Vec::new();
    wrapped(&mut cut, &sentence.unwrap_or_default(), room, style);
    lines.extend(cut.into_iter().map(|(text, style)| Said::of(text, style)));
}

/// The workers a mission names on its card in the zoom on its lead, when there is no
/// room for all of them.
const CREW: usize = 6;
/// How much the cards say, from the least: for the missions in the zoom on a lead, all
/// their agents, what each one does, the first thing it runs, then the others.
const ALL: usize = 1;
const DOES: usize = 2;
const RUNS: usize = 3;
const ALL_RUNS: usize = 4;
/// The programs of an agent listed there at most, as under its card.
const PROGRAMS: usize = 3;

/// Whether `agent` is a mission in the zoom on its lead: who works there has no
/// card of their own.
fn is_of_a_lead(app: &App, agent: &UiAgent) -> bool {
    let on = app.zoom.on.last().and_then(|id| app.agent(id));
    on.is_some_and(|on| on.place == Place::Lead && on.session_id != agent.session_id)
}

/// What the card of a mission says there: how far it is, and who works in it, those
/// that wait for the person first, with as much on each as `parts` says.
fn of_a_lead(app: &App, agent: &UiAgent, parts: usize) -> Vec<Said> {
    let mut lines = Vec::new();
    let counts = app.counts_of(agent, 26);
    if !counts.is_empty() {
        lines.push(Said::of(counts, fg(theme::DIM)));
    }
    let mut crew = tree::subtree(app, agent).split_off(1);
    crew.sort_by_key(|worker| app.wanted(worker));
    // One more is named rather than counted.
    let named = if parts >= ALL || crew.len() == CREW + 1 {
        crew.len()
    } else {
        CREW
    };
    for worker in crew.iter().take(named) {
        let status = app.status(worker);
        let style = fg(color(status));
        lines.push(Said {
            inset: 0,
            left: (app.title(worker), fg(theme::TEXT)),
            mark: Some((glyph(app, status), style)),
            right: Some((app.words(worker, status), style)),
            of: None,
        });
        if parts >= DOES {
            lines.extend(under_a_name(app, worker, parts));
        }
    }
    if crew.len() > named {
        let more = format!("+{} more", crew.len() - named);
        lines.push(Said::of(more, fg(theme::DIM)));
    }
    lines
}

/// What an agent does, or asks, and what it runs, a line each, under its name.
fn under_a_name(app: &App, agent: &UiAgent, parts: usize) -> Vec<Said> {
    let programs = tree::programs(app, agent);
    let shown = match parts {
        ..RUNS => 0,
        RUNS => 1,
        _ => PROGRAMS,
    };
    let mut lines = Vec::new();
    let listed = programs.iter().take(shown);
    if let Some((what, asks)) = does_or_asks(app, agent, listed.clone().copied()) {
        let style = if asks { theme::TEXT } else { theme::DIM };
        lines.push(Said {
            inset: 2,
            ..Said::of(what, fg(style))
        });
    }
    for (at, drone) in listed.enumerate() {
        let (when, hue) = launched::end(drone).unwrap_or_else(|| {
            let running = age(app.now - drone.started_at);
            (running, theme::BLUE.into())
        });
        let more = programs.len() - shown.min(programs.len());
        let left = match more {
            1.. if at + 1 == shown => format!("{} +{more}", launched::name(drone)),
            _ => launched::name(drone),
        };
        let failed = launched::failed(drone);
        lines.push(Said {
            inset: 2,
            left: (left, fg(if failed { theme::RED } else { theme::DIM })),
            mark: Some((subagent_mark(app, drone, at), fg(hue))),
            right: Some((when, fg(hue))),
            of: Some(drone.id.clone()),
        });
    }
    lines
}

/// What something it launched is called: a card says what it is before what it
/// was asked.
fn named(drone: &Drone) -> String {
    let what = match drone.source {
        DroneSource::Subagent => "subagent",
        DroneSource::Command => "command",
        DroneSource::Monitor => "monitor",
        DroneSource::Program => "program",
    };
    format!("{what}: {}", launched::name(drone))
}

/// What a larger card says, always in this order: the state, what it is for,
/// what it does or said last, what it waits for, what became of its work, then
/// all that still runs. A line that would teach nothing is not there.
fn said(app: &App, agent: &UiAgent, width: i32, parts: usize) -> Vec<Said> {
    let room = usize::try_from(width - 4).unwrap_or(0);
    let (text, dim) = (fg(theme::TEXT), fg(theme::DIM));
    let status = app.status(agent);
    let lasts = since(app, agent);
    let (words, shown) = match app.at_work(agent) {
        Some(words) => (words, Status::Working),
        None if agent.preparation.is_none() && !lasts.is_empty() => {
            (format!("{} · {lasts}", app.words(agent, status)), status)
        }
        None => (app.words(agent, status), status),
    };
    let state = format!("{} {words}", glyph(app, shown));
    let mut lines = vec![Said::of(state, fg(color(shown)))];
    let mission = app.card_of(agent);
    tell(&mut lines, purpose(app, agent), room, text);
    if agent.place == Place::Lead {
        lines.push(Said::of(leads_what(app, agent), dim));
    }
    let of_lead = is_of_a_lead(app, agent);
    let runs = tree::programs(app, agent);
    let does = sentences::does(app, agent);
    // Said again below, with since when: what it wrote last says more.
    let again = does.clone().filter(|does| {
        app.own_status(agent) == Status::Working
            && runs.iter().any(|drone| launched::repeats(does, drone))
    });
    let instead = again.and_then(|_| sentences::last_said(agent));
    tell(&mut lines, instead.or(does), room, dim);
    if !crate::missions::facts::is_node(agent) {
        let style = fg(color(app.own_status(agent)));
        tell(&mut lines, sentences::waits(app, agent), room, style);
    }
    let opinion = app.opinion_of(agent).map(|card| format!("◐ {}", card.text));
    tell(&mut lines, opinion, room, fg(theme::YELLOW));
    if app.is_mission(agent) && !of_lead {
        let out = crate::layout::overflows(app, agent, app.room().0, lines.len() + 3);
        tell(&mut lines, sentences::crew(app, agent, out), room, text);
        if mission.is_none_or(|card| card.actions.is_empty()) {
            tell(&mut lines, sentences::next(app, agent), room, text);
        }
    }
    let work = match mission {
        Some(card) => app.published(card),
        None => sentences::commits(app, agent),
    };
    tell(&mut lines, work, room, text);
    if lines.len() == 1 {
        lines.push(Said::of(place_of(agent), text));
    }
    for (at, drone) in runs.iter().enumerate() {
        // The mark says that it runs, or that it failed.
        let (age, hue) = launched::end(drone).unwrap_or_else(|| {
            let running = age(app.now - drone.started_at);
            (running, theme::BLUE.into())
        });
        let dim = if launched::failed(drone) {
            fg(theme::RED)
        } else {
            dim
        };
        let what = named(drone);
        let mut words = Vec::new();
        // The words of a task are whole; a command may have no end.
        if matches!(drone.source, DroneSource::Subagent | DroneSource::Monitor) {
            wrapped(&mut words, &what, room.saturating_sub(age.width() + 4), dim);
        } else {
            words.push((what, dim));
        }
        for (line, left) in words.into_iter().enumerate() {
            let first = line == 0;
            let mark = if first {
                subagent_mark(app, drone, at)
            } else {
                " "
            };
            lines.push(Said {
                inset: 0,
                left,
                mark: Some((mark, fg(hue))),
                right: first.then(|| (age.clone(), fg(hue))),
                of: Some(drone.id.clone()),
            });
        }
    }
    // After all that is of whoever coordinates: under the last agent it would be read as
    // its own.
    if of_lead {
        lines.extend(of_a_lead(app, agent, parts));
    }
    lines
}

/// The parts [`more`] has.
const MORE: usize = 3;
/// The columns from which how something ended is said whole beside its name.
const ROOMY: usize = 56;

/// What a larger card says after all the rest, when the room allows (ADR 0071, point
/// 15): what has ended, then the last calls of an agent that leads nobody.
fn more(app: &App, agent: &UiAgent, width: i32) -> [Vec<Said>; MORE] {
    if crate::missions::facts::is_node(agent) || is_of_a_lead(app, agent) {
        return Default::default();
    }
    let roomy = usize::try_from(width - 4).unwrap_or(0) >= ROOMY;
    let (dim, title) = (fg(theme::DIM), bold(theme::MAUVE));
    let ago = |at: i64| format!("{} ago", age(app.now - at));

    let listed = tree::programs(app, agent);
    let over = |drone: &&Drone| !listed.iter().any(|one| one.id == drone.id);
    let over = agent.drones.iter().filter(over);
    let mut over: Vec<(i64, &Drone)> = over.filter_map(|d| Some((d.ended_at?, d))).collect();
    over.sort_by_key(|(end, _)| -end);
    let counted = usize::try_from(agent.more_ended).unwrap_or(usize::MAX);
    let counted = counted.saturating_add(over.len().saturating_sub(ENDED));
    let mut ended = Vec::new();
    for &(end, drone) in over.iter().take(ENDED) {
        let (mut how, hue) = launched::end(drone).unwrap_or_default();
        if launched::how(drone) == Some(How::Done) {
            // The sign says that it went well.
            how = age(end - drone.started_at);
        }
        if roomy {
            how = format!("{how} · {}", ago(end));
        }
        let mark = match launched::how(drone) {
            Some(How::Done) => "✓",
            Some(How::Failed) => "✗",
            _ => "·",
        };
        ended.push(Said {
            inset: 0,
            left: (named(drone), dim),
            mark: Some((mark, fg(hue))),
            right: Some((how, fg(hue))),
            of: Some(drone.id.clone()),
        });
    }
    if counted > 0 {
        let more = if ended.is_empty() { "" } else { " more" };
        ended.push(Said::of(format!("{counted}{more} finished"), dim));
    }
    if !ended.is_empty() {
        ended.insert(0, Said::of("FINISHED", title));
    }

    let mut calls = Vec::new();
    if agent.place != Place::Lead && tree::children(app, agent).is_empty() {
        calls.extend(
            launched::calls(agent)
                .into_iter()
                .map(|(what, failed, at)| {
                    let style = failed.as_ref().map_or(dim, |_| fg(theme::RED));
                    let when = match failed {
                        Some(how) if roomy => format!("{how} · {}", ago(at)),
                        Some(_) => "failed".to_owned(),
                        None => ago(at),
                    };
                    Said {
                        inset: 0,
                        left: (what, dim),
                        mark: None,
                        right: Some((when, style)),
                        of: None,
                    }
                }),
        );
    }
    if !calls.is_empty() {
        calls.insert(0, Said::of("LAST ACTIONS", title));
    }
    [ended, calls, writes(app, agent, &listed)]
}

/// The last lines of what `agent` runs, when the daemon read some (ADR 0074): the
/// first part to go when the room is short.
fn writes(app: &App, agent: &UiAgent, runs: &[&Drone]) -> Vec<Said> {
    let dim = fg(theme::DIM);
    let mut writes = Vec::new();
    for drone in runs.iter().filter(|drone| drone.ended_at.is_none()) {
        let Some(tail) = app.tail_of(&agent.session_id, &drone.id) else {
            continue;
        };
        let wrote = crate::output::wrote(app.now, tail.wrote_at, true);
        writes.push(Said {
            inset: 0,
            left: (launched::name(drone), dim),
            mark: Some(("▷", fg(theme::BLUE))),
            right: wrote.map(|wrote| (wrote, dim)),
            of: Some(drone.id.clone()),
        });
        writes.extend(tail.lines.iter().map(|line| Said {
            inset: 2,
            left: (line.text.clone(), fg(theme::TEXT)),
            mark: None,
            right: None,
            of: Some(drone.id.clone()),
        }));
    }
    if !writes.is_empty() {
        writes.insert(0, Said::of("LAST LINES", bold(theme::MAUVE)));
    }
    writes
}

/// The most that the cards of a zoom on `on` can say, for [`height`].
pub(crate) fn most(on: &UiAgent) -> usize {
    if on.place == Place::Lead {
        // What it finished itself is worth less than what its missions do.
        ALL_RUNS + MORE
    } else {
        MORE
    }
}

/// All the lines of a larger card that says as much as `parts`.
fn lines(app: &App, agent: &UiAgent, width: i32, parts: usize) -> Vec<Said> {
    let on = app.zoom.on.last().and_then(|id| app.agent(id));
    let parts_more = if on.is_some_and(|on| on.place == Place::Lead) {
        parts.saturating_sub(ALL_RUNS)
    } else {
        parts
    };
    let mut lines = said(app, agent, width, parts);
    if parts_more > 0 {
        let more = more(app, agent, width).into_iter().take(parts_more);
        lines.extend(more.flatten());
    }
    lines
}

/// The lines a larger card that says as much as `parts` takes, its frame included.
pub(crate) fn height(app: &App, agent: &UiAgent, width: i32, parts: usize) -> i32 {
    2 + i32::try_from(lines(app, agent, width, parts).len()).unwrap_or(0)
}

/// Draws the larger card of `node`, and gives the lines of it that are about something
/// the agent launched, for a click.
pub(super) fn card(
    app: &App,
    window: &Window,
    buffer: &mut Buffer,
    node: &Node,
) -> Vec<(Rect, String)> {
    let agent = node.agent;
    let status = app.status(agent);
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    let size = |of: i32| u16::try_from(of).unwrap_or(0);
    let (width, height) = (size(node.width), size(node.height));
    let mut own = Buffer::empty(Rect::new(0, 0, width, height));
    let whole = own.area;
    let frame = if selected {
        Frame::Focused
    } else if status.waits_for_you() {
        Frame::Waiting
    } else {
        Frame::Plain
    };
    let name = app.title(agent);
    aside(&mut own, whole, &name, frame);
    match app.call_of(agent, status) {
        Some(call) if status.waits_for_you() => border(&mut own, call),
        _ if app.opinion_of(agent).is_some() => border(&mut own, theme::YELLOW.into()),
        Some(call) => border(&mut own, call),
        None => {}
    }
    let room = width.saturating_sub(4);
    if selected {
        let title = format!(" {name} ");
        put(&mut own, 2, 0, room, &title, bold(theme::LAVENDER));
        offer(app, &mut own);
    }
    let mut joints = Vec::new();
    let lines = lines(app, agent, node.width, node.parts);
    let mut under = Vec::new();
    for (y, line) in (1..height).zip(lines) {
        let row = window.on_screen(node.x + 1, node.y + i32::from(y), node.width - 2, 1);
        if let Some((row, of)) = row.zip(line.of.as_deref()) {
            under.push((row, crate::output::line_id(&agent.session_id, of)));
        }
        let right = line.right.map_or(0, |(text, style)| {
            let long = size(i32::try_from(text.width()).unwrap_or(0)).min(room);
            put(&mut own, width - 2 - long, y, long, &text, style);
            long + 2
        });
        let mut x = 2 + line.inset;
        if let Some((mark, style)) = line.mark {
            put(&mut own, x, y, 1, mark, style);
            x += 2;
        }
        let end = (width - 2).saturating_sub(right);
        let (text, style) = line.left;
        // Drawn aside: where the line goes on is noted on the screen itself.
        let (text, joint) = map::unmarked(&text);
        let end = put(&mut own, x, y, end.saturating_sub(x), text, style);
        joints.extend(joint.map(|joint| (i32::from(end) - 1, i32::from(y), joint)));
    }
    window.blit(buffer, &own, node.x, node.y);
    for (x, y, joint) in joints {
        if let Some(cell) = window.on_screen(node.x + x, node.y + y, 1, 1) {
            map::joint(cell.x, cell.y, joint);
        }
    }
    if let Some(outer) = window.on_screen(node.x, node.y, node.width, node.height) {
        let inner = window.on_screen(node.x + 1, node.y + 1, node.width - 2, node.height - 2);
        map::framed(outer, inner.unwrap_or_default());
    }
    under
}
