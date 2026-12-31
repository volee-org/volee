//! What can be done now, and otherwise why not: one rule, read by what shows
//! a key and by what the key does.
//!
//! - A key is on screen only when [`App::can`] says `Ok`.
//! - The same key, typed anyway, says the reason in one line ([`App::say`]).
//! - `?` keeps the full list: it teaches the keys, it does not offer them.
//!
//! An action asks `can` first and never writes the condition again. A new
//! action is one more [`Do`], its arm in `can`, and a line where it is shown.

use unicode_width::UnicodeWidthStr;
use volee_proto::notice::NoticeState;
use volee_proto::ui::{Place, UiAgent};

use crate::act::Mode;
use crate::app::{App, CLOSED, Connection, Overlay, Report, Status, Zone};
use crate::drawer::{Drawer, Shape};

/// Why nothing goes to the daemon.
pub(crate) const UNREACHABLE: &str = "The daemon is unreachable: nothing can be asked of it now.";

/// Why no key of the tree answers a request.
const READ_FIRST: &str = "Nothing is answered from here: M opens the request, to read it first.";

/// An action a key or a line of the menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Do {
    /// `↵`: the agent's own screen, inside volee.
    View,
    /// `p`: the agent's pane, in the multiplexer volee runs in.
    There,
    /// `o`: the request, the finished work, or the card.
    Open,
    /// `y`, `a`, `t`: what answered a request before 0.30, out of Messages.
    Answer,
    /// `d` on an agent.
    Diff,
    /// `r` on finished work.
    Review,
    /// `f` on finished work.
    Fix,
    /// `m` on finished work.
    Merge,
    /// `e` and `E` on an agent.
    Edit,
    /// `K` on the open work.
    Risk,
    /// `d` on a line of Worktrees.
    RowDiff,
    /// `e` on a line of Worktrees.
    RowEdit,
    /// `c` on a line of Worktrees.
    RowRemove,
    /// `C` in Worktrees: all that can go.
    RowsRemove,
    /// `p` on a line of Worktrees: what prepares its project.
    RowPrepare,
    RowClean,
    RowsClean,
    /// `s` on a line of Worktrees: put away work nothing proves.
    RowAside,
    /// The same, of what left the selected agent behind.
    SetAside,
    /// The setup, of the selected agent's project.
    Prepare,
    /// `Z` on a line of the projects window.
    RowIgnore,
    /// `z` on a line of the projects window.
    RowRestore,
    /// A new worker, mission or lead.
    New,
    Link,
    Unlink,
    /// A fresh conversation for a heavy lead, or the way back (ADR 0080).
    Fresh,
    TellRole,
    /// Send now the reports volee holds for this agent.
    SendReports,
    /// `w`: a message, without opening the conversation.
    Write,
    /// `x`: it does not wait for the person, whatever volee read in its words.
    NotWaiting,
    /// `A`: start again those that were cut.
    Again,
    /// `S`: the settings of the selected agent.
    Tune,
    /// `]` and `[`: the tab of the next lead, of the one before.
    Tab,
    /// Give a mission another name.
    Rename,
    CloseMission,
    EndAgent,
    /// `Z`: hide the project of the selection.
    Ignore,
    /// `P`: the projects volee lists and ignores.
    Projects,
    Setup,
    Demo,
    /// `.`: ended sessions and old launches.
    Hidden,
    /// `/`.
    Filter,
    /// `s` in the list: another order.
    Sort,
    /// `+` and `-` in the Tree.
    ZoomIn,
    ZoomOut,
    /// `a` in the zoom on a mission: one more action.
    NewAction,
    /// `s` there: the action under the cursor.
    StartAction,
    /// `o` there: all that came of it.
    ReadResult,
    /// `V` there: the number of the version.
    Number,
    /// `1` there: the release of the version.
    Release,
    /// `y` there: closes the mission of a version that is out.
    CloseReleased,
}

