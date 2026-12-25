//! The invented night of the demo, for the film of the birds: a second mission
//! that ends before the morning, and everybody else on the way to what the
//! demo shows.

use volee_proto::between::{AgentMessage, Delivery, Party};
use volee_proto::film::{Actor, Film, Moment, What};
use volee_proto::ui::Place;

use crate::aviary::Reel;

const MINUTE: i64 = 60_000;
const DAY_S: i64 = 24 * 60 * 60;
/// The demo opens at 07:20, whatever the hour.
const MORNING_S: i64 = (7 * 60 + 20) * 60;
/// The night lasts this many minutes.
const NIGHT: i64 = 510;

fn actor(id: &str, place: Place, parent: Option<&str>, mission: Option<&str>) -> Actor {
    Actor {
        session_id: id.to_owned(),
        name: id.to_owned(),
        place,
        parent: parent.map(str::to_owned),
        mission: mission.map(str::to_owned),
        at_first: Some(What::Resting),
    }
}

fn commit(words: &str) -> What {
    What::Commit {
        words: words.to_owned(),
    }
}

fn asks(words: &str) -> What {
    What::Waiting {
        words: words.to_owned(),
    }
}

fn says(id: &str, to: &str, words: &str) -> What {
    What::Message {
        id: id.to_owned(),
        to: to.to_owned(),
        words: words.to_owned(),
    }
}

fn launches(id: &str) -> What {
    What::Launched {
        id: id.to_owned(),
        kind: "Explore".to_owned(),
    }
}

/// The night that ends at `now`.
// One night, told minute by minute.
#[allow(clippy::too_many_lines)]
pub(super) fn film(now: i64) -> Reel {
    let since = now - NIGHT * MINUTE;
    let (refunds, invoices) = (Some("refunds"), Some("invoices"));
    let mut actors = vec![
        actor("lead", Place::Lead, None, None),
        actor("refunds", Place::Mission, Some("lead"), refunds),
        actor("refunds-api", Place::Worker, refunds, refunds),
        actor("refunds-web", Place::Worker, refunds, refunds),
        actor("invoices", Place::Mission, Some("lead"), invoices),
        actor("invoices-pdf", Place::Worker, invoices, invoices),
        actor("invoices-mail", Place::Worker, invoices, invoices),
        actor("docs-fix", Place::Worker, Some("lead"), None),
        actor("search-spike", Place::Own, None, None),
        actor("notes", Place::Own, None, None),
    ];
    for late in ["docs-fix", "search-spike"] {
        let found = actors.iter_mut().find(|a| a.session_id == late);
        if let Some(actor) = found {
            actor.at_first = None;
        }
    }
    let merged = || What::Merged {
        words: "merged into main".to_owned(),
    };
    let night = [
        (4, "lead", What::Working),
        (
            6,
            "lead",
            says("n1", "invoices", "Finish the PDF tonight, please."),
        ),
        (7, "invoices", What::Working),
        (
            9,
            "invoices",
            says(
                "n2",
                "invoices-pdf",
                "The totals first, then the page breaks.",
            ),
        ),
        (10, "invoices-pdf", What::Working),
        (12, "invoices-mail", What::Working),
        (13, "lead", What::Resting),
        (30, "invoices-pdf", launches("x1")),
        (
            38,
            "invoices-pdf",
            commit("feat: print the totals of an invoice"),
        ),
        (
            44,
            "invoices-pdf",
            What::Landed {
                id: "x1".to_owned(),
            },
        ),
        (
            52,
            "invoices-mail",
            commit("feat: attach the invoice to the mail"),
        ),
        (60, "refunds", What::Working),
        (62, "refunds-web", What::Working),
        (
            75,
            "invoices-pdf",
            commit("fix: keep a line whole on a page"),
        ),
        (90, "invoices-mail", What::Resting),
        (
            91,
            "invoices-mail",
            says("n3", "invoices", "The mail is ready."),
        ),
        (110, "refunds-web", commit("feat: add the refund button")),
        (128, "invoices-pdf", What::Failed),
        (140, "invoices-pdf", What::Working),
        (
            165,
            "invoices-pdf",
            commit("test: print an invoice of three pages"),
        ),
        (170, "invoices-pdf", What::Resting),
        (
            172,
            "invoices-pdf",
            says("n4", "invoices", "Three pages, nothing cut."),
        ),
        (190, "invoices-pdf", merged()),
        (196, "invoices-mail", merged()),
        (205, "invoices", says("n5", "lead", "Both are in main.")),
        (207, "lead", What::Working),
        (
            225,
            "invoices",
            What::Closed {
                mission: "invoices".to_owned(),
                words: "Customers get their invoice as a PDF.".to_owned(),
            },
        ),
        (300, "refunds-api", What::Here),
        (302, "refunds-api", What::Working),
        (320, "refunds-api", launches("x2")),
        (341, "refunds-api", commit("feat: add the refunds table")),
        (350, "docs-fix", What::Here),
        (351, "docs-fix", What::Working),
        (
            372,
            "refunds-api",
            What::Landed {
                id: "x2".to_owned(),
            },
        ),
        (380, "refunds-api", commit("feat: refund an order")),
        (
            398,
            "docs-fix",
            commit("docs: fix the links of getting started"),
        ),
        (420, "docs-fix", What::Resting),
        (430, "search-spike", What::Here),
        (431, "search-spike", What::Working),
        (
            495,
            "refunds-web",
            says(
                "m2",
                "refunds",
                "The button is there; the call waits for the route.",
            ),
        ),
        (
            506,
            "search-spike",
            asks("Which search index should I try first?"),
        ),
        (508, "refunds-api", asks("Bash: make migrate")),
    ];
    let moments = night.map(|(minutes, id, what)| Moment {
        at: since + minutes * MINUTE,
        session_id: id.to_owned(),
        what,
    });
    let shift = MORNING_S - (now / 1_000).rem_euclid(DAY_S);
    let shift = i32::try_from(shift).unwrap_or(0);
    Reel {
        shifts: vec![shift; moments.len() + 1],
        film: Film {
            since,
            until: now,
            actors,
            moments: moments.into(),
            days: 14,
        },
    }
}

/// The messages of that night, whole.
pub(super) fn messages(now: i64) -> Vec<AgentMessage> {
    let party = |name: &str| Party {
        name: name.to_owned(),
        session_id: Some(name.to_owned()),
    };
    let night = film(now).film.moments.into_iter();
    night
        .filter_map(|moment| {
            let What::Message { id, to, words } = moment.what else {
                return None;
            };
            Some(AgentMessage {
                id,
                at: moment.at,
                from: party(&moment.session_id),
                to: party(&to),
                text: words,
                state: Delivery::Delivered,
                ..AgentMessage::default()
            })
        })
        .collect()
}
