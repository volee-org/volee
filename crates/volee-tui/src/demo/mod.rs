//! The demo: the interface on an invented machine. The same screens and keys
//! as the real thing; what a key would ask of the daemon or of a multiplexer
//! changes the invented state in memory, and nothing else happens. No daemon,
//! no Claude Code, no file, no quota, and nothing moves on its own.

mod film;
mod scene;
mod tune;
mod work;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::act::{Acted, Decision, JournalLine, WorkView, WorktreeList, WorktreeRow};
use volee_proto::letters::{Letter, LetterSent, LetterState};
use volee_proto::tune::Busy;
use volee_proto::ui::{MissionCard, Place, Snapshot, UiAgent};

use crate::act::{Call, Open, Reply};
use crate::app::{App, Effect, Overlay, Report};
use crate::draw::put;
use crate::end::Target;
use crate::launch::{Kind, Request};
use crate::theme::{self, fg};

/// What the demo remembers beside the snapshot: what the daemon would.
#[derive(Clone, Debug, Default)]
pub(crate) struct Demo {
    /// Newest first.
    journal: Vec<JournalLine>,
    works: BTreeMap<String, WorkView>,
    worktrees: Vec<WorktreeRow>,
    /// The files of the invented change that were marked read, by their path.
    read: std::collections::BTreeSet<String>,
    /// The remarks written on it.
    remarks: Vec<volee_proto::change::Remark>,
}

#[cfg(test)]
pub(crate) fn night(now: i64) -> crate::aviary::Reel {
    film::film(now)
}

/// The demo interface, opened at `now`.
pub(crate) fn app(command: &str, now: i64) -> App {
    let mut app = App::new(command);
    app.now = now;
    app.launching = scene::launching();
    app.act.settings = scene::settings();
    app.demo = Some(Box::new(Demo {
        journal: scene::journal(now),
        works: scene::works(),
        worktrees: scene::worktrees(),
        read: std::collections::BTreeSet::new(),
        remarks: Vec::new(),
    }));
    app.take(scene::snapshot(now));
    app
}

/// The two lines under the tree that say what to look at, where it is free.
pub(crate) fn notes(app: &App, buffer: &mut Buffer, inside: Rect) {
    if app.demo.is_none() || inside.height < 4 {
        return;
    }
    let finished = app.agent("docs-fix").is_some_and(|a| a.finished);
    let mut lines = vec!["A mission is one line while one agent does it: + shows its actions."];
    if finished {
        lines.push("docs-fix is finished: select it and press o to read it.");
    }
    let top = inside.bottom() - 3;
    let free = (top..inside.bottom())
        .all(|y| (inside.x..inside.right()).all(|x| buffer[(x, y)].symbol() == " "));
    if !free {
        return;
    }
    for (row, line) in lines.iter().enumerate() {
        let y = top + u16::try_from(row).unwrap_or(0);
        let width = inside.width.saturating_sub(4);
        put(buffer, inside.x + 2, y, width, line, fg(theme::DIM));
    }
}

/// The daemon took what the person sent.
fn taken() -> Acted {
    Acted {
        ok: true,
        message: String::new(),
    }
}

