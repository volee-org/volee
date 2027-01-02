//! The words of the setting: the three positions as they are asked, and each
//! practice in plain words, with what will happen and an example.

use volee_core::practice::{
    AGENTS_AT_ONCE, AUTO_MERGE, CHECK_IN_BRIEF, CLOSE_FINISHED, COORDINATOR_WORTH, Class,
    HAND_OVER, HEAVY_SESSION, LONG_WAIT, MODEL_BY_TASK, OLD_GUESSED_WAITS, Position, Practice,
    QUIET_REPORTS, QUOTA_STOP, RIGHT_WINDOW, SAME_FILE, SHARE_MACHINE, SHORT_INSTRUCTIONS,
    STUCK_AGENT, Verdict,
};

/// The question, asked once.
pub(crate) const QUESTION: &str = "Good practice with your agents: what does volee do by itself?";

/// What no position changes, said under the three.
pub(crate) const NEVER_AUTOMATIC: &str = "Whatever you choose, volee never deletes work, merges on \
     red or publishes without your yes.";

/// Where it is changed later.
pub(crate) const LATER: &str = "You change it in the settings (,), for everything, a project or a \
     mission.";

/// Said to somebody who updated: nothing moves until they answer.
pub(crate) const UPDATED: &str =
    "New in this version. Until you answer, nothing changes: volee does and says nothing new.";

/// A position as it is asked: what volee does, and one example.
pub(crate) const fn position(position: Position) -> (&'static str, &'static str) {
    match position {
        Position::LookAfter => (
            "It does what costs you nothing, and tells you in the Journal with how to undo \
             it. What changes how you work is proposed, unless you set it apart.",
            "A report that asks nothing waits for your lead's next turn instead of waking it.",
        ),
        Position::Propose => (
            "It does nothing by itself: it advises at a calm moment, and one key does it.",
            "\"3 reports woke your lead in 5 minutes: group them? y yes  n not now  a always\"",
        ),
        Position::Never => (
            "Nothing is done, nothing is said. volee shows your agents and right numbers.",
            "Reports, models and merges stay exactly as you drive them.",
        ),
    }
}

/// What a person reads of a practice.
pub(crate) struct Words {
    /// Its name.
    pub(crate) name: &'static str,
    /// What it is about.
    pub(crate) about: &'static str,
    /// What happens when volee does it.
    pub(crate) does: &'static str,
    /// What happens when volee proposes it, with an example.
    pub(crate) proposes: &'static str,
    /// What happens when volee does nothing.
    pub(crate) nothing: &'static str,
    /// What it never does, when that must be said.
    pub(crate) limit: Option<&'static str>,
}

/// Why volee does nothing of `name` in this version whatever its position,
/// when that is so: the sentence of the constant that says so, shown as it is.
pub(crate) fn only_by_the_command(name: &str) -> Option<&'static str> {
    (name == HAND_OVER && volee_proto::hand::ONLY_BY_THE_COMMAND)
        .then_some(volee_proto::hand::WHY_ONLY_BY_THE_COMMAND)
}

/// Whether `name` is read only at a launch, where it fills in or says one
/// line: "volee looks after it" and "volee proposes" then do the same.
pub(crate) fn at_a_launch(name: &str) -> bool {
    name == MODEL_BY_TASK || name == AGENTS_AT_ONCE
}

/// Why volee asks first for `name` whatever its position, when it does: the
/// sentence of the constant that says so, shown as it is.
pub(crate) fn asks_first(name: &str) -> Option<&'static str> {
    if only_by_the_command(name).is_some() {
        return None;
    }
    if name == HAND_OVER && volee_proto::hand::ONLY_ON_A_YES {
        return Some(volee_proto::hand::WHY_ONLY_ON_A_YES);
    }
    (name == COORDINATOR_WORTH && volee_proto::grow::ONLY_ON_A_YES)
        .then_some(volee_proto::grow::WHY_ONLY_ON_A_YES)
}

