//! `explain.get`, `explain.request` and `explain.stop`. Anybody may read what
//! is written; only the person asks and stops, since asking spends their
//! quota: the daemon checks who calls, as for a file marked read.

use std::sync::Arc;

use volee_proto::explain::{ExplainAsk, ExplainRef, ExplainView};

use super::Explains;
use crate::acts::{caller_of, one_shown, services};
use crate::delegation::person_only;
use crate::error::DaemonError;
use crate::review::Target;
use crate::server::Shared;
use crate::support::blocking;

async fn place(
    shared: &Arc<Shared>,
    session: &str,
) -> Result<(Arc<Explains>, Target), DaemonError> {
    let agent = one_shown(&services(shared)?.agents, session).await?;
    let target = Target::of(&agent).ok_or_else(|| {
        DaemonError::NotFound(
            "this agent has no branch with a known base: there is no change to explain".to_owned(),
        )
    })?;
    let explains = shared.explains.get().cloned().ok_or_else(|| {
        DaemonError::Unavailable(
            "the explanation needs the AI review (review.enabled in config.lua) and volee's \
             database"
                .to_owned(),
        )
    })?;
    Ok((explains, target))
}

fn said(why: String) -> ExplainView {
    ExplainView {
        message: Some(why),
        ..ExplainView::default()
    }
}

/// `explain.get`.
pub(crate) async fn get(
    shared: &Arc<Shared>,
    params: ExplainRef,
) -> Result<ExplainView, DaemonError> {
    let (explains, target) = place(shared, &params.session_id).await?;
    blocking(move || explains.view(&target, None)).await
}

/// `explain.request`.
pub(crate) async fn request(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ExplainAsk,
) -> Result<ExplainView, DaemonError> {
    let caller = caller_of(shared, peer, None).await.0;
    if let Err(why) = person_only(&caller, "asks for an explanation: it spends their quota") {
        return Ok(said(why));
    }
    let (explains, target) = place(shared, &params.session_id).await?;
    let handle = tokio::runtime::Handle::current();
    blocking(move || explains.request(&handle, &target, params.ask, params.again)).await
}

/// `explain.stop`.
pub(crate) async fn stop(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ExplainRef,
) -> Result<ExplainView, DaemonError> {
    let caller = caller_of(shared, peer, None).await.0;
    if let Err(why) = person_only(&caller, "stops the writing of an explanation") {
        return Ok(said(why));
    }
    let (explains, target) = place(shared, &params.session_id).await?;
    blocking(move || explains.stop(&target)).await
}
