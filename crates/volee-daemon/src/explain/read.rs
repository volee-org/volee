//! Reads what the session answered, as volee must read it (ADR 0092).
//!
//! The answer is the session's word, and parts of it are data written by
//! others that went through a model. So nothing is trusted: the block is
//! parsed strictly and shown as text when it does not parse; a place is kept
//! only when its file exists at that commit and its line is in it; every
//! step of the flow is looked for, the name on that exact line, as a whole
//! word, and a step that is not found is kept, marked and counted; a fixed
//! word is kept only when it fits. Every text is bounded and loses its
//! control characters before it reaches a terminal.
//!
//! What volee cannot check is said where it is shown: that a sentence is
//! true, that the flow is the one that matters, and that a name of the code
//! inside a sentence was not translated. Only the `name` of a step is
//! looked for, so a translated one shows as a link that is not found.

use std::collections::BTreeMap;

use serde::Deserialize;
use volee_proto::explain::{Explanation, Flow, Place, Step, WORD_MAX, WORDS};

use super::tongue;

/// The line the session writes between the findings and the explanation.
pub(crate) const MARK: &str = "## Explanation";

/// The most places, steps and other paths that are kept.
const MOST_PLACES: usize = 5;
const MOST_STEPS: usize = 10;
const MOST_PATHS: usize = 5;

/// The longest texts that are kept, in characters.
const TEXT_MAX: usize = 1500;
const SAYS_MAX: usize = 240;
const TITLE_MAX: usize = 80;
const VERB_MAX: usize = 60;
const NAME_MAX: usize = 120;
const PLAIN_MAX: usize = 6000;

