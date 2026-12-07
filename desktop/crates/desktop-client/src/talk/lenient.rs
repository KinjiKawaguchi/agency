//! How an answer is read when a later release of the node adds to it: a word this app does not know is left out and
//! never fails the answer, and a flag only `true` says.
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

/// A field read as `T` when it fits, and as nothing when it does not: a state or a count of a later release.
pub(super) fn or_nothing<'de, D, T>(from: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Option::<Value>::deserialize(from)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

/// A flag the node leaves out when false: any value but `true` is no say.
pub(super) fn only_true<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(Option::<Value>::deserialize(from)? == Some(Value::Bool(true)))
}