impl App {
    /// The demo closes a mission as the plan says, and writes nothing.
    fn closed(&mut self, plan: &crate::close::Plan, summary: &str) -> String {
        let (closed, summary) = (plan.mission.clone(), summary.to_owned());
        let stopped: Vec<String> = plan.stop.iter().map(|s| s.session.clone()).collect();
        let gone: Vec<std::path::PathBuf> = plan.tidy.iter().map(|t| t.path.clone()).collect();
        let now = self.now;
        self.changed(|snapshot, _| {
            let of_it = |a: &&UiAgent| a.mission.as_deref() == Some(closed.as_str());
            let agents: Vec<&UiAgent> = snapshot.agents.iter().filter(of_it).collect();
            let history = volee_proto::history::Closed {
                repos: agents
                    .iter()
                    .filter_map(|a| a.repo.clone())
                    .take(1)
                    .collect(),
                by: agents.iter().map(|a| Self::name(a)).collect(),
                ..volee_proto::history::Closed::default()
            };
            for mission in snapshot.missions.iter_mut().filter(|m| m.name == closed) {
                mission.closed_on = Some("today".to_owned());
                mission.closed_at = Some(now);
                mission.summary = Some(summary.clone());
                mission.history = Some(history.clone());
            }
            // The newest first, after the open ones.
            snapshot
                .missions
                .sort_by_key(|m| std::cmp::Reverse(m.closed_at.unwrap_or(i64::MAX)));
            for agent in &mut snapshot.agents {
                if agent.mission.as_deref() == Some(closed.as_str()) {
                    agent.alive = agent.alive && !stopped.contains(&agent.session_id);
                    agent.kept = false;
                }
            }
        });
        if let Some(demo) = &mut self.demo {
            demo.worktrees.retain(|row| !gone.contains(&row.path));
            for row in &mut demo.worktrees {
                row.mission.take_if(|mission| *mission == plan.mission);
            }
        }
        let report = plan.expected();
        crate::close::Report {
            dry_run: false,
            ..report
        }
        .lines()
        .join("\n")
    }

    /// What closing `mission` would do, on the invented machine.
    fn would_close(&self, mission: &str) -> Option<Result<crate::close::Plan, Vec<String>>> {
        let rows = self.demo.as_ref().map(|d| d.worktrees.clone())?;
        // Every invented session has a pane found for sure.
        let find = |_: &UiAgent| {
            Ok(Target::Pane {
                multiplexer: "tmux",
                pid: 0,
            })
        };
        let inspect = |_: &WorktreeRow| volee_git::sensitive::Sensitive::default();
        let machine = crate::close::Machine {
            rows: &rows,
            find: &find,
            inspect: &inspect,
        };
        Some(crate::close::plan(
            &self.snapshot,
            mission,
            None,
            &machine,
            &[],
        ))
    }

    /// In the demo, carries out what a key asked for and leaves only `q` to
    /// the loop. Elsewhere, hands the effect on.
    pub(crate) fn played(&mut self, effect: Option<Effect>) -> Option<Effect> {
        if self.demo.is_none() {
            return effect;
        }
        let mut next = effect;
        while let Some(effect) = next.take() {
            next = match effect {
                Effect::Quit => return Some(Effect::Quit),
                Effect::Call(call) => self.answer(call),
                Effect::View(session) | Effect::See(session) | Effect::Where(session) => {
                    self.screen_of(&session);
                    None
                }
                Effect::Launch(request) => self.launched(&request),
                Effect::CheckEnd(session) => {
                    // Every invented session has a pane found for sure.
                    let there = Target::Pane {
                        multiplexer: "tmux",
                        pid: 0,
                    };
                    self.can_end(session, Ok(there));
                    None
                }
                Effect::End(session, _) => self.ended(&session),
                Effect::PlanClose(mission) => {
                    let found = self.would_close(&mission)?;
                    self.can_close(&mission, found)
                }
                Effect::PlanOver(asked, missions) => {
                    let look = |mission: String| {
                        let found = self.would_close(&mission)?;
                        Some((mission, found))
                    };
                    let found = missions.into_iter().filter_map(look).collect();
                    self.can_close_over(asked, found);
                    None
                }
                Effect::CloseOver(plans, _) => {
                    let said: Vec<String> = plans.iter().map(|p| self.closed(p, "")).collect();
                    self.done("close", said.join("\n"))
                }
                Effect::Close(plan, summary) => {
                    let said = self.closed(&plan, &summary);
                    self.done("close", said)
                }
                Effect::Prepare(ask) => {
                    self.prepares(ask);
                    None
                }
                Effect::Open(open) => {
                    self.says(
                        "open",
                        &[match open {
                            Open::Diff { .. } => "Here volee opens your diff tool on the worktree.",
                            Open::Editor(_) => "Here volee opens your editor on the file.",
                        }],
                    );
                    None
                }
                Effect::Copy(_) => {
                    self.says("copy", &["Here volee puts the link in your clipboard."]);
                    None
                }
                Effect::Look(_) => {
                    self.says("open", &["Here volee opens the page or the file it shows."]);
                    None
                }
                // Changed on screen, and nowhere else.
                Effect::Setting(_) => self.setting_said(&Acted {
                    ok: true,
                    message: String::new(),
                }),
                Effect::Practice(ask) => {
                    crate::settings::practice::pretend(&mut self.snapshot.practice, ask);
                    None
                }
                // Passed on its own screen, and nowhere else.
                Effect::SkipLanguage => {
                    if let Some(language) = &mut self.snapshot.language {
                        language.asked = volee_proto::language::Asked::Skipped;
                    }
                    None
                }
                // The demo writes nothing: a theme tried here is not kept.
                // No invented agent was cut.
                Effect::Again(..)
                | Effect::ForAction(_)
                | Effect::Beside(_)
                | Effect::Relay(_)
                | Effect::Tool(_)
                | Effect::ToTool(_)
                | Effect::Demo
                | Effect::KeepLook(_)
                | Effect::KeepBirds(_)
                | Effect::KeepSound(_)
                | Effect::KeepWait(_)
                | Effect::PlaySound { .. }
                | Effect::Setup(_)
                | Effect::UpdateConnection
                | Effect::KeepConnection
                | Effect::Terminal(..) => None,
            };
        }
        self.arm();
        None
    }

