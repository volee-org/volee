//! The filter of the tree and of the list (ADR 0071): everything, who waits, who
//! works, what is to read, the opinions asked for, a repository, a mission, or a
//! word. There is one at a time, the same for both, and it is chosen with `/` or
//! by a click on the frame.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;
use volee_proto::questions::FeedbackCard;
use volee_proto::ui::UiAgent;

use crate::app::{App, Status};
use crate::draw::{put, windows};
use crate::drawer::{Press, Shape};
use crate::theme::{self, badge, bold, fg};

/// What the filter shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    /// Who waits for the person.
    Waits,
    Working,
    ToRead,
    /// Who asked for an opinion and goes on.
    Opinion,
    Repository(String),
    Mission(String),
    /// Those a word is in the name, the repository, the branch or the mission of.
    Word(String),
}

impl Filter {
    /// Those that take no name, in the order they are shown.
    const FIXED: [Self; 5] = [
        Self::All,
        Self::Waits,
        Self::Working,
        Self::ToRead,
        Self::Opinion,
    ];

    /// Whether it hides nobody.
    pub(crate) fn is_empty(&self) -> bool {
        match self {
            Self::All => true,
            Self::Word(word) => word.is_empty(),
            _ => false,
        }
    }

    /// Shows everybody again.
    pub(crate) fn clear(&mut self) {
        *self = Self::All;
    }

    /// Whether it shows a closed mission called `name`.
    pub(crate) fn names(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Mission(wanted) => name == wanted,
            Self::Word(word) => name.to_lowercase().contains(&word.to_lowercase()),
            _ => false,
        }
    }

    /// What it is called on the frame and in the list.
    pub(crate) fn words(&self) -> String {
        match self {
            Self::All => "all".to_owned(),
            Self::Waits => "waits for you".to_owned(),
            Self::Working => "at work".to_owned(),
            Self::ToRead => "to read".to_owned(),
            Self::Opinion => "opinion".to_owned(),
            Self::Repository(name) => format!("repo {name}"),
            Self::Mission(name) => format!("mission {name}"),
            Self::Word(word) => format!("« {word} »"),
        }
    }

    fn color(&self) -> ratatui::style::Color {
        match self {
            Self::Waits => theme::RED.into(),
            Self::Working => theme::BLUE.into(),
            Self::ToRead => theme::GREEN.into(),
            Self::Opinion => theme::YELLOW.into(),
            _ => theme::DIM.into(),
        }
    }
}

/// A word, as it is typed.
impl From<&str> for Filter {
    fn from(word: &str) -> Self {
        if word.is_empty() {
            Self::All
        } else {
            Self::Word(word.to_owned())
        }
    }
}

/// The list `/` opens: what is typed, the line under the cursor, and the filter
/// to give back when the person changes their mind.
#[derive(Clone, Debug, Default)]
pub(crate) struct Picker {
    pub(crate) word: String,
    at: usize,
    was: Filter,
    /// Only the repositories, or only the missions.
    only: Option<Named>,
}

/// What a choice of the frame lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Named {
    Repositories,
    Missions,
}

/// The widest the list is.
const WIDTH: u16 = 56;

impl App {
    /// Whether the filter itself shows `agent`, not one under it.
    pub(crate) fn matches(&self, agent: &UiAgent) -> bool {
        self.passes_by(agent, &self.filter)
    }

    fn passes_by(&self, agent: &UiAgent, filter: &Filter) -> bool {
        match filter {
            Filter::All => true,
            Filter::Waits => self.own_status(agent).waits_for_you(),
            Filter::Working => self.own_status(agent) == Status::Working,
            Filter::ToRead => self.own_status(agent).is_to_read(),
            Filter::Opinion => self.opinion_of(agent).is_some(),
            Filter::Repository(name) => agent.repo.as_ref() == Some(name),
            Filter::Mission(name) => self.mission_kept(agent).as_ref() == Some(name),
            Filter::Word(word) => {
                let wanted = word.to_lowercase();
                [
                    Some(Self::name(agent)),
                    agent.repo.clone(),
                    agent.branch.clone(),
                    agent.former_lead.clone(),
                    agent.mission.as_ref().map(|_| self.title(agent)),
                    Some(self.mission_named(agent).to_owned()),
                ]
                .into_iter()
                .flatten()
                .any(|text| text.to_lowercase().contains(&wanted))
            }
        }
    }

