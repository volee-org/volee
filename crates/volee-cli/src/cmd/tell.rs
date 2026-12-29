//! `volee tell`: writes to an agent, or to the coordinator of a mission,
//! without opening its conversation, and says how far the message got
//! (ADR 0051). From a shell the message is the person's; from an agent it is
//! that agent's, and goes only to those under it. The daemon checks who calls.

use std::io::Read as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail};
use volee_proto::client::Client;
use volee_proto::letters::{
    Letter, LetterRef, LetterState, LettersList, LettersSend, LettersTakeBack, ListLetters,
    SendLetter,
};

use crate::connect::connect_or_start;
use crate::text::printable;

fn by() -> Option<String> {
    std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty())
}

/// One line: where the message is, and what to do when it is not arrived.
fn line(letter: &Letter) -> String {
    let from = letter.from.as_ref();
    let from = from.map_or_else(String::new, |from| format!(" from {}", printable(from)));
    format!(
        "message {} to {}{from}: {}",
        letter.id,
        printable(&letter.to),
        printable(&letter.words())
    )
}

async fn read(client: &Client, id: i64) -> Result<Letter> {
    client
        .call::<LettersList>(ListLetters {
            id: Some(id),
            ..ListLetters::default()
        })
        .await?
        .into_iter()
        .next()
        .with_context(|| format!("there is no message {id}"))
}

/// Sends, then follows the message for `wait` seconds.
pub(crate) async fn send(to: String, words: Vec<String>, wait: u64) -> Result<()> {
    let mut text = words.join(" ");
    let piped = text == "-";
    if piped {
        text.clear();
        std::io::stdin()
            .read_to_string(&mut text)
            .context("cannot read the message on the standard input")?;
    }
    let written = text.clone();
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let client = connect_or_start().await?;
    let sent = client
        .call::<LettersSend>(SendLetter {
            to,
            text,
            key: format!(
                "tell-{}-{}",
                std::process::id(),
                since.unwrap_or_default().as_millis()
            ),
            by: by(),
        })
        .await?;
    let Some(mut letter) = sent.letter else {
        if piped {
            // Nothing else has it: a shell keeps what was typed, not this.
            eprintln!("Your message, not sent:\n{}\n", printable(&written));
        }
        bail!("{}", printable(&sent.refused.unwrap_or_default()));
    };
    let until = tokio::time::Instant::now() + Duration::from_secs(wait);
    while !letter.settled() && tokio::time::Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(250)).await;
        letter = read(&client, letter.id).await?;
    }
    println!("{}", line(&letter));
    match letter.state {
        LetterState::Arrived => Ok(()),
        LetterState::NotArrived => bail!("the message did not arrive"),
        LetterState::Waiting | LetterState::Sent => {
            println!(
                "volee goes on following it: `{} tell --list` says where it is.",
                super::name()
            );
            Ok(())
        }
    }
}

/// The last messages, the newest first.
pub(crate) async fn list(json: bool) -> Result<()> {
    let letters = connect_or_start()
        .await?
        .call::<LettersList>(ListLetters::default())
        .await?;
    if json {
        println!("{}", serde_json::to_string_pretty(&letters)?);
        return Ok(());
    }
    if letters.is_empty() {
        println!("No message was written.");
    }
    for letter in letters {
        println!("{}", line(&letter));
    }
    Ok(())
}

/// Takes back a message volee still holds.
pub(crate) async fn take_back(id: i64) -> Result<()> {
    let acted = connect_or_start()
        .await?
        .call::<LettersTakeBack>(LetterRef { id, by: by() })
        .await?;
    if !acted.ok {
        bail!("{}", printable(&acted.message));
    }
    println!("{}", printable(&acted.message));
    Ok(())
}

/// `volee report now`: sends what volee holds for an agent.
pub(crate) async fn reports_now(agent: String) -> Result<()> {
    let sent = connect_or_start()
        .await?
        .call::<volee_proto::report::ReportsSendNow>(volee_proto::report::SendNowParams { agent })
        .await?;
    println!("{}", printable(&sent.message));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_who_wrote_and_where_it_is() {
        let letter = Letter {
            id: 4,
            to: "api".to_owned(),
            from: Some("boss".to_owned()),
            state: LetterState::NotArrived,
            why: Some("its session\u{1b} ended".to_owned()),
            ..Letter::default()
        };
        let said = line(&letter);
        assert!(said.starts_with("message 4 to api from boss: NOT arrived: its session"));
        assert!(!said.contains('\u{1b}'));
    }
}
