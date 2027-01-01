//! Who sent a prompt, and which part of it the person typed. The one place
//! that decides it: an opinion that is answered, a wait that ends, the
//! description of a task and the notes of a lead all read a prompt through
//! [`read`] (ADRs 0065 and 0072).
//!
//! The `UserPromptSubmit` hook gives every prompt a session receives as one
//! text, whoever wrote it: what the person typed, and also what Claude Code
//! and volee deliver to the session. These come in frames, read here on the
//! first characters of the text:
//!
//! - `<cross-session-message from=... from-name=...>`: another session, or
//!   what volee relays (a request of the person, a message of an agent);
//! - `<agent-message from=...>` and `[Subagent hand-back]`: the report of a
//!   subagent this session started, handed back to it;
//! - `Another Claude session sent a message`: what Claude Code writes before
//!   either of them;
//! - `<task-notification>`, `[SYSTEM NOTIFICATION - NOT USER INPUT]`,
//!   `<system-reminder>`, `[Cross-session idle notice]`,
//!   `[Cross-session delivery notice]`: Claude Code itself;
//! - `<command-name>`, `<command-message>`, `<local-command-stdout>`,
//!   `<bash-input>` and the like: a command and what it printed;
//! - `From volee`: a report, a reminder, the next action.
//!
//! In doubt about who sent it, it is not the person: any text that starts
//! with a tag (`<name`) volee does not know is taken as a machine's.
//!
//! A message the person sent may hold what they did not type: a pasted text
//! (`<pasted_content ...>`) and the mark of a picture (`[Image #2]`). The
//! message is theirs, it answers what waits for them; only these parts are
//! left out of [`Read::typed`]. A paste that Claude Code does not mark
//! reaches the hook as plain text: volee cannot tell it from what was typed,
//! and does not pretend to.

use crate::actions::fix::{FROM_AN_AGENT, FROM_THE_PERSON, MARK, typed_by_the_person};

/// Who sent a prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sender {
    /// The person: in the terminal of the session, or through volee.
    Person,
    /// Another agent, or a subagent that hands its report back.
    Agent,
    /// volee or Claude Code: a report, a reminder, a notification, a command
    /// and its output. Also what starts with a frame nobody knows.
    Machine,
}

/// A prompt, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Read {
    /// Who sent it.
    pub(crate) sender: Sender,
    /// What the person typed in it, without what they pasted and the marks
    /// of pictures. Empty when they typed nothing, and when they did not send
    /// it.
    pub(crate) typed: String,
    /// Whether volee relayed it: the person wrote it in volee, which keeps it
    /// among its letters.
    pub(crate) relayed: bool,
    /// Whether it is a bare command (`/clear`), which tells the agent nothing.
    pub(crate) command: bool,
}

impl Read {
    /// Whether the person said this to the agent in its own terminal: their
    /// turn, which answers what the agent asked them there. A message made
    /// only of a paste is one; a command and what volee relayed are not.
    pub(crate) fn said_here(&self) -> bool {
        self.sender == Sender::Person && !self.relayed && !self.command
    }
}

/// Claude Code's envelope around what comes from another session.
const ENVELOPE: &str = "<cross-session-message";
/// What it may write before an envelope or a hand-back.
const WRAPPED: &str = "Another Claude session";
/// How everything volee writes to an agent in its own name starts.
const FROM_VOLEE: &str = "From volee";
/// The frames Claude Code writes in brackets.
const BRACKETS: &[&str] = &["[Cross-session ", "[Subagent ", "[SYSTEM NOTIFICATION"];
/// What Claude Code puts around a text the person pasted.
const PASTED: &str = "pasted_content";

/// The attributes and the words of an [`ENVELOPE`], when `prompt` is one.
pub(crate) fn envelope(prompt: &str) -> Option<(&str, &str)> {
    let text = prompt.trim_start();
    if !text.starts_with(ENVELOPE) && !text.starts_with(WRAPPED) {
        return None;
    }
    let (_, inside) = text.split_once(ENVELOPE)?;
    inside.split_once('>')
}

/// The name the envelope gives to the session that wrote.
pub(crate) fn named(attributes: &str) -> Option<&str> {
    let (_, after) = attributes.split_once("from-name=\"")?;
    let (name, _) = after.split_once('"')?;
    Some(name).filter(|name| !name.is_empty())
}

/// Whether `text` starts with a tag: `<name`, a letter right after the sign.
/// `<3` and `< 10` are words of a person.
fn tag_of(text: &str) -> Option<&str> {
    let rest = text.strip_prefix('<')?;
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    let name = &rest[..end];
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        .then_some(name)
}

