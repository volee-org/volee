//! `volee review <agent> --explain`: the explanation of a change (ADR 0092),
//! from a shell. What the session wrote, what volee checked of it (each link
//! found or not), the model that answered, what it cost (the time first,
//! then the tokens, money as an equivalent) and the language asked and come
//! back. With `--price`, only what asking would cost: nothing is asked.
//!
//! Everything inside the explanation is printed in the person's language
//! when volee has its own sentences in it ([`volee_proto::said`]).

use std::fmt::Write as _;
use std::time::Duration;

use anyhow::Result;
use volee_proto::client::Client;
use volee_proto::explain::{
    Ask, ExplainAsk, ExplainGet, ExplainRef, ExplainRequest, ExplainStop, ExplainView, Explanation,
    MOST_DIFF_BYTES, State,
};
use volee_proto::said::Said;

use crate::text::printable;

/// How long the command waits for a session to write.
const WAIT: Duration = Duration::from_secs(600);

/// What was asked of the explanation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    /// Print it, and ask for it when this commit has none.
    Explain {
        /// With the review, in one pass.
        with_review: bool,
        /// Write again what this commit already has.
        again: bool,
    },
    /// Print what asking would cost, and ask nothing.
    Price,
    /// Stop the writing.
    Stop,
}

pub(crate) async fn run(
    client: &Client,
    session_id: String,
    who: &str,
    wanted: Wanted,
    json: bool,
) -> Result<()> {
    let of = || ExplainRef {
        session_id: session_id.clone(),
    };
    let mut spent = true;
    let view = match wanted {
        Wanted::Price => client.call::<ExplainGet>(of()).await?,
        Wanted::Stop => client.call::<ExplainStop>(of()).await?,
        Wanted::Explain { with_review, again } => {
            let before = client.call::<ExplainGet>(of()).await?;
            // What is written is printed, and nothing is asked: for this
            // commit, or for an older one, which is said to be "of" it until
            // the person asks with `--again`.
            let written = before.state == State::Written && before.explanation.is_some();
            if written && !again {
                spent = false;
                before
            } else {
                let ask = if with_review { Ask::Both } else { Ask::Explain };
                let params = ExplainAsk {
                    session_id: session_id.clone(),
                    ask,
                    again,
                };
                let mut view = client.call::<ExplainRequest>(params).await?;
                let until = tokio::time::Instant::now() + WAIT;
                while view.state == State::Writing && tokio::time::Instant::now() < until {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    view = client.call::<ExplainGet>(of()).await?;
                }
                view
            }
        }
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&view)?);
    } else if wanted == Wanted::Price {
        print!("{}", price_text(&view, who));
    } else {
        print!("{}", explain_text(&view, who, spent));
    }
    Ok(())
}

fn short(commit: &str) -> &str {
    &commit[..commit.len().min(7)]
}

fn title(said: &Said, explanation: Option<&Explanation>, key: &str) -> String {
    // volee's own word when it has one in that language; else the word the
    // session gave, which volee checked; else English.
    let word = if said.no_table().is_none() {
        said.word(key).map(str::to_owned)
    } else {
        explanation.and_then(|e| e.words.get(key).cloned())
    };
    word.or_else(|| said.word(key).map(str::to_owned))
        .unwrap_or_default()
}

/// What each of the three asks would cost, said before asking.
pub(crate) fn price_text(view: &ExplainView, who: &str) -> String {
    let said = Said::for_language(Some(&view.language));
    let mut text = String::new();
    let _ = writeln!(text, "{who}: {}", said.ask_title());
    if let Some(line) = said.no_table() {
        let _ = writeln!(text, "{line}");
    }
    if view.diff_bytes > MOST_DIFF_BYTES {
        let kb = view.diff_bytes.div_ceil(1024);
        let _ = writeln!(text, "{}", said.too_large(kb, MOST_DIFF_BYTES / 1024));
        return text;
    }
    for estimate in &view.estimates {
        let _ = writeln!(text, "  {}", said.ask(estimate.ask));
        let _ = writeln!(
            text,
            "    {} · {}",
            said.ask_gives(estimate.ask),
            said.estimate(
                u64::from(estimate.seconds),
                estimate.read_tokens,
                estimate.written_tokens
            )
        );
        let _ = writeln!(
            text,
            "    {}",
            said.estimate_from(u64::from(estimate.sessions))
        );
    }
    let _ = writeln!(text, "{}", said.what_it_spends());
    let _ = writeln!(
        text,
        "{} · {}",
        said.will_be_in(&view.language),
        said.setting(&view.when)
    );
    text
}