impl Do {
    /// The keys a label of this action starts with, wherever a screen writes
    /// one: the one table the labels, the help and the tests are held to. An
    /// action the menu alone does starts with `space`, which the menu writes `␣`.
    pub(crate) const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::View => &["↵"],
            Self::There | Self::RowPrepare => &["p"],
            // A request opens in Messages: its card says that key, not `o`.
            Self::Open => &["o", "M"],
            Self::ReadResult => &["o"],
            Self::Answer => &["y", "a", "t"],
            Self::Diff | Self::RowDiff => &["d"],
            Self::Review => &["r"],
            Self::Fix => &["f"],
            Self::Merge => &["m"],
            Self::Edit => &["e/E", "e", "E"],
            Self::RowEdit => &["e", "E"],
            Self::Risk => &["K"],
            Self::RowRemove => &["c"],
            Self::RowsRemove => &["C"],
            Self::RowClean | Self::RowRestore => &["z"],
            Self::RowsClean | Self::RowIgnore | Self::Ignore => &["Z"],
            Self::RowAside | Self::Sort | Self::StartAction => &["s"],
            Self::Link => &["L"],
            Self::Write => &["w"],
            Self::NotWaiting => &["x"],
            Self::Again => &["A"],
            Self::Tune => &["S"],
            Self::Tab => &["]", "["],
            Self::Projects => &["P"],
            Self::Hidden => &["."],
            Self::Filter => &["/"],
            Self::ZoomIn => &["+"],
            // `esc` leaves the zoom too, while nothing is filtered.
            Self::ZoomOut => &["-", "esc"],
            Self::NewAction => &["a"],
            Self::Number => &["V"],
            Self::Release => &["1"],
            Self::CloseReleased => &["y"],
            Self::SetAside
            | Self::Prepare
            | Self::New
            | Self::Unlink
            | Self::Fresh
            | Self::TellRole
            | Self::SendReports
            | Self::Rename
            | Self::CloseMission
            | Self::EndAgent
            | Self::Setup
            | Self::Demo => &["space", "␣"],
        }
    }

    /// Whether `label` starts with one of its keys, then a space.
    pub(crate) fn names(self, label: &str) -> bool {
        self.keys().iter().any(|key| {
            label
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(' '))
        })
    }

    /// Whether its key is a letter of the agent on screen, which the lists of
    /// Journal, Worktrees and History do not take.
    fn needs_the_agent_in_front(self) -> bool {
        matches!(
            self,
            Self::View
                | Self::Answer
                | Self::Diff
                | Self::Review
                | Self::Fix
                | Self::Merge
                | Self::Edit
                | Self::Ignore
                | Self::Write
                | Self::NotWaiting
                | Self::Tune
        )
    }

    /// Whether its key is one of the list of Worktrees.
    fn needs_a_worktree_in_front(self) -> bool {
        matches!(
            self,
            Self::RowDiff
                | Self::RowEdit
                | Self::RowPrepare
                | Self::RowClean
                | Self::RowsClean
                | Self::RowAside
                | Self::RowRemove
                | Self::RowsRemove
        )
    }
}

/// `Err(why)`, for a reason written in place.
fn no<T>(why: impl Into<String>) -> Result<T, String> {
    Err(why.into())
}