/// The words of `name`; none for a practice this interface is too old to know.
#[allow(clippy::too_many_lines)] // one arm per practice
pub(crate) fn of(name: &str) -> Option<Words> {
    let words = |name, about, does, proposes, nothing| Words {
        name,
        about,
        does,
        proposes,
        nothing,
        limit: None,
    };
    Some(match name {
        HEAVY_SESSION => words(
            "a heavy session",
            "A long conversation is sent whole with every message. Past a size, a fresh agent \
             costs less.",
            "When a lead is heavy and rests with its cache warm, volee asks it once, late \
             in its rest, to write its notes. The fresh conversation itself waits for your \
             yes.",
            "\"builder's conversation is 260k: each turn reads all of it again. Give it a \
             fresh conversation? y yes  n not now  a always\"",
            "Nothing is done or said. The size stays on the card.",
        ),
        MODEL_BY_TASK => words(
            "a model by kind of task",
            "At launch, the model and the effort follow the kind of task, and the reason is \
             printed. Neither is changed in the middle of a task to save.",
            "A launch fills in the model and the effort from the words of the task and says \
             why: a small fix starts on a small model, a design on a large one. The one you \
             name always wins, and d keeps your own.",
            "The same as when volee looks after it: the launch fills in the model and the \
             effort from the task and says why, and d keeps your own.",
            "A launch of a worker or a coordinator uses your own default.",
        ),
        QUIET_REPORTS => words(
            "quiet reports",
            "A report wakes the agent above, which then sends its whole context again.",
            "A report that asks nothing waits for the next turn of the agent above and goes \
             with it. One that needs it wakes it. A held report is shown, and volee report \
             now sends it.",
            "\"a report woke lead for nothing: 80k tokens\": nothing is left to do for that \
             one, a always holds the next ones that ask nothing, n not now.",
            "Reports leave as they did before.",
        ),
        CHECK_IN_BRIEF => words(
            "a check in each brief",
            "An agent that can run a check that passes or fails goes on alone.",
            "A task has a field for its check, written in the brief before the work. A task \
             without one starts all the same, and the launch says so once.",
            "At launch: \"no check named: add one, such as your test command? y yes  n start \
             without\"",
            "The brief is your words only.",
        ),
        AGENTS_AT_ONCE => words(
            "agents at once",
            "Every agent at work draws on the same quota.",
            "A launch that puts more than 3 agents at work says it in one line: \"3 agents work \
             now, this makes 4, above 3\". It starts as you asked.",
            "A launch that puts more than 3 agents at work says it in one line: \"3 agents work \
             now, this makes 4, above 3\". It starts as you asked.",
            "Nothing is said at a launch.",
        ),
        SAME_FILE => words(
            "two agents on one file",
            "Two agents that edit the same file overwrite each other.",
            "A launch whose task names a file that an action in hand also names says it in one \
             line. It stops nothing and tells no agent.",
            "",
            "",
        ),
        SHORT_INSTRUCTIONS => words(
            "instructions too long",
            "An instruction file is loaded by every agent, and paid at every turn.",
            "The file opens in your editor when it is loaded too long.",
            "\"CLAUDE.md is 412 lines, loaded by 4 agents: open it? y yes  n not now\"",
            "Nothing is said.",
        ),
        RIGHT_WINDOW => words(
            "the right percentage",
            "The card shows the context against the window where Claude Code compacts, or \
             tokens when that window is not known.",
            "It is a display.",
            "",
            "",
        ),
        QUOTA_STOP => words(
            "the limit of your subscription",
            "At the limit every agent stops in the middle of its work, until the reset.",
            "From 80 % of the 5 hours or of the week, next actions and the launches of agents \
             wait for the reset, then go on one at a time. Nobody at work is stopped, and your \
             own launches never wait.",
            "\"82 % of the 5 hours is used: start nothing more until 15:10? y yes  n not now  \
             a always\"",
            "Nothing is said and nothing waits. `volee usage` still says the share.",
        ),
        LONG_WAIT => words(
            "a command that only waits",
            "An agent that only sleeps and looks again never ends its turn, and no message \
             reaches it.",
            "Its card and the Journal say since when it has only waited. volee stops nothing.",
            "",
            "",
        ),
        COORDINATOR_WORTH => words(
            "a coordinator when needed",
            "A coordinator adds about a third to the cost of two workers, and about a \
             quarter from three. What it brings beyond tokens is in no figure.",
            "When a second agent joins a mission and both tasks name the same file, or one \
             names the action of the other, or a third agent joins, a fresh coordinator \
             above them is proposed. It starts only on your yes, and nobody is stopped.",
            "\"2 agents and no coordinator: the tasks of cart and totals both name \
             src/cart.rs. Start a fresh coordinator above them? y yes  n not now  a \
             always\"",
            "Nothing is said.",
        ),
        STUCK_AGENT => words(
            "an agent that is stuck",
            "After two failed tries on the same problem, its brief asks an agent to stop \
             and say it (volee done --stuck), not to try a third way.",
            "An action for a fresh agent is proposed in the mission, with the lines of the one \
             that was stuck. It starts only when you start it, and nobody is stopped.",
            "When that agent rests: \"builder is stuck on action 3 after two tries: propose a \
             fresh agent with its lines? y yes  n not now  a always\"",
            "The action is marked stuck with its lines, and nothing is proposed.",
        ),
        HAND_OVER => Words {
            limit: Some(
                "No commit is ever moved, rewritten, merged or pushed by volee: the agent \
                 delivers them itself, with volee deliver. Never to another project, never an \
                 agent that works or asks. `volee mission handover <agent> --back` takes it \
                 back.",
            ),
            ..words(
                "the work that is left",
                "A mission ends while one of its agents still holds commits it did not \
                 deliver, and another open mission of the same project is where they belong. \
                 The three choices: keep the mission open (never), ask me (propose), hand over \
                 (volee looks after it).",
                "The agent becomes a worker of the other mission, with an action there to \
                 deliver what it holds, and reads that once at its next turn. Nobody is woken, \
                 and the Journal says it with the way back. Done only where you set this very \
                 practice apart.",
                "When that agent rests: \"refunds ends: wren holds 2 commits that refunds did \
                 not get. returns can take it: hand wren over? y yes  n not now  a always\"",
                "Nothing is said. The mission stays open with that work, yours to merge, to \
                 hand over (volee mission handover) or to set aside.",
            )
        },
        SHARE_MACHINE => Words {
            limit: Some(
                "This spares the disk and sets who starts first: it saves no minutes. volee \
             counts the runs its hooks hear (at least that many run), never a load average. \
             It delays, refuses and stops no command: only the next action of a mission \
             waits, 15 min at most, and U lets it go. Who goes first is share.first in \
             config.lua: nobody (all go on together when a run ends), by_hand (you say who, \
             with U) or nearest (the mission with the fewest actions left, a rule of thumb, \
             not a measure).",
            ),
            ..words(
                "share the machine",
                "Several whole test runs at once share the processors and the disk. From two, \
                 the top line says how many volee sees, for everybody.",
                "While at least 2 whole test runs are seen (share.at_once), the next action of \
             a mission waits. Its line says why and since when, U lets it go, and it goes \
             on after 15 min at most. When a run ends it goes on as share.first says. The \
             Journal says both.",
                "\"cart started its next action among at least 2 whole test runs at once: hold \
                 the next ones? y yes  n not now  a always\"",
                "Nothing is held and nothing is advised. The count stays on the top line.",
            )
        },
        AUTO_MERGE => Words {
            limit: Some(
                "Its limit: a check registered more than a minute after all the others passed \
                 is not waited for, unless GitHub requires it. Never while a check is red or \
                 unknown, and never work that a rule marks as risky.",
            ),
            ..words(
                "automatic merge",
                "Finished work whose checks all pass is merged without a key, where you set it \
             apart, project by project, or where rules.lua lists the project.",
                "Finished work that passes is merged by itself, and the Journal says it.",
                "Finished work that passes is offered: your yes merges it, and m still does.",
                "Finished work waits for you, and m merges it. A project that rules.lua lists \
                 keeps its automatic merge until you choose for that project.",
            )
        },
        OLD_GUESSED_WAITS => Words {
            limit: Some(
                "Only a guess: a question, a permission and what an agent said itself with \
                 `volee waits` never leave by themselves. Nothing is sent and nobody is \
                 stopped. `volee waits --back <agent>` shows it again, and so does the agent \
                 when it says it again.",
            ),
            ..words(
                "old guessed waits",
                "volee reads in the last words of an agent that it seems to wait for you. It \
                 is a guess, and old ones pile up in front of you.",
                "A guess older than 24 h is set aside, and the Journal says it with how to \
                 get it back.",
                "\"wren seems to wait for you for 2 days: set it aside? y yes  n not now  a \
                 always\"",
                "A guessed wait stays until you answer it or set it aside with x.",
            )
        },
        CLOSE_FINISHED => Words {
            limit: Some(
                "Its limit: only what your own close removes with proof. A worktree with a \
                 change, a branch that is not proven in its base, a build or any file git \
                 ignores, an agent that cannot be placed: the mission stays open and volee \
                 says why. It stops only the agents of that mission that rest, with \
                 nothing running, asked or unread, never a lead, and their conversations \
                 stay.",
            ),
            ..words(
                "close a finished mission",
                "A mission whose every action is done, with nobody at work and nothing that \
                 waits, stays in your lists until you close it. It is done by itself only \
                 where you set it apart.",
                "After 10 minutes with nothing moving in it, volee runs your own close on it. \
                 The Journal says what was removed, and History keeps the mission.",
                "\"refunds is finished: every action is done. Close it? y yes  n not now  a \
                 always\"",
                "A finished mission stays open until you close it (space a c).",
            )
        },
        _ => return None,
    })
}

