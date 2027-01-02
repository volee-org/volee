//! What a worker of a mission is told of its place (ADR 0050).

use volee_proto::records::{LaunchRecord, Seat};

/// What a worker is told of its action (ADR 0061), once the daemon gave its
/// number.
pub(super) fn action_words(worker: &LaunchRecord, volee: &str) -> String {
    let which = worker.mission.as_ref().zip(worker.action);
    let which = which.map_or_else(String::new, |(name, id)| format!(" --action {name}/{id}"));
    format!(
        "\nONE ACTION AT A TIME\n\
         Your task is one action of a mission. When it is done, say so, then end your turn:\n\
         \x20 {volee} done \"<done, left, where: the next agent has only this>\"{which} --next \"<a step you \
         propose>\"\n\
         `--next`: what you saw and did not do, one goal in one line each, or none. The person sees it in volee and starts it there: never start it \
         yourself, and do not ask for it. volee gives you the next action when there is one, with \
         its number, so wait for none. Waiting for somebody is not done. Stuck after two tries:\n\
         \x20 {volee} done --stuck \"<what you tried, what you saw>\"{which}\n"
    )
}

/// The end of the brief of a worker, once the daemon gave it its place.
pub(super) fn seat_words(seat: &Seat, volee: &str) -> String {
    let branch = &seat.branch;
    let place = if seat.own {
        format!(
            "This repository has one branch for the whole mission, {branch}, shared with other \
             workers. You work in a folder of your own beside it: nothing counts until it is \
             delivered.\n\
             - To deliver: commit, then run\n\
             \x20 git rebase {branch}\n\
             run the tests, and type\n\
             \x20 {volee} deliver\n\
             It moves {branch} to your last commit. It refuses, and says what to do, when \
             somebody delivered before you or is changing the same file: you, who deliver \
             second, settle the conflict. Never move {branch} another way.\n\
             - When your turn ends, all your finished work is delivered.\n"
        )
    } else {
        format!(
            "This repository has one branch for the whole mission, {branch}. You are on it: each \
             commit you make is delivered at once to whoever works with you, so commit often, \
             and only what you tested. Never switch to another branch. Other workers may deliver \
             into it: your files then move, volee tells you which, and you read them again.\n"
        )
    };
    format!(
        "\nTHE BRANCH OF THE MISSION\n\
         {place}\
         - Keep to the files your task gives you. Before you change one that another worker is \
         changing, tell them by message (SendMessage) and agree on who does it. volee warns both \
         of you when it sees the same file changed on two sides.\n\
         - A conflict that lasts is decided by the coordinator of the mission, or by the person \
         when it has none.\n"
    )
}
