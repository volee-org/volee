//! `volee usage`: what each mission and each agent used (ADR 0094, point 5). The tokens
//! are read, the weight is an estimate: each has its own table.

use std::fmt::Write as _;

use anyhow::Result;
use volee_proto::limit::{Limit, LimitLetGo, Window};
use volee_proto::share::LetGo;
use volee_proto::usage::{
    AgentUse, Estimate, Gone, MissionUse, Reading, Usage, UsageParams, UsageRead, Used,
};
use volee_proto::weight::tokens;

use crate::connect::connect_or_start;
use crate::text::{one_line, printable};

/// How wide a line may be.
const WIDTH: usize = 99;
/// How wide the first column is.
const NAME: usize = 24;

/// Prints what was used, or JSON with `--json`.
pub(crate) async fn run(mission: Option<String>, json: bool) -> Result<()> {
    let usage = connect_or_start()
        .await?
        .call::<UsageRead>(UsageParams { mission })
        .await?;
    if json {
        println!("{}", serde_json::to_string_pretty(&usage)?);
    } else {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_millis()).ok());
        let limit = usage.limit.as_deref().zip(now);
        let limit = limit.map_or_else(String::new, |(limit, now)| limit_says(limit, now));
        print!("{}", printable(&format!("{limit}{}", told(&usage))));
    }
    Ok(())
}

/// Lets what waits for the limit go on; the daemon refuses an agent.
pub(crate) async fn let_go(mission: Option<String>) -> Result<()> {
    let done = connect_or_start()
        .await?
        .call::<LimitLetGo>(LetGo { mission })
        .await?;
    if !done.ok {
        anyhow::bail!("{}", done.message);
    }
    println!("{}", printable(&done.message));
    Ok(())
}

/// How near the limit of the subscription is, on the first line, then what waits for it.
fn limit_says(limit: &Limit, now: i64) -> String {
    let mut text = if let Some(read) = &limit.read {
        let window = |window: Option<Window>, name: &str| {
            let window = window?;
            let again = lasts(window.resets_at - now);
            Some(format!("{} % of {name} (again in {again})", window.used))
        };
        let both = [
            window(read.five_hour, "the 5 hours"),
            window(read.seven_day, "the week"),
        ];
        let both: Vec<String> = both.into_iter().flatten().collect();
        let old = if read.old { ", old" } else { "" };
        let ago = match now - read.at {
            ..60_000 => "just now".to_owned(),
            ago => format!("{} ago", lasts(ago)),
        };
        format!("Limit: {}; read {ago}{old}\n", both.join(", "))
    } else {
        let why = limit.unknown.as_deref().unwrap_or("nobody said it");
        format!("Limit unknown: {why}\n")
    };
    match &limit.near {
        Some(near) if near.let_go => {
            let _ = writeln!(text, "{}, and you let what waited go", near.seen);
        }
        // No share says it: what an agent was told is all there is.
        Some(near) if limit.read.is_none() => {
            let _ = writeln!(text, "{}", near.seen);
        }
        _ => {}
    }
    for held in &limit.held {
        let of = match (&held.mission, held.action) {
            (Some(mission), Some(id)) => format!("{mission}, action #{id}: "),
            (Some(mission), None) if *mission != held.what => format!("{mission}, launch of "),
            _ => "launch of ".to_owned(),
        };
        let until = if held.until > now {
            format!("until the reset, in {}", lasts(held.until - now))
        } else {
            "for its turn".to_owned()
        };
        let line = format!("  waits {until}: {of}{}", one_line(&held.what));
        let _ = writeln!(text, "{}", clipped(&line, WIDTH));
    }
    if !limit.held.is_empty() {
        text.push_str("  `volee usage --let-go` lets it go now\n");
    }
    text.push('\n');
    text
}

/// `3 days`, `1 h 10`, `4 min`.
fn lasts(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    match (minutes / 60, minutes % 60) {
        (hours, _) if hours >= 48 => format!("{} days", hours / 24),
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes:02}"),
    }
}

fn told(usage: &Usage) -> String {
    let mut parts: Vec<String> = usage.missions.iter().map(of_mission).collect();
    if !usage.others.is_empty() {
        let mut text = "Agents in no mission\n".to_owned();
        agents(&mut text, &usage.others, None);
        parts.push(text);
    }
    if parts.is_empty() {
        return "No mission is open, and no agent was launched.\n".to_owned();
    }
    parts.join("\n")
}

fn of_mission(mission: &MissionUse) -> String {
    let name = mission.shown.as_deref().unwrap_or(&mission.name);
    let closed = if mission.closed { " (closed)" } else { "" };
    let all = mission.agents.len();
    let mut text = clipped(&format!("{}{closed}", one_line(name)), WIDTH);
    let plural = if all == 1 { "" } else { "s" };
    let _ = writeln!(text, "\n{} of {all} agent{plural} read", mission.read);
    agents(&mut text, &mission.agents, Some(&mission.used));
    text
}

