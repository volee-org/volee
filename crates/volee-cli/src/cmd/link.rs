//! `volee link`: records the role of a session.

use anyhow::Result;
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};

use crate::connect::connect_or_start;

/// Records `role` for `session` and says what it is now. The session is not
/// typed into and not moved.
pub(crate) async fn run(session: String, role: Role) -> Result<()> {
    let client = connect_or_start().await?;
    let by = std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty());
    // A session the person names has no brief: the text of its role goes
    // once with its notice (ADR 0078). An agent that links gives none.
    let text = match &by {
        None => crate::connect::paths()
            .and_then(|paths| super::launch::setup(&paths))
            .ok()
            .and_then(|setup| volee_tui::launch::role_text(&role, &setup)),
        Some(_) => None,
    };
    let linked = client
        .call::<RolesLink>(LinkParams {
            session,
            role,
            source: RoleSource::Linked,
            by,
        })
        .await?;
    println!(
        "{} is now {}. It stays where it is and is not typed in.",
        linked.name.as_deref().unwrap_or(&linked.session_id),
        linked.said
    );
    println!("Its role is told: {}.", linked.told);
    if let Some(text) = text {
        let params = volee_proto::notice::InstructParams {
            session_id: linked.session_id.clone(),
            text,
        };
        let added = client
            .call::<volee_proto::notice::RolesInstruct>(params)
            .await;
        if added.is_ok_and(|done| done.ok) {
            println!("With it, once, the whole text of its role, your own instructions first.");
        }
    }
    if let Some(words) = linked.notice {
        println!(
            "For an AI without hooks, give it these words yourself (volee never types them):\n{words}"
        );
    }
    Ok(())
}