/// The name of `practice` as a person reads it.
pub(crate) fn name(practice: &str) -> &str {
    of(practice).map_or(practice, |words| words.name)
}

/// A position in a word or two, for the line of a scope.
pub(crate) const fn brief(position: Position) -> &'static str {
    match position {
        Position::LookAfter => "looks after",
        Position::Propose => "proposes",
        Position::Never => "never",
    }
}

/// What a line says volee does, in a word or two.
pub(crate) fn short(practice: &Practice, verdict: Verdict) -> &'static str {
    // What this version does not do at all, and what it only does on a yes.
    if only_by_the_command(practice.name).is_some() {
        return "nothing";
    }
    if verdict == Verdict::Do && asks_first(practice.name).is_some() {
        return "proposes";
    }
    // What only a launch says, the same under both positions.
    if at_a_launch(practice.name) && verdict != Verdict::Nothing {
        return "at a launch";
    }
    match (practice.class, verdict) {
        (Class::Forced, _) => "always",
        (Class::Fact, _) => "shown",
        (_, Verdict::Do) => "does it",
        (_, Verdict::Propose) => "proposes",
        (_, Verdict::Nothing) => "nothing",
    }
}

/// Why the arrows change nothing on the line of `practice`.
pub(crate) const fn unchanged(practice: &Practice) -> &'static str {
    match practice.class {
        Class::Forced => "it protects the work: no setting turns it off",
        _ => "it is a fact, shown to everybody: there is nothing to choose",
    }
}

