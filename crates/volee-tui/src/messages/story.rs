//! « Between agents »: a line for each step of the work, which opens into
//! bubbles.

use std::collections::HashSet;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Color;
use unicode_width::UnicodeWidthStr;
use volee_proto::between::{AgentMessage, Party};
use volee_proto::ui::Place;

use super::Click;
use super::bubbles::{self, Row, Shown, bubble, color, flat, follow, report};
use super::header::many;
use super::spans::{Span, cut, fill, high_ground, lines, soft, span, width, write, write_right};
use super::steps::{Filter, Node, Step, rest, steps, title};
use crate::act::draw::honest;
use crate::app::{App, Effect};
use crate::draw::put;
use crate::draw::windows::{keys, window};
use crate::portrait::Crop;
use crate::talk::Page;
use crate::theme::{self, badge, bold, fg, mix};

/// A line of a story longer than this is hard to follow.
const WIDEST: u16 = 150;
/// Up to this width, a screen has no room for whole words around the title.
const THIN: u16 = 60;
/// How many lines `ctrl-d` and `ctrl-u` move by.
const TURN: isize = 4;

/// How many lines a step takes: a bust and who took part, a head and what the
/// message says, or one line.
fn density(steps: usize, area: Rect) -> usize {
    let height = usize::from(area.height);
    if steps * 4 <= height + 1 && area.width > 90 {
        4
    } else if steps * 3 <= height + 1 {
        3
    } else if steps * 2 <= height {
        2
    } else {
        1
    }
}

impl App {
    /// How high an agent stands: a message to someone higher goes up.
    fn rank(&self, party: &Party, mission: Option<&str>) -> u8 {
        match party.session_id.as_deref().and_then(|id| self.agent(id)) {
            Some(agent) => match agent.place {
                Place::Lead => 3,
                Place::Mission => 2,
                Place::Worker => 1,
                Place::Own => 0,
            },
            // No longer listed: a coordinator has the name of its mission.
            None if Some(party.name.as_str()) == mission => 2,
            None => 0,
        }
    }

    fn goes_up(&self, message: &AgentMessage) -> bool {
        let writer = message.from.session_id.as_deref();
        let parent = writer
            .and_then(|id| self.agent(id))
            .and_then(|agent| agent.parent.as_ref());
        if parent.is_some() && parent == message.to.session_id.as_ref() {
            return true;
        }
        let mission = message.mission.as_deref();
        let from = self.rank(&message.from, mission);
        from > 0 && self.rank(&message.to, mission) > from
    }

    /// The steps on screen.
    fn steps(&self) -> Vec<Step> {
        let Some(page) = &self.talk.page else {
            return Vec::new();
        };
        let filter = self.talk.filter.as_ref();
        steps(&page.said.messages, filter, |m| self.goes_up(m))
    }

    /// What the arrows walk, from top to bottom.
    fn nodes(&self) -> Vec<Node> {
        let Some(page) = &self.talk.page else {
            return Vec::new();
        };
        let mut nodes = Vec::new();
        for step in self.steps() {
            let id = step.id.clone();
            let open = self.talk.open.contains(&id);
            nodes.push(Node::Step(id));
            if !open {
                continue;
            }
            for run in runs(&page.said.messages, &step) {
                let ids = run.iter().map(|at| page.said.messages[*at].id.clone());
                let folds = folds(&page.said.messages, run);
                if folds {
                    let first = page.said.messages[run[0]].id.clone();
                    let shown = self.talk.open.contains(&first_report(&first));
                    nodes.push(Node::Reports(first));
                    if !shown {
                        continue;
                    }
                }
                nodes.extend(ids.map(Node::Message));
            }
        }
        nodes
    }

    /// What is under the cursor: what was chosen, else the newest step.
    pub(crate) fn node(&self) -> Option<Node> {
        let nodes = self.nodes();
        let chosen = self.talk.at.as_ref();
        chosen
            .filter(|node| nodes.contains(node))
            .or_else(|| nodes.iter().rfind(|n| matches!(n, Node::Step(_))))
            .cloned()
    }