impl App {
    /// Whether `what` can be done now for the selection, by the menu or by
    /// its key; `Err` is the reason, in one line.
    #[allow(clippy::too_many_lines)] // One arm per action.
    pub(crate) fn can(&self, what: Do) -> Result<(), String> {
        let offline = matches!(self.connection, Connection::Offline(_));
        // What only looks at what is already here works without the daemon.
        let local = matches!(
            what,
            Do::Open
                | Do::Hidden
                | Do::Filter
                | Do::Sort
                | Do::Setup
                | Do::Demo
                | Do::ZoomIn
                | Do::ZoomOut
                | Do::ReadResult
        );
        if offline && !local {
            return no(UNREACHABLE);
        }
        match what {
            Do::View => {
                if let Some(agent) = self.acted_on()
                    && !Self::has_a_screen(agent)
                {
                    return no(format!(
                        "{} has ended: it has no screen.",
                        Self::name(agent)
                    ));
                }
                self.agent_here().map(drop)
            }
            Do::There => {
                self.agent_here()?;
                match (self.there(), self.inside) {
                    (Some(_), _) => Ok(()),
                    (None, None) => no("volee runs in no multiplexer: ↵ views the agent here."),
                    (None, Some(_)) => no("Not found in your multiplexer: ↵ views the agent here."),
                }
            }
            Do::Open => {
                let asks = self
                    .selected
                    .as_deref()
                    .is_some_and(|id| self.decision(id).is_some());
                if asks {
                    return Ok(());
                }
                self.agent_here().map(drop)
            }
            // Nobody answers what they have not read whole (ADR 0071).
            Do::Answer => {
                let agent = self.selected_agent();
                let status = agent.map(|agent| self.status(agent));
                no(match status {
                    _ if self.request().is_some() => READ_FIRST,
                    // Its own terminal asks: Messages shows it too.
                    Some(status) if status.waits_for_you() => READ_FIRST,
                    Some(Status::Waits(_)) => "M opens the requests of its agents.",
                    _ => "Nothing here waits for an answer.",
                })
            }
            Do::Diff => {
                let agent = self.agent_here()?;
                let base = self.work_base().or(agent.base.as_deref());
                if base.is_some() && self.reading_work() {
                    return Ok(());
                }
                Self::changes(agent, base)
            }
            Do::Review => {
                self.finished_here()?;
                match self.review_status() {
                    Some("disabled") => {
                        no("The review is switched off: review.enabled in config.lua.")
                    }
                    Some("pending" | "running") => no("The review is running already."),
                    _ => Ok(()),
                }
            }
            Do::Fix | Do::Merge => {
                let agent = self.finished_here()?;
                if agent.changes.is_some_and(|c| c.merged) {
                    return no(format!("The work of {} is merged.", Self::name(agent)));
                }
                Ok(())
            }
            Do::Edit => {
                self.agent_here()?;
                self.an_editor()
            }
            Do::Risk => {
                if !self.reading_work() {
                    // In To review `o` is the conversation of the agent.
                    return no(if self.drawn(Drawer::ToReview) {
                        "The risk is set on the open work: choose to read it, then ↵."
                    } else {
                        "The risk is set on the open work: o opens it."
                    });
                }
                match self.act.work.as_ref().and_then(|w| w.risk.as_ref()) {
                    Some(_) => Ok(()),
                    None => no("The risk of this work is not known yet."),
                }
            }
            Do::RowDiff => {
                let row = self.worktree().ok_or("No worktree is selected.")?;
                if row.base.is_none() {
                    return no("This repository has no base branch to compare with.");
                }
                if row.ahead == 0 && !row.dirty {
                    return no("This worktree has nothing its base does not have.");
                }
                Ok(())
            }
            Do::RowEdit => {
                self.worktree().ok_or("No worktree is selected.")?;
                self.an_editor()
            }
            Do::RowPrepare => {
                self.worktree().ok_or("No worktree is selected.")?;
                Ok(())
            }
            Do::Prepare => {
                let agent = self.agent_here()?;
                if agent.repo.is_none() {
                    return no(format!("{} works in no git repository.", Self::name(agent)));
                }
                Ok(())
            }
            Do::RowClean => {
                let row = self.worktree().ok_or("No worktree is selected.")?;
                self.why_not_cleaned(row).map_or(Ok(()), no)
            }
            Do::RowsClean if self.heavy(None).is_empty() => {
                no("No worktree without an agent has builds to remove.")
            }
            Do::RowAside => {
                let row = self.worktree().ok_or("No worktree is selected.")?;
                if self.act.removing.is_some() {
                    return no("One removal at a time: this one is not over.");
                }
                if row.unread {
                    return no("Not set aside: it is still being read.");
                }
                match (&row.kept_because, row.unproven_only) {
                    (_, true) => Ok(()),
                    (None, _) => no("Its work landed: c removes it."),
                    (Some(_), _) if row.if_agreed.is_some() => no("Its work landed: c removes it."),
                    (Some(why), _) => no(format!("Not set aside: {why}.")),
                }
            }
            Do::SetAside => {
                let agent = self.agent_here()?;
                if self.on_one_over() {
                    return Ok(());
                }
                if self.left_under(agent).is_none()
                    && !self.left_unread(agent)
                    && !self.left_whole(agent)
                {
                    return no(format!(
                        "{} was not left by a closed mission, nor by a lead that is gone.",
                        self.title(agent)
                    ));
                }
                Ok(())
            }
            Do::RowRemove => {
                let row = self.worktree().ok_or("No worktree is selected.")?;
                match &row.kept_because {
                    _ if self.act.removing.is_some() => {
                        no("One removal at a time: this one is not over.")
                    }
                    Some(_) if row.if_agreed.is_some() => Ok(()),
                    Some(why) if row.holds_ignored => no(format!(
                        "Not removed: {why}. Move or delete them yourself first, then press c \
                         again."
                    )),
                    Some(why) => no(format!("Not removed: {why}.")),
                    None => Ok(()),
                }
            }
            Do::RowsRemove if self.act.removing.is_some() => {
                no("One removal at a time: this one is not over.")
            }
            Do::RowsRemove if self.can_go().is_empty() => {
                no("No worktree can go: each line says why it stays.")
            }
            Do::RowIgnore | Do::RowRestore => {
                let row = self.act.projects.projects.get(self.act.project_row);
                let row = row.ok_or("No project is selected.")?;
                match (what, row.ignored) {
                    (Do::RowIgnore, true) => no(format!("{} is ignored already.", row.name)),
                    (Do::RowRestore, false) => no(format!("{} is not ignored.", row.name)),
                    _ => Ok(()),
                }
            }
            Do::New => match self.connection {
                Connection::Online => Ok(()),
                _ => no("Not connected to the daemon yet: try again in a moment."),
            },
            // The settings: the daemon says what may change, and when.
            Do::Link | Do::Ignore | Do::Tune => self.agent_here().map(drop),
            Do::Unlink => {
                let agent = self.agent_here()?;
                if agent.place == Place::Own && agent.role_source.is_none() {
                    return no(format!("{} is on its own already.", Self::name(agent)));
                }
                Ok(())
            }
            Do::Fresh => self.can_fresh(),
            Do::TellRole => {
                let told = self.agent_here()?.role_notice.as_ref();
                match told {
                    Some(notice) if notice.state == NoticeState::Waiting => Ok(()),
                    _ => no("No role waits to be told to this session."),
                }
            }
            Do::SendReports => {
                let report = self.agent_here()?.report.as_ref();
                match report {
                    Some(report) if report.held.is_some() => Ok(()),
                    _ => no("volee holds no report for this agent."),
                }
            }
            Do::Again if !self.snapshot.looks_again => no(volee_proto::rpc::older_daemon()),
            Do::Again if self.snapshot.again.is_empty() => {
                no("Nothing to resume: no agent was cut.")
            }
            Do::Write => self.can_write(self.agent_here()?),
            Do::NotWaiting => {
                if self.on_the_inbox()
                    && let Some(item) = self.inbox_item()
                    && !self.can_aside(&item)
                {
                    return no(item.not_aside());
                }
                let agent = self.agent_here()?;
                if self.may_set_aside(agent).is_none() {
                    let name = Self::name(agent);
                    return no(format!(
                        "Nothing to set aside: only what volee guesses, or what {name} asked \
                         before its session ended."
                    ));
                }
                Ok(())
            }
            Do::Rename => match self.selected_mission().map(|name| self.card(name)) {
                _ if self.lead_to_name().is_some() => Ok(()),
                Some(Some(_)) => Ok(()),
                Some(None) => no("This mission is closed: `volee mission rename` names it."),
                None => no(format!(
                    "{} names a lead or a mission: select a lead, a coordinator or one of its \
                     workers.",
                    crate::leader::sequence(crate::leader::Act::Rename)
                )),
            },
            Do::CloseMission => self
                .closable()
                .map(drop)
                .map_err(|(_, lines)| lines.join(" ")),
            Do::EndAgent => {
                let agent = self.agent_here()?;
                if !agent.alive {
                    return no(format!("{} has ended already.", Self::name(agent)));
                }
                Ok(())
            }
            Do::Projects | Do::RowsRemove | Do::RowsClean | Do::Again => Ok(()),
            Do::Setup => match self.host {
                Some(_) => Ok(()),
                None => no("The setup is not available here."),
            },
            Do::Demo => {
                if self.demo.is_some() || !self.snapshot.agents.is_empty() {
                    return no("The demo is offered while no session is open.");
                }
                Ok(())
            }
            Do::Hidden => {
                if self.hidden() == 0 && !self.show_hidden {
                    return no("Nothing is hidden.");
                }
                Ok(())
            }
            Do::NewAction
            | Do::StartAction
            | Do::ReadResult
            | Do::Number
            | Do::Release
            | Do::CloseReleased => self.can_on_actions(what),
            Do::ZoomIn => self.can_zoom(true),
            Do::ZoomOut => self.can_zoom(false),
            Do::Filter => {
                if self.snapshot.agents.is_empty() {
                    return no("There is no agent to filter yet.");
                }
                Ok(())
            }
            Do::Tab => {
                if self.shape != Shape::Tree {
                    return no(if self.drawer().is_some() {
                        "The tabs are those of the tree: esc, then v goes there."
                    } else {
                        "The tabs are those of the tree: v goes there."
                    });
                }
                if self.drawer().is_some() || crate::act::draw::takes_view(self) {
                    return no("esc goes back to the tree first.");
                }
                if self.has_tabs() {
                    return Ok(());
                }
                no(
                    "] and [ go from a lead to the next: the tree has a tab per lead from two leads on.",
                )
            }
            Do::Sort => match (self.shape, self.drawer()) {
                (Shape::Tree, Some(_)) => {
                    no("Only the list sorts: esc, then v turns the tree into it.")
                }
                (Shape::Tree, None) => no("Only the list sorts: v turns the tree into it."),
                // Behind a window, the rows would move unseen.
                (Shape::List, None) if self.act.mode == Mode::None => Ok(()),
                (Shape::List, _) => no("The list sorts, not this window: esc goes back."),
            },
        }
    }