#[cfg(test)]
mod tests {
    use volee_core::practice::{PRACTICES, find};

    use super::*;

    /// The question of the guided start and what is said around it name
    /// nothing that is not in this version.
    #[test]
    fn the_question_of_the_guided_start_names_nothing_that_is_not_in_this_version() {
        let mut said = vec![QUESTION, NEVER_AUTOMATIC, LATER, UPDATED];
        for position in Position::ALL {
            let (does, example) = super::position(position);
            said.extend([does, example]);
        }
        for name in volee_core::practice::NOT_IN_THIS_VERSION {
            let plain = of(name).unwrap().name;
            for text in &said {
                assert!(
                    !text.contains(name) && !text.contains(plain),
                    "{name}: {text}"
                );
            }
        }
    }

    /// The word on the row is what the detail and `volee practice` say: nothing
    /// for what this version does not do, proposes for what only a yes does.
    #[test]
    fn the_word_of_a_row_is_what_really_happens_at_each_position() {
        let hand = find(HAND_OVER).unwrap();
        let grows = find(COORDINATOR_WORTH).unwrap();
        for verdict in [Verdict::Do, Verdict::Propose, Verdict::Nothing] {
            assert_eq!(short(hand, verdict), "nothing", "{verdict:?}");
        }
        assert_eq!(short(grows, Verdict::Do), "proposes");
        assert_eq!(short(grows, Verdict::Propose), "proposes");
        assert_eq!(short(grows, Verdict::Nothing), "nothing");
        assert_eq!(short(find(AUTO_MERGE).unwrap(), Verdict::Do), "does it");
        for name in [MODEL_BY_TASK, AGENTS_AT_ONCE] {
            let practice = find(name).unwrap();
            assert_eq!(short(practice, Verdict::Do), "at a launch");
            assert_eq!(short(practice, Verdict::Propose), "at a launch");
            assert_eq!(short(practice, Verdict::Nothing), "nothing");
        }
    }