    /// What would prepare an invented project. Nothing runs and nothing is kept.
    fn prepares(&mut self, ask: crate::prepare::Ask) {
        use crate::prepare::{Ask, Said};
        let said = match ask {
            Ask::Look(params) => Said::Seen(Box::new(scene::proposal(params.repo))),
            Ask::Choose(params) if params.never => Said::Done(Acted {
                ok: true,
                message: "Never prepared (demo: nothing is kept).".to_owned(),
            }),
            Ask::Choose(_) => Said::Done(Acted {
                ok: true,
                message: "Each new worktree would get this before its agent (demo: nothing runs)."
                    .to_owned(),
            }),
            // No invented agent waits for its worktree.
            Ask::GoOn { .. } | Ask::Stop(_) | Ask::GiveUp(_) => return,
        };
        self.prepare_said(Ok(said));
    }

    fn says(&mut self, title: &str, lines: &[&str]) {
        self.overlay = Some(Overlay::Told(Report {
            title: title.to_owned(),
            lines: lines.iter().map(|&line| line.to_owned()).collect(),
        }));
    }

    /// `↵`: an invented screen of the agent, in a window.
    fn screen_of(&mut self, session: &str) {
        self.live = None;
        let Some(agent) = self.agent(session) else {
            return;
        };
        let name = Self::name(agent);
        let doing = agent.doing.clone().unwrap_or_else(|| "Ready.".to_owned());
        let task = scene::task_of(session);
        let back = self.back_key();
        self.says(
            &format!("view · {name}"),
            &[
                &format!("> {task}"),
                "",
                &format!("⏺ {doing}"),
                "",
                &format!(
                    "In volee this is the agent's own screen, live: i writes to it, {back} stops \
                     writing."
                ),
            ],
        );
    }

    /// Takes the snapshot as changed by `change`, as the daemon would send it.
    fn changed(&mut self, change: impl FnOnce(&mut Snapshot, i64)) -> Option<Effect> {
        let mut snapshot = self.snapshot.clone();
        snapshot.revision += 1;
        change(&mut snapshot, self.now);
        volee_proto::plumage::dress(&mut snapshot);
        self.take(snapshot)
    }

    fn noted(&mut self, session: &str, kind: &str, message: String) {
        let repo = self.agent(session).and_then(|a| a.repo.clone());
        let branch = self.agent(session).and_then(|a| a.branch.clone());
        let now = self.now;
        if let Some(demo) = &mut self.demo {
            let id = demo.journal.iter().map(|l| l.id).max().unwrap_or(0) + 1;
            demo.journal.insert(
                0,
                JournalLine {
                    id,
                    at: now,
                    repo: scene::path(repo.as_deref().unwrap_or("api")),
                    branch: branch.unwrap_or_default(),
                    kind: kind.to_owned(),
                    ok: true,
                    automatic: false,
                    message,
                },
            );
        }
    }