    /// The message under the cursor: the one that tells a step.
    pub(crate) fn node_message(&self) -> Option<&AgentMessage> {
        let messages = &self.talk.page.as_ref()?.said.messages;
        match self.node()? {
            Node::Step(id) => {
                let step = self.steps().into_iter().find(|step| step.id == id)?;
                messages.get(step.told)
            }
            Node::Message(id) | Node::Reports(id) => messages.iter().find(|m| m.id == id),
        }
    }

    /// Moves the cursor of the story.
    pub(crate) fn story_step(&mut self, by: isize) {
        let nodes = self.nodes();
        let Some(last) = nodes.len().checked_sub(1) else {
            return;
        };
        let at = self.node();
        let row = nodes.iter().position(|n| Some(n) == at.as_ref());
        let to = row.unwrap_or(last).saturating_add_signed(by).min(last);
        self.talk.at = Some(nodes[to].clone());
    }

    /// `↵`: unfolds a step, or folds it; opens the conversation of a message.
    pub(crate) fn open_node(&mut self) {
        let (id, node) = match self.node() {
            Some(node @ Node::Step(_)) => {
                let Node::Step(id) = &node else { return };
                (id.clone(), node)
            }
            Some(node @ Node::Reports(_)) => {
                let Node::Reports(id) = &node else { return };
                (first_report(id), node)
            }
            Some(Node::Message(id)) => {
                self.open_conversation(&id);
                return;
            }
            None => return,
        };
        if !self.talk.open.remove(&id) {
            self.talk.open.insert(id);
        }
        self.talk.at = Some(node);
    }

    /// A click: chooses, and opens what was chosen already.
    pub(crate) fn node_click(&mut self, node: Node) {
        let shut = matches!(&node, Node::Step(id) if !self.talk.open.contains(id));
        let again = self.node().as_ref() == Some(&node) || matches!(node, Node::Reports(_));
        self.talk.at = Some(node);
        if shut || again {
            self.open_node();
        }
    }

    /// The writer of what is under the cursor, when volee can write to it.
    pub(crate) fn story_writer(&self) -> Option<&Party> {
        let from = &self.node_message()?.from;
        let id = from.session_id.as_deref()?;
        self.agent(id)?;
        Some(from)
    }

    /// `i`: writes to that agent.
    pub(crate) fn write_from_the_story(&mut self) {
        match self.story_writer().and_then(|p| p.session_id.clone()) {
            Some(session) => self.write_to_agent(&session),
            None => self.say("Its writer is no longer listed: volee cannot write to it.".into()),
        }
    }

    /// What can be shown alone, how it is called and how many messages it has.
    pub(crate) fn filters(&self) -> Vec<(Option<Filter>, usize)> {
        let Some(page) = &self.talk.page else {
            return Vec::new();
        };
        let written: Vec<&AgentMessage> =
            page.said.messages.iter().filter(|m| !m.by_volee).collect();
        let mut all = vec![(None, written.len())];
        let mut seen = HashSet::new();
        let mut add = |filter: Filter, name: &str| {
            let count = written.iter().filter(|m| filter.takes(m)).count();
            if count > 0 && seen.insert((std::mem::discriminant(&filter), name.to_owned())) {
                all.push((Some(filter), count));
            }
        };
        add(Filter::Lost, "");
        for message in &written {
            if let Some(name) = &message.mission {
                add(Filter::Mission(name.clone()), name);
            }
        }
        for party in written.iter().flat_map(|m| [&m.from, &m.to]) {
            add(Filter::Agent(party.name.clone()), &party.name);
        }
        all
    }

    pub(crate) fn filter_story(&mut self, filter: Option<Filter>) {
        self.talk.filter = filter;
        self.talk.picking = None;
        self.talk.at = None;
        self.talk.skip = usize::MAX;
    }

    /// The color of a mission: the one its coordinator wears.
    fn color_of_mission(&self, name: &str) -> Color {
        let mut agents = self.snapshot.agents.iter();
        agents
            .find(|agent| agent.mission.as_deref() == Some(name))
            .map_or_else(|| theme::DIM.into(), |agent| self.ground_of(agent))
    }

