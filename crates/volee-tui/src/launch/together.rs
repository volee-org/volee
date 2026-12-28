//! How agents share the work when the person did not say (ADR 0070). One text, in the
//! brief of a lead and in the brief of a coordinator, so that the two say the same.

/// Read at each launch, by any AI: few lines, plain words.
pub(super) const SHARING: &str = "HOW THE WORK IS SHARED\n\
     What the person said about how to work comes first: do that, and write it in the tasks you \
     give. When they said nothing:\n\
     - Cut the objective first into parts that do not block each other, and launch together those \
     that are ready. A part that needs another one says which, and starts when that one is \
     delivered, not when all are.\n\
     - Launch each agent with its own plain `volee launch` command, several in the same \
     response, never through a script or loop.\n\
     - One part stays one part: no agent to make up a number. Never more than three agents at once \
     without the person's yes.\n\
     - Small deliveries: each part as soon as it stands on its own, not a big one at the end.\n\
     - A file that several need has one owner at a time: say whose it is.\n\
     - Checks run at the same time too, when they do not hinder each other. What takes the whole \
     machine is reserved, short and announced.\n\
     - When an agent waits, look for what holds it and lift that first.\n";

/// The same for a worker, in one sentence. `above`: whom it tells, when there is one.
pub(super) fn in_small_parts(above: Option<&str>) -> String {
    let small = "Unless your task says otherwise, deliver in small parts, each as soon as it \
                 stands on its own";
    above.map_or_else(
        || format!("{small}."),
        |above| {
            format!(
                "{small}, and when a part of your task could go to another agent at the same \
                 time, tell {above} and go on."
            )
        },
    )
}
