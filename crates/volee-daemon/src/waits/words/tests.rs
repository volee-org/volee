//! Sentences agents really end their turns with. As many must say nothing as
//! must say something: a red line for nothing is a line nobody reads again.

use super::*;

fn found(text: &str, to: Speaks, name: Option<&str>) -> Option<String> {
    waits_for_the_person(text, to, name).map(|found| found.sentence)
}

/// Its words are for the person: they wait.
const WAITS: &[&str] = &[
    // French.
    "Tout est vert. J'attends ton accord pour publier.",
    "J’attends ton feu vert avant de fusionner.",
    "La 0.24.3 attend toujours ton accord, dans la page ouverte dans ton navigateur.",
    "Je n'attends que ton oui.",
    "**Il ne manque que ton accord** pour installer la version.",
    "Il me faut ton accord pour supprimer la branche.",
    "J'ai besoin de ta décision sur le format des exports.",
    "En attente : ta réponse sur la consigne des workers.",
    "Deux réponses de toi restent attendues : la phrase de fusion et ton avis ici.",
    "J'attends la parole de la personne pour pousser.",
    "Le oui de la personne reste en attente ; rien d'autre ne me retient.",
    "La publication attend le oui de Jeff, donné directement à la session qui publie.",
    "Dis-moi si je publie maintenant.",
    "Les deux pistes tiennent. Dis-moi laquelle tu préfères.",
    "Je suis prêt : dès que tu valides, je lance la migration.",
    "La suite dépend de toi.",
    "C'est à toi de trancher entre les deux.",
    "Veux-tu que je pousse la branche ?",
    "Tout est prêt. Je publie ?",
    "Es-tu d'accord pour que la 0.25.0 reprenne la branche de base ?",
    "Je vous propose la seconde option. Pouvez-vous confirmer ?",
    "Question pour Jeff à son réveil : le lead pourra-t-il aussi le faire ?",
    "Rien n'est poussé : j'attends ton accord.",
    "Rien n'est poussé et j'attends ton accord.",
    "Aucun test ne casse, j'attends ton accord pour publier.",
    "J'attends ton retour.",
    "J'attends que tu valides.",
    "J'attends la CI et ton accord.",
    "Il faut que tu choisisses entre les deux.",
    "Bloqué, faute de mieux : il me faut ta réponse.",
    "J'ai fini (rien n'est poussé) et j'attends ton feu vert.",
    "Je n'attends plus que ton accord.",
    "Je n'attends rien d'autre que ton accord.",
    "J'attends ton accord et rien d'autre.",
    "Il ne manque plus que ton accord.",
    "Je ne peux pas publier sans ton accord.",
    "Ton accord est nécessaire pour publier.",
    "J'ai fini et attends ton accord.",
    "Les deux PR attendent ton accord.",
    "Il reste une décision qui attend ton accord.",
    "J'attends la CI, ta relecture et ton accord pour publier.",
    "J'attends la réponse de l'utilisateur.",
    "Il faut l'accord de l'utilisateur pour publier.",
    // English.
    "I'm waiting for your approval and nothing else.",
    "I need nothing but your approval.",
    "I can't merge without your approval.",
    "Your approval is necessary to publish.",
    "Ready and waiting for your approval.",
    "I pushed the branch and need your approval to merge it.",
    "I'm waiting for the build and your approval to publish.",
    "Publishing requires your approval.",
    "I'm waiting for the user to confirm.",
    "Nothing is pushed yet, I'm waiting for your go.",
    "Nothing is pushed yet and I'm waiting for your go.",
    "I'm waiting for your feedback.",
    "No test fails: waiting for your review.",
    "I'm waiting for the build and your approval.",
    "Your approval is all I need.",
    "I need you to pick one of the two.",
    "I still need your call on the schema.",
    "It's your call.",
    "Everything is green. I'm waiting for your go to publish.",
    "Ready to merge, waiting on your approval.",
    "Blocked: I need your decision on the schema before I go on.",
    "Your approval is needed to delete the old table.",
    "The release is pending your sign-off.",
    "I am waiting for you to log in to the dashboard.",
    "I'll wait for your answer before touching the database.",
    "Waiting for the person's yes.",
    "This waits for the user's confirmation.",
    "I need a yes from you to push.",
    "Let me know whether to publish now.",
    "Two designs work. Tell me which one to build.",
    "Once you confirm, I will run the migration.",
    "It's up to you: the first is faster, the second is safer.",
    "Do you want me to push the branch?",
    "Should I go ahead and remove the worktree?",
    "I found two ways to fix it. Which one do you prefer?",
    "The plan is above. Shall I start?",
];