    /// The opinion an agent would like, which it does not wait for.
    pub(crate) fn opinion_of(&self, agent: &UiAgent) -> Option<&FeedbackCard> {
        let session = Some(agent.session_id.as_str());
        let mut opinions = self.opinions.iter();
        opinions.find(|card| card.session_id.as_deref() == session)
    }

    /// Whether the agent or one under it would like an opinion: a row stands
    /// for those it holds, as it does for one that waits.
    pub(crate) fn seeks_opinion(&self, agent: &UiAgent) -> bool {
        let asks = |a: &UiAgent| self.opinion_of(a).is_some();
        !self.opinions.is_empty()
            && (asks(agent) || self.under(&agent.session_id).into_iter().any(asks))
    }

    /// The mission an agent is of, or is, by the name it was opened with: a filter
    /// goes on when the mission is given another one.
    fn mission_kept(&self, agent: &UiAgent) -> Option<String> {
        let card = self.mission_of(agent).map(|card| card.name.clone());
        card.or_else(|| agent.mission.clone())
    }

    /// What a filter is called on screen: a mission by the name it has now.
    pub(crate) fn filter_words(&self, filter: &Filter) -> String {
        match filter {
            Filter::Mission(name) => format!("mission {}", self.mission_called(name)),
            other => other.words(),
        }
    }

    /// Whether the agent has its place in the tree: it is shown, or one under it
    /// is. A filter keeps the parents of what it shows.
    pub(crate) fn stands(&self, agent: &UiAgent) -> bool {
        self.listed(agent)
            && (self.matches(agent)
                || self
                    .under(&agent.session_id)
                    .into_iter()
                    .any(|below| self.shown(below)))
    }

    /// Whether the filter itself shows the agent of `session`.
    pub(crate) fn shows(&self, session: &str) -> bool {
        self.agent(session)
            .is_some_and(|agent| self.listed(agent) && self.matches(agent))
    }

    /// How many agents a filter shows.
    pub(crate) fn count_of(&self, filter: &Filter) -> usize {
        let agents = self.snapshot.agents.iter();
        agents
            .filter(|agent| self.listed(agent) && self.passes_by(agent, filter))
            .count()
    }

    /// Shows what `filter` does, and keeps a selection it shows.
    pub(crate) fn sift(&mut self, filter: Filter) {
        self.filter = filter;
        self.filtering = false;
        self.follow_filter();
    }

    /// A click on a choice of the frame: chosen again, it is taken away.
    pub(crate) fn toggle_sift(&mut self, filter: Filter) {
        let filter = if self.filter == filter {
            Filter::All
        } else {
            filter
        };
        self.sift(filter);
    }

    /// `/`: opens the list, on what is typed next.
    pub(crate) fn open_sift(&mut self, only: Option<Named>) {
        self.picker = Picker {
            word: match &self.filter {
                Filter::Word(word) if only.is_none() => word.clone(),
                _ => String::new(),
            },
            at: 0,
            was: self.filter.clone(),
            only,
        };
        // On the one that is there: `↵` at once changes nothing.
        let lines = self.choices();
        let at = lines.iter().position(|(line, _)| *line == self.filter);
        self.picker.at = at.unwrap_or(0);
        self.filtering = true;
    }

    /// The lines of the list, with how many agents each shows. The word comes
    /// first: typed then kept with `↵`, it is a filter by itself.
    fn choices(&self) -> Vec<(Filter, usize)> {
        let word = self.picker.word.trim();
        let typed = word.to_lowercase();
        let mut repositories: Vec<String> = Vec::new();
        let mut missions: Vec<String> = Vec::new();
        for agent in self.snapshot.agents.iter().filter(|a| self.listed(a)) {
            repositories.extend(agent.repo.clone());
            missions.extend(self.mission_kept(agent));
        }
        for names in [&mut repositories, &mut missions] {
            names.sort_unstable();
            names.dedup();
        }
        let only = self.picker.only;
        let mut lines: Vec<Filter> = Vec::new();
        if only.is_none() {
            lines.extend(Filter::FIXED);
        }
        if only != Some(Named::Missions) {
            lines.extend(repositories.into_iter().map(Filter::Repository));
        }
        if only != Some(Named::Repositories) {
            lines.extend(missions.into_iter().map(Filter::Mission));
        }
        lines.retain(|line| self.filter_words(line).to_lowercase().contains(&typed));
        if !word.is_empty() && only.is_none() {
            lines.insert(0, Filter::from(word));
        }
        let counted = lines.into_iter().map(|line| {
            let count = self.count_of(&line);
            (line, count)
        });
        counted.collect()
    }