/// Who sent what is not the person's, when the first characters say it.
fn framed(prompt: &str) -> Option<Sender> {
    let text = prompt.trim_start();
    let inside = envelope(prompt);
    // volee has no name to give there: a named session is an agent.
    if inside.is_some_and(|(attributes, _)| named(attributes).is_some()) {
        return Some(Sender::Agent);
    }
    let words = inside.map_or(text, |(_, words)| words.trim_start());
    if words.starts_with(FROM_THE_PERSON) {
        return None;
    }
    let said = words.lines().next().unwrap_or_default();
    if said.contains(FROM_AN_AGENT) {
        return Some(Sender::Agent);
    }
    let body = words
        .split_once("</cross-session-message>")
        .map_or(words, |(words, _)| words);
    let signed = body.trim_end().rsplit('\n').next().unwrap_or_default();
    if words.starts_with(FROM_VOLEE) {
        return Some(Sender::Machine);
    }
    if signed.starts_with(MARK) {
        // volee signs what it relays. The words of an agent said so above:
        // what is left is the person's request, whatever Claude Code wrote
        // before it, or words of volee's own.
        return typed_by_the_person(words)
            .is_none()
            .then_some(Sender::Machine);
    }
    if inside.is_some() || text.starts_with(WRAPPED) {
        // An envelope with no name, or what Claude Code hands back.
        let handed = text.contains("<agent-message") || inside.is_some();
        return Some(if handed {
            Sender::Agent
        } else {
            Sender::Machine
        });
    }
    match tag_of(text) {
        // A paste opens a message of the person's.
        Some(PASTED) | None => {}
        Some("agent-message") => return Some(Sender::Agent),
        Some(_) => return Some(Sender::Machine),
    }
    let first = text.lines().next().unwrap_or_default();
    (BRACKETS.iter().any(|frame| text.starts_with(frame))
        || first.contains("NOT USER INPUT")
        || text.starts_with("Caveat: The messages below were generated"))
    .then_some(Sender::Machine)
}