/// The tokens, then the weight, of `all` when they have a sum and of each agent.
fn agents(text: &mut String, all: &[AgentUse], sum: Option<&Used>) {
    let names = all.iter().map(|agent| (label(agent), agent.used.as_ref()));
    let rows: Vec<(String, Option<&Used>)> = sum
        .map(|sum| ("all".to_owned(), Some(sum)))
        .into_iter()
        .chain(names)
        .collect();
    let _ = writeln!(
        text,
        "\n{:<NAME$}{:>9}{:>8}{:>12}{:>11}{:>8}{:>8}{:>8}{:>10}",
        "tokens, read",
        "requests",
        "input",
        "read again",
        "written 5m",
        "1h",
        "?",
        "output",
        "largest"
    );
    for (name, used) in &rows {
        let Some(used) = used else {
            let _ = writeln!(text, "{name:<NAME$}  unknown");
            continue;
        };
        let of = &used.tokens;
        let _ = writeln!(
            text,
            "{name:<NAME$}{:>9}{:>8}{:>12}{:>11}{:>8}{:>8}{:>8}{:>10}",
            used.requests,
            tokens(of.input),
            tokens(of.read),
            tokens(of.written_5m),
            tokens(of.written_1h),
            tokens(of.written_unknown),
            tokens(of.output),
            tokens(used.largest_context)
        );
        if !used.models.is_empty() {
            let models = format!("  {}", models(used));
            let _ = writeln!(text, "{}", clipped(&models, WIDTH));
        }
    }
    let dated = rows
        .iter()
        .find_map(|(_, used)| used.as_ref()?.estimate.as_ref());
    if let Some(Estimate { prices_read_on, .. }) = dated {
        let _ = writeln!(
            text,
            "\nweight, an estimate by the list prices read on {}",
            one_line(prices_read_on)
        );
        for (name, used) in &rows {
            let Some(used) = used else {
                let _ = writeln!(text, "{name:<NAME$}  unknown");
                continue;
            };
            let _ = writeln!(text, "{name:<NAME$}{}", weight(used));
        }
    }
    notes(text, all, sum);
}

/// What the numbers leave out.
fn notes(text: &mut String, all: &[AgentUse], sum: Option<&Used>) {
    let mut lines = Vec::new();
    if all.iter().any(|agent| agent.reading == Reading::Nothing) {
        lines.push("unknown: volee has no transcript of it to read. No sum counts it.".to_owned());
    }
    if all.iter().any(|agent| agent.reading == Reading::Part) {
        lines.push(
            "in part: the rest is read soon, or an earlier conversation is not there.".to_owned(),
        );
    }
    if let Some(sum) = sum.filter(|sum| sum.without_id > 0) {
        lines.push(format!(
            "{} of the requests had no id: each counts alone.",
            sum.without_id
        ));
    }
    if !lines.is_empty() {
        let _ = writeln!(text, "\n{}", lines.join("\n"));
    }
}

/// `api, released, in part`, in the first column.
fn label(agent: &AgentUse) -> String {
    let gone = match agent.gone {
        None => "",
        Some(Gone::Released) => ", released",
        Some(Gone::Moved) => ", moved",
    };
    let part = match agent.reading {
        Reading::Part => ", in part",
        Reading::Whole | Reading::Nothing => "",
    };
    let after = format!("{gone}{part}");
    let name = clipped(&one_line(&agent.name), NAME - 2 - after.len());
    format!("{name}{after}")
}

/// `Opus 5.6 92%, Haiku 5.5 8%`: the part of the tokens each model has.
fn models(used: &Used) -> String {
    let all = used.tokens.all().max(1);
    let parts = used.models.iter().map(|model| {
        let of = model.tokens.all();
        let percent = of.saturating_mul(100).saturating_add(all / 2) / all;
        let percent = match percent {
            0 if of > 0 => "under 1%".to_owned(),
            percent => format!("{percent}%"),
        };
        format!("{} {percent}", one_line(&model.name))
    });
    parts.collect::<Vec<_>>().join(", ")
}

/// `  $1.24`, with what it leaves out.
fn weight(used: &Used) -> String {
    let Some(estimate) = &used.estimate else {
        return if used.requests == 0 {
            format!("{:>10}", "none")
        } else {
            "  unknown: volee knows no list price for its model".to_owned()
        };
    };
    let cents = estimate.micro_dollars.saturating_add(5_000) / 10_000;
    let said = match cents {
        0 if estimate.micro_dollars > 0 => "under $0.01".to_owned(),
        cents => format!("${}.{:02}", cents / 100, cents % 100),
    };
    let left_out = match estimate.tokens_left_out {
        0 => String::new(),
        count => format!("  without {} tokens: no list price known", tokens(count)),
    };
    format!("{said:>12}{left_out}")
}

