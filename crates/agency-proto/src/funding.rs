//! A node's funding as an allowed reader on another node reads it (docs/protocol.md, "Funding"): each source's id,
//! label, kind, usage windows and when they were read, and a value that tells one reader that two sources report the
//! same account. Nothing of how the node reaches the source (its files, logins or programs) is in it.
//!
//! The account is never sent or written down. The node keeps `subscription_hash` of it, and an answer carries that
//! hash keyed with the reader's account key (`account_for`): one reader sees one value on every node, and two
//! readers' values never match, so the value names a subscription to no one but the reader it was made for.
use crate::client::{FundingKind, UsageWindow};
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::timestamp::Timestamp;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

/// The text that opens what `subscription_hash` hashes, so that the value is never the hash of anything else.
pub const FUNDING_ACCOUNT_TAG: &str = "agency/v1/funding-account";

/// The answer to `GET /fed/v1/orgs/{org}/funding`: the node's funding sources, in the order of its configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NodeFunding {
    pub sources: Vec<FundingReading>,
}

/// One source as another node reads it: what `Me.funding` gives the node's own owner, and `account`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct FundingReading {
    pub id: Id,
    pub label: String,
    pub kind: FundingKind,
    /// Usage windows that could be read. Empty when the usage is unknown.
    pub windows: Vec<UsageWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
    /// `account_for` the reader of the account the source is signed in to, when the node's collector read it. Two
    /// sources with the same value report the same account; it is the node's word, which no one can check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}

/// What the node keeps of the account `id` of `tool` (`claude` or `codex`): SHA-256 over the tag, the tool and the id, each ended
/// by a line feed, written as 64 lowercase hex digits. The id is a random UUID, so the value cannot be turned back
/// into it by guessing. It is never sent as it is: an answer carries `account_for` the reader.
pub fn subscription_hash(tool: &str, id: &str) -> String {
    let text = format!("{FUNDING_ACCOUNT_TAG}\n{tool}\n{id}\n");
    hex(&Sha256::digest(text.as_bytes()))
}

/// What a reader whose account key is `reader` is told of the account behind `subscription` (a `subscription_hash`):
/// HMAC-SHA-256 keyed with the reader's 32-byte public key over the hash's 32 bytes, cut to 16 bytes, as 32 lowercase
/// hex digits. `None` when `subscription` is not a hash as `subscription_hash` writes one.
pub fn account_for(reader: &PublicKey, subscription: &str) -> Option<String> {
    let hash = unhex(subscription).filter(|bytes| bytes.len() == 32)?;
    let mut mac = Hmac::<Sha256>::new_from_slice(reader.bytes()).ok()?;
    mac.update(&hash);
    Some(hex(&mac.finalize().into_bytes()[..16]))
}

/// Whether `text` is written as `subscription_hash` writes a value: 64 lowercase hex digits.
pub fn is_subscription_hash(text: &str) -> bool {
    text.len() == 64 && is_lower_hex(text)
}

/// Whether `text` is written as `account_for` writes a value: 32 lowercase hex digits.
pub fn is_account_value(text: &str) -> bool {
    text.len() == 32 && is_lower_hex(text)
}

fn is_lower_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !is_lower_hex(text) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AccountKey;

    const ID: &str = "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e5";

    #[test]
    fn the_kept_hash_is_of_the_tool_and_the_id_and_holds_neither() {
        let kept = subscription_hash("claude", ID);
        assert!(is_subscription_hash(&kept), "{kept}");
        assert_eq!(kept, subscription_hash("claude", ID), "the same each time");
        assert_ne!(kept, subscription_hash("codex", ID), "the tool is in it");
        assert_ne!(
            kept,
            subscription_hash("claude", "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e6")
        );
        assert!(!kept.contains("6f1c2d3e"));
    }

    #[test]
    fn one_reader_gets_one_value_for_an_account_and_two_readers_never_the_same() {
        let kept = subscription_hash("claude", ID);
        let alice = AccountKey::from_seed([1; 32]).public();
        let bob = AccountKey::from_seed([2; 32]).public();
        let for_alice = account_for(&alice, &kept).unwrap();
        assert!(is_account_value(&for_alice), "{for_alice}");
        assert_eq!(account_for(&alice, &kept), Some(for_alice.clone()));
        assert_ne!(account_for(&bob, &kept), Some(for_alice.clone()));
        assert!(
            !kept.starts_with(&for_alice),
            "keyed, not the hash cut short"
        );
        let other = subscription_hash("claude", "another-account");
        assert_ne!(account_for(&alice, &other), Some(for_alice));
    }

    #[test]
    fn only_a_kept_hash_is_keyed_for_a_reader() {
        let alice = AccountKey::from_seed([1; 32]).public();
        let kept = subscription_hash("claude", ID);
        for bad in [
            "",
            &kept[..62],
            &format!("{kept}00"),
            &kept.to_uppercase(),
            &format!("{}g", &kept[..63]),
        ] {
            assert_eq!(account_for(&alice, bad), None, "{bad}");
        }
    }

    #[test]
    fn values_are_written_in_lowercase_hex_of_their_length() {
        assert!(is_account_value("0123456789abcdef0123456789abcdef"));
        assert!(is_subscription_hash(&"0".repeat(64)));
        for bad in [
            "0123456789abcdef0123456789abcde",
            "0123456789ABCDEF0123456789abcdef",
            "alice@example.com",
        ] {
            assert!(!is_account_value(bad), "{bad}");
        }
        assert!(!is_subscription_hash(&"0".repeat(32)));
    }

    #[test]
    fn a_reading_without_a_time_or_an_account_leaves_both_out() {
        let reading = FundingReading {
            id: Id::parse("max").unwrap(),
            label: "Max".into(),
            kind: FundingKind::Subscription,
            windows: vec![],
            read_at: None,
            account: None,
        };
        assert_eq!(
            serde_json::to_string(&NodeFunding {
                sources: vec![reading]
            })
            .unwrap(),
            r#"{"sources":[{"id":"max","label":"Max","kind":"subscription","windows":[]}]}"#
        );
    }
}