    /// While a hand over needs a yes, its row shows the sentence of the
    /// constant itself, one copy, and no other practice has one.
    #[test]
    fn the_row_of_the_work_that_is_left_shows_why_volee_asks_first() {
        let why = volee_proto::hand::WHY_ONLY_ON_A_YES;
        // In this version it does nothing at all, and the row says that one.
        let off = volee_proto::hand::WHY_ONLY_BY_THE_COMMAND;
        assert!(volee_proto::hand::ONLY_ON_A_YES && !why.is_empty());
        assert_eq!(only_by_the_command(HAND_OVER), Some(off));
        assert_eq!(only_by_the_command(AUTO_MERGE), None);
        assert_eq!(asks_first(HAND_OVER), None);
        assert!(!off.contains("  "), "{off}");
        assert_eq!(asks_first(AUTO_MERGE), None);
        // Written to be shown as it is: no run of spaces, and no second copy.
        assert!(!why.contains("  "), "{why}");
        assert!(
            !of(HAND_OVER)
                .unwrap()
                .limit
                .unwrap()
                .contains("once in three")
        );
    }

    /// While a coordinator above a mission that grows needs a yes, its row shows
    /// the sentence of the constant itself, one copy.
    #[test]
    fn the_row_of_a_coordinator_shows_why_volee_asks_first() {
        let why = volee_proto::grow::WHY_ONLY_ON_A_YES;
        assert_eq!(
            asks_first(COORDINATOR_WORTH),
            volee_proto::grow::ONLY_ON_A_YES.then_some(why)
        );
        // Written to be shown as it is: no run of spaces, and no second copy.
        assert!(!why.contains("  "), "{why}");
        let said = of(COORDINATOR_WORTH).unwrap();
        for text in [said.does, said.proposes, said.about] {
            assert!(!text.contains("twice in a row"), "{text}");
        }
    }

    #[test]
    fn every_practice_has_its_words_and_what_can_be_chosen_has_an_example_for_each_answer() {
        for practice in PRACTICES {
            let words = of(practice.name).unwrap_or_else(|| panic!("{}", practice.name));
            assert!(!words.about.is_empty() && !words.does.is_empty());
            if practice.is_chosen() {
                assert!(!words.proposes.is_empty(), "{}", practice.name);
                assert!(!words.nothing.is_empty(), "{}", practice.name);
            }
        }
        // The automatic merge says its limit.
        assert!(of(AUTO_MERGE).unwrap().limit.unwrap().contains("a minute"));
    }
}