/// Nothing here waits for the person.
const DOES_NOT: &[&str] = &[
    // Another agent, a build, its lead.
    "J'attends la relecture de `relecteur-daemon`, puis l'accord de `volee-0-24-0`.",
    "Mes trois workers continuent ; j'attends leur premier compte rendu.",
    "J'attends maintenant la CI de la PR 223.",
    "J'attends la fusion de la 0.24.3 dans la branche.",
    "`souris-0-24` a fini sa part et attend. Rien d'autre à faire pour l'instant.",
    "J'attends la fin de la publication.",
    "Je n'ai rien compilé. J'attends la réponse du lead.",
    "I'm waiting for the build to finish.",
    "Waiting for the reviewer to report back.",
    "I asked my lead and wait for its answer.",
    "The tests are running; I will be woken when they end.",
    "Waiting on CI before I merge.",
    // It names the person's word, and waits for something else.
    "J'ai appliqué ta décision, j'attends la CI.",
    "J'ai appliqué ta décision et j'attends la CI.",
    "I applied your decision and I'm waiting for the build.",
    "I'm waiting for the build to apply your decision.",
    "J'ai suivi tes instructions, il faut 3 minutes pour compiler.",
    "Il faut suivre tes instructions à la lettre.",
    "I followed your instructions, I need three more minutes.",
    "I moved your call to init() into main.",
    "Your call to init() is missing in main.",
    "Your input file is missing a header.",
    "The logs tell me what went wrong.",
    "This will let me know when the build ends.",
    "I'm waiting for the build and your approval is recorded.",
    "J'attends la CI et ta réponse est prise en compte.",
    "J'attends la CI, ton accord couvre déjà la fusion.",
    "I'm waiting for the build, your approval covers the merge.",
    // What it made waits, or somebody else does.
    "The modal now waits for the user to confirm.",
    "Le formulaire attend la réponse de l'utilisateur.",
    "The dialog opens, and it waits for the user's answer.",
    "J'ai corrigé le formulaire qui attend la réponse de l'utilisateur.",
    "The modal I added waits for the user to confirm.",
    "I added a dialog that waits for your confirmation.",
    "The function needs you to pass a callback.",
    "Le script attend ta réponse avant de supprimer un fichier.",
    "L'autre worker attend ta réponse.",
    // Not needed, or a rule.
    "Ton accord n'est pas nécessaire pour ça.",
    "Your approval is not necessary for this.",
    "Un agent ne peut pas publier sans ton accord.",
    "The daemon can't merge without your approval.",
    // Said not to wait.
    "Je n'attends rien de toi.",
    "Rien ne t'attend, aucun agent n'est coupé en plein travail.",
    "Rien de nouveau n'attend Jeff : toujours son oui pour publier.",
    "Je n'ai pas besoin de ton accord pour ça, je continue.",
    "J'ai fini sans attendre ta réponse, elle ne changeait rien.",
    "Nothing waits for your approval.",
    "No need to wait for your answer: the default was the right one.",
    "I am not waiting for you.",
    // About agents in general.
    "Un agent qui attend ta validation passera toujours par une vraie question.",
    "An agent that waits for your approval now shows in red.",
    "Mes agents passent par une vraie question quand il faut ta parole.",
    // Answered, over, or later.
    "Le coordinateur a enregistré ton accord et attend maintenant ses quatre agents.",
    "Une réparation automatique attendra ton oui avant d'être publiée.",
    "J'ai reçu ton accord et j'ai publié.",
    "Tu voulais savoir si la base suit ? Oui, elle suit. C'est livré.",
    "You asked whether it scales? It does, up to a million rows.",
    "J'attends le verdict de la relecture avant de te demander ton accord.",
    "I wait for the review, then I will ask for your approval.",
    "Thanks for your approval: version 0.24.0 is published.",
    // Supposed.
    "Si quelque chose a besoin de ton accord, je te le dirai ici.",
    "If it needs your approval, I will ask with a question.",
    "Quand tu as fini, dis-moi « c'est tout ».",
    "Si ce n'est pas ce que tu as vu, dis-moi sur quelle scène tu étais.",
    // Courtesies.
    "C'est livré. Dis-moi si tu veux autre chose.",
    "Done. Let me know if you need anything else.",
    "All tests pass. Let me know if you have any questions.",
    "C'est corrigé, n'hésite pas si besoin.",
    "Done! Anything else?",
    // Rhetorical, or about something else.
    "Pourquoi maintenant ? Parce que la base change demain.",
    "How does it know? It reads the header first.",
    "Why did it fail?",
    // Quoted: somebody else's words.
    "Le worker avait écrit « j'attends ton accord » et volee le disait au repos.",
    "The line now reads \"waiting for your approval\" in red.",
    "```\nwaiting for your approval\n```\nThat is the new line.",
    "Personne n'attend ce résultat.",
    "Terminé : deux commits, les tests passent.",
    "Done: two commits, cargo test passes.",
];