    fn done(&mut self, title: &'static str, message: String) -> Option<Effect> {
        self.reply(Reply::Acted {
            title,
            acted: Acted { ok: true, message },
        })
    }

    fn work(&mut self, session: &str) -> Option<&mut WorkView> {
        self.demo.as_mut()?.works.get_mut(session)
    }

    /// What the daemon would answer.
    #[allow(clippy::too_many_lines)] // One arm per call.
    fn answer(&mut self, call: Call) -> Option<Effect> {
        match call {
            Call::Decide(id, decision) => {
                let next = self.decided(&id, decision);
                self.answer_said(&id, &taken());
                next
            }
            Call::Opinion(answer) => {
                let gone = answer.id;
                let next = self.changed(|now, _| now.opinions.retain(|card| card.id != gone));
                let line = crate::messages::opinion_numbered(gone);
                self.answer_said(&line, &taken());
                next
            }
            Call::OpinionAside(id) => {
                self.changed(|now, _| now.opinions.retain(|card| card.id != id))
            }
            // Nothing runs out in the demo.
            Call::Extend(_)
            | Call::Projects
            | Call::TakeBack(..)
            | Call::LeaveEnded(_)
            // No invented launch waits, and the daemon is asked nothing.
            | Call::Beside(_)
            | Call::Judge(_)
            | Call::ExplainFollow(_) => None,
            Call::TuneCancel(session) => {
                let moved = self.changed(|snapshot, _| {
                    if let Some(agent) = find(snapshot, &session) {
                        agent.change = None;
                    }
                });
                let acted = Acted {
                    ok: true,
                    message: "Demo: the change is let go.".to_owned(),
                };
                self.reply(Reply::Tuned(session, acted)).or(moved)
            }
            Call::NotWaiting(session, _) => self.changed(|snapshot, _| {
                if let Some(agent) = find(snapshot, &session) {
                    agent.waits_for_person = None;
                }
            }),
            Call::Work(session) => {
                let work = self.work(&session)?.clone();
                self.reply(Reply::Work(Box::new(work)))
            }
            Call::MergeRead(session) => {
                let work = self.work(&session)?.clone();
                self.reply(Reply::MergeWork(Box::new(work)))
            }
            Call::Review(session) => {
                let review = scene::review();
                self.work(&session)?.review = review.clone();
                self.reply(Reply::Review(session, review))
            }
            Call::Merge(session, ..) => self.merged(&session),
            Call::Fix(session, text) => {
                let name = self.agent(&session).map(Self::name)?;
                self.noted(&session, "fix", format!("Asked {name}: {text}"));
                let moved = self.changed(|snapshot, now| {
                    if let Some(agent) = find(snapshot, &session) {
                        agent.finished = false;
                        agent.state = Some(AgentState::Working);
                        agent.since = Some(now);
                        let doing = Some("Reading the fix request".to_owned());
                        scene::starts(agent, doing, now);
                    }
                });
                if let Some(work) = self.work(&session) {
                    work.mergeable = false;
                }
                let done = self.done("fix request", format!("Sent to {name}."));
                done.or(moved)
            }
            Call::Risk(session, level) => {
                if let Some(risk) = self.work(&session).and_then(|w| w.risk.as_mut()) {
                    risk.overridden = level.is_some();
                    risk.level = level.unwrap_or_else(|| risk.computed.clone());
                }
                self.done("risk", String::new())
            }
            Call::Link(session, role, _) => {
                let said = role.words();
                let moved = self.changed(|snapshot, _| {
                    if let Some(agent) = find(snapshot, &session) {
                        agent.parent = None;
                        agent.role_source = Some(volee_proto::roles::RoleSource::Linked);
                        agent.place = match &role {
                            volee_proto::roles::Role::Lead => Place::Lead,
                            volee_proto::roles::Role::Coordinator { .. } => Place::Mission,
                            volee_proto::roles::Role::Worker { .. } => Place::Worker,
                            volee_proto::roles::Role::Alone => Place::Own,
                        };
                    }
                });
                let done = self.done("link", format!("Linked: {said}."));
                done.or(moved)
            }
            Call::SendReports(_) => self.done(
                "send held reports",
                "Sent (demo: nothing is sent).".to_owned(),
            ),
            Call::Fresh(..) => self.done(
                "a fresh conversation",
                "Asked (demo: nothing is replaced).".to_owned(),
            ),
            Call::TellRole(_) => self.done(
                "tell its role",
                "Told on its socket (demo: nothing is sent).".to_owned(),
            ),
            Call::Write(session, text, key) => {
                let letter = Letter {
                    id: self.now,
                    session_id: session.clone(),
                    text,
                    state: LetterState::Arrived,
                    created_at: self.now,
                    via: Some("demo: nothing is sent".to_owned()),
                    ..Letter::default()
                };
                let shown = letter.clone();
                let moved = self.changed(|snapshot, _| {
                    if let Some(agent) = find(snapshot, &session) {
                        agent.letter = Some(shown);
                    }
                });
                let sent = LetterSent {
                    letter: Some(letter),
                    refused: None,
                };
                self.reply(Reply::Letter(session, key, Ok(sent))).or(moved)
            }
            Call::Journal => {
                let journal = self.demo.as_ref()?.journal.clone();
                self.reply(Reply::Journal(journal))
            }
            Call::Tails(_) => self.reply(Reply::Tails(Ok(volee_proto::output::Tails::default()))),
            Call::Output(asked) => {
                let read = scene::output(self.now, asked.from.is_some());
                self.reply(Reply::Output(asked.session, asked.id, Ok(read)))
            }
            // Every finished work of the demo is read as the same invented change.
            Call::ChangeTree(asked) => {
                let mut tree = Box::new(crate::review::sample::tree());
                let read = self.demo.as_ref().map(|demo| &demo.read);
                crate::review::sample::mark(&mut tree, |path| {
                    read.is_some_and(|read| read.contains(path))
                });
                self.reply(Reply::ChangeTree(asked.session_id, Ok(tree)))
            }
            // An approval is kept nowhere in the demo: it says what volee would.
            Call::Approve(asked) => {
                let approved = volee_proto::change::Approved {
                    approval: volee_proto::change::Approval {
                        commit: asked.tip.clone(),
                        at: volee_core::time::Timestamp::from_millis(self.now),
                        ..Default::default()
                    },
                    since: Some(0),
                    ..Default::default()
                };
                let answer = volee_proto::change::Approving {
                    ok: true,
                    approved: Some(approved),
                    note: None,
                };
                self.reply(Reply::Approved(asked.session_id.clone(), Ok(answer)))
            }
            Call::ApproveBack(session) => {
                let answer = volee_proto::change::Approving {
                    ok: true,
                    approved: None,
                    note: None,
                };
                self.reply(Reply::Approved(session, Ok(answer)))
            }
            // The explanation of the invented change: nothing is asked of a
            // session, the demo says what one would have written.
            Call::Explain(session) | Call::ExplainStop(session) => {
                let view = Box::new(crate::review::sample::not_explained());
                self.reply(Reply::Explained(session, Ok(view)))
            }
            Call::ExplainAsk(asked) => {
                let view = Box::new(crate::review::sample::explained());
                self.reply(Reply::Explained(asked.session_id.clone(), Ok(view)))
            }
            Call::Parts(asked) => {
                let parts = Box::new(crate::review::sample::parts());
                self.reply(Reply::Parts(asked.session_id.clone(), Ok(parts)))
            }
            Call::Summary(session) => {
                let summary = Box::new(crate::review::sample::summary(&session, self.now));
                self.reply(Reply::Summary(session, Ok(summary)))
            }
            // And the remarks: nothing leaves the demo.
            Call::Remarks(asked) => {
                let mut none = Vec::new();
                let kept = self
                    .demo
                    .as_mut()
                    .map_or(&mut none, |demo| &mut demo.remarks);
                let answer = crate::review::sample::answer(kept, &asked);
                self.reply(Reply::Remarks(asked, Box::new(answer)))
            }
            // The demo keeps the marks as the daemon would, for as long as it runs.
            Call::ChangeMark(asked) => {
                let mut read = 0;
                if let Some(demo) = &mut self.demo {
                    if asked.read {
                        demo.read.insert(asked.path.clone());
                    } else {
                        demo.read.remove(&asked.path);
                    }
                    let mut tree = crate::review::sample::tree();
                    crate::review::sample::mark(&mut tree, |path| demo.read.contains(path));
                    read = tree.counts.read;
                }
                let marked = volee_proto::change::Marked {
                    ok: true,
                    read,
                    note: None,
                };
                self.reply(Reply::ChangeMark(asked, Ok(marked)))
            }
            Call::ChangeFile(asked) => {
                let read = crate::review::sample::diff(&asked.path, asked.offset)
                    .map(Box::new)
                    .ok_or_else(|| "The demo has no such file.".to_owned());
                self.reply(Reply::ChangeFile(asked, read))
            }
            Call::Past(name, closed_at) => {
                let closed = self.snapshot.missions.iter();
                let mut closed =
                    closed.filter(|m| m.name == name && m.closed_at == Some(closed_at));
                let whole = closed.find_map(|m| m.history.clone()).unwrap_or_default();
                // The demo keeps the whole of it in its snapshot.
                self.reply(Reply::Past(name, closed_at, Ok(whole)))
            }
            Call::Between(_) => {
                let said = scene::between(self.now);
                let shifts = Vec::new();
                self.reply(Reply::Between(Ok(crate::talk::Page { said, shifts })))
            }
            Call::Message(id) => {
                let mut said = scene::between(self.now);
                said.messages.extend(film::messages(self.now));
                // On the clock of the film.
                let shift = film::film(self.now).shifts[0];
                let shifts = vec![shift; said.messages.len() + 1];
                self.reply(Reply::Message(id, Ok(crate::talk::Page { said, shifts })))
            }
            Call::Film(_) => {
                let reel = film::film(self.now);
                self.reply(Reply::Film(Ok(reel)))
            }
            Call::Worktrees => {
                let rows = self.demo.as_ref()?.worktrees.clone();
                self.reply(Reply::Worktrees(WorktreeList {
                    rows,
                    ..WorktreeList::default()
                }))
            }
            Call::Disk => {
                let rows = &self.demo.as_ref()?.worktrees;
                let view = scene::disk(rows);
                self.reply(Reply::Disk(view))
            }
            Call::Clean(_) => self.done("free room", "The demo removes nothing.".to_owned()),
            Call::Act(asked) => {
                let mut answer = volee_proto::work::Answer::default();
                let moved = self.changed(|snapshot, now| {
                    answer = work::change(snapshot, now, &asked);
                });
                self.reply(Reply::Changed(asked, Box::new(answer)))
                    .or(moved)
            }
            Call::Rename(asked) => {
                let mut answer = volee_proto::work::Answer::default();
                let moved = self.changed(|snapshot, _| {
                    answer = work::rename(snapshot, &asked);
                });
                self.reply(Reply::Renamed(asked, Box::new(answer)))
                    .or(moved)
            }
            Call::RenameLead(asked) => {
                let mut answer = volee_proto::work::Answer::default();
                let moved = self.changed(|snapshot, _| {
                    answer = work::rename_lead(snapshot, &asked);
                });
                self.reply(Reply::LeadRenamed(asked, Box::new(answer)))
                    .or(moved)
            }
            Call::Ignore(_) | Call::Restore(_) => {
                self.done("ignore", "Projects are not ignored in the demo.".to_owned())
            }
            Call::Aside(asked) => {
                let demo = self.demo.as_mut()?;
                let row = demo.worktrees.iter().find(|row| row.path == asked.path);
                let row = row.cloned().unwrap_or_default();
                let branch = row.branch.unwrap_or_default();
                let back = format!("git worktree add {} {branch}", row.path.display());
                if asked.tip.is_none() {
                    return self.reply(Reply::Aside(volee_proto::act::Aside {
                        ok: true,
                        repo: row.repo,
                        path: row.path,
                        branch,
                        tip: "4be19c70".to_owned(),
                        base: row.base,
                        ahead: row.ahead,
                        back,
                        ..volee_proto::act::Aside::default()
                    }));
                }
                demo.worktrees.retain(|row| row.path != asked.path);
                let said = format!("Set aside the work of {branch}. To take it up again: {back}");
                self.done("set aside", said)
            }
            Call::Tuning(session) => {
                let read = tune::read(self.agent(&session)?);
                self.reply(Reply::Tuning(session, Ok(read)))
            }
            Call::Tune(asked) => {
                let volee_proto::tune::AskParams {
                    session_id: session,
                    wanted,
                    ..
                } = *asked;
                let moved = self.changed(|snapshot, now| {
                    let busy = snapshot
                        .agents
                        .iter()
                        .find(|agent| agent.session_id == session)
                        .and_then(|agent| Busy::of(snapshot, agent));
                    if let Some(agent) = find(snapshot, &session) {
                        tune::change(agent, wanted, busy, now);
                    }
                });
                let acted = Acted {
                    ok: true,
                    message: "Demo: nothing is stopped, nothing is kept.".to_owned(),
                };
                self.reply(Reply::Tuned(session, acted)).or(moved)
            }
            Call::Tidy(_, path, _) => {
                if let Some(demo) = &mut self.demo {
                    demo.worktrees.retain(|row| row.path != path);
                }
                self.done(
                    "tidy",
                    "Removed the worktree; its branch is kept.".to_owned(),
                )
            }
        }
    }