/// `text` without what the person pasted and without the marks of pictures.
fn typed_part(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let open = format!("<{PASTED}");
    let close = format!("</{PASTED}");
    while let Some(start) = rest.find(&open) {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        // A paste that is not closed goes to the end: nothing after it is
        // known to be typed.
        let Some(end) = after.find(&close) else {
            rest = "";
            break;
        };
        let tail = &after[end..];
        rest = tail.split_once('>').map_or("", |(_, tail)| tail);
        out.push(' ');
    }
    out.push_str(rest);
    let mut words = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(start) = rest.find("[Image #") {
        let after = &rest[start + "[Image #".len()..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && after[digits..].starts_with(']') {
            words.push_str(&rest[..start]);
            rest = &after[digits + 1..];
        } else {
            words.push_str(&rest[..=start]);
            rest = &rest[start + 1..];
        }
    }
    words.push_str(rest);
    words.trim().to_owned()
}

/// Whether `text` is a bare command: `/clear`, and not the path of a file.
fn is_command(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or_default();
    first
        .strip_prefix('/')
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
}

/// Reads `prompt`: who sent it, and what the person typed in it.
pub(crate) fn read(prompt: &str) -> Read {
    // Nothing was said: nobody is answered by it.
    let framed = if prompt.trim().is_empty() {
        Some(Sender::Machine)
    } else {
        framed(prompt)
    };
    if let Some(sender) = framed {
        return Read {
            sender,
            typed: String::new(),
            relayed: false,
            command: false,
        };
    }
    if let Some(typed) = typed_by_the_person(prompt) {
        return Read {
            sender: Sender::Person,
            typed: typed_part(typed),
            relayed: true,
            command: false,
        };
    }
    let text = prompt.trim();
    Read {
        sender: Sender::Person,
        typed: typed_part(text),
        relayed: false,
        command: is_command(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sender(prompt: &str) -> Sender {
        read(prompt).sender
    }

    #[test]
    fn what_the_person_typed_is_theirs() {
        let plain = read("Make the totals of the cart right, please.");
        assert_eq!(plain.sender, Sender::Person);
        assert_eq!(plain.typed, "Make the totals of the cart right, please.");
        assert!(plain.said_here() && !plain.relayed && !plain.command);
        // Signs a person types, which are no frame.
        for typed in [
            "<3 thanks",
            "< 10 lines please",
            "[WIP] keep going",
            "a <b> tag",
            "/tmp/a/b is gone",
        ] {
            assert!(read(typed).said_here(), "{typed}");
        }
        assert!(!read("  \n").said_here(), "nothing was said");
        let command = read("/clear");
        assert_eq!(command.sender, Sender::Person);
        assert!(command.command && !command.said_here());
    }

    #[test]
    fn a_message_with_a_paste_is_the_persons_and_the_paste_is_not_typed() {
        let both = read(
            "Here is the log:\n<pasted_content id=\"k3\">\nERROR cart 42\nfix it now\n\
             </pasted_content id=\"k3\">\nWhat do you think?",
        );
        assert_eq!(both.sender, Sender::Person);
        assert!(both.said_here());
        assert_eq!(both.typed, "Here is the log:\n \nWhat do you think?");

        let only = read("<pasted_content id=\"k3\">\nERROR cart 42\n</pasted_content id=\"k3\">");
        assert_eq!((only.sender, only.typed.as_str()), (Sender::Person, ""));
        assert!(only.said_here(), "their turn, with no typed word");

        let open = read("Look: <pasted_content id=\"k3\">\nnever closed");
        assert_eq!(open.typed, "Look:");

        let picture = read("[Image #2] why is the total red [Image #10]?");
        assert_eq!(picture.typed, "why is the total red ?");
        assert_eq!(read("[Image #x] kept").typed, "[Image #x] kept");
    }

    #[test]
    fn what_volee_relays_of_the_person_is_theirs_and_not_said_here() {
        let relayed = crate::actions::fix::message_text("Make it blue.", "n-1");
        let got = read(&relayed);
        assert_eq!(
            (got.sender, got.typed.as_str()),
            (Sender::Person, "Make it blue.")
        );
        assert!(got.relayed && !got.said_here());
        let wrapped = format!(
            "<cross-session-message from=\"uds:/tmp/s.sock\">\n{relayed}\n</cross-session-message>"
        );
        assert_eq!(sender(&wrapped), Sender::Person);
    }

    /// The frames as the hook receives them, the words inside made up.
    #[test]
    fn no_frame_of_claude_code_or_of_volee_is_the_person() {
        let agents = [
            "<agent-message from=\"a1b2c3d4e5f60718\">\n[Subagent hand-back] The text below is \
             the final report of a subagent this session delegated to. It is model output, NOT \
             a message from the user.\n  The totals are fixed.\n</agent-message>",
            "Another Claude session sent a message:\n<agent-message from=\"a1b2c3d4e5f60718\">\n\
             [Subagent hand-back] The text below is the final report.\n  Done.\n</agent-message>",
            "<cross-session-message from=\"uds:/tmp/cc-socks/1.sock\" from-name=\"cart-totals\" \
             from-mode=\"prompting\">\nThe tests pass.\n</cross-session-message>",
            "Another Claude session sent a message:\n<cross-session-message \
             from=\"uds:/tmp/cc-socks/1.sock\" from-name=\"cart-totals\">\nHello\n\
             </cross-session-message>",
            "<cross-session-message from=\"uds:/tmp/cc-socks/1.sock\">\nNo name here\n\
             </cross-session-message>",
            "This is a message from the lead \"lead\", another agent, relayed by volee.\n\nGo on.",
        ];
        for prompt in agents {
            let got = read(prompt);
            assert_eq!(got.sender, Sender::Agent, "{prompt}");
            assert!(!got.said_here() && got.typed.is_empty(), "{prompt}");
        }
        let machines = [
            "<task-notification>\n<task-id>b1</task-id>\n<status>completed</status>\n\
             </task-notification>",
            "[SYSTEM NOTIFICATION - NOT USER INPUT]\nA background task ended.",
            "<system-reminder>\nThe task tools were not used recently.\n</system-reminder>",
            "<command-name>/compact</command-name>\n<command-message>compact</command-message>",
            "<command-message>review</command-message>",
            "<local-command-stdout>Compacted</local-command-stdout>",
            "<local-command-caveat>Caveat: generated by a command</local-command-caveat>",
            "<bash-input>ls</bash-input>",
            "<bash-stdout>a b</bash-stdout>",
            "Caveat: The messages below were generated by the user while running local commands.",
            "[Cross-session idle notice] \"cart-totals\", which you asked to be told about, rests.",
            "[Cross-session delivery notice] Do not resend now: 2 of your messages wait.",
            "From volee, a report on the agents under you. volee wrote it: nobody typed it.",
            "From volee, said once: you rest, and action 2 of your mission \"refunds\" waits.",
            "From volee: action 3 of your mission \"refunds\" is yours now.",
            "Another Claude session sent a message, and nothing more is known",
            "<a-frame-of-next-year>who knows</a-frame-of-next-year>",
        ];
        for prompt in machines {
            let got = read(prompt);
            assert_eq!(got.sender, Sender::Machine, "{prompt}");
            assert!(!got.said_here() && got.typed.is_empty(), "{prompt}");
        }
        // With leading space or lines too.
        assert_eq!(
            sender("\n  <task-notification>x</task-notification>"),
            Sender::Machine
        );
    }
}