    /// [`App::can`], for the key pressed on this screen: the lists of Journal
    /// and Worktrees have keys of their own.
    pub(crate) fn can_press(&self, what: Do) -> Result<(), String> {
        // The birds have the keys, over any window: theirs is the one chosen.
        if self.aviary.on {
            return self.can(what);
        }
        if self.talking() && what.needs_the_agent_in_front() {
            return no("These messages are only read here: tab goes back to what waits for you.");
        }
        if self.on_a_list() && what.needs_the_agent_in_front() {
            return no(format!(
                "Not from the list of {}: esc goes back to the agents.",
                self.named()
            ));
        }
        if !self.on_a_list() && what.needs_a_worktree_in_front() {
            return no("tab goes to the list of worktrees first.");
        }
        self.can(what)
    }

    /// The keys of `keys` that can be pressed now, in their order.
    pub(crate) fn offered<'a>(&self, keys: &[(&'a str, Do)]) -> Vec<&'a str> {
        keys.iter()
            .filter(|(_, what)| self.can_press(*what).is_ok())
            // A key that moves fails every screen that still writes the old one.
            .inspect(|(label, what)| {
                debug_assert!(
                    what.names(label),
                    "the label {label:?} does not start with a key of {what:?}"
                );
            })
            .map(|(key, _)| *key)
            .collect()
    }

    /// [`App::offered`] on one line of `width` columns: what does not fit is
    /// left out whole, the last ones first.
    pub(crate) fn key_line(&self, keys: &[(&str, Do)], gap: &str, width: u16) -> String {
        let mut offered = self.offered(keys);
        while offered.len() > 1 && offered.join(gap).width() > usize::from(width) {
            offered.pop();
        }
        offered.join(gap)
    }

    /// Says `why` until the next key: in the bottom line, or in a window when
    /// the line would cut it.
    pub(crate) fn say(&mut self, why: String) {
        // The badge of the mode and its margins.
        const BADGE: usize = 15;
        if self.width > 0 && why.width() + BADGE > usize::from(self.width) {
            self.overlay = Some(Overlay::Told(Report {
                title: "not now".to_owned(),
                lines: vec![why],
            }));
        } else {
            self.note = Some(why);
        }
    }

    /// Whether the arrows and letters are those of Journal, Worktrees or
    /// History: the list covers the agents, and a letter of an agent would act
    /// on one the person does not see.
    pub(crate) fn on_a_list(&self) -> bool {
        self.zone == Zone::View
            && (matches!(
                self.drawer(),
                Some(Drawer::Journal | Drawer::Worktrees | Drawer::History)
            ) || self.talking())
            && self.open_work_of().is_none()
    }

    /// The session whose work is on screen, under its merge or fix window too.
    fn open_work_of(&self) -> Option<&str> {
        match &self.act.mode {
            Mode::Work(session) | Mode::Merge { session, .. } | Mode::Fix { session, .. } => {
                Some(session)
            }
            _ => None,
        }
    }

    /// Whether `agent` runs, or can be shown all the same.
    pub(crate) fn has_a_screen(agent: &UiAgent) -> bool {
        agent.alive || agent.background || agent.preparation.is_some()
    }

    /// The agent the keys act on: the one whose work is open, else the
    /// selection.
    pub(crate) fn acted_on(&self) -> Option<&UiAgent> {
        if let Some(session) = self.open_work_of() {
            return self.agent(session);
        }
        match &self.act.mode {
            Mode::Next(next) => self.agent(&next.session),
            // An opinion has a line of its own.
            _ if self.on_the_inbox() => {
                let session = self.whose_line(self.selected.as_deref()?)?;
                self.agent(&session)
            }
            _ => self.selected_agent(),
        }
    }

    pub(crate) fn agent_here(&self) -> Result<&UiAgent, String> {
        if self.selected.as_deref() == Some(CLOSED) && !self.reading_work() {
            return no("These missions are closed: select an agent.");
        }
        if self
            .selected
            .as_deref()
            .and_then(crate::rows::heads)
            .is_some()
            && !self.reading_work()
        {
            return no("This is a heading: select an agent.");
        }
        if let Some(node) = self.selected_agent().filter(|_| !self.reading_work())
            && crate::missions::facts::is_node(node)
        {
            let title = self.title(node);
            return no(if self.under(&node.session_id).is_empty() {
                format!("{title} has no agent now.")
            } else {
                format!("{title} is a mission: select one of its agents.")
            });
        }
        self.acted_on()
            // « For you » has lines of agents that ended and left the list.
            .filter(|agent| {
                self.reading_work()
                    // Kept on screen by the filter for one under it, too.
                    || self.stands(agent)
                    || self.on_the_inbox() && self.inbox_item().is_some()
            })
            .ok_or_else(|| "No agent is selected.".to_owned())
    }

    fn finished_here(&self) -> Result<&UiAgent, String> {
        let agent = self.agent_here()?;
        if self.reading_work() || self.status(agent) == Status::Finished {
            return Ok(agent);
        }
        let name = Self::name(agent);
        no(if agent.changes.is_some_and(|c| c.merged) {
            format!("The work of {name} is merged.")
        } else {
            format!("{name} has no finished work to read.")
        })
    }

    pub(crate) fn an_editor(&self) -> Result<(), String> {
        if self.act.settings.editors.is_empty() {
            return no("No editor is known yet: the daemon did not answer.");
        }
        Ok(())
    }

    pub(crate) fn reading_work(&self) -> bool {
        self.open_work_of().is_some()
    }

    /// The base the open work was read against.
    /// Whether `d` shows something over the conversation of `agent`.
    pub(crate) fn has_a_diff(&self, agent: &UiAgent) -> Result<(), String> {
        if matches!(self.connection, Connection::Offline(_)) {
            return no(UNREACHABLE);
        }
        Self::changes(agent, agent.base.as_deref())
    }

    /// Whether `agent` changed something against `base`.
    fn changes(agent: &UiAgent, base: Option<&str>) -> Result<(), String> {
        let name = Self::name(agent);
        let Some(base) = base else {
            return no(format!("No base branch is known for {name}: no diff."));
        };
        match agent.changes {
            // A squash merge leaves its commits ahead of the base.
            Some(found) if found.merged && !found.dirty => {
                let into = crate::draw::merged_into(agent).unwrap_or(base);
                no(format!("{name} is merged into {into}: no diff is left."))
            }
            Some(found) if found.files > 0 || found.ahead > 0 || found.dirty => Ok(()),
            _ => no(format!("{name} has changed nothing against {base}.")),
        }
    }

    pub(crate) fn work_base(&self) -> Option<&str> {
        let session = self.open_work_of()?;
        let work = self.act.work.as_ref()?;
        (work.session_id == session).then_some(work.base.as_deref()?)
    }

    fn review_status(&self) -> Option<&str> {
        let session = &self.acted_on()?.session_id;
        let work = self.act.work.as_ref()?;
        (&work.session_id == session).then_some(work.review.status.as_str())
    }
}