    fn decided(&mut self, id: &str, decision: Decision) -> Option<Effect> {
        let card = self.snapshot.decisions.iter().find(|d| d.id == id)?.clone();
        let session = card.session_id.clone();
        let asked = card.summary.clone();
        let (kind, said, doing) = match decision {
            Decision::Allow { suggestion: None } => ("allow", "Allowed", Some(asked.clone())),
            Decision::Allow {
                suggestion: Some(_),
            } => ("allow", "Always allowed", Some(asked.clone())),
            Decision::Answer { answers } => {
                let answer = answers.into_values().collect::<Vec<_>>().join(", ");
                (
                    "answer",
                    "Answered",
                    Some(format!("Goes on with: {answer}")),
                )
            }
            Decision::Deny { .. } => ("deny", "Denied", Some("Looking for another way".to_owned())),
            Decision::Terminal => ("terminal", "Left to the terminal", None),
        };
        self.noted(&session, kind, format!("{said}: {asked}"));
        self.changed(|snapshot, now| {
            snapshot.decisions.retain(|d| d.id != id);
            if let Some(agent) = find(snapshot, &session) {
                agent.since = Some(now);
                agent.state = Some(match &doing {
                    Some(_) => AgentState::Working,
                    None => AgentState::NeedsInput {
                        request: InputRequest::Permission {
                            tool: Some(card.tool_name.clone()),
                        },
                    },
                });
                scene::starts(agent, doing, now);
            }
        })
    }

