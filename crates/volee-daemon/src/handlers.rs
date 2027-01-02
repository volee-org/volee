//! Request handlers: one function per method.

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use volee_proto::PROTOCOL_VERSION;
use volee_proto::act;
use volee_proto::again::{AgainClaim, AgainDone};
use volee_proto::disk;
use volee_proto::letters;
use volee_proto::methods::{
    AgentsView, Empty, Method, Shutdown, Status, StatusInfo, StatusParams, ViewAgents, ViewParams,
};
use volee_proto::prepare;
use volee_proto::questions::{Answers, Ask};
use volee_proto::records::{
    LaunchCame, LaunchStarts, RecordsClose, RecordsCloseMission, RecordsEnding, RecordsPut,
};
use volee_proto::rpc::{self, RpcError};
use volee_proto::tune;
use volee_proto::ui::AgentPanes;
use volee_proto::waits;

use crate::acts;
use crate::error::DaemonError;
use crate::missions;
use crate::server::Shared;

/// The mission a launch is for, by whichever of its names the client said. A launch
/// that opens one says a new name, which is left as it is.
fn means(shared: &Shared, record: &mut volee_proto::records::LaunchRecord) {
    if record.kind != volee_proto::ui::Place::Mission {
        missions::resolve_some(shared, &mut record.mission);
    }
}

