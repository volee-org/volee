//! The "your sessions" step of the guided start: the sessions already running,
//! each with the role it has. The ones another tool's registry states come
//! ticked and marked as such; the others are proposed by the setup's AI, with
//! a short reason. One Enter validates the whole list, and every line can be
//! changed first. Without a lead, a line offers to create one.
//!
//! State and keys only, as the rest of the setup: what must be written comes
//! out as [`RoleChoice`]s.

use std::path::{Path, PathBuf};

use volee_setup::Detection;
use volee_setup::roles::{Role, RoleLine, Source};

/// One role to record, as the person left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleChoice {
    /// The session's name.
    pub session: String,
    /// Its identifier, when known: what the daemon is told, names being shared.
    pub id: Option<String>,
    /// The AI that runs it, when known.
    pub harness: String,
    /// Its role.
    pub role: Role,
    /// Its mission, for a worker or a coordinator.
    pub under: Option<String>,
    /// Who said it: the registry, or the AI.
    pub source: Source,
    /// The person changed what was proposed.
    pub changed: bool,
}

/// One session of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) line: RoleLine,
    pub(crate) ticked: bool,
    /// What the AI said, once the person changed it.
    pub(crate) ai_said: Option<(Role, Option<String>)>,
}

/// The line that offers to create the lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeadRow {
    pub(crate) ticked: bool,
    pub(crate) name: String,
    pub(crate) dir: PathBuf,
    /// The name is being typed.
    pub(crate) editing: bool,
    /// The model, an index of [`MODELS`].
    pub(crate) model: usize,
}

/// The models offered to the lead: Claude Code's default first.
pub(crate) const MODELS: [Option<&str>; 4] = [None, Some("opus"), Some("sonnet"), Some("haiku")];

/// The step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SessionsStep {
    pub(crate) lead: Option<LeadRow>,
    pub(crate) rows: Vec<Row>,
}

impl SessionsStep {
    /// The list from what was found: the registry's roles, the AI's, and the
    /// sessions nobody has a word about. `home` is the lead's folder when the
    /// projects share none.
    pub(crate) fn build(found: &Detection, home: &Path) -> Self {
        let mut rows: Vec<Row> = Vec::new();
        for line in &found.roles {
            // One line per session: by identifier, names are shared.
            let same = |row: &Row| match (&row.line.id, &line.id) {
                (Some(a), Some(b)) => a == b,
                _ => row.line.session == line.session,
            };
            if rows.iter().any(same) {
                continue;
            }
            rows.push(Row {
                line: line.clone(),
                // A doubt is left to the person; a link they made is kept.
                ticked: !line.unsure && line.source != Source::Linked,
                ai_said: None,
            });
        }
        // The sessions that nobody gave a role to: left unticked, so that they
        // stay without one unless the person decides.
        for session in &found.sessions.list {
            let Some(name) = &session.name else { continue };
            // By identifier: two sessions can share a name.
            if rows
                .iter()
                .any(|row| row.line.id.as_deref() == Some(&session.id))
            {
                continue;
            }
            rows.push(Row {
                line: RoleLine {
                    session: name.clone(),
                    id: Some(session.id.clone()),
                    unsure: false,
                    harness: "claude".to_owned(),
                    role: Role::Alone,
                    under: None,
                    source: Source::Ai,
                    note: "no proposal: it stays without a role".to_owned(),
                },
                ticked: false,
                ai_said: None,
            });
        }
        let has_lead = rows.iter().any(|row| row.line.role == Role::Lead);
        let lead = (!has_lead).then(|| LeadRow {
            ticked: true,
            name: "lead".to_owned(),
            dir: lead_folder(found, home),
            editing: false,
            model: 0,
        });
        Self { lead, rows }
    }

    /// Whether there is anything to show.
    pub(crate) fn is_empty(&self) -> bool {
        self.lead.is_none() && self.rows.is_empty()
    }

    /// The lines the cursor goes through: the lead's, then the sessions'.
    pub(crate) fn lines(&self) -> usize {
        usize::from(self.lead.is_some()) + self.rows.len()
    }

    fn row_at(&mut self, cursor: usize) -> Option<&mut Row> {
        let at = cursor.checked_sub(usize::from(self.lead.is_some()))?;
        self.rows.get_mut(at)
    }

    /// The session on that line; the lead's line has none.
    pub(crate) fn line_at(&self, cursor: usize) -> Option<String> {
        let at = cursor.checked_sub(usize::from(self.lead.is_some()))?;
        self.rows.get(at).map(|row| row.line.session.clone())
    }