    pub(crate) fn filter_shown(&self, filter: Option<&Filter>) -> (String, Color) {
        match filter {
            None => ("All".to_owned(), theme::LAVENDER.into()),
            Some(Filter::Lost) => ("✗ not delivered".to_owned(), theme::RED.into()),
            Some(Filter::Mission(name)) => {
                (flat(self.mission_called(name)), self.color_of_mission(name))
            }
            Some(Filter::Agent(name)) => {
                let mut agents = self.snapshot.agents.iter();
                let agent =
                    agents.find(|agent| Self::name(agent) == *name || agent.is_called(name));
                let color = agent.map_or_else(|| theme::DIM.into(), |agent| self.color_of(agent));
                (flat(name), color)
            }
        }
    }

    /// A key of the story; `None` when the rest of the interface takes it.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn story_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        if let Some(row) = self.talk.picking {
            let filters = self.filters();
            let last = filters.len().saturating_sub(1);
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    self.talk.picking = Some(row.saturating_sub(1));
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.talk.picking = Some((row + 1).min(last));
                }
                KeyCode::Char('g') => self.talk.picking = Some(0),
                KeyCode::Char('G') => self.talk.picking = Some(last),
                KeyCode::Enter => {
                    let chosen = filters.get(row).and_then(|(filter, _)| filter.clone());
                    self.filter_story(chosen);
                }
                KeyCode::Esc | KeyCode::Char('q' | '/') => self.talk.picking = None,
                _ => {}
            }
            return Some(None);
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Up | KeyCode::Char('k') if !control => self.story_step(-1),
            KeyCode::Down | KeyCode::Char('j') if !control => self.story_step(1),
            KeyCode::Char('d') if control => self.story_step(TURN),
            KeyCode::Char('u') if control => self.story_step(-TURN),
            _ if control => return None,
            KeyCode::Char('g') => self.story_step(isize::MIN),
            KeyCode::Char('G') => self.story_step(isize::MAX),
            KeyCode::Enter => self.open_node(),
            KeyCode::Char('i') => {
                self.write_from_the_story();
                self.hold_unless_it_writes();
            }
            KeyCode::Char('/') if self.talk.page.is_some() => {
                let at = |(filter, _): &(Option<Filter>, usize)| *filter == self.talk.filter;
                self.talk.picking = Some(self.filters().iter().position(at).unwrap_or(0));
            }
            KeyCode::Esc | KeyCode::Char('q') if self.talk.filter.is_some() => {
                self.filter_story(None);
            }
            KeyCode::Esc | KeyCode::Char('q') => self.close_drawer(),
            // The card of who wrote it.
            KeyCode::Char('o') => {
                let session = self.story_writer()?.session_id.clone()?;
                self.selected = Some(session);
                return None;
            }
            _ => return None,
        }
        Some(None)
    }
}

impl App {
    /// The keys of the story, each with its rank.
    pub(crate) fn story_keys(&self) -> Vec<(u8, String)> {
        let mut keys: Vec<(u8, String)> = Vec::new();
        let mut key = |rank: u8, words: &str| keys.push((rank, words.to_owned()));
        if self.talk.picking.is_some() {
            key(1, "↑↓ choose");
            key(0, "↵ show only this");
            key(2, "esc back");
            return keys;
        }
        let node = self.node();
        if node.is_some() {
            key(2, "↑↓ choose");
        }
        match node {
            Some(Node::Message(_)) => key(0, "↵ conversation"),
            Some(Node::Step(id)) if !self.talk.open.contains(&id) => key(0, "↵ unfold"),
            Some(_) => key(0, "↵ fold"),
            None => {}
        }
        if self.can_undo() {
            key(1, "u undo");
        }
        if let Some(party) = self.story_writer() {
            key(3, &format!("i write to {}", flat(&party.name)));
        }
        if self.talk.page.is_some() {
            key(4, "/ filter");
        }
        if self.talk.filter.is_some() {
            key(2, "esc show all");
        }
        key(5, "tab for you");
        keys
    }
}

/// How the fold of some reports is known, among the open steps.
fn first_report(id: &str) -> String {
    format!("reports {id}")
}

/// The messages of a step, the reports of volee that follow one another
/// together.
fn runs<'a>(messages: &[AgentMessage], step: &'a Step) -> Vec<&'a [usize]> {
    let both = |a: &usize, b: &usize| messages[*a].by_volee && messages[*b].by_volee;
    step.places.chunk_by(both).collect()
}

