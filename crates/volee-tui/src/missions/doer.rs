//! Who does an action, as the screens say it before the person starts it: what
//! is shown is what is sent.

use volee_core::choice::choose;
use volee_proto::ui::{MissionCard, UiAgent};
use volee_proto::weight::CacheState;
use volee_proto::work::{Action, Origin, Step};

use crate::app::{App, Status};

/// From how many tokens a warm conversation is heavy for some model: the lowest
/// size of `heavy_session` (ADR 0079, named values). The daemon knows the others.
const HEAVY: u64 = 200_000;

/// Who would do an action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Doer {
    /// Another agent than the one there.
    pub(crate) new: bool,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    /// Why another one, when the words say it.
    why: Option<&'static str>,
}

impl Doer {
    /// The model and the effort to name: none for the agent already there.
    pub(crate) fn named(&self) -> (Option<String>, Option<String>) {
        if self.new {
            (self.model.clone(), self.effort.clone())
        } else {
            (None, None)
        }
    }

    /// `opus medium`, as far as it is known.
    pub(crate) fn runs(&self) -> String {
        runs(self.model.as_deref(), self.effort.as_deref())
    }

    /// `same agent · opus medium`, `new agent · haiku low · prepares or tidies`.
    pub(crate) fn words(&self) -> String {
        let who = if self.new { "new agent" } else { "same agent" };
        let mut parts = vec![who.to_owned(), self.runs()];
        parts.extend(self.why.map(str::to_owned));
        parts.retain(|part| !part.is_empty());
        parts.join(" · ")
    }
}

/// `opus medium`.
pub(crate) fn runs(model: Option<&str>, effort: Option<&str>) -> String {
    let words: Vec<&str> = model.into_iter().chain(effort).collect();
    words.join(" ")
}

/// The family of a model, however it is written: `Opus 5.5`, `claude-opus-5-6`.
fn family(model: &str) -> String {
    let model = model.to_lowercase();
    ["haiku", "sonnet", "opus", "fable"]
        .into_iter()
        .find(|family| model.contains(family))
        .map_or(model, str::to_owned)
}

/// What the person set for an action instead of what was proposed.
pub(crate) type Named = (String, String);

impl App {
    /// The agent that goes on with a mission: the one at work, else the one that
    /// did the last action, else any that is there. None once it ended.
    pub(crate) fn hand_of(&self, card: &MissionCard) -> Option<&UiAgent> {
        let there = |a: &UiAgent| a.alive && a.ended.is_none();
        let launch = |agent: &Option<String>| {
            let launch = agent.as_ref()?;
            let mut all = self.snapshot.agents.iter();
            all.find(|a| a.launch.as_ref() == Some(launch) && there(a))
        };
        let done = || {
            let done = card.actions.iter().filter(|a| a.state == Step::Done);
            done.max_by_key(|a| a.done_at)
        };
        let doing = card.actions.iter().rfind(|a| a.state == Step::Doing);
        doing
            .and_then(|a| launch(&a.agent))
            .or_else(|| done().and_then(|a| launch(&a.agent)))
            .or_else(|| {
                let mut all = self.snapshot.agents.iter();
                all.find(|a| there(a) && card.no_session && super::facts::works_for(a, card))
            })
    }

    /// Who would do what `words` ask in this mission: with `named`, what the
    /// person chose or the action names. Another agent is proposed only when the
    /// words were recognised: in doubt, the one there goes on. So does one that is
    /// free, warm and not heavy, whatever the level ([`App::goes_on`]).
    /// `by_hand`: the person named them on this screen.
    pub(crate) fn doer(
        &self,
        card: &MissionCard,
        words: &str,
        named: Option<&Named>,
        by_hand: bool,
    ) -> Doer {
        let hand = self.hand_of(card);
        let known = |name: &str| Some(name.to_owned()).filter(|n| !n.is_empty() && n != "default");
        let own = hand.map(|agent| Doer {
            new: false,
            model: agent.model.as_deref().map(family),
            effort: agent.effort.clone(),
            why: None,
        });
        let choice = choose(words);
        let model = Some(self.launching.models.of(choice.tier).to_owned());
        let effort = Some(choice.effort.to_owned());
        let other_model = |model: Option<&String>| {
            let own = own.as_ref().and_then(|own| own.model.as_ref());
            matches!((own, model), (Some(own), Some(model)) if *own != family(model))
        };
        let other_effort = |effort: Option<&String>| {
            let own = own.as_ref().and_then(|own| own.effort.as_ref());
            matches!((own, effort), (Some(own), Some(effort)) if own != effort)
        };
        if let Some((named_model, named_effort)) = named {
            let (named_model, named_effort) = (known(named_model), known(named_effort));
            // What the person names is never what they were not told it is.
            let unknown = |own: Option<&Option<String>>, named: &Option<String>| {
                by_hand && named.is_some() && own.is_some_and(Option::is_none)
            };
            let new = own.is_none()
                || other_model(named_model.as_ref())
                || other_effort(named_effort.as_ref())
                || unknown(own.as_ref().map(|own| &own.model), &named_model)
                || unknown(own.as_ref().map(|own| &own.effort), &named_effort);
            return match own {
                Some(own) if !new => own,
                // What is not named is what volee chooses, and it is said.
                _ => Doer {
                    new: true,
                    model: named_model.or(model),
                    effort: named_effort.or(effort),
                    why: None,
                },
            };
        }
        match own {
            Some(own)
                if !choice.recognised
                    || !other_model(model.as_ref())
                    || hand.is_some_and(|hand| self.goes_on(hand)) =>
            {
                own
            }
            _ => Doer {
                new: true,
                model,
                effort,
                why: choice.recognised.then_some(choice.reason),
            },
        }
    }