/// Dispatches a request to its handler and returns the JSON result.
#[allow(clippy::too_many_lines)] // One line per method.
pub(crate) async fn dispatch(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    method: &str,
    params: Value,
) -> Result<Value, RpcError> {
    match method {
        Status::NAME => respond(status(shared, &parse::<Status>(params)?)),
        // The connection asks for the stop itself, once the answer is on its way.
        Shutdown::NAME => {
            parse::<Shutdown>(params)?;
            respond(Ok(Empty {}))
        }
        Ask::NAME => respond(shared.questions.ask(&parse::<Ask>(params)?, shared.now())),
        Answers::NAME => respond(
            shared
                .questions
                .answers(&parse::<Answers>(params)?, shared.now()),
        ),
        _ if method.starts_with(volee_proto::questions::FEEDBACK) => {
            crate::questions::feedback::dispatch(shared, peer, method, params).await
        }
        _ if method.starts_with(volee_proto::fresh::PREFIX) => {
            crate::fresh::service::dispatch(shared, peer, method, params).await
        }
        ViewAgents::NAME => respond(view_agents(shared, parse::<ViewAgents>(params)?).await),
        AgentPanes::NAME => respond(crate::ui::panes(shared, parse::<AgentPanes>(params)?).await),
        RecordsPut::NAME => {
            let mut record = parse::<RecordsPut>(params)?;
            means(shared, &mut record);
            respond(crate::ui::put_record(shared, peer, record).await)
        }
        volee_proto::trees::MissionSeat::NAME => {
            let mut record = parse::<volee_proto::trees::MissionSeat>(params)?;
            means(shared, &mut record);
            respond(crate::trees::give_seat(shared, peer, record).await)
        }
        volee_proto::subject::LaunchOpen::NAME => {
            let mut params = parse::<volee_proto::subject::LaunchOpen>(params)?;
            means(shared, &mut params.record);
            respond(missions::open(shared, peer, params).await)
        }
        volee_proto::subject::SubjectJudge::NAME => {
            let params = parse::<volee_proto::subject::SubjectJudge>(params)?;
            respond(missions::judge(shared, peer, params).await)
        }
        volee_proto::subject::SubjectList::NAME => {
            parse::<volee_proto::subject::SubjectList>(params)?;
            respond(missions::pending::list(shared).await)
        }
        volee_proto::subject::SubjectAnswer::NAME => {
            let params = parse::<volee_proto::subject::SubjectAnswer>(params)?;
            respond(missions::pending::answer(shared, peer, params).await)
        }
        volee_proto::trees::MissionDeliver::NAME => {
            let params = parse::<volee_proto::trees::MissionDeliver>(params)?;
            respond(crate::trees::deliver(shared, peer, params).await)
        }
        volee_proto::trees::MissionRelease::NAME => {
            let params = parse::<volee_proto::trees::MissionRelease>(params)?;
            respond(crate::release::release(shared, peer, params).await)
        }
        volee_proto::work::MissionDone::NAME => {
            let mut params = parse::<volee_proto::work::MissionDone>(params)?;
            if let Some(action) = &mut params.action {
                missions::resolve(shared, &mut action.mission);
            }
            respond(missions::done(shared, peer, params).await)
        }
        volee_proto::work::MissionFix::NAME => {
            let params = parse::<volee_proto::work::MissionFix>(params)?;
            respond(missions::fix(shared, peer, params).await)
        }
        volee_proto::work::MissionAct::NAME => {
            let mut params = parse::<volee_proto::work::MissionAct>(params)?;
            missions::resolve(shared, &mut params.mission);
            respond(missions::act(shared, peer, params).await)
        }
        volee_proto::history::MissionPast::NAME => {
            let params = parse::<volee_proto::history::MissionPast>(params)?;
            respond(crate::ui::mission_past(shared, params).await)
        }
        volee_proto::grow::MissionGrow::NAME => {
            let mut params = parse::<volee_proto::grow::MissionGrow>(params)?;
            missions::resolve(shared, &mut params.mission);
            respond(crate::grow::grow(shared, peer, params).await)
        }
        volee_proto::hand::MissionHandOver::NAME => {
            let mut params = parse::<volee_proto::hand::MissionHandOver>(params)?;
            missions::resolve_some(shared, &mut params.to);
            respond(crate::hand::asked(shared, peer, params).await)
        }
        volee_proto::split::MissionSplit::NAME => {
            let mut params = parse::<volee_proto::split::MissionSplit>(params)?;
            missions::resolve(shared, &mut params.mission);
            missions::resolve_some(shared, &mut params.into);
            respond(missions::split(shared, peer, params).await)
        }
        volee_proto::grow::MissionGrowBack::NAME => {
            let mut params = parse::<volee_proto::grow::MissionGrowBack>(params)?;
            missions::resolve(shared, &mut params.mission);
            respond(crate::grow::back(shared, peer, params).await)
        }
        volee_proto::work::MissionRename::NAME => {
            let params = parse::<volee_proto::work::MissionRename>(params)?;
            respond(missions::rename(shared, peer, params).await)
        }
        volee_proto::work::LeadRename::NAME => {
            let params = parse::<volee_proto::work::LeadRename>(params)?;
            respond(crate::lead_names::rename(shared, peer, params).await)
        }
        volee_proto::trees::LiveLooking::NAME => {
            let params = parse::<volee_proto::trees::LiveLooking>(params)?;
            respond(Ok(crate::release::looking(shared, params)))
        }
        volee_proto::roles::RolesLink::NAME => {
            let mut params = parse::<volee_proto::roles::RolesLink>(params)?;
            missions::resolve_role(shared, &mut params.role);
            respond(missions::linked(shared, peer, params).await)
        }
        volee_proto::notice::RolesInstruct::NAME => {
            let params = parse::<volee_proto::notice::RolesInstruct>(params)?;
            respond(acts::instruct_role(shared, peer, params).await)
        }
        volee_proto::notice::RolesTell::NAME => {
            respond(acts::tell_role(shared, parse::<volee_proto::notice::RolesTell>(params)?).await)
        }
        RecordsCloseMission::NAME => {
            let mut params = parse::<RecordsCloseMission>(params)?;
            missions::resolve(shared, &mut params.name);
            respond(crate::ui::close_mission(shared, peer, params).await)
        }
        RecordsEnding::NAME => {
            let mut params = parse::<RecordsEnding>(params)?;
            missions::resolve_some(shared, &mut params.mission);
            respond(crate::ui::ending(shared, peer, params).await)
        }
        volee_proto::report::ReportsSendNow::NAME => respond(
            crate::reports::send_now(
                shared,
                parse::<volee_proto::report::ReportsSendNow>(params)?,
            )
            .await,
        ),
        RecordsClose::NAME => {
            respond(missions::not_started(shared, peer, parse::<RecordsClose>(params)?).await)
        }
        LaunchStarts::NAME => {
            respond(missions::starts(shared, parse::<LaunchStarts>(params)?).await)
        }
        LaunchCame::NAME => respond(Ok(crate::ui::came(
            shared,
            peer,
            parse::<LaunchCame>(params)?,
        )
        .await)),
        act::Decide::NAME => {
            respond(acts::decide(shared, peer, parse::<act::Decide>(params)?).await)
        }
        act::AnswerAgent::NAME => {
            respond(acts::answer_agent(shared, peer, parse::<act::AnswerAgent>(params)?).await)
        }
        act::Extend::NAME => respond(acts::extend(shared, &parse::<act::Extend>(params)?)),
        act::WorkGet::NAME => respond(acts::work(shared, parse::<act::WorkGet>(params)?).await),
        volee_proto::change::Tree::NAME => respond(
            crate::work::change::tree(shared, parse::<volee_proto::change::Tree>(params)?).await,
        ),
        volee_proto::change::TouchedParts::NAME => respond(
            crate::work::change::parts(shared, parse::<volee_proto::change::TouchedParts>(params)?)
                .await,
        ),
        volee_proto::change::File::NAME => respond(
            crate::work::change::file(shared, parse::<volee_proto::change::File>(params)?).await,
        ),
        volee_proto::change::MarkRead::NAME => respond(
            crate::work::marks::mark(
                shared,
                peer,
                parse::<volee_proto::change::MarkRead>(params)?,
            )
            .await,
        ),
        volee_proto::change::Summary::NAME => respond(
            crate::work::summary::summary(shared, parse::<volee_proto::change::Summary>(params)?)
                .await,
        ),
        volee_proto::change::Approve::NAME => respond(
            crate::work::approval::approve(
                shared,
                peer,
                parse::<volee_proto::change::Approve>(params)?,
            )
            .await,
        ),
        volee_proto::change::ApproveBack::NAME => respond(
            crate::work::approval::back(
                shared,
                peer,
                parse::<volee_proto::change::ApproveBack>(params)?,
            )
            .await,
        ),
        volee_proto::change::RemarksRead::NAME => respond(
            crate::work::remarks::read(
                shared,
                peer,
                parse::<volee_proto::change::RemarksRead>(params)?,
            )
            .await,
        ),
        volee_proto::change::RemarkWrite::NAME => respond(
            crate::work::remarks::write(
                shared,
                peer,
                parse::<volee_proto::change::RemarkWrite>(params)?,
            )
            .await,
        ),
        volee_proto::change::RemarksSend::NAME => respond(
            crate::work::remarks::send(
                shared,
                peer,
                parse::<volee_proto::change::RemarksSend>(params)?,
            )
            .await,
        ),
        act::SetRisk::NAME => {
            respond(acts::set_risk(shared, peer, parse::<act::SetRisk>(params)?).await)
        }
        act::ReviewGet::NAME => {
            respond(acts::review_get(shared, parse::<act::ReviewGet>(params)?).await)
        }
        act::ReviewRequest::NAME => {
            respond(acts::review_request(shared, parse::<act::ReviewRequest>(params)?).await)
        }
        volee_proto::explain::ExplainGet::NAME => respond(
            crate::explain::acts::get(shared, parse::<volee_proto::explain::ExplainGet>(params)?)
                .await,
        ),
        volee_proto::explain::ExplainRequest::NAME => respond(
            crate::explain::acts::request(
                shared,
                peer,
                parse::<volee_proto::explain::ExplainRequest>(params)?,
            )
            .await,
        ),
        volee_proto::explain::ExplainStop::NAME => respond(
            crate::explain::acts::stop(
                shared,
                peer,
                parse::<volee_proto::explain::ExplainStop>(params)?,
            )
            .await,
        ),
        act::Merge::NAME => respond(acts::merge(shared, peer, parse::<act::Merge>(params)?).await),
        act::Fix::NAME => respond(acts::fix(shared, peer, parse::<act::Fix>(params)?).await),
        letters::LettersSend::NAME => respond(
            crate::letters::send(shared, peer, parse::<letters::LettersSend>(params)?).await,
        ),
        letters::LettersList::NAME => {
            respond(crate::letters::list(shared, parse::<letters::LettersList>(params)?).await)
        }
        letters::LettersTakeBack::NAME => respond(
            crate::letters::take_back(shared, peer, parse::<letters::LettersTakeBack>(params)?)
                .await,
        ),
        AgainClaim::NAME => {
            respond(crate::again::claim(shared, peer, parse::<AgainClaim>(params)?).await)
        }
        AgainDone::NAME => {
            respond(crate::again::done(shared, peer, parse::<AgainDone>(params)?).await)
        }
        tune::TuneRead::NAME => {
            respond(crate::tune::read(shared, parse::<tune::TuneRead>(params)?).await)
        }
        tune::TuneAsk::NAME => {
            respond(crate::tune::ask(shared, peer, parse::<tune::TuneAsk>(params)?).await)
        }
        tune::TuneCancel::NAME => {
            respond(crate::tune::cancel(shared, peer, parse::<tune::TuneCancel>(params)?).await)
        }
        act::EditorCommand::NAME => {
            respond(acts::editor_command(shared, parse::<act::EditorCommand>(params)?).await)
        }
        act::UiSettings::NAME => {
            parse::<act::UiSettings>(params)?;
            respond(acts::settings(shared).await)
        }
        volee_proto::settings::SettingsList::NAME => {
            respond(crate::settings::list(shared, peer).await)
        }
        volee_proto::language::LanguageGet::NAME => respond(crate::language::get(shared).await),
        volee_proto::language::LanguageSkip::NAME => {
            respond(crate::language::skip(shared, peer).await)
        }
        volee_proto::settings::SettingsSet::NAME => {
            let params = parse::<volee_proto::settings::SettingsSet>(params)?;
            respond(crate::settings::set(shared, peer, params).await)
        }
        volee_proto::practice::PracticeSet::NAME => {
            let params = parse::<volee_proto::practice::PracticeSet>(params)?;
            respond(crate::practice::set(shared, peer, params).await)
        }
        volee_proto::practice::PracticeAnswer::NAME => {
            let params = parse::<volee_proto::practice::PracticeAnswer>(params)?;
            respond(crate::practice::answer(shared, peer, params).await)
        }
        volee_proto::limit::LimitSeen::NAME => {
            let params = parse::<volee_proto::limit::LimitSeen>(params)?;
            respond(Ok(crate::limit::seen(shared, &params)))
        }
        volee_proto::limit::LimitStart::NAME => {
            let params = parse::<volee_proto::limit::LimitStart>(params)?;
            respond(crate::limit::start(shared, peer, params).await)
        }
        volee_proto::limit::LimitLetGo::NAME => {
            let params = parse::<volee_proto::limit::LimitLetGo>(params)?;
            respond(crate::limit::let_go(shared, peer, params).await)
        }
        volee_proto::share::ShareLetGo::NAME => {
            let params = parse::<volee_proto::share::ShareLetGo>(params)?;
            respond(crate::share::let_go(shared, peer, params).await)
        }
        volee_proto::practice::PracticeRead::NAME => {
            parse::<volee_proto::practice::PracticeRead>(params)?;
            respond(crate::practice::read(shared).await)
        }
        volee_proto::practice::PracticeAsked::NAME => {
            respond(crate::practice::asked(shared, peer).await)
        }
        volee_proto::practice::PracticeGiveBack::NAME => {
            let params = parse::<volee_proto::practice::PracticeGiveBack>(params)?;
            respond(crate::practice::give_back(shared, peer, params).await)
        }
        volee_proto::practice::PracticeNotNow::NAME => {
            let params = parse::<volee_proto::practice::PracticeNotNow>(params)?;
            respond(crate::practice::not_now(shared, peer, params).await)
        }
        volee_proto::practice::PracticeStance::NAME => {
            let params = parse::<volee_proto::practice::PracticeStance>(params)?;
            respond(crate::practice::stance(shared, params).await)
        }
        volee_proto::conversation::ConversationTail::NAME => {
            let params = parse::<volee_proto::conversation::ConversationTail>(params)?;
            respond(crate::ui::conversation::tail(shared, peer, params).await)
        }
        volee_proto::output::LaunchedOutput::NAME => {
            let params = parse::<volee_proto::output::LaunchedOutput>(params)?;
            respond(crate::output::output(shared, peer, params).await)
        }
        volee_proto::output::LaunchedTails::NAME => {
            let params = parse::<volee_proto::output::LaunchedTails>(params)?;
            respond(crate::output::tails(shared, peer, params).await)
        }
        act::JournalList::NAME => {
            respond(acts::journal(shared, parse::<act::JournalList>(params)?).await)
        }
        volee_proto::anomaly::Anomalies::NAME => {
            parse::<volee_proto::anomaly::Anomalies>(params)?;
            respond(crate::anomalies::list(shared).await)
        }
        volee_proto::usage::UsageRead::NAME => {
            let mut params = parse::<volee_proto::usage::UsageRead>(params)?;
            missions::resolve_some(shared, &mut params.mission);
            respond(crate::usage::read(shared, params).await)
        }
        volee_proto::between::Between::NAME => respond(
            crate::between::between(shared, parse::<volee_proto::between::Between>(params)?).await,
        ),
        volee_proto::film::FilmRead::NAME => {
            respond(crate::film::film(shared, parse::<volee_proto::film::FilmRead>(params)?).await)
        }
        act::WorktreesList::NAME => {
            respond(crate::worktrees::list(shared, parse::<act::WorktreesList>(params)?).await)
        }
        act::ProjectsList::NAME => {
            parse::<act::ProjectsList>(params)?;
            respond(crate::project_acts::projects(shared).await)
        }
        act::ProjectsIgnore::NAME => respond(
            crate::project_acts::ignore_project(
                shared,
                peer,
                parse::<act::ProjectsIgnore>(params)?,
            )
            .await,
        ),
        act::ProjectsRestore::NAME => respond(
            crate::project_acts::restore_project(
                shared,
                peer,
                &parse::<act::ProjectsRestore>(params)?,
            )
            .await,
        ),
        prepare::PrepareLook::NAME => {
            respond(crate::prepare::look(shared, parse::<prepare::PrepareLook>(params)?).await)
        }
        prepare::PrepareChoose::NAME => respond(
            crate::prepare::choose(shared, peer, parse::<prepare::PrepareChoose>(params)?).await,
        ),
        prepare::PrepareStart::NAME => {
            respond(crate::prepare::start(shared, parse::<prepare::PrepareStart>(params)?).await)
        }
        prepare::PrepareState::NAME => {
            respond(crate::prepare::state(shared, parse::<prepare::PrepareState>(params)?).await)
        }
        prepare::PrepareCancel::NAME => respond(
            crate::prepare::cancel(shared, peer, parse::<prepare::PrepareCancel>(params)?).await,
        ),
        prepare::PrepareAbandon::NAME => respond(
            crate::prepare::abandon(shared, peer, parse::<prepare::PrepareAbandon>(params)?).await,
        ),
        prepare::PrepareUnstarted::NAME => respond(
            crate::prepare::unstarted(shared, parse::<prepare::PrepareUnstarted>(params)?).await,
        ),
        disk::DiskRead::NAME => respond(crate::disk::read(shared).await),
        disk::DiskClean::NAME => {
            respond(crate::disk::clean(shared, peer, parse::<disk::DiskClean>(params)?).await)
        }
        act::WorktreesTidy::NAME => {
            let mut params = parse::<act::WorktreesTidy>(params)?;
            missions::resolve_some(shared, &mut params.closing);
            respond(acts::tidy(shared, peer, params).await)
        }
        act::WorktreesSetAside::NAME => respond(
            crate::set_aside::set_aside(shared, peer, parse::<act::WorktreesSetAside>(params)?)
                .await,
        ),
        waits::UiFocus::NAME => {
            let said = parse::<waits::UiFocus>(params)?;
            respond(Ok(crate::ui::focus(shared, peer, said)))
        }
        waits::WaitsDeclare::NAME => {
            let params = parse::<waits::WaitsDeclare>(params)?;
            respond(crate::waits::declare(shared, peer, params).await)
        }
        waits::WaitsSetAside::NAME => {
            let params = parse::<waits::WaitsSetAside>(params)?;
            respond(crate::waits::set_aside(shared, peer, params).await)
        }
        waits::WaitsBringBack::NAME => {
            let params = parse::<waits::WaitsBringBack>(params)?;
            respond(crate::waits::old::bring_back(shared, peer, params).await)
        }
        other => Err(unknown(other)),
    }
}