#[derive(Debug, Deserialize)]
struct Raw {
    what: String,
    why: String,
    #[serde(default)]
    look_first: Vec<RawPlace>,
    #[serde(default)]
    not_in_it: String,
    #[serde(default)]
    flow: Option<RawFlow>,
    #[serde(default)]
    words: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct RawPlace {
    file: String,
    line: u32,
    #[serde(default)]
    says: String,
}

#[derive(Debug, Deserialize)]
struct RawFlow {
    #[serde(default)]
    title: String,
    steps: Vec<RawStep>,
    #[serde(default)]
    other_paths: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawStep {
    from: String,
    verb: String,
    to: String,
    file: String,
    line: u32,
    name: String,
}

/// The findings of the review and the explanation, cut at the LAST line
/// [`MARK`]: the explanation is one JSON object, which cannot hold such a
/// line, while a finding may quote one. With no such line, everything is the
/// first part.
pub(crate) fn cut(text: &str) -> (&str, Option<&str>) {
    let (mut at, mut last) = (0, None);
    for line in text.split_inclusive('\n') {
        if line.trim().trim_matches('*') == MARK {
            last = Some((at, at + line.len()));
        }
        at += line.len();
    }
    match last {
        Some((from, to)) => (&text[..from], Some(&text[to..])),
        None => (text, None),
    }
}

/// The one JSON object of `text`: the whole of it, or what its first fence
/// holds. Nothing is repaired.
fn block(text: &str) -> &str {
    let text = text.trim();
    let Some(open) = text.find("```") else {
        return text;
    };
    let inside = &text[open + 3..];
    let inside = inside.strip_prefix("json").unwrap_or(inside);
    inside
        .find("```")
        .map_or(text, |close| inside[..close].trim())
}

/// `text` without what a terminal would obey, cut at `most` characters.
pub(crate) fn tidy(text: &str, most: usize) -> String {
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
        .collect();
    let clean = clean.trim();
    if clean.chars().count() <= most {
        return clean.to_owned();
    }
    let mut cut: String = clean.chars().take(most.saturating_sub(1)).collect();
    cut.push('\u{2026}');
    cut
}

fn one_line(text: &str, most: usize) -> String {
    tidy(&text.replace('\n', " "), most)
}

/// A path of the repository, and nothing that leaves it.
pub(crate) fn inside(file: &str) -> Option<&str> {
    let file = file.trim().trim_start_matches("./");
    let leaves = file.is_empty()
        || file.starts_with('/')
        || file.starts_with('-')
        || file.contains(':')
        || file.contains('\\')
        || file.chars().any(char::is_control)
        || file.split('/').any(|part| part == ".." || part.is_empty());
    (!leaves).then_some(file)
}

/// Whether `name` is on `line` as a whole word: what is before and after it
/// is neither a letter, a digit nor an underscore.
pub(crate) fn whole_word(line: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let part = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name).any(|(at, found)| {
        let before = line[..at].chars().next_back();
        let after = line[at + found.len()..].chars().next();
        !before.is_some_and(part) && !after.is_some_and(part)
    })
}

/// What is asked of git: the lines of a file at the commit explained, or
/// nothing when it is not there.
pub(crate) type Lines<'a> = &'a mut dyn FnMut(&str) -> Option<Vec<String>>;

/// What the session wrote after [`MARK`], read and checked. `lines` gives a
/// file of the commit; `parts` is how many parts the change touches;
/// `asked` is the language asked, already bounded.
pub(crate) fn read(answer: &str, lines: Lines<'_>, parts: u32, asked: &str) -> Explanation {
    let mut explanation = Explanation {
        language_asked: asked.to_owned(),
        ..Explanation::default()
    };
    let raw: Raw = match serde_json::from_str(block(answer)) {
        Ok(raw) => raw,
        Err(error) => {
            tracing::info!(%error, "an explanation did not parse: it is kept as text");
            explanation.plain = Some(tidy(answer, PLAIN_MAX));
            explanation.words = words(&BTreeMap::new()).0;
            explanation.language_back = tongue::detect(answer).map(str::to_owned);
            explanation.language_differs = differs(asked, explanation.language_back.as_deref());
            return explanation;
        }
    };
    let mut files: BTreeMap<String, Option<Vec<String>>> = BTreeMap::new();
    let mut line_of = |file: &str, line: u32| -> Option<String> {
        let file = inside(file)?;
        let known = files.entry(file.to_owned()).or_insert_with(|| lines(file));
        let at = usize::try_from(line).ok()?.checked_sub(1)?;
        known.as_ref()?.get(at).cloned()
    };

    let mut prose = format!("{} {} {}", raw.what, raw.why, raw.not_in_it);
    let given = raw.look_first.len();
    for place in raw.look_first.into_iter().take(MOST_PLACES) {
        if line_of(&place.file, place.line).is_none() {
            continue;
        }
        prose.push(' ');
        prose.push_str(&place.says);
        explanation.places.push(Place {
            file: inside(&place.file).unwrap_or_default().to_owned(),
            line: place.line,
            says: one_line(&place.says, SAYS_MAX),
        });
    }
    explanation.places_dropped =
        u32::try_from(given - explanation.places.len()).unwrap_or(u32::MAX);

    explanation.flow = raw.flow.filter(|flow| !flow.steps.is_empty()).map(|flow| {
        let steps_left = flow.steps.len().saturating_sub(MOST_STEPS);
        let paths: Vec<String> = flow
            .other_paths
            .iter()
            .map(|path| one_line(path, TITLE_MAX))
            .filter(|path| !path.is_empty())
            .collect();
        let paths_left = paths.len().saturating_sub(MOST_PATHS);
        let steps: Vec<Step> = flow
            .steps
            .into_iter()
            .take(MOST_STEPS)
            .map(|step| {
                let name = one_line(&step.name, NAME_MAX);
                let found =
                    line_of(&step.file, step.line).is_some_and(|line| whole_word(&line, &name));
                prose.push(' ');
                prose.push_str(&step.verb);
                Step {
                    from: one_line(&step.from, NAME_MAX),
                    verb: one_line(&step.verb, VERB_MAX),
                    to: one_line(&step.to, NAME_MAX),
                    file: one_line(&step.file, 400),
                    line: step.line,
                    name,
                    found,
                }
            })
            .collect();
        Flow {
            title: one_line(&flow.title, TITLE_MAX),
            found: u32::try_from(steps.iter().filter(|step| step.found).count())
                .unwrap_or(u32::MAX),
            steps,
            other_paths: paths.into_iter().take(MOST_PATHS).collect(),
            parts,
            steps_left: u32::try_from(steps_left).unwrap_or(u32::MAX),
            paths_left: u32::try_from(paths_left).unwrap_or(u32::MAX),
        }
    });

    explanation.what = tidy(&raw.what, TEXT_MAX);
    explanation.why = tidy(&raw.why, TEXT_MAX);
    explanation.not_in_it = tidy(&raw.not_in_it, TEXT_MAX);
    (explanation.words, explanation.words_kept) = words(&raw.words);
    explanation.language_back = tongue::detect(&prose).map(str::to_owned);
    explanation.language_differs = differs(asked, explanation.language_back.as_deref());
    explanation
}

/// Whether the language that came back is another than the one asked, as
/// far as volee knows both.
fn differs(asked: &str, back: Option<&str>) -> bool {
    matches!((tongue::code_of(asked), back), (Some(asked), Some(back)) if asked != back)
}

/// The fixed words: the session's where it gave one that fits on one line
/// of at most [`WORD_MAX`] characters, English otherwise. And how many are
/// the session's.
fn words(given: &BTreeMap<String, String>) -> (BTreeMap<String, String>, u32) {
    let mut kept = 0;
    let words = WORDS
        .iter()
        .map(|(key, english)| {
            let own = given.get(*key).map(|word| word.trim()).filter(|word| {
                !word.is_empty()
                    && word.chars().count() <= WORD_MAX
                    && !word.chars().any(char::is_control)
            });
            kept += u32::from(own.is_some());
            ((*key).to_owned(), own.unwrap_or(english).to_owned())
        })
        .collect();
    (words, kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/tests/fixtures/explain/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        // The fixtures are real answers; their long dash is written `{DASH}`.
        std::fs::read_to_string(path)
            .unwrap()
            .replace("{DASH}", "\u{2014}")
    }

    /// A made-up commit: each file is a hundred lines, and line `n` of
    /// `file` holds the words given for `(file, n)`.
    fn tree(known: &[(&str, u32, &str)]) -> impl FnMut(&str) -> Option<Vec<String>> {
        let known: Vec<(String, u32, String)> = known
            .iter()
            .map(|(file, line, text)| ((*file).to_owned(), *line, (*text).to_owned()))
            .collect();
        move |file: &str| {
            if !known.iter().any(|(name, ..)| name == file) {
                return None;
            }
            Some(
                (1..=100)
                    .map(|number| {
                        known
                            .iter()
                            .find(|(name, line, _)| name == file && *line == number)
                            .map_or_else(String::new, |(.., text)| text.clone())
                    })
                    .collect(),
            )
        }
    }

    #[test]
    fn the_answer_is_cut_at_the_line_of_the_explanation() {
        let (findings, explanation) = cut("a.rs:1 - important - x\n\n## Explanation\n{}\n");
        assert_eq!(findings, "a.rs:1 - important - x\n\n");
        assert_eq!(explanation, Some("{}\n"));
        assert_eq!(
            cut("no such line\n## Explanations\n"),
            ("no such line\n## Explanations\n", None)
        );
        assert_eq!(cut("x\n**## Explanation**\ny").1, Some("y"));
        // A finding may quote the line: the cut is at the last one.
        let quoted =
            "docs/a.md:3 - nit - the title\n## Explanation\nis twice\n\n## Explanation\n{}";
        let (findings, explanation) = cut(quoted);
        assert!(findings.ends_with("is twice\n\n") && findings.contains("## Explanation\nis"));
        assert_eq!(explanation, Some("{}"));
    }

    #[test]
    fn the_real_answers_of_the_trial_are_read() {
        for (name, flow) in [
            ("small-both", false),
            ("medium-both-german", true),
            ("large-both", true),
        ] {
            let text = fixture(name);
            let (findings, answer) = cut(&text);
            assert!(!findings.trim().is_empty(), "{name}");
            let mut every = |_: &str| Some(vec![String::new(); 400]);
            let read = read(answer.expect(name), &mut every, 3, "French");
            assert!(read.plain.is_none(), "{name} parses");
            assert!(
                read.what.chars().count() > 40 && !read.why.is_empty(),
                "{name}"
            );
            assert!(
                !read.places.is_empty() && read.places_dropped == 0,
                "{name}"
            );
            assert_eq!(read.flow.is_some(), flow, "{name}");
            assert_eq!(read.words.len(), WORDS.len(), "{name}");
        }
    }

    #[test]
    fn the_explanation_alone_is_read_and_its_language_is_said() {
        let text = fixture("medium-explain-german");
        assert_eq!(cut(&text).1, None, "it has no line to cut at");
        let mut every = |_: &str| Some(vec![String::new(); 400]);
        let asked = read(&text, &mut every, 1, "Deutsch");
        assert_eq!(asked.language_back.as_deref(), Some("de"));
        assert!(!asked.language_differs);
        let other = read(&text, &mut every, 1, "français");
        assert!(
            other.language_differs,
            "asked in French, came back in German"
        );
        let unknown = read(&text, &mut every, 1, "Klingon");
        assert!(
            !unknown.language_differs,
            "volee cannot compare: it says nothing"
        );
    }

    const ANSWER: &str = r#"```json
{"what": "Refunds go through the shop.", "why": "The script did not send the money back.",
 "look_first": [
   {"file": "src/refund.ts", "line": 3, "says": "the check"},
   {"file": "src/gone.ts", "line": 3, "says": "a file that is not there"},
   {"file": "src/refund.ts", "line": 900, "says": "a line after the end"},
   {"file": "../../home/keys", "line": 1, "says": "outside"},
   {"file": "/etc/passwd", "line": 1, "says": "outside"}],
 "not_in_it": "No partial refund.",
 "flow": {"title": "A refund", "other_paths": ["the coupons", "the returns"], "steps": [
   {"from": "Api", "verb": "asks", "to": "RefundPolicy.mayRefund", "file": "src/refund.ts", "line": 3, "name": "mayRefund"},
   {"from": "Api", "verb": "asks", "to": "refund", "file": "src/refund.ts", "line": 4, "name": "refund"},
   {"from": "Api", "verb": "writes", "to": "Ledger.record", "file": "src/refund.ts", "line": 5, "name": "record"},
   {"from": "Api", "verb": "writes", "to": "gone", "file": "src/gone.ts", "line": 1, "name": "gone"}]},
 "words": {"what": "Ce qui change", "why": "",
           "link_added": "une liaison ajoutee par ce changement precis", "not_found": "introuvable"}}
```"#;

    fn checked() -> Explanation {
        let mut lines = tree(&[
            (
                "src/refund.ts",
                3,
                "  if (!policy.mayRefund(order)) return;",
            ),
            ("src/refund.ts", 4, "  gateway.refundable(order);"),
            ("src/refund.ts", 6, "  ledger.record(order);"),
        ]);
        read(ANSWER, &mut lines, 4, "French")
    }

    #[test]
    fn a_place_is_kept_only_when_its_file_and_its_line_are_there() {
        let read = checked();
        assert_eq!(read.places.len(), 1);
        assert_eq!(
            (read.places[0].file.as_str(), read.places[0].line),
            ("src/refund.ts", 3)
        );
        assert_eq!(read.places_dropped, 4);
    }

    #[test]
    fn a_step_is_found_only_as_a_whole_word_on_its_exact_line() {
        let flow = checked().flow.unwrap();
        let found: Vec<bool> = flow.steps.iter().map(|step| step.found).collect();
        // On its line; part of a longer name; one line too early; no file.
        assert_eq!(found, [true, false, false, false]);
        assert_eq!((flow.found, flow.steps.len()), (1, 4), "kept and counted");
        assert_eq!(flow.other_paths, ["the coupons", "the returns"]);
        assert_eq!(flow.parts, 4, "one path, of four parts touched");
    }

    #[test]
    fn a_word_is_kept_when_it_fits_and_english_otherwise() {
        let read = checked();
        assert_eq!(read.words["what"], "Ce qui change");
        assert_eq!(read.words["not_found"], "introuvable");
        assert_eq!(read.words["why"], "Why", "empty");
        assert_eq!(read.words["link_added"], "added link", "too long");
        assert_eq!(read.words["parts"], "The parts touched", "not given");
        assert_eq!(read.words_kept, 2);
    }

    #[test]
    fn what_does_not_parse_is_kept_as_text_and_said_to_be_one() {
        let mut none = |_: &str| None;
        for broken in [
            "Here is the explanation: the change adds refunds.",
            "```json\n{\"what\": \"x\", \"why\": \"y\",}\n```",
            "```json\n{\"why\": \"no what\"}\n```",
            "```json\n[1, 2]\n```",
        ] {
            let read = read(broken, &mut none, 1, "English");
            assert_eq!(read.plain.as_deref(), Some(broken), "{broken}");
            assert!(read.what.is_empty() && read.flow.is_none());
            assert_eq!(read.words.len(), WORDS.len());
        }
    }

    #[test]
    fn nothing_a_terminal_would_obey_is_kept() {
        let answer = "{\"what\": \"a\\u001b[31mred\\u0007\", \"why\": \"b\", \
                      \"words\": {\"what\": \"x\\u001b[2J\"}}";
        let mut none = |_: &str| None;
        let read = read(answer, &mut none, 1, "English");
        assert_eq!(read.what, "a [31mred");
        assert_eq!(read.words["what"], "What changes");
        assert_eq!(tidy(&"é".repeat(30), 10).chars().count(), 10);
    }

    #[test]
    fn a_name_is_a_whole_word_or_is_not_found() {
        assert!(whole_word("  ledger.record(order);", "record"));
        assert!(whole_word("record", "record"));
        assert!(whole_word("a = Ledger.record", "Ledger.record"));
        assert!(!whole_word("  ledger.recorded(order);", "record"));
        assert!(!whole_word("  pre_record(order);", "record"));
        assert!(!whole_word("  écrit dans le journal", "record"));
        assert!(!whole_word("anything", ""));
    }
}
