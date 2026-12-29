//! What Claude Code gave an agent when a command it waited for ended, read from the
//! event volee stored then: the file the command wrote to is removed at that moment.
//!
//! The same bounds as for a file: only the end is taken, and it is cleaned the same
//! way. Nothing is copied elsewhere, logged or kept between two calls.

use serde_json::Value;
use volee_proto::output::{FIRST_BYTES, Line, Output, Place};
use volee_store::HookEvent;

use super::clean::{self, Limits, Start};

/// What names this source in a [`Place`]: it is read once, then nothing is new.
const STORED: &str = "stored";

/// The words of `payload` that are what the command wrote: its output and its errors
/// when it ended well, what Claude Code said of it when it failed.
fn written(payload: &Value) -> Option<String> {
    let text = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
    if let Some(error) = text(payload.get("error")) {
        return Some(error);
    }
    let answer = payload.get("tool_response")?;
    let (out, errors) = (text(answer.get("stdout")), text(answer.get("stderr")));
    match (out, errors.filter(|errors| !errors.trim().is_empty())) {
        (Some(out), Some(errors)) if out.trim().is_empty() => Some(errors),
        (Some(out), Some(errors)) => Some(format!("{out}\n{errors}")),
        (out, errors) => out.or(errors),
    }
}

/// The output `event` holds for the tool call `id`, as [`super::read::follow`] gives
/// that of a file; nothing when the event is about another call or holds no text.
pub(super) fn told(event: &HookEvent, id: &str, from: Option<&Place>) -> Option<Output> {
    let payload: Value = serde_json::from_str(&event.payload).ok()?;
    if payload.get("tool_use_id").and_then(Value::as_str) != Some(id) {
        return None;
    }
    let text = written(&payload).filter(|text| !text.trim().is_empty())?;
    let bytes = text.as_bytes();
    let place = Place {
        at: bytes.len() as u64,
        file: STORED.to_owned(),
        in_line: false,
    };
    let mut output = Output {
        told: true,
        wrote_at: Some(event.received_at),
        next: Some(place.clone()),
        ..Output::default()
    };
    // It was read whole the first time: an event does not grow.
    if from.is_some_and(|from| *from == place) {
        return Some(output);
    }
    output.again = from.is_some();
    let limits = Limits::default();
    let first = usize::try_from(FIRST_BYTES).unwrap_or(usize::MAX);
    let mut start = bytes.len().saturating_sub(first);
    start += clean::pass_over(&bytes[start..], start == 0, limits);
    output.left_out = start as u64;
    let cleaned = clean::clean(&bytes[start..], Start::Line, limits);
    let line = |line: clean::Line| Line {
        text: line.text,
        cut: line.cut,
    };
    output.lines = cleaned.lines.into_iter().map(line).collect();
    // The last line of a text that is over is whole, with or without its end.
    output.lines.extend(cleaned.open.map(line));
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(payload: &Value) -> HookEvent {
        HookEvent {
            seq: 1,
            received_at: 5_000,
            event: "PostToolUse".to_owned(),
            session_id: Some("s1".to_owned()),
            cwd: None,
            payload: payload.to_string(),
        }
    }

    fn texts(output: &Output) -> Vec<&str> {
        output.lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn what_a_command_that_ended_well_wrote_is_read_from_its_event_cleaned() {
        let payload = serde_json::json!({
            "tool_use_id": "t1",
            "tool_response": {"stdout": "one\n\u{1b}[32mtwo\u{1b}[0m\nthree", "stderr": "oops\n"},
        });
        let read = told(&event(&payload), "t1", None).unwrap();
        assert_eq!(texts(&read), ["one", "two", "three", "oops"]);
        assert!(read.told && read.open.is_none() && !read.more);
        assert_eq!(read.wrote_at, Some(5_000));

        // Asked again from where it ended: nothing is new, and nothing starts over.
        let again = told(&event(&payload), "t1", read.next.as_ref()).unwrap();
        assert!(again.lines.is_empty() && !again.again && again.told);
        assert_eq!(again.next, read.next);
    }

    #[test]
    fn what_claude_code_said_of_a_failure_is_read_too() {
        let payload =
            serde_json::json!({"tool_use_id": "t1", "error": "Exit code 3\nno such table"});
        let read = told(&event(&payload), "t1", None).unwrap();
        assert_eq!(texts(&read), ["Exit code 3", "no such table"]);
    }

    #[test]
    fn an_event_about_another_call_or_without_a_text_gives_nothing() {
        let other = serde_json::json!({"tool_use_id": "t2", "tool_response": {"stdout": "x"}});
        assert_eq!(told(&event(&other), "t1", None), None);
        let empty = serde_json::json!({"tool_use_id": "t1", "tool_response": {"stdout": " \n"}});
        assert_eq!(told(&event(&empty), "t1", None), None);
        let odd = HookEvent {
            payload: "not json".to_owned(),
            ..event(&other)
        };
        assert_eq!(told(&odd, "t1", None), None);
    }

    #[test]
    fn only_the_end_of_a_very_long_one_is_taken() {
        let lines: Vec<String> = (0..60_000).map(|n| format!("line {n}")).collect();
        let long = lines.join("\n");
        let payload = serde_json::json!({"tool_use_id": "t1", "tool_response": {"stdout": long}});
        let read = told(&event(&payload), "t1", None).unwrap();
        assert!(read.left_out > 0);
        assert_eq!(texts(&read).last(), Some(&"line 59999"));
        let kept: usize = read.lines.iter().map(|line| line.text.len() + 1).sum();
        assert!(kept as u64 <= FIRST_BYTES);
    }
}
