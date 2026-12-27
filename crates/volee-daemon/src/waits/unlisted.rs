//! The sessions that asked the person something and that Claude Code stopped
//! listing (ADR 0065). It lists a session of a terminal only while it runs:
//! killed, it would take its question with it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::{AgentState, InputRequest};
use volee_store::Store;

use super::Kept;
use crate::digest::Digest;

/// Where the store keeps the sessions that ask, by id.
const KEY: &str = "asking";

/// A session that asks, as it was listed last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Asking {
    pid: u32,
    cwd: PathBuf,
    name: Option<String>,
    /// Its process was seen gone. Its number may be another one's since.
    #[serde(default)]
    gone: bool,
}

/// The sessions with a question nobody answered that `listed` no longer has: ended
/// once their process is `gone`, which is given its number and when it asked, and
/// still there until then. A listing that forgot one proves nothing.
pub(crate) fn unlisted(
    listed: &[ListedSession],
    store: &Mutex<Store>,
    digest: &dyn Fn(&str) -> Option<Arc<Digest>>,
    gone: &dyn Fn(u32, i64) -> bool,
) -> Vec<ListedSession> {
    let open = || store.lock().unwrap_or_else(PoisonError::into_inner);
    let (before, kept, went_on) = {
        let store = open();
        let text = store.meta(KEY).ok().flatten().unwrap_or_default();
        let before: BTreeMap<String, Asking> = serde_json::from_str(&text).unwrap_or_default();
        let went_on = store.went_on().unwrap_or_default();
        (before, Kept::read(&store), went_on)
    };
    let asked = |id: &str| {
        let digest = digest(id)?;
        let (at, cut) = digest.asked.as_ref().map(|asked| (asked.at, asked.cut))?;
        Some((at, cut, digest))
    };
    let mut asking = before.clone();
    for session in listed {
        let id = &session.key.id;
        match session.pid.filter(|_| session.alive && asked(id).is_some()) {
            Some(pid) => {
                let now = Asking {
                    pid,
                    cwd: session.cwd.clone(),
                    name: session.name.clone(),
                    gone: false,
                };
                asking.insert(id.clone(), now);
            }
            None => {
                asking.remove(id);
            }
        }
    }
    let mut found = Vec::new();
    asking.retain(|id, session| {
        if listed.iter().any(|listed| listed.key.id == *id) {
            return true;
        }
        let Some((at, cut, digest)) = asked(id) else {
            return false;
        };
        let left = digest.left.as_ref();
        if left.is_some_and(|left| crate::again::on_purpose(left.reason.as_deref()))
            || kept.aside.get(id) == Some(&at)
            || went_on.iter().any(|row| row.session_id == *id)
        {
            return false;
        }
        session.gone = session.gone || gone(session.pid, at);
        if !session.gone && (cut || left.is_some()) {
            // No dialog is open: it ends now, or its process goes on without it.
            return true;
        }
        let state = if session.gone {
            AgentState::Stopped
        } else {
            AgentState::NeedsInput {
                request: InputRequest::Question,
            }
        };
        let key = SessionKey::claude(id.clone());
        found.push(ListedSession {
            name: session.name.clone(),
            alive: !session.gone,
            pid: (!session.gone).then_some(session.pid),
            ..ListedSession::new(key, session.cwd.clone(), state)
        });
        true
    });
    if asking != before {
        let text = serde_json::to_string(&asking).unwrap_or_default();
        if let Err(error) = open().set_meta(KEY, &text) {
            tracing::warn!(%error, "cannot keep which sessions ask something");
        }
    }
    found
}

/// Whether the process that asked something at `at` is gone, a restart of the
/// machine included.
pub(crate) fn gone(pid: u32, at: i64) -> bool {
    crate::actions::fix::process_gone(pid) || crate::again::boot().is_some_and(|boot| boot > at)
}