#[cfg(test)]
mod tests {
    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::layout::Rect;
    use volee_proto::act::EditorInfo;

    use super::*;
    use crate::fixture::{NOW, snapshot};
    use crate::leader::{Entry, To};

    fn app(selected: &str) -> App {
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(snapshot());
        app.selected = Some(selected.to_owned());
        app.act.settings.editors = vec![EditorInfo {
            name: "nvim".to_owned(),
            run_in: volee_proto::act::RunIn::Pane,
        }];
        screen(&mut app);
        app
    }

    fn screen(app: &mut App) -> String {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 100, 30));
        crate::draw::draw(app, &mut buffer);
        (0..30)
            .map(|y| {
                (0..100)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn press(app: &mut App, keys: &str) -> Option<crate::app::Effect> {
        keys.chars().fold(None, |_, c| {
            app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE))
        })
    }

    #[test]
    fn a_key_that_cannot_act_is_not_shown_and_says_why_when_typed() {
        // (who is selected, the key, what the screen would call it, the reason)
        for (who, key, word, why) in [
            (
                "try-ratatui",
                "d",
                "d Diff",
                "has changed nothing against main",
            ),
            (
                "web-checkout",
                "m",
                "m merge",
                "has no finished work to read",
            ),
            ("web-checkout", "f", "f ask", "has no finished work to read"),
            ("web-checkout", "r", "r re", "has no finished work to read"),
            (
                "web-checkout",
                "y",
                "y allow",
                "Nothing here waits for an answer",
            ),
            ("api-orders", "a", "a always", "M opens the request"),
            // The mission of the one that asks.
            (
                "checkout",
                "y",
                "y allow",
                "M opens the requests of its agents.",
            ),
            ("web-checkout", "K", "K risk", "set on the open work"),
        ] {
            let mut app = app(who);
            app.now += crate::act::GUARD_MS;
            assert!(!screen(&mut app).contains(word), "{who}: {word} is shown");
            assert_eq!(press(&mut app, key), None, "{who}: {key}");
            let note = app.note.clone().unwrap_or_default();
            assert!(note.contains(why), "{who}, {key}: {note:?}");
            assert!(screen(&mut app).contains(why), "the bottom line says it");
        }
    }

    /// An agent that only its own terminal can be answered in waits too.
    #[test]
    fn a_key_that_answered_never_says_nothing_waits_of_one_who_does() {
        let mut app = app("api-orders");
        app.snapshot.decisions.clear();
        let agent = app.selected_agent().unwrap();
        assert!(app.status(agent).waits_for_you() && app.request().is_none());
        for key in ["y", "a", "t"] {
            assert_eq!(press(&mut app, key), None);
            assert_eq!(app.note.as_deref(), Some(READ_FIRST), "{key}");
        }
    }

    #[test]
    fn the_menu_shows_only_what_can_be_done_and_answers_for_the_rest() {
        let mut idle = app("try-ratatui");
        press(&mut idle, " ");
        assert!(
            !screen(&mut idle).contains("git…"),
            "nothing to diff or merge"
        );
        assert_eq!(press(&mut idle, "g"), None);
        assert!(idle.overlay.is_none());
        assert!(
            idle.note
                .as_ref()
                .is_some_and(|n| n.contains("changed nothing"))
        );

        let mut working = app("web-checkout");
        press(&mut working, " g");
        let shown = screen(&mut working);
        assert!(shown.contains("changes") && !shown.contains("merges the tip"));
        press(&mut working, "m");
        assert!(
            working
                .note
                .as_ref()
                .is_some_and(|n| n.contains("no finished work"))
        );

        let mut alone = app("try-ratatui");
        press(&mut alone, " a");
        let shown = screen(&mut alone);
        assert!(
            shown.contains("link…") && !shown.contains("unlink"),
            "{shown}"
        );
        press(&mut alone, "u");
        assert!(
            alone
                .note
                .as_ref()
                .is_some_and(|n| n.contains("on its own already"))
        );
    }

    #[test]
    fn an_ended_agent_has_no_screen_to_view() {
        let mut app = app("old-fix");
        app.show_hidden = true;
        assert!(!screen(&mut app).contains("↵ view"));
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.live.is_none());
        assert!(
            app.note
                .as_ref()
                .is_some_and(|n| n.contains("old-fix has ended"))
        );
    }

    #[test]
    fn the_lists_say_that_a_letter_of_an_agent_is_not_theirs() {
        let mut app = app("docs-api");
        press(&mut app, "J");
        assert!(!screen(&mut app).contains("d diff"));
        assert_eq!(press(&mut app, "d"), None);
        assert!(
            app.note
                .as_ref()
                .is_some_and(|n| n.contains("Not from the list of Journal"))
        );
        // The menu names the agent it applies to: it still acts from there.
        assert!(press(&mut app, " gd").is_some());
    }

    #[test]
    fn without_the_daemon_every_key_that_needs_it_says_so() {
        for keys in ["d", "p", "L", "P", "Z", " a"] {
            let mut app = app("docs-api");
            app.lost();
            assert_eq!(press(&mut app, keys), None, "{keys}");
            assert_eq!(app.note.as_deref(), Some(UNREACHABLE), "{keys}");
        }
    }

    #[test]
    fn a_reason_too_long_for_the_line_gets_a_window() {
        let mut app = app("docs-api");
        app.say("short".to_owned());
        assert_eq!(app.note.as_deref(), Some("short"));
        app.say("long ".repeat(30));
        assert!(matches!(app.overlay, Some(Overlay::Told(_))));
    }

    /// A lead that a filter keeps for one of its workers is on screen: what can be
    /// done with it, and why not, is what it is without the filter.
    #[test]
    fn who_is_kept_for_another_is_acted_on_like_the_others() {
        for session in ["lead-shop", "checkout"] {
            let whole = app(session);
            let mut sifted = app(session);
            sifted.sift("web-checkout".into());
            sifted.selected = Some(session.to_owned());
            let agent = sifted.selected_agent().unwrap();
            assert!(sifted.stands(agent) && !sifted.shown(agent), "{session}");
            for (_, _, what) in SHOWN {
                assert_eq!(sifted.can(*what), whole.can(*what), "{session} {what:?}");
            }
            press(&mut sifted, "L");
            let overlay = &sifted.overlay;
            assert!(matches!(overlay, Some(Overlay::Link(_))), "{overlay:?}");
        }
        // One that is not on screen is not acted on.
        let mut hidden = app("docs-api");
        hidden.filter = "web-checkout".into();
        let said = hidden.can(Do::Link);
        assert_eq!(said, Err("No agent is selected.".to_owned()));
    }

    /// Every key the panels and the windows write, with its action.
    const SHOWN: &[(char, &[&str], Do)] = &[
        ('d', &["d Diff", "d diff"], Do::Diff),
        ('r', &["r review"], Do::Review),
        ('f', &["f fix"], Do::Fix),
        ('m', &["m merge"], Do::Merge),
        ('e', &["e/E edit"], Do::Edit),
        ('K', &["K risk"], Do::Risk),
        ('L', &["L Link"], Do::Link),
        ('w', &["w Write", "w write"], Do::Write),
        ('x', &["x not waiting"], Do::NotWaiting),
        ('S', &["S settings"], Do::Tune),
        (']', &["] lead"], Do::Tab),
        (
            'o',
            &[
                "o Open its card",
                "o whole",
                " o detail",
                " o result",
                " o read",
            ],
            Do::Open,
        ),
        ('A', &["A to resume"], Do::Again),
        ('p', &["p view in"], Do::There),
        ('.', &[". show"], Do::Hidden),
        ('/', &["/ Filter"], Do::Filter),
        ('s', &["s most urgent first"], Do::Sort),
        ('Z', &["Z ignore"], Do::Ignore),
        ('+', &["+ zoom", "+ cards"], Do::ZoomIn),
        ('-', &["- overview", "- back"], Do::ZoomOut),
    ];

    /// Every session of the fixture, on every view, with and without the
    /// daemon.
    fn everywhere(mut visit: impl FnMut(&App, &str)) {
        let sessions: Vec<String> = snapshot()
            .agents
            .iter()
            .map(|agent| agent.session_id.clone())
            .collect();
        for session in &sessions {
            for view in ["", "v", "M", "J", "W"] {
                for lost in [false, true] {
                    let mut app = app(session);
                    app.show_hidden = true;
                    press(&mut app, view);
                    app.selected = Some(session.clone());
                    if lost {
                        app.lost();
                    }
                    app.now += 2 * crate::act::GUARD_MS;
                    screen(&mut app);
                    app.now += 2 * crate::act::GUARD_MS;
                    app.note = None;
                    visit(&app, &format!("{session}, view {view}, lost {lost}"));
                }
            }
        }
    }

    /// What was answered instead of acting.
    fn refusal(app: &App) -> Option<String> {
        match &app.overlay {
            Some(Overlay::Told(report)) => Some(report.lines.join(" ")),
            _ => app.note.clone(),
        }
    }

    #[test]
    fn a_key_on_screen_can_act_and_one_that_cannot_answers_everywhere() {
        let (mut shown, mut refused) = (0, 0);
        everywhere(|app, place| {
            for (key, words, what) in SHOWN {
                let mut app = app.clone();
                // A list of worktrees has its own `d`, `e` and `Z`.
                let what = match key {
                    'd' if app.drawn(Drawer::Worktrees) => &Do::RowDiff,
                    'e' if app.drawn(Drawer::Worktrees) => &Do::RowEdit,
                    'Z' if app.drawn(Drawer::Worktrees) => &Do::RowsClean,
                    's' if app.drawn(Drawer::Worktrees) => &Do::RowAside,
                    _ => what,
                };
                let text = screen(&mut app);
                let can = app.can_press(*what);
                if words.iter().any(|word| text.contains(word)) {
                    shown += 1;
                    assert!(can.is_ok(), "{place}: {key} is shown: {can:?}");
                }
                // `p` looks for the pane before it says that there is none.
                let looks = *key == 'p' && !matches!(app.connection, Connection::Offline(_));
                if let Err(why) = can
                    && !looks
                {
                    refused += 1;
                    assert_eq!(press(&mut app, &key.to_string()), None, "{place}: {key}");
                    let said = refusal(&app);
                    assert!(
                        said.as_ref()
                            .is_some_and(|said| *said == why || *key == 'r'),
                        "{place}: {key} says {said:?}, not {why:?}"
                    );
                }
            }
        });
        // The answers are in Messages only.
        assert!(shown > 60 && refused > 100, "{shown} {refused}");
    }

    #[test]
    fn every_line_of_the_menu_acts_or_says_why_everywhere() {
        fn lines(entries: &'static [Entry], path: &str, all: &mut Vec<(String, &'static Entry)>) {
            for entry in entries {
                let path = format!("{path}{}", entry.key);
                if let To::Group(inner) = entry.to {
                    lines(inner, &path, all);
                }
                all.push((path, entry));
            }
        }
        let mut all = Vec::new();
        lines(crate::leader::ROOT, "", &mut all);
        everywhere(|app, place| {
            for (path, entry) in &all {
                let mut app = app.clone();
                press(&mut app, " ");
                let (parents, last) = path.split_at(path.len() - 1);
                press(&mut app, parents);
                // A group with nothing to do does not open.
                let Some(Overlay::Leader(open)) = app.overlay.clone() else {
                    assert!(entry.offered(&app).is_err(), "{place}: {path}");
                    continue;
                };
                assert_eq!(open.len(), parents.len());
                let written = screen(&mut app).contains(entry.said(&app).1);
                assert_eq!(written, entry.offered(&app).is_ok(), "{place}: {path}");
                if let Err(why) = entry.offered(&app) {
                    assert_eq!(press(&mut app, last), None, "{place}: {path}");
                    let said = refusal(&app).unwrap_or_default();
                    assert!(
                        said.contains(&why) || *path == "ac",
                        "{place}: {path} says {said:?}, not {why:?}"
                    );
                    assert!(!said.is_empty(), "{place}: {path}");
                }
            }
        });
    }

    /// The words the help has for an action: they stand on one line, whose
    /// first columns name a key of that action.
    const HELPED: &[(&str, Do)] = &[
        ("read the agent here", Do::View),
        ("in your multiplexer", Do::There),
        ("its request, work or card", Do::Open),
        ("review window (inside", Do::Diff),
        ("r: a review", Do::Review),
        ("fix; merge", Do::Fix),
        ("; merge;", Do::Merge),
        ("risk: again", Do::Risk),
        ("editor: the file", Do::Edit),
        ("write; link", Do::Write),
        ("link; resume", Do::Link),
        ("resume the cut", Do::Again),
        ("not waiting for me", Do::NotWaiting),
        ("ignore a project", Do::Ignore),
        ("list them", Do::Projects),
        ("S: of the agent", Do::Tune),
        ("sort the list", Do::Sort),
        ("next lead", Do::Tab),
        ("closer", Do::ZoomIn),
        ("closer, whole", Do::ZoomOut),
        ("show ended sessions", Do::Hidden),
        ("sessions; filter", Do::Filter),
        ("Worktrees: remove", Do::RowRemove),
        ("remove, all;", Do::RowsRemove),
        ("set aside what none took", Do::RowAside),
        ("free its builds", Do::RowClean),
        ("free its builds, all", Do::RowsClean),
        ("its setup", Do::RowPrepare),
        ("its whole result", Do::ReadResult),
        ("start it", Do::StartAction),
        ("one more;", Do::NewAction),
        ("its version", Do::Number),
        ("close once out", Do::CloseReleased),
    ];

    /// Over the Journal and over History the list covers the agents: a letter
    /// of an agent merges, sets aside, opens or sends nothing there, on work
    /// that is finished as on a wait volee guessed. It says how to get there.
    #[test]
    fn a_letter_of_an_agent_does_nothing_over_the_journal_nor_over_history() {
        let guessed = "api-orders";
        let waiting = || {
            let mut next = snapshot();
            let agent = next.agents.iter_mut().find(|a| a.session_id == guessed);
            let agent = agent.unwrap();
            agent.state = Some(volee_core::AgentState::Idle);
            agent.waits_for_person = Some(volee_proto::ui::WaitsForPerson {
                since: NOW - 60_000,
                why: "your go to publish".to_owned(),
                declared: false,
            });
            next.decisions.retain(|d| d.session_id != guessed);
            next
        };
        let on = |session: &str, view: &str| {
            let mut app = app(session);
            app.take(waiting());
            press(&mut app, view);
            app.selected = Some(session.to_owned());
            app.now += 2 * crate::act::GUARD_MS;
            screen(&mut app);
            app.now += 2 * crate::act::GUARD_MS;
            app.note = None;
            app
        };
        // In front of the agents, the same letters do act.
        assert!(
            press(&mut on(guessed, ""), "x").is_some(),
            "x sets it aside"
        );
        assert!(press(&mut on("docs-api", ""), "d").is_some(), "d reads it");
        assert!(press(&mut on("docs-api", ""), "m").is_some(), "m opens it");
        for (view, name) in [("J", "Journal"), ("H", "History")] {
            for session in [guessed, "docs-api"] {
                for letter in "mxdrfweE".chars() {
                    let mut app = on(session, view);
                    let effect = press(&mut app, &letter.to_string());
                    let place = format!("{letter} on {session} over {name}");
                    assert!(effect.is_none(), "{place}: {effect:?}");
                    assert!(matches!(app.act.mode, Mode::None), "{place}");
                    let said = refusal(&app).unwrap_or_default();
                    let sentence = format!("Not from the list of {name}");
                    assert!(said.contains(&sentence), "{place}: {said}");
                    assert_eq!(app.drawer().map(Drawer::name), Some(name), "{place}");
                }
                // `o` opens nothing either.
                let mut app = on(session, view);
                assert!(press(&mut app, "o").is_none(), "o over {name}");
                assert!(matches!(app.act.mode, Mode::None), "o over {name}");
            }
        }
    }

    #[test]
    fn a_label_on_screen_starts_with_a_key_of_its_action() {
        for (key, labels, what) in SHOWN {
            assert!(
                what.keys().iter().any(|written| written.starts_with(*key)),
                "{key} is pressed for {what:?}, whose labels may only name {:?}",
                what.keys()
            );
            for label in *labels {
                assert!(what.names(label.trim_start()), "{label:?} for {what:?}");
            }
        }
    }

    #[test]
    fn the_help_names_each_action_beside_its_key() {
        let lines = crate::draw::windows::help_lines();
        // Wider, a line is cut in a terminal of 80 columns.
        for (line, _) in &lines {
            assert!(line.chars().count() <= 64, "{line}");
        }
        for (words, what) in HELPED {
            let on: Vec<&str> = lines
                .iter()
                .map(|(line, _)| line.as_str())
                .filter(|line| line.contains(words))
                .collect();
            assert_eq!(on.len(), 1, "{words:?} stands on {on:?}");
            let column: String = on[0].chars().take(15).collect();
            let named = column
                .split_whitespace()
                .any(|key| what.keys().contains(&key));
            assert!(
                named,
                "{:?} are not beside {words:?}: {}",
                what.keys(),
                on[0]
            );
        }
    }

    #[test]
    fn the_help_keeps_every_key() {
        let mut app = app("try-ratatui");
        press(&mut app, "?");
        screen(&mut app);
        press(&mut app, "jjjjjjj");
        let shown = screen(&mut app);
        assert!(shown.contains("diff") && shown.contains("merge"), "{shown}");
    }
}
