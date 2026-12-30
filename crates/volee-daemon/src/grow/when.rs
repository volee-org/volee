//! When a coordinator is proposed above the agents of a mission nobody
//! coordinates, and when one may be started there (ADR 0084). Pure: each
//! answer comes from what is written, never from what an agent said.

use volee_core::named::{actions_in, paths_in, same};
use volee_proto::grow::{AGENTS_WITH_NO_FACT, Fact};

/// What one agent of the mission was asked, in the words of its task and of
/// the action it does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Task {
    /// The agent, by name.
    pub(crate) name: String,
    /// The number of the action it does, when it has one.
    pub(crate) action: Option<u32>,
    /// The words.
    pub(crate) words: String,
}

/// The fact that says the works of `tasks` depend on each other: a path two of
/// them name, then an action of one that another names. With neither, their
/// number alone from [`AGENTS_WITH_NO_FACT`]. Two agents of one repository
/// with nothing in common are independent: nothing is said.
pub(crate) fn fact(mission: &str, tasks: &[Task]) -> Option<Fact> {
    if tasks.len() < 2 {
        return None;
    }
    let pairs = || {
        let all = tasks.iter().enumerate();
        all.flat_map(|(at, one)| tasks[at + 1..].iter().map(move |other| (one, other)))
    };
    for (one, other) in pairs() {
        let theirs = paths_in(&other.words);
        let mut mine = paths_in(&one.words).into_iter();
        if let Some(path) = mine.find(|path| theirs.iter().any(|other| same(path, other))) {
            return Some(Fact::Path {
                path,
                one: one.name.clone(),
                other: other.name.clone(),
            });
        }
    }
    for who in tasks {
        let named = actions_in(&who.words, mission);
        let of = tasks.iter().find(|of| {
            of.name != who.name && of.action.is_some_and(|action| named.contains(&action))
        });
        if let Some((of, action)) = of.and_then(|of| Some((of, of.action?))) {
            return Some(Fact::Action {
                who: who.name.clone(),
                action,
                of: of.name.clone(),
            });
        }
    }
    (tasks.len() >= AGENTS_WITH_NO_FACT).then_some(Fact::Many {
        agents: tasks.len(),
    })
}

/// Where a mission is, for who would coordinate it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum State {
    /// Open, and nobody coordinates it.
    #[default]
    Alone,
    /// It is being closed.
    Closing,
    /// An agent coordinates it in a session of its own.
    Coordinated,
    /// It was given a coordinator since it was opened, which is to come.
    Growing,
}

/// A mission, when somebody asks for a coordinator above its agents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Now<'a> {
    /// The name it is called.
    pub(crate) name: &'a str,
    /// Whether somebody coordinates it, or it ends.
    pub(crate) state: State,
    /// The agent somebody linked as its coordinator, by name.
    pub(crate) linked: Option<String>,
    /// How many agents work in it, or are being started.
    pub(crate) agents: usize,
    /// The name asked for the coordinator, and who has it already.
    pub(crate) wanted: &'a str,
    pub(crate) taken: bool,
}

