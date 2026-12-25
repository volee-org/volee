//! Whether a JSON text names a key twice: who reads it then differs from one
//! program to the next.

use std::collections::BTreeSet;
use std::fmt;

use serde::Deserialize;
use serde::de::{Deserializer, Error, IgnoredAny, MapAccess, SeqAccess, Visitor};

struct Once;

struct Look;

/// Whether an object of `text`, which is JSON, has the same key twice. What is
/// not JSON has none.
pub(crate) fn written_twice(text: &[u8]) -> bool {
    serde_json::from_slice::<Once>(text).is_err()
        && serde_json::from_slice::<IgnoredAny>(text).is_ok()
}

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(Look)
    }
}

impl<'de> Visitor<'de> for Look {
    type Value = Once;

    fn expecting(&self, to: &mut fmt::Formatter) -> fmt::Result {
        to.write_str("JSON")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_str<E>(self, _: &str) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_unit<E>(self) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<Once, A::Error> {
        while all.next_element::<Once>()?.is_some() {}
        Ok(Once)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut all: A) -> Result<Once, A::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = all.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(A::Error::custom("twice"));
            }
            all.next_value::<Once>()?;
        }
        Ok(Once)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_key_twice_in_one_object() {
        for (text, twice) in [
            (r#"{"a":1,"b":{"a":[{"a":null}]}}"#, false),
            (r#"{"a":1,"a":1}"#, true),
            (r#"{"a":[{"b":1.5,"\u0062":true}]}"#, true),
            ("not json", false),
        ] {
            assert_eq!(written_twice(text.as_bytes()), twice, "{text}");
        }
    }
}
