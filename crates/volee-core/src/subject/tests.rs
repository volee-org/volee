//! The cases of ADR 0093, by their number, then what is around them.

use super::tables::VERBS;
use super::*;

/// The folders of a repository like many: two levels.
const AREAS: &[&str] = &[
    "crates",
    "crates/volee-daemon",
    "crates/volee-tui",
    "docs",
    "docs/site",
    "src",
];

fn side(name: &str, objective: &str) -> Side {
    Side {
        repository: "/work/shop".to_owned(),
        name: name.to_owned(),
        objective: objective.to_owned(),
        ..Side::default()
    }
}

fn open(side: Side) -> Mission {
    Mission {
        side,
        finished: false,
    }
}

fn areas(folders: &[&str]) -> Vec<String> {
    folders.iter().map(|&folder| folder.to_owned()).collect()
}

fn asked(launch: &Side, missions: &[Mission]) -> Judged {
    judge(launch, missions, &areas(AREAS), &Values::default())
}

/// `same S3`, `unsure D1 D2`, `other`: the answer, then the fact of each mission.
fn short(judged: &Judged) -> String {
    let (word, matches) = match &judged.answer {
        Answer::Same(one) => ("same", std::slice::from_ref(one)),
        Answer::Unsure(several) => ("unsure", several.as_slice()),
        Answer::Other(apart) => ("other", apart.as_slice()),
    };
    let codes = matches.iter().map(|one| one.decides.fact.code());
    let all: Vec<&str> = std::iter::once(word).chain(codes).collect();
    all.join(" ")
}

fn actions(words: &[&str]) -> Vec<Action> {
    let numbered = (1..).zip(words);
    let action = |(number, words): (u32, &&str)| Action {
        number,
        goal: (*words).to_owned(),
    };
    numbered.map(action).collect()
}

/// One row of the table: the mission, the launch, and the answer.
struct Row {
    number: u32,
    mission: (&'static str, &'static str),
    launch: (&'static str, &'static str),
    answer: &'static str,
}

const fn row(
    number: u32,
    mission: (&'static str, &'static str),
    launch: (&'static str, &'static str),
    answer: &'static str,
) -> Row {
    Row {
        number,
        mission,
        launch,
        answer,
    }
}

const LANDING: (&str, &str) = (
    "landing-redesign",
    "Redesign the landing page of the product",
);
const VARIATIONS: (&str, &str) = (
    "landing-5-variations",
    "Five variations of the landing page of the product",
);

/// Rows 4 and 14 have a test of their own. Where the ADR writes no name, these
/// are the names volee makes of the words.
const ROWS: &[Row] = &[
    row(1, LANDING, VARIATIONS, "same S3"),
    row(
        2,
        (
            "nouvelle-doc-nouveau-readme",
            "Nouvelle doc, nouveau README, nouveau logo et démo interactive",
        ),
        (
            "finish-site-bring-up",
            "Finish the site and bring it up to the current version",
        ),
        "unsure D2",
    ),
    row(
        3,
        (
            "landing-redesign",
            "Redesign the landing page of the product for small teams",
        ),
        VARIATIONS,
        "unsure D1",
    ),
    row(
        5,
        ("redesign-landing-page", "Redesign the landing page"),
        ("redesign-pricing-page", "Redesign the pricing page"),
        "other",
    ),
    row(
        6,
        ("fix-site-search", "Fix the site's search"),
        ("fix-daemon-search", "Fix the daemon's search"),
        "other V",
    ),
    row(
        7,
        ("export-invoices-pdf", "Export invoices to PDF"),
        ("import-invoices-from-csv", "Import invoices from CSV"),
        "other",
    ),
    row(
        8,
        ("dark-theme-tui", "Dark theme of the tui"),
        ("keyboard-tui", "Keyboard of the tui"),
        "other",
    ),
    row(
        9,
        ("cart-loses-items-12", "Cart loses its items, #12"),
        ("corrige-panier-12", "Corrige le panier, #12"),
        "same S1",
    ),
    row(
        10,
        ("cart-loses-items-12", "Cart loses its items, #12"),
        (
            "show-totals-as-they",
            "Show the totals, as they were after #12",
        ),
        "unsure D5",
    ),
    row(
        11,
        ("fix-daemon", "Fix the daemon"),
        ("refactor-daemon", "Refactor the daemon"),
        "unsure D1",
    ),
    row(
        12,
        ("fix-rounding-src-cart", "Fix the rounding in src/cart.rs"),
        ("split-src-cart-rs", "Split src/cart.rs"),
        "unsure D3",
    ),
    row(
        13,
        ("refunds", "Add refunds to the checkout"),
        ("remboursements", "Ajoute les remboursements au paiement"),
        "same S3",
    ),
    row(
        15,
        ("finish-site", "Finish the site"),
        ("redesign-landing-page", "Redesign the landing page"),
        "other",
    ),
    row(
        16,
        ("write-adr-93", "Write ADR 93"),
        ("write-adr-94", "Write ADR 94"),
        "unsure D1",
    ),
    row(
        17,
        ("cart-loses-items-12", "Cart loses its items, #12"),
        ("cart-loses-items-13", "Cart loses its items, #13"),
        "unsure D1",
    ),
    row(
        18,
        ("refunds", "Write the code of the refunds, and only that"),
        ("menu", "Write the code of the menu, and only that"),
        "other",
    ),
    row(
        19,
        (
            "proofread",
            "You read the guide as a beginner and you report…",
        ),
        (
            "proofread-again",
            "You read the guide as a beginner and you report…",
        ),
        "unsure D1",
    ),
    row(
        20,
        ("rounding", "Fix the rounding in src/cart.rs"),
        ("rounding-2", "Fix the rounding in src/refund.rs"),
        "unsure D1",
    ),
];

