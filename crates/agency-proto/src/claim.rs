//! Where a claim link stands for the person who opened it (docs/protocol.md, "Claim link"): what the node answers
//! to the browser that redeemed the link, so that it can show the pairing code and wait for the owner.
use crate::ids::Id;
use crate::keys::{AccountKey, PublicKey};
use crate::signed::Kind;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a browser sends to redeem a claim link: the code of the link, the device key it just made (as text, Ed25519
/// or P-256), what it calls itself, and the key's signature over the code. An unknown field is refused.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ClaimInput {
    pub code: String,
    pub public_key: String,
    pub label: String,
    /// The signature of the device key over the link's code (`redeem_text`): the sender holds the key.
    pub signature: String,
}

crate::debug_redacting!(ClaimInput { public_key, label } redacts [code, signature]);

impl ClaimInput {
    /// The redeem of the link `code` names, by a browser that holds `key`.
    pub fn signed(code: &str, key: &AccountKey, label: &str) -> Self {
        Self {
            code: code.to_owned(),
            public_key: key.public().encoded(),
            label: label.to_owned(),
            signature: key.sign(&redeem_text(code)),
        }
    }
}

/// The text a device key signs to redeem the link whose code is `code`: the kind line `agency/v1/claim-redeem`, then
/// the code as it is sent.
pub fn redeem_text(code: &str) -> Vec<u8> {
    Kind::ClaimRedeem.message(code)
}

/// Whether `signature` shows that the sender of a redeem of the link `code` names holds `key`.
pub fn proves_key(key: &PublicKey, code: &str, signature: &str) -> bool {
    key.verify(&redeem_text(code), signature)
}

/// Whether the owner has confirmed the claim yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ClaimProgress {
    /// The browser's key is kept, and the owner has not compared the pairing code and confirmed.
    Waiting,
    /// The owner confirmed: the person is a member the node hosts.
    In,
}

/// The answer to a redeem of a claim link, and to a later ask for where it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaimStatus {
    pub state: ClaimProgress,
    /// The seat's label, as the org writes it.
    pub seat: String,
    /// The org's label.
    pub org: String,
    /// The pairing code of the key the browser sent (the first 12 hex characters of its fingerprint, in groups of
    /// four), for the owner to compare with the one this browser shows.
    pub pairing_code: String,
}

/// Every 403 of `GET` and `POST /api/claim`: why, and the node's sign-out place, the one `GET /api/about` gives,
/// absent when the node has none. The person refused (another address than the link's, or one no link was made for)
/// may not read `GET /api/about`, so the claim page learns from the refusal where to sign out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ClaimRefused {
    pub error: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_out: Option<String>,
}

/// The id a client names a waiting claim by: the org's id, a dot, and the seat's id (neither holds a dot).
pub fn claim_id(org: &Id, seat: &Id) -> String {
    format!("{org}.{seat}")
}

/// The org and the seat a claim id names, or `None` for a text that is not one.
pub fn parse_claim_id(raw: &str) -> Option<(Id, Id)> {
    let (org, seat) = raw.split_once('.')?;
    Some((Id::parse(org).ok()?, Id::parse(seat).ok()?))
}

/// A claim that waits for the owner (`GET /api/claims`): what the owner compares with what the person's screen
/// shows. It holds no address of the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WaitingClaim {
    /// What the routes under `/api/claims/<id>/` name it by (`claim_id`).
    pub id: String,
    pub org: Id,
    pub seat: Id,
    /// The seat's label as the org's definition has it (its id when the seat has gone).
    pub seat_label: String,
    /// What the browser calls itself.
    pub device_label: String,
    /// The pairing code of the key the browser sent, for the owner to compare with the person's screen.
    pub pairing_code: String,
    pub redeemed_at: Timestamp,
    /// The node's own presence prompt for this claim's held confirmation. Absent while the claim is not held, and
    /// when a confirm from this asker would raise no prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub screen_prompt: Option<ScreenPrompt>,
}

/// Where the node's presence prompt for a held confirmation stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScreenPrompt {
    /// It is on the node's screen now.
    Up,
    /// A confirm would put it on the screen.
    Ready,
}

/// The claims that wait for the owner, the oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaimList {
    pub claims: Vec<WaitingClaim>,
}

/// What the owner sends to confirm a claim: the pairing code read off the person's screen. An unknown field is
/// refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ClaimConfirmInput {
    pub pairing_code: String,
}

/// What the owner sends to make a seat's claim link: the address of the person it is for. An unknown field is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ClaimLinkInput {
    pub email: String,
}

/// A claim link just made. The link holds the secret code, which the node keeps no copy of: it is answered this once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaimLink {
    pub link: String,
    /// The address the link was made for, as the node keeps it
    pub email: String,
    /// The node has no sign-in in front of it, so the link opens on the node's own machine only
    pub local_only: bool,
}

/// The owner's view of an open seat's invitation. A used link waits for confirmation until its own deadline.
/// An ended invitation omits the deadline when the recorded time cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
#[ts(export)]
pub enum ClaimLinkStatus {
    None,
    Waiting {
        until: Timestamp,
    },
    Used {
        until: Timestamp,
    },
    Ended {
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        until: Option<Timestamp>,
    },
}

/// The answer to a confirm: the seat is now a member the node hosts, in this version of the org's definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClaimConfirmed {
    pub org: Id,
    pub seat: Id,
    #[ts(type = "number")]
    pub version: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redeem_is_proved_by_the_key_it_names_over_its_own_code() {
        let (named, other) = (
            AccountKey::from_seed([1; 32]),
            AccountKey::from_seed([2; 32]),
        );
        let input = ClaimInput::signed("code", &named, "Phone");
        assert!(proves_key(&named.public(), "code", &input.signature));
        assert!(!proves_key(&other.public(), "code", &input.signature));
        assert!(!proves_key(&named.public(), "another", &input.signature));
        assert_eq!(redeem_text("code"), b"agency/v1/claim-redeem\ncode");
    }

    #[test]
    fn a_claim_id_is_the_org_a_dot_and_the_seat_and_nothing_else_parses() {
        let (org, seat) = (Id::parse("acme").unwrap(), Id::parse("carol").unwrap());
        assert_eq!(claim_id(&org, &seat), "acme.carol");
        assert_eq!(parse_claim_id("acme.carol"), Some((org, seat)));
        for bad in [
            "",
            "acme",
            "acme.",
            ".carol",
            "acme.carol.x",
            "ACME.carol",
            "acme.car ol",
            "acme/carol",
        ] {
            assert_eq!(parse_claim_id(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_confirmation_refuses_a_field_it_does_not_know() {
        let ok: Result<ClaimConfirmInput, _> =
            serde_json::from_str(r#"{"pairingCode":"abcd-ef01-2345"}"#);
        assert_eq!(ok.unwrap().pairing_code, "abcd-ef01-2345");
        let extra: Result<ClaimConfirmInput, _> =
            serde_json::from_str(r#"{"pairingCode":"x","seat":"carol"}"#);
        assert!(extra.is_err());
    }
}