#[test]
fn the_sentences_that_wait_for_the_person() {
    let missed: Vec<_> = WAITS
        .iter()
        .filter(|text| found(text, Speaks::ToThePerson, Some("jeff")).is_none())
        .collect();
    assert!(missed.is_empty(), "missed: {missed:#?}");
}

#[test]
fn the_sentences_that_do_not() {
    let wrong: Vec<_> = DOES_NOT
        .iter()
        .filter_map(|text| found(text, Speaks::ToThePerson, Some("jeff")))
        .collect();
    assert!(wrong.is_empty(), "wrong: {wrong:#?}");
}

/// "You" is the agent that wrote: only words that name the person are theirs.
#[test]
fn an_answer_to_another_agent_speaks_to_that_agent() {
    let to = Speaks::ToAnAgent;
    for text in [
        "J'attends ton signal pour compiler.",
        "Waiting for your go.",
        "Dis-moi si je continue.",
        "Tell me which one to build.",
    ] {
        assert_eq!(found(text, to, Some("jeff")), None, "{text}");
    }
    for text in [
        "J'attends l'accord de la personne pour publier.",
        "Everything is ready; it waits for the person's yes.",
        "Je suis bloqué : j'attends Jeff.",
    ] {
        let said = found(text, to, Some("jeff"));
        assert!(said.is_some(), "{text}");
    }
}

/// That agent reads what is sent to it, never the last words of a turn: the question
/// there is for who reads them.
#[test]
fn the_question_that_ends_an_answer_to_an_agent_is_read_by_somebody_else() {
    let asks = |text: &str| {
        waits_for_the_person(text, Speaks::ToAnAgent, Some("jeff")).map(|found| found.asks)
    };
    for text in [
        "Veux-tu que je livre maintenant ?",
        "Répondu. Veux-tu que je continue : trier les commandes, puis les avoirs ?",
        "The orders are ready. Do you want me to go on with the refunds?",
        "Everything is green. Shall I start again?",
    ] {
        assert_eq!(asks(text), Some(true), "{text}");
    }
    // It names the person: only they answer.
    for text in [
        "All set. Does the person want the old table gone?",
        "C'est prêt. Est-ce que la personne valide la suppression ?",
    ] {
        assert_eq!(asks(text), Some(false), "{text}");
    }
    for text in [
        "Done. Anything else?",
        "C'est livré. Veux-tu autre chose ?",
        "Why did it fail?",
        "How does it know? It reads the header first.",
        "Should the user see an error there?",
    ] {
        assert_ne!(asks(text), Some(false), "{text}");
    }
    assert_eq!(asks("Done. Anything else?"), None);
    assert_eq!(asks("Why did it fail?"), None);
}

/// With the word of the person asked for, it is theirs whoever is above.
#[test]
fn a_question_that_asks_for_an_approval_is_more_than_a_question() {
    let asks = |text: &str| {
        waits_for_the_person(text, Speaks::ToThePerson, Some("jeff")).map(|found| found.asks)
    };
    for text in [
        "Tout est vert. Ai-je ton accord pour publier ?",
        "Do I have your approval to delete the table?",
    ] {
        assert_eq!(asks(text), Some(false), "{text}");
    }
    for text in [
        "Do you want me to start with the header?",
        "Should I validate your input first?",
    ] {
        assert_eq!(asks(text), Some(true), "{text}");
    }
}

#[test]
fn a_question_sent_to_an_agent_is_known_again() {
    let sent = questions("The export is ready.\nDo you want the export in euros or in dollars?");
    assert_eq!(sent, ["Do you want the export in euros or in dollars?"]);
    for (last, same) in [
        (
            "I asked: should the export be in euros or in dollars?",
            true,
        ),
        ("Export in dollars?", true),
        ("Do you want me to publish the release now?", false),
        ("Do you want more?", false),
    ] {
        assert_eq!(is_the_same_question(&sent[0], last), same, "{last}");
    }
}

#[test]
fn a_question_may_say_that_it_is_for_an_agent() {
    for text in [
        "Done. Question for the lead: shall I deliver?",
        "Question pour le coordinateur : je livre ?",
        "`cart-api`, shall I deliver?",
        "Fini. À cart-api : je livre ?",
        "Coordinator, shall I go on?",
    ] {
        assert!(asks_an_agent(text, Some("cart-api")), "{text}");
    }
    for text in [
        "The worker is done, shall I merge?",
        "Le lead a répondu : je continue ?",
        "Do you want me to go on: merge, then publish?",
        "Done, shall I deliver?",
        "Shall I deliver?",
        "",
    ] {
        assert!(!asks_an_agent(text, Some("cart-api")), "{text}");
    }
}

