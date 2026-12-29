//! The window that links a session: where does it go? It records a fact of
//! volee (`roles.json`); the session is not typed into and not moved. The
//! choices are the ones of the `a` of rex-cockpit, numbered, plus "make it a
//! lead" and "on its own" (which unlinks).

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;
use volee_proto::roles::{Role, circles};
use volee_proto::ui::{Place, Snapshot, UiAgent};

use crate::act::lists;
use crate::draw::{put, windows};
use crate::theme::{self, bold, fg};

/// One line of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// `worker of lead-developer`.
    pub label: String,
    /// What it means, in a few words.
    pub detail: String,
    /// What it records. For a new mission the name is filled in by the person.
    pub role: Role,
    /// Whether the person types the name of a new mission first.
    pub asks_name: bool,
}

/// The window and what is typed in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkForm {
    /// The session linked.
    pub session: String,
    /// Its name.
    pub name: String,
    /// `Claude Code · a terminal · on its own`.
    pub header: String,
    /// The choices, in order.
    pub choices: Vec<Choice>,
    /// The one the arrows are on.
    pub at: usize,
    /// The name of a new mission while it is typed.
    pub naming: Option<String>,
    /// Why what was asked cannot be done.
    pub refusal: Option<String>,
    /// What the session was told of its role, and whether that arrived.
    pub notice: Option<volee_proto::notice::NoticeView>,
}

/// What a key did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkKey {
    /// Still choosing or typing.
    Open,
    /// Closed without recording.
    Cancel,
    /// Record this.
    Link(Role),
    /// Tell the session the role that waits, now.
    Tell,
}

/// A name the daemon and the files accept: letters, digits, `.`, `_`, `-`.
#[must_use]
pub fn clean(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    cleaned.trim_matches('-').to_owned()
}

impl LinkForm {
    /// The window for `agent`, with the places the snapshot offers.
    #[must_use]
    pub fn new(agent: &UiAgent, snapshot: &Snapshot, where_it_runs: &str) -> Self {
        let name = crate::app::App::name(agent);
        let mut choices = Vec::new();
        let leads: Vec<&UiAgent> = snapshot
            .agents
            .iter()
            .filter(|a| {
                a.place == Place::Lead
                    && !circles(&agent.session_id, &a.session_id, &snapshot.agents)
            })
            .collect();
        for lead in &leads {
            let lead_name = crate::app::App::name(lead);
            choices.push(Choice {
                label: format!("worker of lead {lead_name}"),
                detail: "one task, straight under the lead".to_owned(),
                role: Role::Worker {
                    mission: None,
                    lead: Some(lead.session_id.clone()),
                },
                asks_name: false,
            });
        }
        for mission in snapshot.missions.iter().filter(|m| m.closed_on.is_none()) {
            let coordinator = snapshot
                .agents
                .iter()
                .filter(|a| !crate::missions::facts::is_node(a))
                .find(|a| a.place == Place::Mission && a.mission.as_ref() == Some(&mission.name));
            // Not under a mission it leads.
            if coordinator
                .is_some_and(|c| circles(&agent.session_id, &c.session_id, &snapshot.agents))
            {
                continue;
            }
            let coordinator = coordinator.map(crate::app::App::name);
            choices.push(Choice {
                label: format!("worker of mission {}", mission.called()),
                detail: coordinator.map_or_else(
                    || {
                        let none = mission.no_session;
                        let said = if none {
                            "beside the agents it has"
                        } else {
                            "no coordinator listed yet"
                        };
                        said.to_owned()
                    },
                    |c| format!("under its coordinator {c}"),
                ),
                role: Role::Worker {
                    mission: Some(mission.name.clone()),
                    lead: None,
                },
                asks_name: false,
            });
        }
        for lead in &leads {
            let lead_name = crate::app::App::name(lead);
            choices.push(Choice {
                label: format!("new mission under {lead_name}"),
                detail: "this session becomes its coordinator".to_owned(),
                role: Role::Coordinator {
                    mission: String::new(),
                    objective: None,
                    lead: Some(lead.session_id.clone()),
                },
                asks_name: true,
            });
        }
        choices.push(Choice {
            label: "make it a lead".to_owned(),
            detail: "you talk to it, it starts the others".to_owned(),
            role: Role::Lead,
            asks_name: false,
        });
        choices.push(Choice {
            label: "on its own".to_owned(),
            detail: "no link (this is also how you unlink)".to_owned(),
            role: Role::Alone,
            asks_name: false,
        });
        let now = if agent.place == Place::Own && agent.role_source.is_none() {
            "on its own, not linked".to_owned()
        } else {
            role_words(snapshot, agent)
        };
        Self {
            session: agent.session_id.clone(),
            header: format!("Claude Code · {where_it_runs} · {now}"),
            name,
            choices,
            at: 0,
            naming: None,
            refusal: None,
            notice: agent.role_notice.clone(),
        }
    }

