//! What the agents of the test night wrote to one another, and a far bigger
//! night.

use volee_proto::between::{AgentMessage, AgentMessages, Delivery, Party};

use crate::fixture::minutes;
use crate::talk::Page;

const C: &str = "volee-0-25-0";
const D: &str = "actions-daemon";
const R: &str = "review-daemon";
const B: &str = "birds-nests";

fn message(
    id: usize,
    ago: i64,
    mission: Option<&str>,
    (from, to): (&str, &str),
    summary: &str,
    text: &str,
) -> AgentMessage {
    let party = |name: &str| Party {
        name: name.to_owned(),
        session_id: Some(name.to_owned()),
    };
    AgentMessage {
        id: format!("m{id}"),
        at: minutes(ago),
        from: party(from),
        to: party(to),
        mission: mission.map(str::to_owned),
        summary: (!summary.is_empty()).then(|| summary.to_owned()),
        text: text.to_owned(),
        state: Delivery::Delivered,
        ..AgentMessage::default()
    }
}

fn page(messages: Vec<AgentMessage>) -> Page {
    Page {
        said: AgentMessages {
            messages,
            more: false,
            days: 14,
        },
        shifts: Vec::new(),
    }
}

/// Six steps of the work, one message lost, some reports of volee.
#[allow(clippy::too_many_lines)] // One message after the other.
pub(crate) fn talked() -> Page {
    let m = Some(C);
    let mut all = vec![
        message(
            1,
            151,
            m,
            (R, C),
            "Sixth pass: 4 blocking, 3 important",
            "Four of them block, among which two live agents in one folder, proven for real in two \
             ways. The worst: to release an agent while its project is being prepared puts two \
             agents in the same folder.",
        ),
        message(
            2,
            151,
            m,
            (C, D),
            "Sixth pass: 4 blocking, one common rule",
            "733 tests pass, almost everything holds. The four have the same cause: volee does not \
             know everywhere that an agent is being launched. One rule for the four, in one place.",
        ),
        message(
            3,
            150,
            m,
            (R, C),
            "",
            "review-daemon has finished its turn. It rests.",
        ),
        message(
            4,
            101,
            m,
            (D, C),
            "A lead left by /exit comes back",
            "The person leaves its lead by /exit, and ten seconds later volee starts it again to \
             hand it a report. Seen twice out of twice.",
        ),
        message(
            5,
            100,
            m,
            (C, D),
            "What the person leaves stays left",
            "Measure it first with a real Claude Code, then fix it on the side of the daemon.",
        ),
        message(
            6,
            74,
            Some(B),
            (B, "lead"),
            "The nests are ready to be seen",
            "What an agent launched, its commits and its egg are all in its nest, on a tree where \
             every branch grows from the trunk. I recommend \"The great oak\": the only staging \
             that holds in every size tried.",
        ),
        message(
            7,
            62,
            m,
            (C, R),
            "Seventh pass: the new screens",
            "Your four blocking ones are with actions-daemon. While it fixes them, read the \
             screens: closed missions, birds, screen saver.",
        ),
        message(
            8,
            60,
            m,
            (R, C),
            "",
            "One blocking, three important, seven minor. The screen saver holds, and the thirteen \
             points of before are fixed. The blocking one: an agent is said delivered while its \
             commit is nowhere.",
        ),
        message(
            9,
            59,
            m,
            (C, D),
            "The blocking one first",
            "Say \"delivered\" only when volee checked where the commit is. It is the second time \
             that this sentence is false.",
        ),
        message(
            10,
            55,
            m,
            (R, C),
            "",
            "review-daemon has finished its turn. It rests.",
        ),
        message(
            11,
            54,
            m,
            (D, C),
            "",
            "actions-daemon has finished its turn. 2 commits are not delivered yet.",
        ),
        message(
            12,
            48,
            Some("shop-design"),
            ("lead", "shop-design"),
            "Where is the design?",
            "The document has waited to be read for nine days. Tell me whether it still holds.",
        ),
        message(
            13,
            14,
            m,
            (D, C),
            "Fixed and delivered, 42 trials out of 42",
            "\"Delivered\" now asks that git was read on the branch of the mission. The blocking \
             one, the three important ones and six minor ones are done.",
        ),
        message(
            14,
            13,
            m,
            (C, R),
            "Eighth pass: the fixed screens",
            "Do not stop what you do. Tell me plainly whether something still blocks.",
        ),
    ];
    for at in [2, 9, 10] {
        all[at].by_volee = true;
    }
    all[11].state = Delivery::Failed;
    all[13].state = Delivery::Sent;
    page(all)
}

/// Two hundred messages and the reports between them, of three missions.
pub(crate) fn big_night() -> Page {
    let teams = [
        (
            C,
            [D, R],
            [
                "Closing missions",
                "Screen saver",
                "Launches on their way",
                "Sounds",
            ],
        ),
        (
            B,
            ["absent-birds", R],
            ["Branches in the void", "Names", "Nests", "80x24"],
        ),
        (
            "shop-design",
            ["take-over", R],
            ["Page of the offers", "Sign in", "Palette", "Menu"],
        ),
    ];
    let mut all = Vec::new();
    for round in 0i64..6 {
        for (at, (mission, [worker, reader], subjects)) in (0i64..).zip(teams) {
            for (nth, subject) in (0i64..).zip(subjects) {
                let start = 700 - round * 110 - nth * 26 - at * 7;
                let mut say = |after: i64, who: (&str, &str), what: &str, text: &str| {
                    let title = format!("{subject}: {what}");
                    let id = all.len() + 1;
                    all.push(message(id, start - after, Some(mission), who, &title, text));
                };
                say(
                    0,
                    (mission, worker),
                    "yours",
                    "Reproduce the defect first, then one commit for each subject.",
                );
                say(
                    1,
                    (worker, mission),
                    "delivered",
                    "The tests pass. No real trial yet.",
                );
                say(
                    3,
                    (reader, mission),
                    "nothing to fix",
                    "It all holds on the last commit.",
                );
                if nth == 0 {
                    say(4, (worker, mission), "over", "It has finished its turn.");
                    if let Some(last) = all.last_mut() {
                        last.by_volee = true;
                        last.summary = None;
                    }
                }
            }
        }
    }
    all.sort_by_key(|message| message.at);
    page(all)
}
