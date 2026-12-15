//! Tolerant deserialization of harness output.
//!
//! Harnesses add fields and occasionally change their types. An optional
//! field with an unexpected type becomes `None` instead of rejecting the
//! whole object: losing one detail is better than losing a session.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Deserializes an optional field, turning a value of an unexpected type into
/// `None`. Use with `#[serde(default, deserialize_with = "lenient::optional")]`.
pub(crate) fn optional<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Sample {
        #[serde(default, deserialize_with = "optional")]
        name: Option<String>,
        #[serde(default, deserialize_with = "optional")]
        count: Option<u32>,
    }

    #[test]
    fn wrong_types_become_none() {
        let sample: Sample = serde_json::from_str(r#"{"name": 42, "count": "seven"}"#).unwrap();
        assert_eq!(sample.name, None);
        assert_eq!(sample.count, None);
    }

    #[test]
    fn right_types_and_missing_fields() {
        let sample: Sample = serde_json::from_str(r#"{"name": "x", "count": 7}"#).unwrap();
        assert_eq!(sample.name.as_deref(), Some("x"));
        assert_eq!(sample.count, Some(7));
    }
}