#[test]
fn the_cases_of_the_adr_have_their_answer_and_their_fact() {
    for Row {
        number,
        mission,
        launch,
        answer,
    } in ROWS
    {
        let (mission, launch) = (side(mission.0, mission.1), side(launch.0, launch.1));
        let judged = asked(&launch, &[open(mission.clone())]);
        println!("row {number}: {judged}");
        assert_eq!(short(&judged), *answer, "row {number}: {judged}");
        // The rule is symmetric.
        let back = asked(&mission, &[open(launch)]);
        assert_eq!(short(&back), *answer, "row {number}, turned over: {back}");
    }
}

#[test]
fn the_cases_written_without_a_name_hold_without_one() {
    for row in ROWS.iter().filter(|row| ![1, 3, 13].contains(&row.number)) {
        let (mission, launch) = (side("", row.mission.1), side("", row.launch.1));
        let judged = asked(&launch, &[open(mission)]);
        assert_eq!(short(&judged), row.answer, "row {}: {judged}", row.number);
    }
}

#[test]
fn case_4_another_repository_is_not_compared() {
    let mission = side("landing", "Redesign the landing page");
    for words in ["Redesign the pricing page", "Redesign the landing page"] {
        let launch = Side {
            repository: "/work/other".to_owned(),
            ..side("landing", words)
        };
        let judged = asked(&launch, &[open(mission.clone())]);
        assert_eq!(short(&judged), "other", "row 4: {judged}");
    }
}

#[test]
fn case_14_a_finished_mission_is_named_and_never_joined() {
    let launch = side("", "Redesign the landing page");
    let mission = Mission {
        side: side("landing-redesign", "Redesign the landing page"),
        finished: true,
    };
    let judged = asked(&launch, &[mission]);
    assert_eq!(judged.answer, Answer::Other(vec![]), "row 14: {judged}");
    assert_eq!(judged.finished[0].name, "landing-redesign");
    assert_eq!(judged.finished[0].decides.fact.code(), "S2");
}

#[test]
fn case_15_is_found_when_the_site_has_a_folder_of_that_name() {
    let launch = side("", "Redesign the landing page");
    let mission = [open(side("finish-site", "Finish the site"))];
    for (folder, line) in [
        (
            "docs/landing",
            "unsure: finish-site, its objective: the same place (landing)",
        ),
        // Elsewhere, it is another place.
        (
            "apps/landing",
            "other: finish-site, its objective: other places (landing, and site)",
        ),
    ] {
        let judged = judge(&launch, &mission, &areas(&[folder]), &Values::default());
        assert_eq!(judged.to_string(), line);
    }
}

#[test]
fn two_launches_that_write_different_paths_are_never_the_same() {
    let asked_of = |one: &str, other: &str| {
        let mission = open(side("rounding", one));
        short(&asked(&side("rounding-2", other), &[mission]))
    };
    let first = "Fix the rounding in src/cart.rs";
    for (other, answer) in [
        ("Fix the rounding in src/refund.rs", "unsure D1"),
        (
            "Fix the rounding in src/cart.rs and src/refund.rs",
            "unsure D1",
        ),
        // A folder is not the file it holds.
        ("Fix the rounding in src/", "unsure D1"),
        // One that writes none, or the same one without its folder, is equal.
        ("Fix the rounding", "same S3"),
        ("Fix a rounding in cart.rs", "same S3"),
    ] {
        assert_eq!(asked_of(first, other), answer, "{other}");
    }
    // Nor for one issue.
    let two = asked_of("Fix #12 in src/cart.rs", "Fix #12 in src/refund.rs");
    assert!(two.starts_with("unsure"), "{two}");
    // A product is no path.
    assert_eq!(
        asked_of("Move the shop menu to Next.js", "Move the menu to Next.js"),
        "same S3"
    );
}