/// Where the explanation is, when it is not simply written.
fn where_it_is(text: &mut String, view: &ExplainView, said: &Said, who: &str) {
    // What the daemon says of the ask itself: who may ask, why nothing was
    // asked. It comes first, as it was written.
    let refused = matches!(view.state, State::Nothing | State::Written | State::Writing);
    if let (true, Some(message)) = (refused, &view.message) {
        let _ = writeln!(text, "{who}: {}", printable(message));
        if view.state == State::Nothing {
            return;
        }
    }
    match view.state {
        State::Nothing => {
            let _ = writeln!(text, "{who}: {} {}", said.none_yet(), said.nothing_spent());
        }
        State::Writing => {
            let since = view.since.unwrap_or_default();
            let now = i64::try_from(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis()),
            )
            .unwrap_or(since);
            let seconds = u64::try_from((now - since) / 1000).unwrap_or(0);
            let _ = writeln!(text, "{who}: {}", said.writing(seconds));
        }
        State::Failed => {
            let why = printable(view.message.as_deref().unwrap_or_default());
            let _ = writeln!(text, "{who}: {}", said.failed(&why));
        }
        State::TooLarge => {
            let kb = view.diff_bytes.div_ceil(1024);
            let _ = writeln!(
                text,
                "{who}: {}",
                said.too_large(kb, MOST_DIFF_BYTES / 1024)
            );
        }
        State::Written => {}
    }
}

/// The one path the session drew, each link found or not in the code.
fn flow_text(text: &mut String, explanation: &Explanation, said: &Said, of: &str) {
    let Some(flow) = &explanation.flow else {
        let _ = writeln!(
            text,
            "\n{}",
            title(said, Some(explanation), "no_flow").to_uppercase()
        );
        return;
    };
    let _ = writeln!(
        text,
        "\n{}   {}",
        printable(&flow.title).to_uppercase(),
        said.ai_drawing()
    );
    let total = u64::try_from(flow.steps.len()).unwrap_or(u64::MAX);
    let found = u64::from(flow.found);
    let mut line = said.links_found(found, total, of);
    if total > found {
        let _ = write!(line, " · {}", said.not_found_dotted(total - found));
    }
    let _ = writeln!(text, "{line}");
    if flow.steps_left > 0 {
        let given = total + u64::from(flow.steps_left);
        let _ = writeln!(text, "{}", said.steps_drawn(given, total));
    }
    if flow.parts > 1 {
        let _ = writeln!(text, "{}", said.one_path(u64::from(flow.parts)));
    }
    if !flow.other_paths.is_empty() {
        let shown = u64::try_from(flow.other_paths.len()).unwrap_or(u64::MAX);
        let others = shown + u64::from(flow.paths_left);
        let paths: Vec<String> = flow
            .other_paths
            .iter()
            .map(|path| printable(path).into_owned())
            .collect();
        let mut line = format!("{} {}", said.other_paths(others), paths.join(" · "));
        if flow.paths_left > 0 {
            let _ = write!(line, " · {}", said.and_more(u64::from(flow.paths_left)));
        }
        let _ = writeln!(text, "{line}");
    }
    let not_found = title(said, Some(explanation), "not_found");
    for step in &flow.steps {
        let (sign, word) = if step.found {
            ('\u{2713}', said.found())
        } else {
            ('\u{2717}', not_found.clone())
        };
        let _ = writeln!(
            text,
            "  {sign} {} \u{2500}\u{2500} {} \u{2500}\u{2500}\u{25b6} {}   {word} {}:{}",
            printable(&step.from),
            printable(&step.verb),
            printable(&step.to),
            printable(&step.file),
            step.line
        );
    }
    let _ = writeln!(text, "{}", said.what_found_means(of));
}