    /// Whether `cursor` is on the lead's line.
    pub(crate) fn on_lead(&self, cursor: usize) -> bool {
        self.lead.is_some() && cursor == 0
    }

    /// `space`: takes the line or leaves it.
    pub(crate) fn toggle(&mut self, cursor: usize) {
        if self.on_lead(cursor) {
            if let Some(lead) = &mut self.lead {
                lead.ticked = !lead.ticked;
            }
        } else if let Some(row) = self.row_at(cursor)
            && row.line.source != Source::Linked
        {
            row.ticked = !row.ticked;
        }
    }

    /// `←` and `→`: the next or the previous role of the line.
    pub(crate) fn cycle(&mut self, cursor: usize, forward: bool) {
        let Some(row) = self.row_at(cursor) else {
            return;
        };
        // What the person linked is changed with `L`, not here.
        if row.line.source == Source::Linked {
            return;
        }
        if row.ai_said.is_none() {
            row.ai_said = Some((row.line.role, row.line.under.clone()));
        }
        let all = Role::ALL;
        let at = all.iter().position(|r| *r == row.line.role).unwrap_or(0);
        let next = if forward {
            (at + 1) % all.len()
        } else {
            (at + all.len() - 1) % all.len()
        };
        row.line.role = all[next];
        if matches!(row.line.role, Role::Lead | Role::Alone) {
            row.line.under = None;
        }
        // What the person changed they mean.
        row.ticked = true;
        if row.ai_said == Some((row.line.role, row.line.under.clone())) {
            row.ai_said = None;
        }
    }

    /// `tab`: the next mission known, for a worker or a coordinator.
    pub(crate) fn next_under(&mut self, cursor: usize) {
        let missions: Vec<String> = {
            let mut all: Vec<String> = self
                .rows
                .iter()
                .filter_map(|row| row.line.under.clone())
                .collect();
            all.sort();
            all.dedup();
            all
        };
        let Some(row) = self.row_at(cursor) else {
            return;
        };
        if !matches!(row.line.role, Role::Worker | Role::Coordinator) || missions.is_empty() {
            return;
        }
        let at = row
            .line
            .under
            .as_ref()
            .and_then(|under| missions.iter().position(|m| m == under));
        let next = at.map_or(0, |at| (at + 1) % missions.len());
        row.line.under = Some(missions[next].clone());
        row.ticked = true;
    }

    /// What `↵` records: every ticked line.
    pub(crate) fn choices(&self) -> Vec<RoleChoice> {
        self.rows
            .iter()
            .filter(|row| row.ticked && row.line.source != Source::Linked)
            .map(|row| RoleChoice {
                session: row.line.session.clone(),
                id: row.line.id.clone(),
                harness: row.line.harness.clone(),
                role: row.line.role,
                under: row.line.under.clone(),
                source: row.line.source,
                changed: row.ai_said.is_some(),
            })
            .collect()
    }

    /// The lead to create, when its line is ticked.
    pub(crate) fn lead_to_create(&self) -> Option<(String, PathBuf, Option<String>)> {
        self.lead
            .as_ref()
            .filter(|lead| lead.ticked && !lead.name.is_empty())
            .map(|lead| {
                (
                    lead.name.clone(),
                    lead.dir.clone(),
                    MODELS[lead.model % MODELS.len()].map(str::to_owned),
                )
            })
    }

    /// `m`: the next model of the lead.
    pub(crate) fn next_model(&mut self) {
        if let Some(lead) = &mut self.lead {
            lead.model = (lead.model + 1) % MODELS.len();
        }
    }

    /// How many things `↵` will do.
    pub(crate) fn count(&self) -> usize {
        self.choices().len() + usize::from(self.lead_to_create().is_some())
    }

    /// A key typed in the lead's name.
    pub(crate) fn type_name(&mut self, key: ratatui::crossterm::event::KeyCode) {
        use ratatui::crossterm::event::KeyCode;
        let Some(lead) = &mut self.lead else { return };
        match key {
            KeyCode::Char(c) if c.is_ascii_alphanumeric() || "-_.".contains(c) => {
                if lead.name.len() < 40 {
                    lead.name.push(c);
                }
            }
            KeyCode::Backspace => {
                lead.name.pop();
            }
            _ => lead.editing = false,
        }
    }
}