/// Whether a run is reports enough to be folded.
fn folds(messages: &[AgentMessage], run: &[usize]) -> bool {
    run.len() > 1 && messages[run[0]].by_volee
}

/// Draws the tab in `area`.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect) {
    crate::select::map::bare(area);
    if area.height < 4 {
        return;
    }
    let Some(page) = app
        .talk
        .page
        .clone()
        .filter(|page| !page.said.messages.is_empty())
    else {
        nobody_wrote(app, buffer, area);
        return;
    };
    chips(app, buffer, Rect { height: 1, ..area });
    let mut body = Rect::new(area.x, area.y + 2, area.width, area.height - 2);
    if let Some(why) = &app.talk.why {
        body.height -= 1;
        let words = format!("not up to date: {why}");
        let room = area.width - 2;
        let line = cut(&words, usize::from(room));
        put(
            buffer,
            area.x + 1,
            body.bottom(),
            room,
            &line,
            fg(theme::YELLOW),
        );
    }
    let wide = body.width.saturating_sub(2).min(WIDEST);
    let body = Rect::new(body.x + (body.width - wide) / 2, body.y, wide, body.height);
    let (rows, chosen) = story(app, &page, body, area.width);
    let height = usize::from(body.height);
    let skip = follow(app.talk.skip, rows.len(), height, chosen);
    app.talk.skip = skip;
    bubbles::draw(app, buffer, body, &rows, skip);
    if app.talk.picking.is_some() {
        picker(app, buffer, area);
    }
}

fn nobody_wrote(app: &App, buffer: &mut Buffer, area: Rect) {
    let said = match (&app.talk.why, &app.talk.page) {
        (Some(why), _) => why.clone(),
        (None, None) => "Reading the messages…".to_owned(),
        (None, Some(page)) if page.said.days > 0 => format!(
            "No agent wrote to another in the last {} days.",
            page.said.days
        ),
        (None, Some(_)) => "No agent wrote to another yet.".to_owned(),
    };
    let room = area.width.saturating_sub(4);
    let y = area.y + area.height / 3;
    for (line, y) in lines(&said, room.into()).iter().zip(y..area.bottom()) {
        let columns = u16::try_from(line.width()).unwrap_or(room);
        let x = area.x + area.width.saturating_sub(columns) / 2;
        put(buffer, x, y, room, line, soft());
    }
}

/// The filters, as far as they fit.
fn chips(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let filters = app.filters();
    let now = app.talk.filter.clone();
    let key = [
        span("/ ", bold(theme::LAVENDER)),
        span("filter", fg(theme::DIM)),
    ];
    let end = write_right(buffer, area.right() - 1, area.y, &key);
    let button = Rect::new(end, area.y, area.right() - end, 1);
    app.inbox.hits.push((button, Click::Pick));
    let agent = |filter: &Option<Filter>| matches!(filter, Some(Filter::Agent(_)));
    // The one in use is always there.
    let shown = filters
        .iter()
        .filter(|(filter, _)| !agent(filter) || *filter == now);
    let mut shown: Vec<_> = shown.collect();
    shown.sort_by_key(|(filter, _)| (filter.is_some(), *filter != now));
    let mut x = area.x + 1;
    for (filter, count) in shown {
        let (words, color) = app.filter_shown(filter.as_ref());
        let words = format!(" {} {count} ", cut(&words, 30));
        let columns = u16::try_from(width(&[span(words.clone(), soft())])).unwrap_or(u16::MAX);
        if x.saturating_add(columns) >= end {
            break;
        }
        let style = if *filter == now {
            badge(color)
        } else {
            fg(color).bg(mix(theme::BASE, theme::TEXT, 0.1))
        };
        write(buffer, x, area.y, end, &[span(words, style)]);
        let chip = Rect::new(x, area.y, columns, 1);
        app.inbox.hits.push((chip, Click::Only(filter.clone())));
        x += columns + 1;
    }
}

