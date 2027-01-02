//! What agents used, added up from the requests their transcripts hold, in the way
//! `journeys/MEASURE.md` fixes: each request once, by model and by kind of token.
//!
//! Two voices that are never mixed. The tokens are read. The weight is an estimate, by
//! the list prices of [`crate::price`] on their date: never a bill, nor a share of a
//! subscription.

use std::collections::{BTreeMap, HashMap};

use crate::price;

/// The family whose price has two tiers, by the length of the prompt.
const TWO_TIERS: &str = "haiku";
/// A prompt longer than this is in the second tier.
const LONG_PROMPT: u64 = 100_000;
/// How many times the first tier the second one costs.
const SECOND_TIER: u64 = 5;

/// Tokens, by kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Sent, and not from the cache.
    pub input: u64,
    /// Read again from the cache.
    pub read: u64,
    /// Written to the cache for 5 minutes.
    pub written_5m: u64,
    /// Written to the cache for an hour.
    pub written_1h: u64,
    /// Written to the cache, for how long is not said: weighed as an hour.
    pub written_unknown: u64,
    /// Answered.
    pub output: u64,
}

impl Tokens {
    /// What the model was sent: the size of the conversation at that request.
    #[must_use]
    pub const fn context(&self) -> u64 {
        self.input
            .saturating_add(self.read)
            .saturating_add(self.written())
    }

    /// Written to the cache, whatever the kind.
    #[must_use]
    pub const fn written(&self) -> u64 {
        self.written_5m
            .saturating_add(self.written_1h)
            .saturating_add(self.written_unknown)
    }

    /// Every token.
    #[must_use]
    pub const fn all(&self) -> u64 {
        self.context().saturating_add(self.output)
    }

    /// Adds `more`, kind by kind.
    pub const fn add(&mut self, more: &Self) {
        self.input = self.input.saturating_add(more.input);
        self.read = self.read.saturating_add(more.read);
        self.written_5m = self.written_5m.saturating_add(more.written_5m);
        self.written_1h = self.written_1h.saturating_add(more.written_1h);
        self.written_unknown = self.written_unknown.saturating_add(more.written_unknown);
        self.output = self.output.saturating_add(more.output);
    }

    /// What one request of `model` weighs, in billionths of a dollar. `None` for a model
    /// whose price is not in the table.
    #[must_use]
    pub fn weight(&self, model: &str) -> Option<u64> {
        let price = price::of_id(model)?;
        let tier = if price.family == TWO_TIERS && self.context() > LONG_PROMPT {
            SECOND_TIER
        } else {
            1
        };
        // A price is in thousandths of a dollar for a million tokens.
        let weighed = [
            (self.input, price.input),
            (self.read, price.read),
            (self.written_5m, price.written_5m),
            (self.written_1h, price.written_1h),
            (self.written_unknown, price.written_1h),
            (self.output, price.output),
        ]
        .into_iter()
        .fold(0_u64, |sum, (tokens, price)| {
            sum.saturating_add(tokens.saturating_mul(u64::from(price)))
        });
        Some(weighed.saturating_mul(tier))
    }
}

/// What tells one request from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// Made from its `message.id` and its `requestId`: the same in every copy.
    Named(i64),
    /// It has no id: it is known by its place, a file and a line of it, and counts alone.
    Alone(i64, i64),
}

/// One request, as its last line says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// What tells it from another.
    pub key: Key,
    /// The id of the model that answered.
    pub model: String,
    /// What it used.
    pub tokens: Tokens,
}

/// The requests of an agent, or of a mission, each once.
#[derive(Clone, Debug, Default)]
pub struct Requests(HashMap<Key, Request>);

impl Requests {
    /// Puts a request in. The last one put with a key is the one that counts.
    pub fn put(&mut self, request: Request) {
        self.0.insert(request.key, request);
    }

    /// What they used together.
    #[must_use]
    pub fn sum(&self) -> Sum {
        let mut sum = Sum::default();
        for request in self.0.values() {
            sum.add(request);
        }
        sum
    }
}

/// What the requests of one model used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OfModel {
    /// How many there are.
    pub requests: u64,
    /// Their tokens.
    pub tokens: Tokens,
    /// What they weigh, in billionths of a dollar. `None`: its price is not known, which
    /// is not zero.
    pub weight: Option<u64>,
}

/// What requests used together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    /// By the id of the model.
    pub models: BTreeMap<String, OfModel>,
    /// How many of the requests had no id, and count alone.
    pub without_id: u64,
    /// The most one request was sent.
    pub largest_context: u64,
}