    fn merged(&mut self, session: &str) -> Option<Effect> {
        let name = self.agent(session).map(Self::name)?;
        self.noted(session, "merge", format!("Merged {name} into main."));
        if let Some(work) = self.work(session) {
            work.mergeable = false;
        }
        let moved = self.changed(|snapshot, _| {
            if let Some(agent) = find(snapshot, session) {
                agent.finished = false;
                agent.merged_commit = Some(scene::TIP.to_owned());
                if let Some(changes) = &mut agent.changes {
                    changes.ahead = 0;
                    changes.merged = true;
                }
            }
        });
        if let Some(demo) = &mut self.demo {
            for row in demo
                .worktrees
                .iter_mut()
                .filter(|r| r.branch.as_deref() == Some(session))
            {
                row.ahead = 0;
                row.delivered = Some("merged into main".to_owned());
            }
        }
        let done = self.done("merge", format!("Merged {name} into main."));
        done.or(moved)
    }

    /// `X`, confirmed: the agent ends, its worktree and branch stay.
    fn ended(&mut self, session: &str) -> Option<Effect> {
        let name = self.agent(session).map(Self::name)?;
        self.act.busy = None;
        self.noted(session, "end", format!("Ended {name}."));
        for row in self.demo.iter_mut().flat_map(|d| &mut d.worktrees) {
            let before = row.agents.len();
            row.agents.retain(|agent| agent != session);
            if row.main || row.agents.len() == before {
                continue;
            }
            // Nobody is in it any more: what it holds decides.
            let nothing = row.ahead == 0;
            row.delivered = nothing.then(|| "no commit of its own".to_owned());
            row.kept_because = (!nothing).then(|| "its work is not in main".to_owned());
        }
        let moved = self.changed(|snapshot, now| {
            snapshot.decisions.retain(|d| d.session_id != session);
            if let Some(agent) = find(snapshot, session) {
                agent.alive = false;
                // As the daemon says it: who is of an open mission stays listed.
                agent.kept = agent.mission.is_some();
                agent.state = Some(AgentState::Stopped);
                agent.since = Some(now);
            }
        });
        self.says(
            "end",
            &[&format!(
                "Ended {name} in the demo: its worktree and branch stay."
            )],
        );
        moved
    }

