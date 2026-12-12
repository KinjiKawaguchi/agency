//! What a node's refusal says: the `code` it names the cause by, and its own words, which are made printable and cut.
use crate::printable_text;

/// The longest reason of a node that is kept, in characters.
const MOST_REASON_CHARACTERS: usize = 300;

/// The `code` of a node's refusal: what it names the cause of a 401 by, whatever words it gives with it.
pub(crate) fn code(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    Some(value.get("code")?.as_str()?.to_owned())
}

/// The node's own words for a refusal, made printable and cut: its `error`, when the body has one.
pub(crate) fn reason(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let text = printable_text(value.get("error")?.as_str()?);
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(MOST_REASON_CHARACTERS).collect())
}