#[test]
fn accents_and_case_change_nothing() {
    let mission = side("", "Écarte l'aperçu à l'arrêt");
    let launch = side("", "ECARTE L'APERCU, A L'ARRET !");
    let judged = asked(&launch, &[open(mission)]);
    assert_eq!(short(&judged), "same S2");
}

#[test]
fn a_text_that_says_no_subject_matches_only_itself() {
    let cart = side("cart", "Show the totals of the cart");
    for words in ["", "  \n", "?!", "Fix it", "Finish the new version", "12"] {
        let judged = asked(&side("", words), &[open(cart.clone())]);
        assert_eq!(short(&judged), "other", "{words}");
        // And not another one that says nothing.
        let judged = asked(&side("", words), &[open(side("work", "Redesign it"))]);
        assert_eq!(short(&judged), "other", "{words}");
    }
    let nothing = asked(&side("", ""), &[open(side("", ""))]);
    assert_eq!(short(&nothing), "other");
    let itself = asked(&side("", "fix it!"), &[open(side("", "Fix it"))]);
    assert_eq!(short(&itself), "same S2");
}

#[test]
fn actions_are_compared_one_at_a_time_and_the_one_that_matched_is_said() {
    let mission = Side {
        actions: actions(&[
            "Export invoices to PDF",
            "Show the discount of each customer",
            "Round the totals of the cart",
        ]),
        ..side("quality", "Make the shop better")
    };
    // `invoice` and `discount` are of two actions: together they would be D1.
    let apart = asked(
        &side("", "Send invoices with the discount by mail"),
        &[open(mission.clone())],
    );
    assert_eq!(short(&apart), "other");
    let launch = side("", "Round the totals of the cart in euros");
    let judged = asked(&launch, &[open(mission)]);
    let Answer::Unsure(found) = &judged.answer else {
        panic!("{judged}");
    };
    assert_eq!(found[0].decides.mission, Place::Action(3));
    assert_eq!(found[0].decides.launch, Place::Objective);
    let line = "quality, action 3: words in common (cart, round, totals)";
    assert_eq!(found[0].to_string(), line);
}

#[test]
fn two_words_are_enough_when_one_is_in_the_name_of_the_mission() {
    let launch = side("", "Show the totals of the cart in euros");
    for (name, answer) in [("cart", "unsure D1"), ("quality", "other")] {
        let mission = side(name, "Round the totals of the cart");
        let judged = asked(&launch, &[open(mission)]);
        assert_eq!(short(&judged), answer, "{name}: {judged}");
    }
}

#[test]
fn a_line_that_was_cut_is_never_the_same() {
    let cut = "You read the refunds and you report…";
    for launch in [cut, "You read the refunds and you report"] {
        let judged = asked(&side("read", launch), &[open(side("read", cut))]);
        assert_eq!(short(&judged), "unsure D1", "{launch}");
    }
}

