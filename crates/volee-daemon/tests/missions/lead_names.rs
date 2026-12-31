//! A lead is given another name (ADR 0087): the daemon and its socket, two leads
//! that are listed, no agent.

use volee_proto::letters::{LettersSend, SendLetter};
use volee_proto::work::{LeadRename, LeadRenameParams};

use super::*;

async fn rename(world: &World, lead: &str, name: &str) -> Answer {
    let params = LeadRenameParams {
        session_id: lead.to_owned(),
        name: name.to_owned(),
        by: None,
    };
    world.client.call::<LeadRename>(params).await.unwrap()
}

/// The lead with the session `id`, once it is called `called`.
async fn lead_called(world: &World, id: &str, called: &str) -> UiAgent {
    let is = |a: &&UiAgent| a.session_id == id && a.called() == Some(called);
    let snapshot = world.snapshot(|s| s.agents.iter().any(|a| is(&a))).await;
    snapshot.agents.iter().find(is).unwrap().clone()
}

/// The session a message to `who` is kept for.
async fn written_to(world: &World, who: &str) -> Result<String, String> {
    let params = SendLetter {
        to: who.to_owned(),
        text: format!("A word for {who}"),
        key: format!("to-{who}"),
        by: None,
    };
    let said = world.client.call::<LettersSend>(params).await.unwrap();
    match (said.letter, said.refused) {
        (Some(letter), _) => Ok(letter.session_id),
        (None, why) => Err(why.unwrap_or_default()),
    }
}

/// Only the person renames a lead; nothing of it moves, and every name it had
/// means it. A name that is taken is refused in one line, and changes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_renamed_lead_keeps_all_it_has() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let other = world.lead("other").await;
    // An agent is refused: another lead, and the lead itself.
    for no in [other, boss] {
        let _by = common::run_by(no);
        let said = rename(&world, "boss", "billing").await;
        assert!(!said.ok, "{said:?}");
        assert!(
            said.message.contains("only the person renames a lead"),
            "{said:?}"
        );
    }
    assert_eq!(lead_called(&world, "boss", "boss").await.shown, None);
    // The person does.
    let said = rename(&world, "boss", "billing").await;
    assert!(said.ok, "{said:?}");
    assert_eq!(
        said.message,
        "renamed from boss to billing: boss still finds it, as every name it had"
    );
    let lead = lead_called(&world, "boss", "billing").await;
    assert_eq!(lead.name.as_deref(), Some("boss"), "its first name stays");
    assert_eq!(lead.place, Place::Lead);
    assert_eq!(lead.pid, Some(boss));
    // A name that is taken, now or before, by a lead: one line, and nothing moves.
    let said = rename(&world, "other", "billing").await;
    assert!(!said.ok);
    assert_eq!(
        said.message,
        "a lead is called billing already: choose another name"
    );
    let said = rename(&world, "other", "boss").await;
    assert_eq!(
        said.message,
        "a lead was called boss already: choose another name"
    );
    let said = rename(&world, "other", "two words").await;
    assert!(!said.ok && said.message.contains("a name is"), "{said:?}");
    assert_eq!(lead_called(&world, "other", "other").await.shown, None);
    // Each name it had means it: for a message, and for the next rename.
    for name in ["boss", "billing"] {
        assert_eq!(
            written_to(&world, name).await.as_deref(),
            Ok("boss"),
            "{name}"
        );
    }
    assert!(rename(&world, "billing", "ledger").await.ok);
    let lead = lead_called(&world, "boss", "ledger").await;
    assert_eq!(lead.before, ["billing"]);
    for name in ["boss", "billing", "ledger"] {
        assert_eq!(
            written_to(&world, name).await.as_deref(),
            Ok("boss"),
            "{name}"
        );
    }
    // The Journal has both, under the name that stays.
    let journal = world.store.journal(50).unwrap();
    let renames: Vec<_> = journal
        .iter()
        .filter(|line| line.kind == "rename")
        .collect();
    assert_eq!(renames.len(), 2, "{renames:?}");
    assert!(renames.iter().all(|line| line.branch == "boss"));
    assert!(
        renames
            .iter()
            .any(|line| line.message == "renamed from billing to ledger, by you")
    );
    // The name it was launched with takes the other one away.
    assert!(rename(&world, "ledger", "boss").await.ok);
    let lead = lead_called(&world, "boss", "boss").await;
    assert_eq!(lead.shown, None);
    assert_eq!(lead.before, ["billing", "ledger"]);
    // An agent that is no lead has no name of that kind.
    let agent = common::a_process();
    world.launched("proto", None, agent).await;
    let said = rename(&world, "proto", "tax").await;
    assert!(
        !said.ok && said.message.contains("is not a lead"),
        "{said:?}"
    );
    // On a coordinator, it is its mission that gets the name (ADR 0068).
    let pid = common::a_process();
    world.list("guide", &world.repo, AgentState::Idle, pid);
    let listed = |s: &Snapshot| s.agents.iter().any(|a| a.session_id == "guide");
    world.snapshot(listed).await;
    let coordinates = Role::Coordinator {
        mission: "proto".to_owned(),
        objective: None,
        lead: None,
    };
    world.link("guide", coordinates).await;
    let is = |a: &UiAgent| a.session_id == "guide" && a.place == Place::Mission;
    world.snapshot(|s| s.agents.iter().any(is)).await;
    let said = rename(&world, "guide", "tax").await;
    assert!(said.ok, "{said:?}");
    let card = world.mission("proto", |m| m.shown.is_some()).await;
    assert_eq!(card.called(), "tax");
    let snapshot = world.snapshot(|_| true).await;
    let guide = snapshot.agents.iter().find(|a| a.session_id == "guide");
    assert_eq!(
        guide.unwrap().shown,
        None,
        "the coordinator keeps its own name"
    );
}