/// The error for a method this daemon does not have.
pub(crate) fn unknown(method: &str) -> RpcError {
    RpcError::new(rpc::METHOD_NOT_FOUND, format!("unknown method `{method}`"))
}

/// Parses parameters; `null` counts as an empty object, so methods without
/// parameters accept both.
pub(crate) fn parse<M: Method>(params: Value) -> Result<M::Params, RpcError> {
    let params = if params.is_null() {
        Value::Object(serde_json::Map::new())
    } else {
        params
    };
    serde_json::from_value(params).map_err(|error| {
        RpcError::new(
            rpc::INVALID_PARAMS,
            format!("invalid parameters for `{}`: {error}", M::NAME),
        )
    })
}

pub(crate) fn respond<T: serde::Serialize>(
    result: Result<T, DaemonError>,
) -> Result<Value, RpcError> {
    let output = result.map_err(RpcError::from)?;
    serde_json::to_value(output)
        .map_err(|error| RpcError::new(rpc::INTERNAL_ERROR, error.to_string()))
}

fn status(shared: &Arc<Shared>, params: &StatusParams) -> Result<StatusInfo, DaemonError> {
    if params.protocol != 0 && params.protocol != PROTOCOL_VERSION {
        return Err(DaemonError::VersionMismatch(format!(
            "this daemon speaks protocol {PROTOCOL_VERSION}, the client speaks {}; \
             stop it with `{} daemon stop` and run your command again",
            params.protocol,
            volee_proto::command_name()
        )));
    }
    Ok(StatusInfo {
        version: volee_core::LONG_VERSION.to_owned(),
        protocol: PROTOCOL_VERSION,
        pid: std::process::id(),
        started_at: shared.started_at,
        harnesses: shared.harnesses.clone(),
        forge: shared.forge_status(),
        config_unread: shared.settings.unread.clone(),
    })
}

/// `agents.view`: the agents, read again when the last reading is older than
/// the caller allows.
async fn view_agents(shared: &Arc<Shared>, params: ViewParams) -> Result<AgentsView, DaemonError> {
    let Some(agents) = &shared.agents else {
        return Err(DaemonError::Unavailable(format!(
            "the agents view is not running: this daemon found no Claude Code to list, see \
             `{} daemon status`",
            volee_proto::command_name()
        )));
    };
    let max_age = Duration::from_millis(params.max_age_ms.unwrap_or(2_000));
    let mut view = agents.get(max_age).await;
    if let Some(snapshot) = shared.ui.get().and_then(|ui| ui.newest()) {
        crate::waits::say_on(&mut view.agents, &snapshot);
    }
    Ok(view)
}