/// The list of the filters.
fn picker(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let filters = app.filters();
    let row = app.talk.picking.unwrap_or(0);
    let rows = u16::try_from(filters.len() + 2).unwrap_or(u16::MAX);
    // Behind the window, nothing takes a click.
    app.inbox.hits.push((area, Click::Nothing));
    let inside = window(buffer, area, 54, rows, "SHOW ONLY");
    let room = inside.height.saturating_sub(2);
    let skip = (row + 1).saturating_sub(room.into());
    let (left, end) = (inside.x + 1, inside.right() - 1);
    for (y, (at, (filter, count))) in
        (inside.y..inside.y + room).zip(filters.iter().enumerate().skip(skip))
    {
        let (words, color) = app.filter_shown(filter.as_ref());
        let line = Rect::new(inside.x, y, inside.width, 1);
        if at == row {
            fill(buffer, line, high_ground());
        }
        let kind = match filter {
            None | Some(Filter::Lost) => "",
            Some(Filter::Mission(_)) => "mission ",
            Some(Filter::Agent(_)) => "● ",
        };
        let count = [span(count.to_string(), fg(theme::DIM))];
        let to = write_right(buffer, end, y, &count).saturating_sub(1);
        let kind_style = match filter {
            Some(Filter::Agent(_)) => fg(color),
            _ => fg(theme::DIM),
        };
        let name = cut(
            &words,
            usize::from(to.saturating_sub(left)).saturating_sub(kind.len()),
        );
        write(
            buffer,
            left,
            y,
            to,
            &[span(kind, kind_style), span(name, bold(color))],
        );
        app.inbox.hits.push((line, Click::Only(filter.clone())));
    }
    keys(
        buffer,
        left,
        inside.bottom() - 1,
        inside.width - 2,
        "j k choose   ↵ show   esc close",
    );
}

/// All the lines, and which ones are those of the cursor.
fn story(app: &App, page: &Page, area: Rect, screen: u16) -> (Vec<Row>, (usize, usize)) {
    let steps = app.steps();
    let chosen = app.node();
    let tall = density(
        steps.len(),
        Rect {
            width: screen,
            ..area
        },
    );
    let mut rows: Vec<Row> = Vec::new();
    let mut place = (0, 0);
    if page.said.more {
        let words = format!("The last {} messages only.", page.said.messages.len());
        rows.push(Row::default().say(1, area.width, vec![span(words, fg(theme::DIM))]));
        rows.push(Row::default());
    }
    let today = page.today(app.now);
    let mut day = today.clone();
    let several =
        app.talk.filter.is_none() && steps.iter().any(|step| step.mission != steps[0].mission);
    let look = Look {
        width: area.width,
        thin: screen <= THIN,
        wide: screen > 90,
        tall,
        several,
    };
    let mut above: Option<&Step> = None;
    for (at, step) in steps.iter().enumerate() {
        let its = page.day(step.places[step.places.len() - 1]);
        if its != day {
            let words = if its == today { "today" } else { &its };
            let rule = "─".repeat(usize::from(area.width).saturating_sub(words.len() + 4));
            let spans = vec![
                span(format!(" {words} "), bold(theme::DIM)),
                span(rule, fg(theme::FAINT)),
            ];
            rows.push(Row::default().say(1, area.width, spans));
            if tall > 2 {
                rows.push(Row::default());
            }
            day = its;
        }
        let on = chosen == Some(Node::Step(step.id.clone()));
        let from = rows.len();
        let names_mission = above.is_none_or(|above| above.mission != step.mission);
        let last = at + 1 == steps.len();
        rows.extend(look.step(app, page, step, on, last, names_mission));
        if on {
            place = (from, rows.len());
        }
        if tall > 2 {
            rows.push(Row::default());
        }
        if app.talk.open.contains(&step.id) {
            if tall < 3 {
                rows.push(Row::default());
            }
            let most = usize::from(area.height).saturating_sub(6).max(2);
            unfolded(
                app,
                page,
                step,
                chosen.as_ref(),
                &look,
                most,
                &mut rows,
                &mut place,
            );
        }
        above = Some(step);
    }
    (rows, place)
}