    /// What recording the highlighted choice would say, for the window.
    fn will_record(&self) -> String {
        let name = &self.name;
        let Some(choice) = self.choices.get(self.at) else {
            return String::new();
        };
        match &choice.role {
            Role::Worker {
                mission: Some(_), ..
            }
            | Role::Worker { lead: Some(_), .. } => {
                format!("« {name} » becomes a {}.", choice.label)
            }
            Role::Coordinator { .. } => {
                format!(
                    "« {name} » becomes the coordinator of a new mission, {}.",
                    choice.label.trim_start_matches("new mission ")
                )
            }
            Role::Lead => format!("« {name} » becomes a lead."),
            Role::Alone => format!("« {name} » is on its own: no lead, no mission."),
            Role::Worker { .. } => String::new(),
        }
    }

    /// Whether a notice of a role waits for this session.
    pub fn waiting(&self) -> bool {
        self.notice
            .as_ref()
            .is_some_and(|n| n.state == volee_proto::notice::NoticeState::Waiting)
    }

    /// A key of the window.
    pub fn key(&mut self, key: KeyCode) -> LinkKey {
        self.refusal = None;
        if let Some(typed) = &mut self.naming {
            match key {
                KeyCode::Esc => self.naming = None,
                KeyCode::Backspace => {
                    typed.pop();
                }
                KeyCode::Char(c) if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') => {
                    typed.push(c);
                }
                KeyCode::Enter => {
                    let name = clean(typed);
                    if name.is_empty() {
                        self.refusal = Some("a mission needs a name".to_owned());
                    } else if let Some(Choice {
                        role: Role::Coordinator { lead, .. },
                        ..
                    }) = self.choices.get(self.at)
                    {
                        return LinkKey::Link(Role::Coordinator {
                            mission: name,
                            objective: None,
                            lead: lead.clone(),
                        });
                    }
                }
                _ => {}
            }
            return LinkKey::Open;
        }
        match key {
            KeyCode::Esc => return LinkKey::Cancel,
            KeyCode::Char('t') if self.waiting() => return LinkKey::Tell,
            KeyCode::Up | KeyCode::Char('k') => self.at = self.at.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                self.at = (self.at + 1).min(self.choices.len().saturating_sub(1));
            }
            KeyCode::Char(c @ '1'..='9') => {
                let wanted = usize::from(c as u8 - b'1');
                if wanted < self.choices.len() {
                    self.at = wanted;
                }
            }
            KeyCode::Enter => {
                let Some(choice) = self.choices.get(self.at) else {
                    return LinkKey::Cancel;
                };
                if choice.asks_name {
                    self.naming = Some(clean(&self.name));
                } else {
                    return LinkKey::Link(choice.role.clone());
                }
            }
            _ => {}
        }
        LinkKey::Open
    }
}

fn role_words(snapshot: &Snapshot, agent: &UiAgent) -> String {
    let mission = agent.mission.as_deref();
    let mission = mission.map(|name| volee_proto::mission::called(&snapshot.missions, name));
    let words = match (agent.place, mission) {
        (Place::Lead, _) => "lead".to_owned(),
        (Place::Mission, Some(mission)) => format!("coordinator of {mission}"),
        (Place::Worker, Some(mission)) => format!("worker of {mission}"),
        (Place::Worker, None) => "worker".to_owned(),
        (Place::Mission, None) => "coordinator".to_owned(),
        (Place::Own, _) => "on its own".to_owned(),
    };
    match agent.role_source {
        Some(source) => format!("{words}, {}", source.words()),
        None => words,
    }
}

/// What the session was told of its role: its state, and its words, to copy
/// for an AI that has no hook. Nothing is ever typed.
fn notice_lines(form: &LinkForm, width: usize) -> Vec<(String, ratatui::style::Style)> {
    let Some(notice) = &form.notice else {
        return Vec::new();
    };
    let mut lines = vec![
        (String::new(), fg(theme::TEXT)),
        (
            format!("ROLE NOTICE   {}", notice.words()),
            if notice.state == volee_proto::notice::NoticeState::Waiting {
                fg(theme::YELLOW)
            } else {
                fg(theme::TEXT)
            },
        ),
    ];
    lines.extend(
        windows::wrap(&notice.text, width.saturating_sub(4))
            .into_iter()
            .map(|text| (format!("  {text}"), fg(theme::DIM))),
    );
    lines.push((
        "An AI without hooks: copy these words to it yourself.".to_owned(),
        fg(theme::DIM),
    ));
    lines
}