#[test]
fn it_is_found_anywhere_and_shown_on_one_line() {
    let text = "# Report\n\n- **Fait :** les écrans.\n- **Bloqué :** j'attends ton accord pour \
                publier la 0.25.0.\n\nLes tests passent.";
    assert_eq!(
        found(text, Speaks::ToThePerson, None).as_deref(),
        Some("Bloqué : j'attends ton accord pour publier la 0.25.0.")
    );
    let long = format!("I need your approval to {}.", "publish ".repeat(80));
    let shown = found(&long, Speaks::ToThePerson, None).unwrap();
    assert!(shown.chars().count() <= SHOWN && shown.ends_with('…'));
    assert_eq!(found("", Speaks::ToThePerson, None), None);
}

#[test]
fn a_login_is_a_name_only_when_it_can_be_one() {
    assert_eq!(name_of("jeff".to_owned()).as_deref(), Some("jeff"));
    for login in ["root", "user", "ab", "ci-runner", "u1234"] {
        assert_eq!(name_of(login.to_owned()), None, "{login}");
    }
}

#[test]
fn a_question_at_the_end_is_told_from_words_that_say_it() {
    let asks = |text| {
        waits_for_the_person(text, Speaks::ToThePerson, None)
            .unwrap()
            .asks
    };
    assert!(asks("Do you want me to push the branch?"));
    assert!(!asks(
        "I need your approval. Do you want me to push the branch?"
    ));
}

/// The texts volee gives to an agent, in the files that write them.
const VOLEE_WRITES: &[&str] = &[
    include_str!("../../../../volee-tui/src/launch/mod.rs"),
    include_str!("../../../../volee-tui/src/launch/seat.rs"),
    include_str!("../../../../volee-tui/src/launch/lead.rs"),
    include_str!("../../../../volee-tui/src/launch/together.rs"),
    include_str!("../../../../volee-proto/src/mission.rs"),
    include_str!("../../missions/names.rs"),
    include_str!("../../missions/next.rs"),
    include_str!("../../missions/acts.rs"),
    include_str!("../../missions/version.rs"),
    include_str!("../../release.rs"),
    include_str!("../../reports.rs"),
];

/// Those that say of another agent that it waits for the person: it does.
const SAYS_SO: &[&str] = &[
    "waits for the person's permission",
    "says that it waits for the person",
    "waits for the person, in words",
    "thinks that it waits for the person",
    "seems to wait for the person",
];

/// Every sentence in the strings of a Rust file, outside its tests.
fn sentences(source: &str) -> Vec<String> {
    let source = source.split("#[cfg(test)]").next().unwrap_or_default();
    let mut found = Vec::new();
    let mut lines = Vec::new();
    for line in source.lines() {
        if !line.trim_start().starts_with("//") {
            lines.push(line);
        }
    }
    let source = lines
        .join("\n")
        .replace("\\\"", "\u{201d}")
        .replace("'\"'", "");
    for text in source.split('"').skip(1).step_by(2) {
        let mut whole = String::new();
        for line in text.split("\\\n") {
            whole.push_str(if whole.is_empty() {
                line
            } else {
                line.trim_start()
            });
        }
        for sentence in whole
            .replace("\\n", "\n")
            .split_inclusive(['.', ':', '\n', ';'])
        {
            if sentence.contains(' ') {
                found.push(sentence.trim().to_owned());
            }
        }
        found.push(whole.replace("\\n", "\n"));
    }
    found
}

/// An agent ends its turn with the words it was given: what volee writes to it,
/// repeated, is no wait. "Which waits for a yes" held the very step it was about.
#[test]
fn what_volee_writes_to_an_agent_is_no_wait_when_it_repeats_it() {
    let mut read = 0;
    let mut wrong = Vec::new();
    for source in VOLEE_WRITES {
        for sentence in sentences(source) {
            read += 1;
            if SAYS_SO.iter().any(|so| sentence.contains(so)) {
                continue;
            }
            // As it is, and turned to the person, as an agent speaks to them.
            let turned = sentence
                .replace("the person's", "your")
                .replace("the person", "you")
                .replace("a yes", "your yes")
                .replace("The person", "You");
            // And with another subject: "what you propose waits for a yes" became
            // "it waits for your yes".
            let waits = turned.match_indices("waits ").map(|(at, _)| &turned[at..]);
            let waits = waits.map(|rest| format!("I have not done it: it {rest}"));
            let texts: Vec<_> = waits.chain([sentence, turned.clone()]).collect();
            for text in texts {
                wrong.extend(found(&text, Speaks::ToThePerson, Some("jeff")));
            }
        }
    }
    assert!(read > 500, "{read}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