    /// Shows behind the list what the line under the cursor would.
    fn preview(&mut self) {
        let lines = self.choices();
        self.picker.at = self.picker.at.min(lines.len().saturating_sub(1));
        // On nothing, what was there stays: it is not an answer.
        if let Some((filter, _)) = lines.into_iter().nth(self.picker.at) {
            self.filter = filter;
            self.follow_filter();
        }
    }

    /// Goes to the first line that shows somebody: a word no name has never empties
    /// the screen while a choice below it has it.
    fn first(&mut self) {
        let lines = self.choices();
        let at = lines.iter().position(|(_, count)| *count > 0);
        self.picker.at = at.unwrap_or(0);
        self.preview();
    }

    /// Text for the list, typed or pasted.
    pub(crate) fn sift_text(&mut self, text: &str) {
        self.picker.word.push_str(text);
        self.first();
    }

    /// A key while the list is open.
    pub(crate) fn sift_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Enter => {
                self.preview();
                self.filtering = false;
            }
            KeyCode::Esc => {
                let was = std::mem::take(&mut self.picker.was);
                self.sift(was);
            }
            KeyCode::Up => {
                self.picker.at = self.picker.at.saturating_sub(1);
                self.preview();
            }
            KeyCode::Down => {
                self.picker.at += 1;
                self.preview();
            }
            KeyCode::Backspace => {
                self.picker.word.pop();
                self.first();
            }
            KeyCode::Char(c) => self.sift_text(c.encode_utf8(&mut [0; 4])),
            _ => {}
        }
    }

    /// A click on a line of the list.
    pub(crate) fn sift_click(&mut self, line: usize) {
        self.picker.at = line;
        self.sift_key(KeyCode::Enter);
    }
}

fn columns(text: &str) -> u16 {
    u16::try_from(text.width()).unwrap_or(u16::MAX)
}

/// Draws the list in the middle of `area`.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let lines = app.choices();
    let most = area.height.saturating_sub(10).clamp(1, 18);
    let rows = u16::try_from(lines.len())
        .unwrap_or(u16::MAX)
        .clamp(1, most);
    let room = windows::window(buffer, area, WIDTH, rows + 4, "filter");
    let width = room.width.saturating_sub(4);
    let x = put(buffer, room.x + 2, room.y, 2, "/ ", bold(theme::LAVENDER));
    let word = format!("{}▏", app.picker.word);
    let end = put(buffer, x, room.y, width - 2, &word, fg(theme::TEXT));
    if app.picker.word.is_empty() {
        let left = room.right().saturating_sub(end + 2);
        put(
            buffer,
            end + 1,
            room.y,
            left,
            "a word, or ↑↓",
            fg(theme::DIM),
        );
    }
    let shown = usize::from(room.height.saturating_sub(4));
    let skip = (app.picker.at + 1).saturating_sub(shown);
    let mut hits = Vec::new();
    for (row, (at, (filter, count))) in lines.iter().enumerate().skip(skip).take(shown).enumerate()
    {
        let y = room.y + 2 + u16::try_from(row).unwrap_or(0);
        let on = at == app.picker.at;
        let words = match filter {
            Filter::All => "everything".to_owned(),
            Filter::Word(word) => format!("names with « {word} »"),
            other => app.filter_words(other),
        };
        let count = count.to_string();
        let long = columns(&count);
        if on {
            put(buffer, room.x + 2, y, 1, "▌", bold(theme::LAVENDER));
        }
        let style = if on {
            bold(theme::TEXT)
        } else {
            fg(theme::DIM)
        };
        let left = width.saturating_sub(long + 3);
        put(buffer, room.x + 4, y, left, &words, style);
        let end = room.right().saturating_sub(long + 2);
        put(buffer, end, y, long, &count, fg(filter.color()));
        hits.push((Rect::new(room.x, y, room.width, 1), Press::Line(at)));
    }
    if lines.is_empty() {
        let none = "Nothing has this name.";
        put(buffer, room.x + 4, room.y + 2, width, none, fg(theme::DIM));
    }
    windows::foot(buffer, room, "↵ keep   ↑↓ choose   esc as it was");
    app.presses.extend(hits);
}

