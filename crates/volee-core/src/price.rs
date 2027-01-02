//! The list price of a token on each model, in one table with its date: the one of
//! `journeys/MEASURE.md`. It weighs a use, and is never a bill: nobody publishes how a
//! subscription counts a token.

/// When the table was read, as a person says it.
pub const READ_ON: &str = "2 January 2027";

/// What a million tokens of one model cost, in thousandths of a dollar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price {
    /// The family of the model, in the name Claude Code gives it.
    pub family: &'static str,
    /// The model it is the price of.
    pub model: &'static str,
    /// Sent.
    pub input: u32,
    /// Written to the cache for 5 minutes.
    pub written_5m: u32,
    /// Written to the cache for an hour.
    pub written_1h: u32,
    /// Read again from the cache.
    pub read: u32,
    /// Answered.
    pub output: u32,
}

const fn price(
    (family, model): (&'static str, &'static str),
    [input, written_short, written_long, read, output]: [u32; 5],
) -> Price {
    Price {
        family,
        model,
        input,
        written_5m: written_short,
        written_1h: written_long,
        read,
        output,
    }
}

/// The prices, the dearest first. That of Haiku is for a prompt of up to 100k tokens:
/// over it, each is five times as much.
pub const PRICES: [Price; 4] = [
    price(("fable", "Fable 5.2"), [8_000, 10_000, 16_000, 200, 40_000]),
    price(("opus", "Opus 5.6"), [4_000, 5_000, 8_000, 200, 20_000]),
    price(("sonnet", "Sonnet 5.6"), [2_000, 2_500, 4_000, 100, 10_000]),
    price(("haiku", "Haiku 5.5"), [100, 125, 200, 10, 500]),
];

/// Thousandths of a dollar, in dollars: `$40`, `$0.20`.
fn dollars(thousandths: u32) -> String {
    let (whole, rest) = (thousandths / 1000, thousandths % 1000);
    match rest {
        0 => format!("${whole}"),
        rest if rest % 10 == 0 => format!("${whole}.{:02}", rest / 10),
        rest => format!("${whole}.{rest:03}"),
    }
}

/// The price of the model called `name`, by its family; `None` for one that is not in
/// the table.
#[must_use]
pub fn of(name: &str) -> Option<&'static Price> {
    let name = name.to_ascii_lowercase();
    PRICES.iter().find(|price| name.contains(price.family))
}

/// The price of the model whose whole id is `id`, as a reply says it: of that version
/// only, for an earlier or a later one may have another price.
#[must_use]
pub fn of_id(id: &str) -> Option<&'static Price> {
    let id = id.to_ascii_lowercase();
    PRICES.iter().find(|price| {
        let named = price.model.to_ascii_lowercase().replace([' ', '.'], "-");
        let mut after = id.split(named.as_str()).skip(1);
        after.any(|rest| !rest.starts_with(|next: char| next.is_ascii_digit()))
    })
}

/// The price of a token on the model called `name`, with its date, for who chooses it.
#[must_use]
pub fn said(name: &str) -> String {
    of(name).map_or_else(
        || format!("volee knows no list price for {name}"),
        |price| {
            format!(
                "list price of {}, read on {READ_ON}: {} for a million tokens it writes, {} for a \
                 million it is sent",
                price.model,
                dollars(price.output),
                dollars(price.input)
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of the measure is the same one, line by line.
    #[test]
    fn the_prices_are_those_of_the_measure_with_their_date() {
        let measure = include_str!("../../../journeys/MEASURE.md");
        assert!(measure.contains(READ_ON));
        for price in &PRICES {
            let row = measure
                .lines()
                .find(|line| line.starts_with(&format!("| {}", price.model)))
                .unwrap();
            let cells: Vec<u32> = row
                .split('|')
                .skip(2)
                .filter_map(|cell| cell.split_whitespace().next()?.parse::<f64>().ok())
                .map(|dollars| format!("{:.0}", dollars * 1000.0).parse().unwrap())
                .collect();
            let ours = [
                price.input,
                price.written_5m,
                price.written_1h,
                price.read,
                price.output,
            ];
            assert_eq!(cells, ours, "{row}");
        }
    }

    #[test]
    fn a_price_is_said_with_its_date_and_an_unknown_model_has_none() {
        assert_eq!(
            said("claude-fable-5-2[1m]"),
            "list price of Fable 5.2, read on 2 January 2027: $40 for a million tokens it writes, \
             $8 for a million it is sent"
        );
        assert!(said("Haiku").contains("$0.50") && said("haiku").contains("$0.10"));
        assert_eq!(said("other"), "volee knows no list price for other");
        assert_eq!(dollars(125), "$0.125");
    }

    #[test]
    fn a_reply_is_priced_for_its_version_only() {
        let of = |id| of_id(id).map(|price| price.model);
        assert_eq!(of("claude-opus-5-6"), Some("Opus 5.6"));
        assert_eq!(
            of("us.anthropic.claude-haiku-5-5-20260901"),
            Some("Haiku 5.5")
        );
        assert_eq!(of("claude-opus-5-5"), None);
        assert_eq!(of("claude-opus-5-60"), None);
        assert_eq!(of("opus"), None);
    }
}