/// `text` in `width` characters at most.
fn clipped(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let kept: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use volee_proto::usage::{ModelUse, TokensUsed};

    use super::*;

    fn used(requests: u64, scale: u64) -> Used {
        let tokens = TokensUsed {
            input: 2 * scale,
            read: 900 * scale,
            written_5m: 0,
            written_1h: 80 * scale,
            written_unknown: 0,
            output: 18 * scale,
        };
        let model = |name: &str, tokens| ModelUse {
            id: name.to_owned(),
            name: name.to_owned(),
            requests,
            tokens,
            estimate: None,
        };
        Used {
            requests,
            tokens,
            largest_context: 365_000,
            estimate: Some(Estimate {
                micro_dollars: 1_234_567 * scale,
                prices_read_on: "2 January 2027".to_owned(),
                tokens_left_out: 0,
            }),
            models: vec![
                model("Opus 5.6", tokens),
                model(
                    "Haiku 5.5",
                    TokensUsed {
                        output: 1,
                        ..TokensUsed::default()
                    },
                ),
            ],
            ..Used::default()
        }
    }

    fn agent(name: &str, reading: Reading, used: Option<Used>) -> AgentUse {
        AgentUse {
            name: name.to_owned(),
            reading,
            used,
            ..AgentUse::default()
        }
    }

    #[test]
    fn tokens_and_the_estimate_are_told_apart_and_the_unknown_is_no_zero() {
        let mut released = agent("api", Reading::Whole, Some(used(40, 1_000)));
        released.gone = Some(Gone::Released);
        let usage = Usage {
            limit: None,
            missions: vec![MissionUse {
                name: "cart".to_owned(),
                read: 1,
                used: used(40, 1_000),
                agents: vec![released, agent("web", Reading::Nothing, None)],
                ..MissionUse::default()
            }],
            others: Vec::new(),
        };
        let text = told(&usage);
        assert!(text.starts_with("cart\n1 of 2 agents read\n"), "{text}");
        assert!(text.contains("Opus 5.6 100%, Haiku 5.5 under 1%"), "{text}");
        assert!(text.contains("weight, an estimate by the list prices read on 2 January 2027"));
        assert!(text.contains("$1234.57"), "{text}");
        assert!(text.contains("api, released"), "{text}");
        assert_eq!(text.matches("  unknown\n").count(), 2, "{text}");
        for word in ["bill", "quota"] {
            assert!(!text.contains(word), "{text}");
        }
    }

    #[test]
    fn no_line_is_wider_than_a_hundred_columns() {
        let long = "a very long name of an agent that says all it does".repeat(3);
        let mut whole = used(u64::from(u32::MAX), 1_000_000_000);
        whole.models = vec![whole.models[0].clone(); 12];
        whole.without_id = 7;
        if let Some(estimate) = &mut whole.estimate {
            estimate.tokens_left_out = 9_000_000_000;
        }
        let mut one = agent(&long, Reading::Part, Some(whole.clone()));
        one.gone = Some(Gone::Released);
        let usage = Usage {
            limit: None,
            missions: vec![MissionUse {
                name: long,
                used: whole,
                agents: vec![one],
                ..MissionUse::default()
            }],
            others: vec![agent("lead", Reading::Nothing, None)],
        };
        let text = told(&usage);
        for line in text.lines() {
            assert!(line.chars().count() < 100, "{line}");
        }
        assert!(text.contains("Agents in no mission"));
        assert!(told(&Usage::default()).starts_with("No mission is open"));
    }

    #[test]
    fn the_first_line_says_the_share_with_its_time_or_that_it_is_unknown() {
        use volee_proto::limit::{HeldStart, Near, Read};
        const MIN: i64 = 60_000;
        let now = 1_000_000 * MIN;
        let window = |used, minutes| {
            let resets_at = now + minutes * MIN;
            Some(Window { used, resets_at })
        };
        let mut limit = Limit {
            read: Some(Read {
                at: now - 2 * MIN,
                old: false,
                five_hour: window(82, 70),
                seven_day: window(40, 3 * 24 * 60),
            }),
            ..Limit::default()
        };
        assert_eq!(
            limit_says(&limit, now),
            "Limit: 82 % of the 5 hours (again in 1 h 10), 40 % of the week (again in 3 days); \
             read 2 min ago\n\n"
        );
        limit.read = limit.read.map(|read| Read {
            at: now - 45 * MIN,
            old: true,
            seven_day: None,
            ..read
        });
        limit.near = Some(Near {
            seen: "82 % of the 5 hours is used".to_owned(),
            let_go: false,
            until: now + 70 * MIN,
        });
        let held = |action, until| HeldStart {
            mission: Some("cart".to_owned()),
            action,
            what: "a long goal ".repeat(20),
            until,
            ..HeldStart::default()
        };
        limit.held = vec![held(Some(3), now + 70 * MIN), held(None, now - 1)];
        let text = limit_says(&limit, now);
        assert!(
            text.starts_with(
                "Limit: 82 % of the 5 hours (again in 1 h 10); read 45 min ago, old\n"
            )
        );
        assert!(text.contains("  waits until the reset, in 1 h 10: cart, action #3: a long"));
        assert!(text.contains("  waits for its turn: cart, launch of a long"));
        assert!(text.contains("volee usage --let-go"));
        assert!(
            text.lines().all(|line| line.chars().count() <= WIDTH),
            "{text}"
        );
        let unknown = Limit {
            unknown: Some("why".to_owned()),
            ..Limit::default()
        };
        assert_eq!(limit_says(&unknown, now), "Limit unknown: why\n\n");
    }
}