/// The explanation, or where it is.
pub(crate) fn explain_text(view: &ExplainView, who: &str, spent: bool) -> String {
    let asked = view
        .explanation
        .as_ref()
        .map_or(view.language.as_str(), |e| e.language_asked.as_str());
    let said = Said::for_language(Some(asked));
    let mut text = String::new();
    where_it_is(&mut text, view, &said, who);
    let (Some(explanation), Some(of)) = (&view.explanation, &view.of) else {
        return text;
    };
    let of = short(of);
    let whose = if view.current {
        said.of_commit(of)
    } else {
        said.not_current(of)
    };
    let _ = writeln!(text, "{who}: {} · {whose}", said.opinion());
    if let Some(line) = said.no_table() {
        let _ = writeln!(text, "{line}");
    }
    // What it cost: the time, the tokens, who answered, then the equivalent.
    if spent {
        let cost = &explanation.cost;
        let mut line = format!(
            "{} · {}, {}",
            said.seconds(u64::from(cost.seconds)),
            said.tokens_read(cost.read_tokens),
            said.tokens_written(cost.written_tokens)
        );
        for model in &cost.models {
            let _ = write!(line, " · {}", said.answered_by(&printable(&model.model)));
        }
        if let Some(usd) = cost.usd {
            let _ = write!(line, " · {}", said.equivalent(usd));
        }
        let _ = writeln!(text, "{line}");
    } else {
        // Printed again: nothing was asked for it this time.
        let line = if view.current {
            said.cost_nothing()
        } else {
            said.nothing_spent()
        };
        let _ = writeln!(text, "{line}");
    }
    if explanation.with_review {
        let _ = writeln!(text, "{}", said.with_review());
    }
    let language = match (&explanation.language_back, explanation.language_differs) {
        (Some(back), true) => said.came_back(&explanation.language_asked, back),
        _ => said.written_in(&explanation.language_asked),
    };
    let _ = writeln!(text, "{language} · {}", said.code_names());
    if let Some(plain) = &explanation.plain {
        let _ = writeln!(text, "\n{}\n{}", said.plain_text(), printable(plain));
        return text;
    }
    let head = |key: &str| title(&said, Some(explanation), key).to_uppercase();
    let _ = writeln!(text, "\n{}\n{}", head("what"), printable(&explanation.what));
    let _ = writeln!(text, "\n{}\n{}", head("why"), printable(&explanation.why));
    let _ = writeln!(text, "\n{}", head("look_first"));
    for (index, place) in explanation.places.iter().enumerate() {
        let _ = writeln!(
            text,
            "  {} {}:{}\n    {}",
            index + 1,
            printable(&place.file),
            place.line,
            printable(&place.says)
        );
    }
    if explanation.places_dropped > 0 {
        let dropped = u64::from(explanation.places_dropped);
        let _ = writeln!(text, "  {}", said.places_dropped(dropped));
    }
    if !explanation.not_in_it.trim().is_empty() {
        let _ = writeln!(
            text,
            "\n{}\n{}",
            head("not_in_it"),
            printable(&explanation.not_in_it)
        );
    }
    flow_text(&mut text, explanation, &said, of);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use volee_proto::explain::{Cost, Estimate, Flow, ModelUse, Place, Step};

    fn written(language: &str) -> ExplainView {
        let step = |to: &str, found: bool| Step {
            from: "RefundService".into(),
            verb: "appelle".into(),
            to: to.into(),
            file: "packages/api/src/refunds/service.ts".into(),
            line: 24,
            name: to.into(),
            found,
        };
        ExplainView {
            state: State::Written,
            tip: Some("4f1c2ab000".into()),
            of: Some("4f1c2ab000".into()),
            current: true,
            language: language.into(),
            when: "on_a_key".into(),
            explanation: Some(Explanation {
                what: "Un client peut être remboursé.".into(),
                why: "La demande.".into(),
                places: vec![Place {
                    file: "packages/payments/src/gateway.ts".into(),
                    line: 47,
                    says: "Le contrôle compare au montant capturé.".into(),
                }],
                places_dropped: 1,
                not_in_it: "Les cartes cadeaux.".into(),
                flow: Some(Flow {
                    title: "Le parcours d'un remboursement".into(),
                    steps: vec![
                        step("RefundPolicy.allows", true),
                        step("notifyCustomer", false),
                    ],
                    found: 1,
                    other_paths: vec!["lister les remboursements".into()],
                    parts: 3,
                    steps_left: 2,
                    paths_left: 1,
                }),
                language_asked: language.into(),
                language_back: Some("fr".into()),
                cost: Cost {
                    seconds: 41,
                    read_tokens: 227_000,
                    written_tokens: 7000,
                    models: vec![ModelUse {
                        model: "claude-haiku-5-5".into(),
                        ..ModelUse::default()
                    }],
                    usd: Some(0.019),
                    ..Cost::default()
                },
                ..Explanation::default()
            }),
            ..ExplainView::default()
        }
    }

    #[test]
    fn an_explanation_is_printed_in_the_persons_language_with_each_link() {
        let text = explain_text(&written("français"), "refunds-api", true);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "refunds-api: explication de l'IA · un avis · du commit 4f1c2ab"
        );
        // The time first, then the tokens, who answered, then the equivalent.
        assert_eq!(
            lines[1],
            "41\u{a0}s · 227\u{a0}000 jetons lus, 7\u{a0}000 écrits · réponse de \
             claude-haiku-5-5 · l'équivalent de 0,019 USD, pas une facture"
        );
        assert_eq!(lines[2], "écrite en français · noms du code tels quels");
        for wanted in [
            "CE QUI CHANGE",
            "POURQUOI",
            "À REGARDER EN PREMIER",
            "  1 packages/payments/src/gateway.ts:47",
            "  1 endroit écarté\u{a0}: absent du code à ce commit",
            "CE QUI N'Y EST PAS",
            "LE PARCOURS D'UN REMBOURSEMENT   dessin de l'IA · un avis",
            "1 lien sur 2 trouvé dans le code à 4f1c2ab · 1 introuvable, en pointillé",
            "4 étapes, 2 dessinées",
            "un seul parcours, sur 3 parties touchées",
            "l'IA en cite 2 autres, non dessinés\u{a0}: lister les remboursements · et 1 autre",
            "  \u{2713} RefundService \u{2500}\u{2500} appelle \u{2500}\u{2500}\u{25b6} RefundPolicy.allows   \
             trouvé packages/api/src/refunds/service.ts:24",
            "  \u{2717} RefundService \u{2500}\u{2500} appelle \u{2500}\u{2500}\u{25b6} notifyCustomer   \
             introuvable packages/api/src/refunds/service.ts:24",
        ] {
            assert!(lines.contains(&wanted), "{wanted}\n---\n{text}");
        }
    }

    #[test]
    fn asked_again_for_the_same_commit_says_that_nothing_was_spent() {
        let text = explain_text(&written("English"), "refunds-api", false);
        assert!(text.contains("already written for this commit: nothing was spent"));
        assert!(!text.contains("tokens read"));
        assert!(text.contains("1 of 2 links found in the code at 4f1c2ab · 1 not found"));
        assert!(text.contains("WHAT CHANGES"));
    }

    #[test]
    fn one_more_commit_and_it_is_said_to_be_of_the_older_one() {
        let mut view = written("English");
        view.current = false;
        view.tip = Some("9999999abc".into());
        let text = explain_text(&view, "refunds-api", false);
        assert!(text.starts_with(
            "refunds-api: AI explanation · an opinion · of 4f1c2ab, not of the last commit\n"
        ));
        assert!(!text.contains("for this commit"), "{text}");
        assert!(
            text.contains("nothing spent") || text.contains("Nothing"),
            "{text}"
        );
    }

    #[test]
    fn another_language_that_came_back_and_a_language_with_no_table_are_said() {
        let mut view = written("Deutsch");
        if let Some(explanation) = &mut view.explanation {
            explanation.language_differs = true;
            explanation
                .words
                .insert("what".into(), "Was sich ändert".into());
        }
        let text = explain_text(&view, "refunds-api", true);
        assert!(
            text.contains("asked in Deutsch, came back in French"),
            "{text}"
        );
        assert!(text.contains("volee has no sentences of its own in Deutsch"));
        assert!(
            text.contains("WAS SICH ÄNDERT"),
            "the session's word, checked"
        );
        assert!(
            text.contains("\nWHY\n"),
            "English where the session gave none"
        );
    }

    #[test]
    fn the_price_is_said_without_asking_the_time_first() {
        let view = ExplainView {
            language: "fr".into(),
            when: "several_parts".into(),
            diff_bytes: 19_000,
            estimates: vec![Estimate {
                ask: Ask::Both,
                seconds: 35,
                read_tokens: 180_000,
                written_tokens: 7000,
                sessions: 0,
            }],
            ..ExplainView::default()
        };
        let text = price_text(&view, "refunds-api");
        assert!(text.contains("  L'explication et la relecture, en une passe\n"));
        assert!(
            text.contains("environ 35\u{a0}s · environ 180\u{a0}000 jetons lus, 7\u{a0}000 écrits")
        );
        assert!(text.contains("les chiffres de l'essai de volee"));
        assert!(text.contains("Elle sera écrite en français"));
        assert!(!text.contains("USD"), "no sum of money before asking");
        let large = ExplainView {
            diff_bytes: 300 * 1024,
            language: "en".into(),
            ..ExplainView::default()
        };
        assert!(price_text(&large, "x").contains("too large to be explained: a diff of 300 KB"));
    }

    #[test]
    fn the_states_before_it_is_written_are_said() {
        let nothing = ExplainView {
            language: "fr".into(),
            ..ExplainView::default()
        };
        assert_eq!(
            explain_text(&nothing, "a", true),
            "a: Pas encore d'explication pour ce changement. Rien n'a été demandé, rien \
             dépensé.\n"
        );
        let refused = ExplainView {
            message: Some("only the person asks for an explanation".into()),
            ..ExplainView::default()
        };
        assert_eq!(
            explain_text(&refused, "a", true),
            "a: only the person asks for an explanation\n"
        );
        let failed = ExplainView {
            state: State::Failed,
            message: Some("claude exited with 1".into()),
            language: "en".into(),
            ..ExplainView::default()
        };
        assert_eq!(
            explain_text(&failed, "a", true),
            "a: It failed: claude exited with 1\n"
        );
    }
}