/// Draws the window over `area`.
pub(crate) fn draw(form: &LinkForm, buffer: &mut Buffer, area: Rect) {
    let rows = u16::try_from(form.choices.len()).unwrap_or(u16::MAX);
    let notice = notice_lines(form, 88);
    let rows = rows + 11 + u16::try_from(notice.len()).unwrap_or(0);
    let inside = windows::window(buffer, area, 92, rows, &format!("link · {}", form.name));
    let width = inside.width.saturating_sub(4);
    let tight = inside.height < rows;
    let mut y = inside.y;
    let mut line = |buffer: &mut Buffer, text: &str, style: ratatui::style::Style| {
        // On a small screen the empty lines go first; the keys never do.
        if tight && text.is_empty() {
            return;
        }
        if y + 1 < inside.bottom() {
            put(buffer, inside.x + 2, y, width, text, style);
        }
        y += 1;
    };
    line(buffer, &form.header, fg(theme::DIM));
    line(buffer, "", fg(theme::TEXT));
    line(buffer, "WHERE DOES IT GO?", bold(theme::MAUVE));
    line(buffer, "", fg(theme::TEXT));
    // As wide as the longest place, but the words after it keep some room.
    let longest = form.choices.iter().map(|c| c.label.width() + 2).max();
    let most = usize::from(width).saturating_sub(5 + 30);
    let column = longest.unwrap_or(0).max(38).min(most);
    for (index, choice) in form.choices.iter().enumerate() {
        let selected = index == form.at;
        let pointer = if selected { "▸" } else { " " };
        let text = format!(
            "{pointer} {}  {}  {}",
            index + 1,
            lists::column(&choice.label, column.saturating_sub(2)),
            choice.detail
        );
        line(
            buffer,
            &text,
            if selected {
                bold(theme::LAVENDER)
            } else {
                fg(theme::TEXT)
            },
        );
    }
    line(buffer, "", fg(theme::TEXT));
    if let Some(typed) = &form.naming {
        line(
            buffer,
            &format!("mission name   ▏{typed}   (letters, digits, . _ -)"),
            fg(theme::YELLOW),
        );
    } else {
        line(buffer, "", fg(theme::TEXT));
    }
    line(
        buffer,
        &format!("WILL RECORD   {}", form.will_record()),
        fg(theme::TEXT),
    );
    line(
        buffer,
        "It stays where it is and is not typed in.",
        fg(theme::DIM),
    );
    line(
        buffer,
        "A lead or a coordinator gets the text of its role once, at its next turn.",
        fg(theme::DIM),
    );
    for (text, style) in notice {
        line(buffer, &text, style);
    }
    if let Some(why) = &form.refusal {
        line(buffer, why, fg(theme::RED));
    } else {
        line(buffer, "", fg(theme::TEXT));
    }
    line(buffer, "", fg(theme::TEXT));
    let tell = if form.waiting() {
        "   t tell it now"
    } else {
        ""
    };
    let keys = format!("1-9 or ↑↓ choose   ↵ link{tell}   esc cancel");
    windows::foot(buffer, inside, &keys);
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::MissionCard;

    use super::*;

    fn agent(id: &str, name: &str, place: Place) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            place,
            alive: true,
            ..UiAgent::default()
        }
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            agents: vec![
                agent("lead", "lead-developer", Place::Lead),
                agent("coord", "coord-shop", Place::Mission),
                agent("solo", "try-ratatui", Place::Own),
            ],
            missions: vec![MissionCard {
                name: "refunds".to_owned(),
                ..MissionCard::default()
            }],
            ..Snapshot::default()
        }
    }

    #[test]
    fn the_five_choices_of_a_session_with_one_lead_and_one_mission() {
        let snapshot = snapshot();
        let form = LinkForm::new(&snapshot.agents[2], &snapshot, "a terminal tab");
        let labels: Vec<&str> = form.choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "worker of lead lead-developer",
                "worker of mission refunds",
                "new mission under lead-developer",
                "make it a lead",
                "on its own"
            ]
        );
        assert!(form.header.contains("not linked"));
    }

    #[test]
    fn a_long_mission_does_not_touch_what_its_line_means() {
        let mut snapshot = snapshot();
        for (name, cut) in [("exports-to-the-new-billing", false), ("m", false)]
            .into_iter()
            .chain([("a-mission-with-the-longest-name-there-is", true)])
        {
            snapshot.missions[0].name = name.to_owned();
            let form = LinkForm::new(&snapshot.agents[2], &snapshot, "a terminal tab");
            let detail = &form.choices[1].detail;
            let mut buffer = Buffer::empty(Rect::new(0, 0, 120, 40));
            draw(&form, &mut buffer, Rect::new(0, 0, 120, 40));
            let line = |y| -> String { (0..120).map(|x| buffer[(x, y)].symbol()).collect() };
            let mut lines = (0..40).map(line);
            let shown = lines.find(|line| line.contains("worker of mission"));
            let shown = shown.unwrap();
            let start: String = detail.chars().take(12).collect();
            let before = shown.split_once(&start).unwrap().0;
            assert!(before.ends_with("  "), "{shown}");
            assert_eq!(before.contains('…'), cut, "{shown}");
        }
    }

    #[test]
    fn a_session_is_not_offered_a_place_under_what_it_leads() {
        let mut snapshot = snapshot();
        snapshot.agents[1].parent = Some("lead".to_owned());
        snapshot.agents[1].mission = Some("refunds".to_owned());
        // A lead linked under the mission.
        let mut second = agent("second", "second-lead", Place::Lead);
        second.parent = Some("coord".to_owned());
        snapshot.agents.push(second);
        let labels = |of: usize| -> Vec<String> {
            let form = LinkForm::new(&snapshot.agents[of], &snapshot, "a terminal tab");
            form.choices.into_iter().map(|c| c.label).collect()
        };
        assert_eq!(labels(0), ["make it a lead", "on its own"]);
        assert!(labels(2).contains(&"worker of mission refunds".to_owned()));
        assert!(!labels(1).contains(&"worker of mission refunds".to_owned()));
    }

    #[test]
    fn a_number_chooses_and_enter_links() {
        let snapshot = snapshot();
        let mut form = LinkForm::new(&snapshot.agents[2], &snapshot, "a terminal tab");
        assert_eq!(form.key(KeyCode::Char('2')), LinkKey::Open);
        assert_eq!(
            form.key(KeyCode::Enter),
            LinkKey::Link(Role::Worker {
                mission: Some("refunds".to_owned()),
                lead: None
            })
        );
        form.key(KeyCode::Char('5'));
        assert_eq!(form.key(KeyCode::Enter), LinkKey::Link(Role::Alone));
        assert_eq!(form.key(KeyCode::Esc), LinkKey::Cancel);
    }

    #[test]
    fn a_new_mission_asks_its_name_first_proposed_from_the_session_name() {
        let snapshot = snapshot();
        let mut form = LinkForm::new(&snapshot.agents[2], &snapshot, "a terminal tab");
        form.key(KeyCode::Char('3'));
        assert_eq!(form.key(KeyCode::Enter), LinkKey::Open);
        assert_eq!(form.naming.as_deref(), Some("try-ratatui"));
        for _ in 0.."try-ratatui".len() {
            form.key(KeyCode::Backspace);
        }
        assert_eq!(form.key(KeyCode::Enter), LinkKey::Open);
        assert!(form.refusal.is_some());
        for c in "two".chars() {
            form.key(KeyCode::Char(c));
        }
        assert_eq!(
            form.key(KeyCode::Enter),
            LinkKey::Link(Role::Coordinator {
                mission: "two".to_owned(),
                objective: None,
                lead: Some("lead".to_owned())
            })
        );
    }

    #[test]
    fn names_are_cleaned_to_what_files_accept() {
        assert_eq!(clean("Try this! now"), "Try-this--now");
        assert_eq!(clean("--x--"), "x");
    }

    #[test]
    fn a_mission_nobody_coordinates_waits_for_no_coordinator() {
        let mut snapshot = Snapshot {
            agents: vec![agent("a", "api", Place::Own)],
            missions: vec![MissionCard {
                name: "cart".to_owned(),
                no_session: true,
                ..MissionCard::default()
            }],
            ..Snapshot::default()
        };
        let said = |snapshot: &Snapshot| {
            let form = LinkForm::new(&snapshot.agents[0], snapshot, "a terminal tab");
            let one = form
                .choices
                .into_iter()
                .find(|c| c.label.ends_with("mission cart"));
            one.expect("offered").detail
        };
        assert_eq!(said(&snapshot), "beside the agents it has");
        snapshot.missions[0].no_session = false;
        assert_eq!(said(&snapshot), "no coordinator listed yet");
    }
}
