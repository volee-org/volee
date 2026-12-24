//! `volee link`: records the role of a session.

use anyhow::Result;
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};

use crate::connect::connect_or_start;

/// Records `role` for `session` and says what it is now. The session is not
/// typed into and not moved.
pub(crate) async fn run(session: String, role: Role) -> Result<()> {
    let client = connect_or_start().await?;
    let linked = client
        .call::<RolesLink>(LinkParams {
            session,
            role,
            source: RoleSource::Linked,
            by: std::env::var("CLAUDE_CODE_SESSION_ID")
                .ok()
                .filter(|id| !id.is_empty()),
        })
        .await?;
    println!(
        "{} is now {}. It stays where it is and is not typed in.",
        linked.name.as_deref().unwrap_or(&linked.session_id),
        linked.said
    );
    println!("Its role is told: {}.", linked.told);
    if let Some(words) = linked.notice {
        println!(
            "For an AI without hooks, give it these words yourself (volee never types them):\n{words}"
        );
    }
    Ok(())
}
