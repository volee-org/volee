//! The steps of the work, from what the agents wrote to one another: the
//! messages of a mission with no long silence between them. No model reads
//! them: the title of a step is what one of its messages says.

use volee_proto::between::{AgentMessage, Delivery, Party};

use super::items::sentence;

/// A silence longer than this ends a step.
const SILENCE_MS: i64 = 10 * 60_000;
/// No first sentence is read further than this.
const LONGEST: usize = 600;

/// What the arrows walk.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Node {
    /// A step, by its first message.
    Step(String),
    Message(String),
    /// Some reports of volee, by the first one.
    Reports(String),
}

/// The only messages shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Filter {
    Lost,
    Mission(String),
    /// By its name.
    Agent(String),
}

impl Filter {
    pub(crate) fn takes(&self, message: &AgentMessage) -> bool {
        match self {
            Self::Lost => message.state == Delivery::Failed,
            Self::Mission(name) => message.mission.as_ref() == Some(name),
            Self::Agent(name) => &message.from.name == name || &message.to.name == name,
        }
    }
}

/// Some messages of one mission, or of two agents outside of any, close in
/// time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    /// The id of its first message.
    pub(crate) id: String,
    pub(crate) mission: Option<String>,
    /// Its messages, by their places in the page.
    pub(crate) places: Vec<usize>,
    /// The one that says how it went.
    pub(crate) told: usize,
    /// How many the agents wrote; the others are reports of volee.
    pub(crate) written: usize,
    pub(crate) lost: usize,
}

/// What messages belong together.
fn thread(message: &AgentMessage) -> (Option<&str>, [&str; 2]) {
    let mission = message.mission.as_deref();
    let mut pair = [message.from.name.as_str(), message.to.name.as_str()];
    pair.sort_unstable();
    (mission, if mission.is_some() { ["", ""] } else { pair })
}

/// The steps of `messages`, the one that moved last at the end. `up` says
/// whether a message goes to the agent above its writer.
pub(crate) fn steps(
    messages: &[AgentMessage],
    filter: Option<&Filter>,
    up: impl Fn(&AgentMessage) -> bool,
) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let taken = |message: &AgentMessage| filter.is_none_or(|filter| filter.takes(message));
    for (place, message) in messages.iter().enumerate().filter(|(_, m)| taken(m)) {
        let open = steps.iter_mut().rev().find(|step| {
            step.places
                .last()
                .is_some_and(|last| thread(&messages[*last]) == thread(message))
        });
        let near = |step: &Step| {
            let last = step.places.last().map_or(0, |last| messages[*last].at);
            message.at - last <= SILENCE_MS
        };
        match open.filter(|step| near(step)) {
            Some(step) => step.places.push(place),
            None => steps.push(Step {
                id: message.id.clone(),
                mission: message.mission.clone(),
                places: vec![place],
                told: place,
                written: 0,
                lost: 0,
            }),
        }
    }
    for step in &mut steps {
        let its = |test: &dyn Fn(&AgentMessage) -> bool| {
            let places = step.places.iter().copied();
            places
                .filter(|place| test(&messages[*place]))
                .collect::<Vec<_>>()
        };
        let written = its(&|m| !m.by_volee);
        let going_up = its(&|m| !m.by_volee && up(m));
        step.told = *going_up
            .last()
            .or(written.first())
            .unwrap_or(&step.places[0]);
        step.written = written.len();
        step.lost = its(&|m| m.state == Delivery::Failed).len();
    }
    steps.sort_by_key(|step| step.places.last().copied());
    steps
}

/// What a message says in one line: the words its writer gave it, else its
/// first sentence.
pub(crate) fn title(message: &AgentMessage) -> &str {
    match &message.summary {
        Some(summary) => summary,
        None => sentence(start(&message.text)),
    }
}

/// The rest of it.
pub(crate) fn rest(message: &AgentMessage) -> &str {
    if message.summary.is_some() {
        return message.text.trim();
    }
    let said = sentence(start(&message.text));
    let text = message.text.trim_start();
    text.strip_prefix(said)
        .unwrap_or(text)
        .trim_start_matches(['.', ' ', '\n'])
        .trim_end()
}

