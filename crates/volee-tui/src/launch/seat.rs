//! What a worker of a mission is told of its place (ADR 0050).

use volee_proto::records::Seat;

/// The end of the brief of a worker, once the daemon gave it its place.
pub(super) fn seat_words(seat: &Seat, volee: &str) -> String {
    let branch = &seat.branch;
    let place = if seat.own {
        format!(
            "This repository has one branch for the whole mission, {branch}, and you share it with \
             other workers. You work in a folder of your own beside it, on a branch that is only \
             a means: nothing counts until it is delivered.\n\
             - Deliver often, in small tested pieces: commit, then run\n\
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
         - Settle a conflict with the other worker; if it lasts, your coordinator decides. Never \
         ask the person about it.\n"
    )
}