impl Sum {
    fn add(&mut self, request: &Request) {
        let first = OfModel {
            weight: Some(0),
            ..OfModel::default()
        };
        let model = self.models.entry(request.model.clone()).or_insert(first);
        model.requests += 1;
        model.tokens.add(&request.tokens);
        model.weight = model
            .weight
            .zip(request.tokens.weight(&request.model))
            .map(|(sum, more)| sum.saturating_add(more));
        self.without_id += u64::from(matches!(request.key, Key::Alone(..)));
        self.largest_context = self.largest_context.max(request.tokens.context());
    }

    /// How many requests there are.
    #[must_use]
    pub fn requests(&self) -> u64 {
        self.models.values().map(|model| model.requests).sum()
    }

    /// The tokens of every model.
    #[must_use]
    pub fn tokens(&self) -> Tokens {
        let mut all = Tokens::default();
        for model in self.models.values() {
            all.add(&model.tokens);
        }
        all
    }

    /// What the models whose price is known weigh together, in billionths of a dollar.
    /// `None` when there is no such model.
    #[must_use]
    pub fn weight(&self) -> Option<u64> {
        let known = self.models.values().filter_map(|model| model.weight);
        known.reduce(u64::saturating_add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPUS: &str = "claude-opus-5-6";
    const HAIKU: &str = "claude-haiku-5-5";

    fn request(key: Key, model: &str, output: u64) -> Request {
        Request {
            key,
            model: model.to_owned(),
            tokens: Tokens {
                input: 10,
                read: 1_000,
                output,
                ..Tokens::default()
            },
        }
    }

    fn sum(requests: impl IntoIterator<Item = Request>) -> Sum {
        let mut all = Requests::default();
        requests.into_iter().for_each(|one| all.put(one));
        all.sum()
    }

    #[test]
    fn a_repeated_line_counts_once_as_its_last_one_says() {
        let named = Key::Named(1);
        let sum = sum([request(named, OPUS, 1), request(named, OPUS, 7)]);
        assert_eq!(sum.requests(), 1);
        assert_eq!(sum.tokens().output, 7);
        assert_eq!(sum.largest_context, 1_010);
        assert_eq!(sum.without_id, 0);
    }

    #[test]
    fn a_copy_in_another_file_adds_only_what_is_new() {
        let first = [1, 2].map(|id| request(Key::Named(id), OPUS, 5));
        let copy = [1, 2, 3].map(|id| request(Key::Named(id), OPUS, 5));
        let sum = sum(first.into_iter().chain(copy));
        assert_eq!((sum.requests(), sum.tokens().output), (3, 15));
    }

    #[test]
    fn a_line_with_no_id_counts_alone_and_is_said() {
        let alone = [(1, 0), (1, 90), (2, 0), (1, 90)];
        let sum = sum(alone.map(|(file, line)| request(Key::Alone(file, line), OPUS, 5)));
        assert_eq!((sum.requests(), sum.without_id), (3, 3));
    }

    #[test]
    fn each_kind_is_weighed_by_its_price_and_an_unknown_one_as_an_hour() {
        let tokens = Tokens {
            input: 1,
            read: 10,
            written_5m: 100,
            written_1h: 1_000,
            written_unknown: 10_000,
            output: 100_000,
        };
        let expected = 4_000 + 10 * 200 + 100 * 5_000 + 11_000 * 8_000 + 100_000 * 20_000;
        assert_eq!(tokens.weight(OPUS), Some(expected));
        assert_eq!(tokens.all(), 111_111);
    }

    #[test]
    fn haiku_has_two_tiers_judged_request_by_request() {
        let of = |input| Tokens {
            input,
            ..Tokens::default()
        };
        assert_eq!(of(100_000).weight(HAIKU), Some(100_000 * 100));
        assert_eq!(of(100_001).weight(HAIKU), Some(100_001 * 500));
        let two = [1, 2].map(|id| Request {
            key: Key::Named(id),
            model: HAIKU.to_owned(),
            tokens: of(60_000),
        });
        assert_eq!(sum(two).weight(), Some(120_000 * 100));
    }

    #[test]
    fn a_model_with_no_price_counts_in_tokens_only() {
        let known = request(Key::Named(1), OPUS, 5);
        let weight = known.tokens.weight(OPUS);
        let other = request(Key::Named(2), "claude-next-9", 5);
        let both = sum([known, other.clone()]);
        assert_eq!(both.tokens().output, 10);
        assert_eq!(both.models["claude-next-9"].weight, None);
        assert_eq!(both.weight(), weight);
        assert_eq!(sum([other]).weight(), None);
        assert_eq!(sum([]).weight(), None);
    }
}