    /// Whether `agent` rests, with the cache of its conversation still warm, and not
    /// heavy: a new one would write its start again, so a level of work alone never
    /// replaces it (ADR 0094, point 1). What was not read is no reason to keep it.
    fn goes_on(&self, agent: &UiAgent) -> bool {
        let warm = (agent.cache.as_ref()).is_some_and(|c| c.at(self.now) == CacheState::Warm);
        // Two thirds of a smaller window, as the daemon counts.
        let window = agent.context_window.as_ref().map(|window| window.tokens);
        let heavy = window.map_or(HEAVY, |window| HEAVY.min(window / 3 * 2));
        let light = agent.context_tokens.is_some_and(|tokens| tokens < heavy);
        warm && light && self.rests(agent)
    }

    /// Whether an agent could be given something now.
    fn rests(&self, agent: &UiAgent) -> bool {
        matches!(
            self.own_status(agent),
            Status::Idle | Status::Finished | Status::Result | Status::Stuck | Status::Merged
        )
    }

    /// The agents of a mission that could get `action` now, as far as this screen
    /// knows: the daemon chooses among them, and may see that none is free.
    pub(crate) fn free_for(&self, card: &MissionCard, action: &Action) -> Vec<&UiAgent> {
        let named = |name: &Option<String>| {
            let name = name.clone().filter(|n| !n.is_empty() && n != "default");
            name.map(|name| name.to_lowercase())
        };
        let model = named(&action.model).map(|model| family(&model));
        let effort = named(&action.effort);
        let fits = |agent: &UiAgent| {
            let runs = agent.model.as_deref().map(family);
            (model.is_none() || runs == model) && (effort.is_none() || agent.effort == effort)
        };
        let holds = |agent: &UiAgent| {
            let its = |a: &Action| a.holds_its_agent() && a.agent == agent.launch;
            agent.launch.is_some() && card.actions.iter().any(its)
        };
        let all = self.snapshot.agents.iter();
        // A fresh agent takes it: none that is there could.
        all.filter(|_| !action.fresh)
            .filter(|agent| super::facts::works_for(agent, card))
            .filter(|agent| agent.alive && agent.ended.is_none() && self.rests(agent))
            .filter(|agent| !holds(agent) && fits(agent))
            .collect()
    }

    /// The same for an action of the list.
    pub(crate) fn doer_of(
        &self,
        card: &MissionCard,
        action: &Action,
        chosen: Option<&Named>,
    ) -> Doer {
        let named = (action.model.is_some() || action.effort.is_some()).then(|| {
            let or = |name: &Option<String>| name.clone().unwrap_or_default();
            (or(&action.model), or(&action.effort))
        });
        let words = action.words.as_deref().unwrap_or(&action.goal);
        let doer = self.doer(card, words, chosen.or(named.as_ref()), chosen.is_some());
        if action.fresh {
            // What an agent was stuck on never goes to one that was there.
            return Doer {
                new: true,
                why: Some("takes over what was stuck"),
                ..doer
            };
        }
        doer
    }

    /// Who does the release of a version: the agent there, whatever the words of
    /// the release would choose, else the one volee chooses for it.
    pub(crate) fn releaser(&self, card: &MissionCard, release: &Action) -> Doer {
        let there = self.hand_of(card).map(|agent| Doer {
            new: false,
            model: agent.model.as_deref().map(family),
            effort: agent.effort.clone(),
            why: None,
        });
        there.unwrap_or_else(|| self.doer(card, &release.goal, None, false))
    }

    /// What the agent of an action that started runs on.
    pub(crate) fn ran_on(&self, action: &Action) -> String {
        let agent = self.agent_of(action);
        let model = agent.and_then(|a| a.model.as_deref().map(family));
        let effort = agent.and_then(|a| a.effort.clone());
        runs(
            action.model.clone().or(model).as_deref(),
            action.effort.clone().or(effort).as_deref(),
        )
    }

    /// The agent an action waits for, by name.
    pub(crate) fn waits_for(&self, action: &Action) -> Option<String> {
        let launch = action.waits_for()?;
        let mut agents = self.snapshot.agents.iter();
        let agent = agents.find(|a| a.launch.as_deref() == Some(launch));
        Some(agent.map_or_else(|| "its agent".to_owned(), Self::name))
    }

    /// The agent of an action, while it is listed.
    pub(crate) fn agent_of(&self, action: &Action) -> Option<&UiAgent> {
        let launch = action.agent.as_ref()?;
        let mut agents = self.snapshot.agents.iter();
        agents.find(|a| a.launch.as_ref() == Some(launch))
    }
}

/// What an agent proposed and nobody started yet.
pub(crate) fn is_offered(action: &Action) -> bool {
    action.origin == Origin::Proposed
        && action.state == Step::Next
        && action.started_by.is_none()
        && !action.release
}