/// A choice on the frame: its words, whether it is on, its color, its click.
type Chip = (String, bool, ratatui::style::Color, Press);

/// Tree or list, then the choices, on the top border of the view at `area`: its
/// title goes for them, what it says of the agents out of sight stays.
pub(crate) fn border(app: &mut App, buffer: &mut Buffer, area: Rect) {
    if area.width < 24 || area.height < 2 {
        return;
    }
    let last = area.right() - 1;
    let out = (area.x + 1..last).find(|x| buffer[(*x, area.y)].symbol() == "▴");
    let end = out.map_or(last - 1, |x| x - 1);
    let bare = if app.zone == crate::app::Zone::View {
        ("━", fg(theme::LAVENDER))
    } else {
        ("─", fg(theme::FAINT))
    };
    for x in area.x + 1..end {
        buffer[(x, area.y)].reset();
        buffer[(x, area.y)].set_symbol(bare.0).set_style(bare.1);
    }
    let mut chips: Vec<Chip> = [Shape::Tree, Shape::List]
        .into_iter()
        .map(|shape| {
            let words = shape.name().to_owned();
            (
                words,
                app.shape == shape,
                theme::DIM.into(),
                Press::Shape(shape),
            )
        })
        .collect();
    chips.push(key_chip('v'));
    let shapes = chips.len();
    for filter in Filter::FIXED {
        let count = app.count_of(&filter);
        let on = app.filter == filter;
        if filter == Filter::Opinion && count == 0 && !on {
            continue;
        }
        let words = format!("{} {count}", filter.words());
        chips.push((words, on, filter.color(), Press::Sift(filter)));
    }
    let dim = ratatui::style::Color::from(theme::DIM);
    let named = match &app.filter {
        Filter::Repository(_) => Some(Named::Repositories),
        Filter::Mission(_) => Some(Named::Missions),
        _ => None,
    };
    let word = matches!(&app.filter, Filter::Word(_));
    for (kind, words) in [
        (Named::Repositories, "repo…"),
        (Named::Missions, "mission…"),
    ] {
        let on = named == Some(kind);
        let words = if on {
            app.filter_words(&app.filter)
        } else {
            words.to_owned()
        };
        chips.push((words, on, dim, Press::Names(kind)));
    }
    if word {
        chips.push((
            app.filter_words(&app.filter),
            true,
            dim,
            Press::Key(KeyCode::Char('/')),
        ));
    }
    chips.push(key_chip('/'));
    // What is on and how to change it stay; the rest leaves whole, from the end.
    let long = |chips: &[Chip]| -> u16 { chips.iter().map(|c| columns(&c.0) + 2).sum::<u16>() + 1 };
    while long(&chips) > end.saturating_sub(area.x + 1) {
        let slash = chips.len() - 1;
        let Some(at) = (shapes..slash).rev().find(|at| !chips[*at].1) else {
            break;
        };
        chips.remove(at);
    }
    let mut x = area.x + 1;
    for (at, (words, on, color, press)) in chips.into_iter().enumerate() {
        // The filters are apart from the shape.
        x += u16::from(at == shapes);
        let room = end.saturating_sub(x);
        if room < 3 {
            return;
        }
        let style = if on {
            badge(theme::LAVENDER)
        } else if matches!(press, Press::Key(_)) && words.len() == 1 {
            bold(theme::LAVENDER)
        } else {
            fg(color)
        };
        let to = put(buffer, x, area.y, room, &format!(" {words} "), style);
        app.presses.push((Rect::new(x, area.y, to - x, 1), press));
        x = to;
    }
}

fn key_chip(key: char) -> Chip {
    let press = Press::Key(KeyCode::Char(key));
    (key.to_string(), false, theme::LAVENDER.into(), press)
}

#[cfg(test)]
mod tests;
