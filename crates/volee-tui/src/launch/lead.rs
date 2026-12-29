//! The brief of a lead: what volee does with the agents, and what the lead
//! does on its first turn. Plain text; the lead reads it as its instructions.
//!
//! The text itself is `briefs/lead.md` (ADR 0078): never edit, hand out work,
//! ask the person with written choices, never delete without a yes, never
//! wait in a loop, and a first turn that takes stock of the machine.

use super::briefs::{LEAD, fill};
use super::together::SHARING;

/// What the brief is made of.
pub(super) struct Lead<'a> {
    /// The lead's name.
    pub name: &'a str,
    /// The command that runs volee, quoted for a shell.
    pub volee: &'a str,
    /// The known repositories, one `- name: path` line each.
    pub known: &'a str,
    /// What it is told about the model and effort of what it launches.
    pub told: &'a str,
    /// The model word for its example commands.
    pub model: &'a str,
    /// The effort word for its example commands.
    pub effort: &'a str,
    /// How it follows what it launched.
    pub follow: &'a str,
    /// Whether the person lets it answer for them (ADR 0031).
    pub answers: bool,
    /// How finished work reaches the main branch.
    pub flow: &'a str,
    /// The commands that set a session's role, from [`link_commands`].
    pub linking: &'a str,
}

/// What a lead is told when it was started with nothing to do: one short
/// human sentence, the only text the person sees in its terminal. What to do
/// with it (the first turn) is in the brief, in the system prompt.
pub(super) const FIRST_MESSAGE: &str = "Take stock of my projects and propose a tidy-up.";

/// The commands that put a session in its place, for the lead's brief.
pub(super) fn link_commands(volee: &str) -> String {
    format!(
        "Put a session in its place (it changes only how volee lists it; nothing is typed in). \
         <session> is an id, the start of an id or a name:\n\
         \x20 {volee} link <session> worker --mission <name>      a worker of that mission\n\
         \x20 {volee} link <session> worker --lead <lead>          a worker straight under that lead\n\
         \x20 {volee} link <session> mission <name> [--lead <lead>] [--objective <text>]   its coordinator\n\
         \x20 {volee} link <session> lead                          make it a lead\n\
         \x20 {volee} link <session> alone                         on its own (also how you unlink)\n"
    )
}

/// The whole text: volee's own for a lead, its named places filled.
pub(super) fn brief(lead: &Lead) -> String {
    let in_their_place = if lead.answers {
        "Answer in their place only the questions volee reports to you as yours to answer, with \
         `volee answer`"
    } else {
        "Never answer in their place"
    };
    // The same choice, for the workers of a coordinator.
    let worker = format!("{}{}", lead.model, lead.effort).replace(" --", " --worker-");
    fill(
        LEAD,
        &[
            ("name", lead.name),
            ("volee", lead.volee),
            ("known", lead.known),
            ("model", lead.model),
            ("effort", lead.effort),
            ("worker", &worker),
            ("told", lead.told),
            ("sharing", SHARING),
            ("follow", lead.follow.trim_end()),
            ("flow", lead.flow.trim_end()),
            ("linking", lead.linking),
            ("first", ""),
            ("in_their_place", in_their_place),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> String {
        brief(&Lead {
            name: "chief",
            volee: "volee",
            known: "- api: /code/api",
            told: "",
            model: " --model sonnet",
            effort: "",
            follow: "",
            answers: false,
            flow: "",
            linking: &link_commands("volee"),
        })
    }

    #[test]
    fn it_keeps_notes_of_what_the_person_decided() {
        let text = text();
        assert!(text.contains("YOUR NOTES\nOnly when volee asks for your notes, keep"));
        assert!(text.contains("`volee note \"<what they decided>\"`"));
        assert!(text.contains("`volee note \"nothing to keep\"`"));
        // Two lines of a terminal, heading apart: nothing is asked at each turn.
        let notes = text.split("YOUR NOTES\n").nth(1).unwrap();
        assert!(notes.split("\n\n").next().unwrap().len() < 200);
    }

    #[test]
    fn it_names_every_role() {
        let text = text();
        for role in [
            "lead:",
            "coordinator:",
            "worker:",
            "subagent:",
            "on its own:",
        ] {
            assert!(text.contains(role), "{role}");
        }
        assert!(text.contains("whatever AI runs it"));
    }

    #[test]
    fn the_first_turn_takes_stock_and_proposes() {
        let text = text();
        assert!(text.contains("YOUR FIRST TURN"));
        assert!(text.contains(FIRST_MESSAGE));
        assert!(text.contains("change nothing before the person says yes"));
        for what in [
            "Sessions with no role",
            "already merged",
            "finished or dead",
            "Orphan branches",
        ] {
            assert!(text.contains(what), "{what}");
        }
        assert!(text.contains("`volee propose -- git worktree remove <path>`"));
    }

    #[test]
    fn the_first_turn_ends_with_the_question_and_the_short_message_is_only_the_signal() {
        let text = text();
        assert!(text.contains("Your first turn ENDS with that question"));
        assert!(text.contains("never with a sentence"));
        assert!(text.contains("only the signal to start"));
    }

    #[test]
    fn the_first_message_is_a_short_human_sentence() {
        assert!(FIRST_MESSAGE.len() < 80 && !FIRST_MESSAGE.contains("FIRST TURN"));
    }

    #[test]
    fn the_perimeter_is_named_and_outside_it_the_person_is_asked() {
        let text = text();
        assert!(text.contains("Your perimeter is the repositories listed above"));
        assert!(text.contains("not the folder the volee program sits in"));
    }

    #[test]
    fn nothing_is_deleted_without_a_yes_and_questions_have_choices() {
        let text = text();
        assert!(text.contains("never delete anything without the person's yes"));
        assert!(text.contains("goes through the question tool (AskUserQuestion), with its choices written"));
        assert!(text.contains("recommended one first"));
        assert!(text.contains("never forbid it the question tool, in a task or a message"));
        assert!(text.contains("never carries words for you"));
    }

    #[test]
    fn the_link_commands_are_the_ones_the_cli_takes() {
        let text = text();
        for command in [
            "volee link <session> worker --mission <name>",
            "volee link <session> worker --lead <lead>",
            "volee link <session> mission <name>",
            "volee link <session> lead",
            "volee link <session> alone",
        ] {
            assert!(text.contains(command), "{command}");
        }
    }

    /// Writes the text the person asked to read; run on demand.
    #[test]
    #[ignore = "writes the brief where the person reads it"]
    fn write_the_brief_for_reading() {
        let Some(dir) = std::env::var_os("VOLEE_BRIEF_OUT") else {
            return;
        };
        std::fs::write(dir, text()).unwrap();
    }
}