/// The messages of a step, under its line.
#[allow(clippy::too_many_arguments)]
fn unfolded(
    app: &App,
    page: &Page,
    step: &Step,
    chosen: Option<&Node>,
    look: &Look,
    most: usize,
    rows: &mut Vec<Row>,
    place: &mut (usize, usize),
) {
    let messages = &page.said.messages;
    let from = if look.thin { 0 } else { look.text() };
    let mut put_in = |new: Vec<Row>, on: bool| {
        if on {
            *place = (rows.len(), rows.len() + new.len());
        }
        rows.extend(new);
    };
    for run in runs(messages, step) {
        let volee = messages[run[0]].by_volee;
        if folds(messages, run) {
            let node = Node::Reports(messages[run[0]].id.clone());
            let on = chosen == Some(&node);
            let open = app.talk.open.contains(&first_report(&messages[run[0]].id));
            let mark = if open { "▾" } else { "▸" };
            let words = format!("┄ {} reports of volee {mark}", run.len());
            let style = if on {
                bold(theme::LAVENDER)
            } else {
                fg(theme::DIM)
            };
            let row = Row {
                node: Some(node),
                ..Row::default()
            };
            let left = from + bubbles::BESIDE_A_FACE;
            put_in(
                vec![row.say(left, look.width, vec![span(words, style)])],
                on,
            );
            if !open {
                put_in(vec![Row::default()], false);
                continue;
            }
        }
        for at in run {
            let message = &messages[*at];
            let on = chosen == Some(&Node::Message(message.id.clone()));
            let shown = Shown {
                from,
                to: look.width,
                on,
                most: if on { most } else { 1 },
            };
            let new = if volee {
                report(message, shown)
            } else {
                bubble(app, message, &page.time(*at), shown)
            };
            put_in(new, on);
            if !volee {
                put_in(vec![Row::default()], false);
            }
        }
        if volee {
            put_in(vec![Row::default()], false);
        }
    }
}

/// How the lines of the steps are laid out.
struct Look {
    width: u16,
    /// A phone.
    thin: bool,
    /// Room for whole words around the title.
    wide: bool,
    /// How many lines a step takes.
    tall: usize,
    /// More than one mission is on screen.
    several: bool,
}

impl Look {
    /// Where the portraits are.
    fn face(&self) -> u16 {
        if self.thin { 7 } else { 8 }
    }

    /// Where the words are.
    fn text(&self) -> u16 {
        let after = match (self.tall, self.thin) {
            (4, _) => 10,
            (2 | 3, true) => 6,
            (2 | 3, false) => 7,
            _ => 3,
        };
        self.face() + after
    }

