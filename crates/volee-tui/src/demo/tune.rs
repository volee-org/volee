//! The settings of an invented agent: what is chosen shows, and nothing is
//! stopped nor kept.

use volee_proto::tune::{
    Answers, Busy, Change, Field, Progress, Setting, Source, Tuning, Wanted, Way,
};
use volee_proto::ui::UiAgent;

/// What the daemon would say of `agent`.
pub(super) fn read(agent: &UiAgent) -> Tuning {
    let made = agent.change.as_ref().filter(|c| !c.progress.open());
    let changed = made.map(|change| &change.wanted);
    let settings = Field::ALL.into_iter().map(|field| {
        let (value, source) = match field {
            Field::Model => (agent.model.clone(), Source::Turn),
            Field::Effort => (Some("high".to_owned()), Source::Turn),
            Field::PermissionMode => (Some("auto".to_owned()), Source::Launch),
            Field::LeadAnswers => (Some("yes".to_owned()), Source::General),
        };
        let new = changed.and_then(|wanted| match field {
            Field::Model => None,
            Field::Effort => wanted.effort.clone(),
            Field::PermissionMode => wanted.permission_mode.clone(),
            Field::LeadAnswers => {
                let own = wanted.lead_answers.and_then(Answers::own)?;
                Some(if own { "yes" } else { "no" }.to_owned())
            }
        });
        let source = match (&new, field) {
            (Some(_), Field::LeadAnswers) => Source::Agent,
            (Some(_), _) => Source::Change,
            (None, _) => source,
        };
        Setting {
            field,
            value: new.or(value),
            source,
            fixed: None,
        }
    });
    Tuning {
        session_id: agent.session_id.clone(),
        name: agent.name.clone().unwrap_or_default(),
        settings: settings.collect(),
        way: Way::Same,
        context_tokens: Some(48_000),
        change: agent.change.clone(),
        ..Tuning::default()
    }
}

/// Gives `agent` the settings that were asked, or has them wait while it is `busy`.
pub(super) fn change(agent: &mut UiAgent, wanted: Wanted, busy: Option<Busy>, now: i64) {
    if let Some(busy) = busy.filter(|_| wanted.restarts()) {
        agent.change = Some(Change {
            wanted,
            by: None,
            asked_at: now,
            since: now,
            progress: Progress::Waiting {
                why: busy.why().to_owned(),
            },
            doubt: None,
            gone: false,
        });
        return;
    }
    let before = agent.change.take().map(|change| change.wanted);
    let before = before.unwrap_or_default();
    if wanted.model.is_some() {
        agent.model.clone_from(&wanted.model);
    }
    agent.change = Some(Change {
        wanted: Wanted {
            model: wanted.model.or(before.model),
            effort: wanted.effort.or(before.effort),
            permission_mode: wanted.permission_mode.or(before.permission_mode),
            lead_answers: wanted.lead_answers.or(before.lead_answers),
        },
        by: None,
        asked_at: now,
        since: now,
        progress: Progress::Back {
            session_id: agent.session_id.clone(),
            model_to_confirm: false,
        },
        doubt: None,
        gone: false,
    });
}