/// Why no coordinator is started above the agents of the mission, in one
/// sentence. Nothing was changed.
pub(crate) fn may(now: &Now<'_>) -> Result<(), String> {
    let name = now.name;
    match now.state {
        State::Closing => {
            return Err(format!(
                "the mission {name} is being closed: no coordinator is started in it"
            ));
        }
        State::Growing => {
            return Err(format!(
                "a coordinator is being started above the mission {name} already"
            ));
        }
        State::Coordinated => return Err(format!("the mission {name} has a coordinator already")),
        State::Alone => {}
    }
    if let Some(linked) = &now.linked {
        return Err(format!(
            "{linked} was linked as the coordinator of the mission {name}: it has one already"
        ));
    }
    if now.agents == 0 {
        return Err(format!(
            "nobody works in the mission {name}: a coordinator would coordinate nothing. Launch \
             an agent in it first"
        ));
    }
    if now.taken {
        return Err(format!(
            "an agent is called {} already: give the coordinator another name",
            now.wanted
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(name: &str, action: u32, words: &str) -> Task {
        Task {
            name: name.to_owned(),
            action: Some(action),
            words: words.to_owned(),
        }
    }

    #[test]
    fn one_agent_is_never_a_reason() {
        assert_eq!(fact("refunds", &[]), None);
        let one = [task("cart", 1, "Rewrite src/cart.rs, see action 1")];
        assert_eq!(fact("refunds", &one), None);
    }

    #[test]
    fn two_agents_with_nothing_in_common_are_independent() {
        // The same repository and the same subject say nothing: no guess.
        let tasks = [
            task("cart", 1, "Make the cart faster"),
            task("totals", 2, "Add a total to the cart page"),
        ];
        assert_eq!(fact("refunds", &tasks), None);
    }

    #[test]
    fn a_path_named_in_two_tasks_is_a_fact_and_says_which() {
        let tasks = [
            task("cart", 1, "Rewrite `src/cart.rs` and its tests"),
            task("totals", 2, "Add a total in cart.rs"),
        ];
        let read = fact("refunds", &tasks).expect("a fact");
        assert_eq!(
            read.says(),
            "the tasks of cart and totals both name src/cart.rs"
        );
        // A folder holds its files; a part of a name is not a name.
        let folder = [
            task("cart", 1, "Move everything in src/"),
            task("totals", 2, "Change src/total.rs"),
        ];
        assert!(matches!(fact("refunds", &folder), Some(Fact::Path { .. })));
        let part = [
            task("cart", 1, "Change cart.rs"),
            task("totals", 2, "Change art.rs"),
        ];
        assert_eq!(fact("refunds", &part), None);
    }

    #[test]
    fn a_task_that_names_the_action_of_another_is_a_fact() {
        let tasks = [
            task("cart", 1, "Rewrite the cart"),
            task("totals", 2, "Once action 1 is delivered, add the totals"),
        ];
        assert_eq!(
            fact("refunds", &tasks).map(|fact| fact.says()),
            Some("the task of totals names action 1, which cart does".to_owned())
        );
        let by_mission = [
            task("cart", 1, "Rewrite the cart"),
            task("totals", 2, "Go on from refunds/1"),
        ];
        assert!(matches!(
            fact("refunds", &by_mission),
            Some(Fact::Action { action: 1, .. })
        ));
        // Its own action, an action nobody does, another mission: nothing.
        let own = [
            task("cart", 1, "This is action 1"),
            task("totals", 2, "See action 7 and other/1"),
        ];
        assert_eq!(fact("refunds", &own), None);
    }

    #[test]
    fn with_no_fact_three_agents_are_one() {
        let tasks = [
            task("cart", 1, "Make the cart faster"),
            task("totals", 2, "Add the totals"),
            task("mails", 3, "Send the mail"),
        ];
        assert_eq!(fact("refunds", &tasks), Some(Fact::Many { agents: 3 }));
        // What is written goes first: it says more.
        let named = [
            task("cart", 1, "Change src/cart.rs"),
            task("totals", 2, "Add the totals"),
            task("mails", 3, "Read src/cart.rs first"),
        ];
        assert!(matches!(fact("refunds", &named), Some(Fact::Path { .. })));
    }

    fn now() -> Now<'static> {
        Now {
            name: "refunds",
            agents: 2,
            wanted: "refunds-coordinator",
            ..Now::default()
        }
    }

    #[test]
    fn each_refusal_says_why_and_a_mission_of_agents_passes() {
        assert_eq!(may(&now()), Ok(()));
        let refused = |now: Now<'_>, word: &str| {
            let why = may(&now).expect_err("refused");
            assert!(why.contains(word), "{why}");
            assert!(why.contains("refunds"), "{why}");
        };
        refused(
            Now {
                state: State::Closing,
                ..now()
            },
            "being closed",
        );
        refused(
            Now {
                state: State::Growing,
                ..now()
            },
            "being started",
        );
        refused(
            Now {
                state: State::Coordinated,
                ..now()
            },
            "has a coordinator already",
        );
        refused(
            Now {
                linked: Some("ada".to_owned()),
                ..now()
            },
            "ada was linked",
        );
        refused(Now { agents: 0, ..now() }, "nobody works");
        refused(
            Now {
                taken: true,
                ..now()
            },
            "another name",
        );
    }
}