    /// `+`: the new agent appears, at work. Nothing is started.
    fn launched(&mut self, request: &Request) -> Option<Effect> {
        if self.agent(&request.name).is_some() {
            self.says(
                &format!("new {}", request.kind.word()),
                &["That name is taken: choose another one."],
            );
            return None;
        }
        let repo = request.repos.first().map(|r| r.name.clone())?;
        let place = match request.kind {
            Kind::Worker => Place::Worker,
            Kind::Mission => Place::Mission,
            Kind::Lead => Place::Lead,
        };
        // Under what the dialog says, else under the mission it names.
        let parent = request.parent.clone().or_else(|| {
            self.snapshot
                .agents
                .iter()
                .find(|a| a.place == Place::Mission && a.mission == request.mission)
                .filter(|_| request.mission.is_some())
                .map(|a| a.session_id.clone())
        });
        let name = request.name.clone();
        let mission = match request.kind {
            Kind::Mission => Some(name.clone()),
            _ => request.mission.clone(),
        };
        let objective = (request.kind == Kind::Mission).then(|| request.task.clone());
        let moved = self.changed(|snapshot, now| {
            if request.kind == Kind::Mission {
                snapshot.missions.push(MissionCard {
                    name: name.clone(),
                    objective: objective.clone(),
                    ..MissionCard::default()
                });
            }
            snapshot.agents.push(UiAgent {
                session_id: name.clone(),
                name: Some(name.clone()),
                place,
                parent,
                mission,
                objective,
                state: Some(AgentState::Working),
                since: Some(now),
                alive: true,
                cwd: scene::path(&repo).into(),
                repo: Some(repo.clone()),
                branch: Some(if request.kind == Kind::Worker {
                    name.clone()
                } else {
                    "main".to_owned()
                }),
                base: Some("main".to_owned()),
                context_percent: Some(3),
                doing: Some("Reading the repository".to_owned()),
                ..UiAgent::default()
            });
        });
        self.noted(
            &request.name,
            "launch",
            format!("Started {}.", request.name),
        );
        self.selected = Some(request.name.clone());
        self.says(
            &format!("new {}", request.kind.word()),
            &[
                &format!("{} is at work in the demo.", request.name),
                "Nothing was started on this machine.",
            ],
        );
        moved
    }
}

fn find<'a>(snapshot: &'a mut Snapshot, session: &str) -> Option<&'a mut UiAgent> {
    snapshot.agents.iter_mut().find(|a| a.session_id == session)
}