#[test]
fn a_mission_that_looks_like_everything_shows_it() {
    let many: Vec<String> = (1..=60).map(|n| format!("Cart step{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let mission = Side {
        actions: actions(&many),
        ..side("everything", "")
    };
    let judged = asked(&side("", "Fix the cart"), &[open(mission)]);
    let Answer::Unsure(found) = &judged.answer else {
        panic!("{judged}");
    };
    assert_eq!(found[0].also.len(), 59);
}

#[test]
fn two_missions_that_are_the_same_are_unsure_and_one_is_enough() {
    let same = || open(side("one", "Show the totals"));
    let alike = || open(side("two", "Show the totals in euros"));
    let launch = side("", "Show the totals");
    let judged = asked(&launch, &[alike(), same(), same()]);
    assert_eq!(short(&judged), "unsure S2 S2");
    let judged = asked(&launch, &[alike(), same()]);
    let Answer::Same(one) = &judged.answer else {
        panic!("{judged}");
    };
    assert_eq!((one.index, one.name.as_str()), (1, "one"));
}

#[test]
fn a_number_is_an_issue_of_this_repository_or_nothing() {
    let mission = open(side("", "Cart loses its items, #12"));
    for (words, answer) in [
        ("Round the prices (#12).", "same S1"),
        ("Round the prices, issue 12", "same S1"),
        ("Round the prices, pull request #12", "same S1"),
        (
            "Round the prices, https://github.com/me/shop/issues/12",
            "same S1",
        ),
        ("Round the prices, me/shop#12", "same S1"),
        ("Round the prices, me/elsewhere#12", "other"),
        ("Round the prices, action #12", "other"),
        ("Round the 12 prices of #120", "other"),
        ("Round the prices, #12 and #14", "unsure D5"),
        ("Round the prices, comme #12", "unsure D5"),
        ("Round the prices, after pull request #12", "unsure D5"),
    ] {
        let judged = asked(&side("", words), std::slice::from_ref(&mission));
        assert_eq!(short(&judged), answer, "{words}");
    }
}

#[test]
fn only_different_numbers_on_both_sides_take_same_away() {
    for (mission, launch, answer) in [
        ("Write ADR 93", "Write ADR 093", "same S3"),
        ("Write ADR 93", "Write the ADR", "same S3"),
        ("Draw three menus", "Draw 3 menus", "same S3"),
        ("Draw trois menus", "Draw six menus", "unsure D1"),
        ("Write ADR 93", "Write ADR 93 and 94", "unsure D1"),
        (
            "Prepare the notes of 0.33.0",
            "Prepare the notes of 0.3.30",
            "unsure D1",
        ),
        // The same issue is the same subject, whatever else is counted.
        ("Round 3 prices, #12", "Round 4 prices, #12", "same S1"),
    ] {
        let judged = asked(&side("one", launch), &[open(side("one", mission))]);
        assert_eq!(short(&judged), answer, "{mission}, {launch}");
    }
}

#[test]
fn a_name_is_a_fact_by_its_stem_and_when_it_is_written() {
    let mission = Side {
        shown: vec!["night-export".to_owned()],
        ..side("refunds", "Give the money back")
    };
    for (name, words, answer) in [
        ("refunds-by-mail", "Send a letter", "unsure D4"),
        ("export-night-2", "Send a letter", "unsure D4"),
        ("", "Send a letter, as night-export does", "unsure D5"),
        ("", "Go on with refunds/3", "unsure D5"),
        ("", "Go on with the mission refunds", "unsure D5"),
        // One word is a word, not the name of a mission.
        ("", "Send a letter for refunds", "other"),
        ("letter", "Send a letter", "other"),
    ] {
        let judged = asked(&side(name, words), &[open(mission.clone())]);
        assert_eq!(short(&judged), answer, "{name}: {words}");
    }
}

#[test]
fn what_a_branch_changed_counts_where_the_launch_names_it() {
    let mission = Side {
        changed: vec!["crates/volee-daemon/src/lock.rs".to_owned()],
        ..side("speed", "Start in less time")
    };
    for (words, answer) in [
        ("Refactor the daemon", "unsure D2"),
        ("Split lock.rs", "unsure D3"),
        ("Refactor the tui", "other"),
        ("Write the journal of the daemon", "other"),
    ] {
        let judged = asked(&side("", words), &[open(mission.clone())]);
        assert_eq!(short(&judged), answer, "{words}");
        if answer != "other" {
            assert!(judged.to_string().contains("its branch"), "{judged}");
        }
    }
}

#[test]
fn another_place_wins_over_the_words_in_common() {
    let mission = open(side("", "Fix the slow search index of the daemon"));
    let launch = side("", "Fix the slow search index of the site");
    assert_eq!(short(&asked(&launch, &[mission])), "other V");
}

#[test]
fn the_name_of_the_repository_says_nothing_in_it() {
    let mission = open(side("", "Shop totals"));
    assert_eq!(short(&asked(&side("", "Shop menu"), &[mission])), "other");
}

#[test]
fn the_values_are_the_ones_the_caller_gives() {
    let mission = [open(side("", "Export invoices to PDF"))];
    let launch = side("", "Import invoices from CSV");
    let one = Values {
        words_in_common: 1,
        ..Values::default()
    };
    let judged = judge(&launch, &mission, &areas(AREAS), &one);
    assert_eq!(short(&judged), "unsure D1");
    // At one level, `daemon` is a word like another.
    let shallow = Values {
        area_depth: 1,
        ..Values::default()
    };
    let (mission, launch) = (ROWS[4].mission, ROWS[4].launch);
    let mission = [open(side("", mission.1))];
    let launch = side("", launch.1);
    let judged = judge(&launch, &mission, &areas(AREAS), &shallow);
    assert_eq!(short(&judged), "other");
}

#[test]
fn plurals_and_pairs_are_one_word() {
    for (one, other) in [
        ("queries", "query"),
        ("branches", "branch"),
        ("boxes", "box"),
        ("caches", "cache"),
        ("paniers", "cart"),
    ] {
        let judged = asked(&side("", one), &[open(side("", other))]);
        assert_eq!(short(&judged), "unsure D1", "{one}, {other}");
    }
}

#[test]
fn every_verb_left_out_is_work_for_the_choice_of_a_model_too() {
    for verb in VERBS {
        assert!(crate::choice::names_work(verb), "{verb}");
    }
}