fn start(text: &str) -> &str {
    let text = text.trim_start();
    let end = text.char_indices().nth(LONGEST).map_or(text.len(), |c| c.0);
    &text[..end]
}

/// Whether both names are the same agent.
pub(crate) fn same(a: &Party, b: &Party) -> bool {
    match (&a.session_id, &b.session_id) {
        (Some(a), Some(b)) => a == b,
        _ => a.name == b.name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    fn message(id: &str, minute: i64, mission: Option<&str>, from: &str, to: &str) -> AgentMessage {
        let party = |name: &str| Party {
            name: name.to_owned(),
            session_id: None,
        };
        AgentMessage {
            id: id.to_owned(),
            at: minute * MINUTE,
            from: party(from),
            to: party(to),
            mission: mission.map(str::to_owned),
            text: format!("Message {id}. And more."),
            ..AgentMessage::default()
        }
    }

    fn ids(messages: &[AgentMessage], filter: Option<&Filter>) -> Vec<(String, usize, usize)> {
        let up = |m: &AgentMessage| m.to.name == "coord";
        let all = steps(messages, filter, up);
        all.into_iter()
            .map(|s| (s.id, s.places.len(), s.told))
            .collect()
    }

    #[test]
    fn a_step_ends_after_ten_minutes_of_silence_in_its_mission() {
        let messages = [
            message("a", 0, Some("shop"), "coord", "api"),
            message("b", 5, Some("docs"), "lead", "writer"),
            message("c", 10, Some("shop"), "api", "coord"),
            message("d", 11, Some("shop"), "coord", "api"),
            message("e", 22, Some("shop"), "api", "coord"),
        ];
        let step = |id: &str, n, told| (id.to_owned(), n, told);
        assert_eq!(
            ids(&messages, None),
            [step("b", 1, 1), step("a", 3, 2), step("e", 1, 4)],
            "told by the last message that goes up, else by the first one"
        );
        let docs = Filter::Mission("docs".to_owned());
        assert_eq!(ids(&messages, Some(&docs)), [step("b", 1, 1)]);
        let api = Filter::Agent("api".to_owned());
        assert_eq!(ids(&messages, Some(&api)).len(), 2);
        assert_eq!(ids(&messages, Some(&Filter::Lost)), []);
    }

    #[test]
    fn outside_a_mission_two_pairs_of_agents_are_two_steps() {
        let messages = [
            message("a", 0, None, "x", "y"),
            message("b", 1, None, "v", "w"),
            message("c", 2, None, "y", "x"),
        ];
        assert_eq!(ids(&messages, None).len(), 2);
    }

    #[test]
    fn a_report_of_volee_does_not_tell_a_step_an_agent_wrote_in() {
        let mut messages = [
            message("a", 0, Some("shop"), "api", "coord"),
            message("b", 1, Some("shop"), "coord", "api"),
        ];
        messages[0].by_volee = true;
        messages[0].state = Delivery::Failed;
        let step = &steps(&messages, None, |m| m.to.name == "coord")[0];
        assert_eq!((step.told, step.written, step.lost), (1, 1, 1));
        messages[1].by_volee = true;
        let step = &steps(&messages, None, |_| true)[0];
        assert_eq!((step.told, step.written), (0, 0));
    }

    #[test]
    fn the_title_is_the_words_of_the_writer_or_its_first_sentence() {
        let mut said = message("a", 0, None, "x", "y");
        assert_eq!((title(&said), rest(&said)), ("Message a", "And more."));
        said.text = "\n Is it 0.25.0?\nYes".to_owned();
        assert_eq!((title(&said), rest(&said)), ("Is it 0.25.0?", "Yes"));
        said.summary = Some("The version".to_owned());
        assert_eq!(title(&said), "The version");
        assert_eq!(rest(&said), "Is it 0.25.0?\nYes");
        said.summary = None;
        said.text = "é".repeat(5_000);
        assert_eq!(title(&said).chars().count(), LONGEST);
        said.text.clear();
        assert_eq!((title(&said), rest(&said)), ("", ""));
    }
}