    /// The lines of a step.
    #[allow(clippy::too_many_lines)] // Its three lines, from left to right.
    fn step(
        &self,
        app: &App,
        page: &Page,
        step: &Step,
        on: bool,
        last: bool,
        names_mission: bool,
    ) -> Vec<Row> {
        let message = &page.said.messages[step.told];
        let end = self.width.saturating_sub(1);
        let text = self.text();
        // A step nobody wrote in is only what volee reported.
        let volee = message.by_volee;
        let (name, its) = if volee {
            ("volee".to_owned(), theme::DIM.into())
        } else {
            (flat(&message.from.name), color(app, &message.from))
        };
        let mission = step.mission.as_deref().map(|mission| {
            let shown = flat(app.mission_called(mission));
            (shown, app.color_of_mission(mission))
        });
        let row = || Row {
            node: Some(Node::Step(step.id.clone())),
            on,
            ground: on.then(|| (0, self.width, high_ground())),
            ..Row::default()
        };
        let heading = if last || on {
            bold(theme::TEXT)
        } else {
            fg(theme::TEXT)
        };
        let time = page.time(step.places[step.places.len() - 1]);
        let time = span(
            time,
            if last {
                bold(theme::TEXT)
            } else {
                fg(theme::DIM)
            },
        );
        let count = self.count(app, step);
        let count_at = end.saturating_sub(u16::try_from(width(&count)).unwrap_or(0));
        let mut first = row()
            .say(if self.thin { 1 } else { 2 }, self.face(), vec![time])
            .say(count_at, end, count);
        if self.tall == 1 {
            let dot = if self.several {
                mission.as_ref().map_or(its, |(_, color)| *color)
            } else {
                its
            };
            first = first.say(self.face(), text, vec![span("●", fg(dot))]);
        }
        let mut head = Vec::new();
        if self.tall == 1 && self.wide {
            let (who, color) = match (&mission, self.several) {
                (Some((mission, color)), true) => (mission.as_str(), *color),
                _ => (name.as_str(), its),
            };
            let who = cut(who, 20);
            let pad = " ".repeat(21usize.saturating_sub(width(&[span(who.clone(), soft())])));
            head.push(span(who + &pad, fg(color)));
        }
        let words = honest(title(message)).replace('\n', " ");
        let room = usize::from(count_at.saturating_sub(text + 1)).saturating_sub(width(&head));
        let mut wrapped = if self.thin && self.tall > 1 {
            lines(&words, room)
        } else {
            vec![cut(&words, room)]
        };
        let under = (wrapped.len() > 1).then(|| wrapped.split_off(1).join(" "));
        head.push(span(wrapped.pop().unwrap_or_default(), heading));
        let mut rows = vec![first.say(text, count_at, head)];
        let who = span(name, fg(its));
        if self.tall > 1 {
            let mut second = row();
            if self.thin {
                let line = match under {
                    Some(more) => span(cut(&more, usize::from(end - text)), heading),
                    None => who,
                };
                second = second.say(text, end, vec![line]);
            } else {
                let mut to = end;
                if let Some((mission, _)) = &mission
                    && self.several
                    && names_mission
                    && self.tall < 4
                    && self.width > 108
                {
                    let words = vec![span(cut(mission, 30), fg(theme::DIM))];
                    to = end.saturating_sub(u16::try_from(width(&words)).unwrap_or(0));
                    second = second.say(to, end, words);
                }
                let used = text + u16::try_from(width(std::slice::from_ref(&who))).unwrap_or(0);
                let mut spans = vec![who];
                let room = usize::from(to.saturating_sub(used + 3));
                if room > 14 {
                    let start: String = rest(message).chars().take(room + 1).collect();
                    let more = cut(&honest(&start), room);
                    spans.push(span(format!("  {more}"), soft()));
                }
                second = second.say(text, to, spans);
            }
            rows.push(second);
        }
        if self.tall == 4 {
            let mut spans = took_part(app, page, step, message);
            if let Some((mission, _)) = &mission
                && self.several
                && names_mission
            {
                spans.push(span(format!("   mission {mission}"), fg(theme::DIM)));
            }
            rows.push(row().say(text, end, spans));
        }
        if self.tall > 1
            && !volee
            && let Some(session) = &message.from.session_id
        {
            let crop = if self.tall == 4 {
                Crop::Bust
            } else {
                Crop::Head
            };
            for (row, part) in rows.iter_mut().zip(0..crop.size().1) {
                row.face = Some((self.face(), session.clone(), crop, part));
            }
        }
        rows
    }

    /// How many messages, how many of them were lost, and the fold.
    fn count(&self, app: &App, step: &Step) -> Vec<Span> {
        let mut spans = Vec::new();
        if step.lost > 0 {
            let words = if self.thin {
                format!("✗{} ", step.lost)
            } else {
                format!("✗ {} not delivered  ", step.lost)
            };
            spans.push(span(words, bold(theme::RED)));
        }
        let (n, what) = if step.written == 0 {
            (step.places.len(), ("report", "reports"))
        } else {
            (step.written, ("message", "messages"))
        };
        let words = if self.thin {
            n.to_string()
        } else {
            many(n, what.0, what.1)
        };
        let open = app.talk.open.contains(&step.id);
        let fold = if open { " ▾" } else { " ▸" };
        spans.push(span(words + fold, fg(theme::DIM)));
        spans
    }
}

/// Who else wrote or read in this step.
fn took_part(app: &App, page: &Page, step: &Step, told: &AgentMessage) -> Vec<Span> {
    let mut seen = HashSet::from([told.from.name.as_str()]);
    let mut others = Vec::new();
    for place in &step.places {
        let message = &page.said.messages[*place];
        for party in [&message.from, &message.to] {
            if seen.insert(party.name.as_str()) {
                others.push(party);
            }
        }
    }
    let mut spans = Vec::new();
    for (at, party) in others.iter().enumerate() {
        let joint = match at {
            0 => "with ",
            _ if at + 1 == others.len() => " and ",
            _ => ", ",
        };
        spans.push(span(joint, fg(theme::DIM)));
        let its = mix(color(app, party), theme::BASE, 0.3);
        spans.push(span(flat(&party.name), fg(its)));
    }
    spans
}