/// Where the lead starts: the folder the listed projects share, else home.
fn lead_folder(found: &Detection, home: &Path) -> PathBuf {
    let mut parents = found
        .repositories
        .iter()
        .filter(|r| r.listed_in.is_some() && r.exists)
        .filter_map(|r| r.path.parent().map(Path::to_path_buf));
    let Some(first) = parents.next() else {
        return home.to_path_buf();
    };
    if parents.all(|p| p == first) {
        first
    } else {
        home.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::tests::machine;

    fn line(name: &str, role: Role, under: Option<&str>, source: Source) -> RoleLine {
        RoleLine {
            session: name.to_owned(),
            id: None,
            unsure: false,
            harness: "claude".to_owned(),
            role,
            under: under.map(str::to_owned),
            source,
            note: "why".to_owned(),
        }
    }

    fn found_with(roles: Vec<RoleLine>) -> Detection {
        let mut found = machine(true);
        found.roles = roles;
        found
    }

    #[test]
    fn registry_lines_come_ticked_and_without_a_lead_one_is_offered() {
        let step = SessionsStep::build(
            &found_with(vec![
                line(
                    "coord-shop",
                    Role::Coordinator,
                    Some("shop"),
                    Source::Registry,
                ),
                line("shop-api", Role::Worker, Some("shop"), Source::Registry),
            ]),
            Path::new("/home/me"),
        );
        assert!(
            step.rows
                .iter()
                .filter(|row| row.line.source == Source::Registry)
                .all(|row| row.ticked)
        );
        assert_eq!(step.lead.as_ref().map(|l| l.name.as_str()), Some("lead"));
        assert_eq!(step.count(), step.choices().len() + 1);
    }

    #[test]
    fn a_lead_in_the_list_means_no_lead_is_offered() {
        let step = SessionsStep::build(
            &found_with(vec![line("chief", Role::Lead, None, Source::Registry)]),
            Path::new("/home/me"),
        );
        assert!(step.lead.is_none());
    }

    #[test]
    fn a_line_is_changed_and_remembers_what_the_ai_said() {
        let mut step = SessionsStep::build(
            &found_with(vec![line("x", Role::Worker, Some("shop"), Source::Ai)]),
            Path::new("/h"),
        );
        // The lead's line is first: the session is the second line.
        step.cycle(1, true);
        assert_eq!(step.rows[0].line.role, Role::Alone);
        assert_eq!(
            step.rows[0].ai_said,
            Some((Role::Worker, Some("shop".into())))
        );
        assert_eq!(step.rows[0].line.under, None);
        step.cycle(1, false);
        assert_eq!(step.rows[0].line.role, Role::Worker);
    }

    #[test]
    fn a_line_left_unticked_is_not_recorded() {
        let mut step = SessionsStep::build(
            &found_with(vec![line("x", Role::Worker, None, Source::Ai)]),
            Path::new("/h"),
        );
        step.toggle(1);
        assert_eq!(step.choices().len(), 0);
        step.toggle(0);
        assert_eq!(step.count(), 0);
    }

    #[test]
    fn the_lead_name_is_typed() {
        use ratatui::crossterm::event::KeyCode;
        let mut step = SessionsStep::build(&found_with(Vec::new()), Path::new("/h"));
        step.lead.as_mut().unwrap().editing = true;
        for _ in 0..4 {
            step.type_name(KeyCode::Backspace);
        }
        for c in "chief".chars() {
            step.type_name(KeyCode::Char(c));
        }
        step.type_name(KeyCode::Char(' '));
        assert_eq!(step.lead.as_ref().unwrap().name, "chief");
        assert!(!step.lead.as_ref().unwrap().editing);
    }

    #[test]
    fn two_sessions_of_one_name_stay_two_lines_and_a_doubt_starts_unticked() {
        let twin = |id: &str| {
            let mut l = line("volee setup", Role::Alone, None, Source::Ai);
            l.id = Some(id.to_owned());
            l.unsure = true;
            l.note = "2 sessions are named volee setup".to_owned();
            l
        };
        let step = SessionsStep::build(
            &found_with(vec![twin("id-1"), twin("id-2")]),
            Path::new("/h"),
        );
        assert_eq!(
            step.rows.len(),
            2 + found_with(Vec::new()).sessions.list.len()
        );
        assert!(step.rows.iter().take(2).all(|row| !row.ticked));
        assert_eq!(step.choices().len(), 0);
        let mut step = step;
        step.toggle(1);
        step.toggle(2);
        let ids: Vec<_> = step.choices().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, [Some("id-1".to_owned()), Some("id-2".to_owned())]);
    }
}
