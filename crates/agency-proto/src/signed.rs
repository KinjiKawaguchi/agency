//! Signed documents: `{ body, signer, signature }`. The signed text is a kind line followed by canonical JSON.
use crate::canonical::{canonical, canonical_of};
use crate::ids::Id;
use crate::keys::{AccountKey, PublicKey};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

/// What a signature is for. Because of the kind line, a signature for one kind cannot be reused for another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Envelope,
    Org,
    Join,
    Read,
    /// A read bound to the node it is made for (`read_text_for`): a new signed-text version of `Read`.
    ReadFor,
    Device,
    /// A member's message to an agent of a team (`message::Message`), signed by one of the member's devices.
    Message,
    /// A version of an org definition signed by a unit's key (agency#684): its kind line names the unit, so a
    /// signature for one unit's subtree is no signature for another's (`Signed::sign_unit`).
    OrgUnit,
    /// A version of an org definition signed by an agent's unit key (agency#2024): its text names the unit and the
    /// note, so that neither can be changed after it is signed, and it is no signature of a person's unit key.
    OrgAgentUnit,
    /// The root's node's mark of a unit-signed version's place in the chain (`SignedOrg::sequence_text`).
    OrgSequence,
    /// A call an agent makes with its agent key (`agent_call::AgentCall`, agency#1167).
    AgentCall,
    /// An owner device's approval of one draft of the org's next version (`root_approval::RootApproval`).
    RootApproval,
    /// An owner device's approval of one change the root's node holds (`held_approval::HeldApproval`).
    HeldApproval,
    /// A reader's `PASS` on one commit of a pull request (`verdict::Verdict`, agency#4354).
    Verdict,
    /// A browser's redeem of a claim link, signed by the device key it sends (`claim::redeem_text`).
    ClaimRedeem,
}

impl Kind {
    fn line(self) -> &'static str {
        match self {
            Self::Envelope => "agency/v1/envelope\n",
            Self::Org => "agency/v1/org\n",
            Self::Join => "agency/v1/join\n",
            Self::Read => "agency/v1/read\n",
            Self::ReadFor => "agency/v2/read\n",
            Self::Device => "agency/v1/device\n",
            Self::Message => "agency/v1/message\n",
            Self::OrgUnit => "agency/v1/org-unit\n",
            Self::OrgAgentUnit => "agency/v1/org-agent-unit\n",
            Self::OrgSequence => "agency/v1/org-sequence\n",
            Self::AgentCall => "agency/v1/agent-call\n",
            Self::RootApproval => "agency/v1/root-approval\n",
            Self::HeldApproval => "agency/v1/held-approval\n",
            Self::Verdict => "agency/v1/verdict\n",
            Self::ClaimRedeem => "agency/v1/claim-redeem\n",
        }
    }

    pub fn message(self, text: &str) -> Vec<u8> {
        [self.line().as_bytes(), text.as_bytes()].concat()
    }
}

/// `signer` is an account id, or a device id for envelopes and device changes signed by a device. `unit` and
/// `sequence` are set only on a version of an org definition signed by a unit's key (agency#684): the unit whose
/// delegation signed it, and the root's node's mark of its place in the chain. Both are left out otherwise, so every
/// other signed document keeps its bytes, and `verify` refuses a document that carries either.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Signed<T> {
    pub body: T,
    pub signer: Id,
    pub signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unit: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sequence: Option<Sequence>,
    /// Set only on a version signed by an agent's unit key: where the agent says who asked for the change. The key
    /// signs it (`Signed::sign_agent_unit`); it decides nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// The root's node's mark of a unit-signed version: a signature by the org's sequencer key over
/// `SignedOrg::sequence_text`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Sequence {
    pub signature: String,
}

/// Why `Signed::completed` made no document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotCompleted {
    /// The body cannot be written as canonical JSON.
    #[error("the body cannot be written as canonical JSON")]
    Body,
    /// The signature does not verify over that body and kind with that key.
    #[error("the signature does not verify over this body and kind with this key")]
    Signature,
}

/// The text a unit's key signs for `body`: the kind line, the unit's id on a line of its own, and the body's canonical
/// JSON.
fn unit_text(unit: &Id, canonical_body: &str) -> Vec<u8> {
    Kind::OrgUnit.message(&format!("{unit}\n{canonical_body}"))
}

/// The text an agent's unit key signs for `body`: the kind line, the unit's id and the note (empty for none) on a
/// line each, and the body's canonical JSON. A note never holds a line break (`agent_unit_keys::check_note`).
fn agent_unit_text(unit: &Id, note: Option<&str>, canonical_body: &str) -> Vec<u8> {
    let note = note.unwrap_or_default();
    Kind::OrgAgentUnit.message(&format!("{unit}\n{note}\n{canonical_body}"))
}

impl<T: Serialize + DeserializeOwned> Signed<T> {
    pub fn sign(kind: Kind, body: T, signer: Id, key: &AccountKey) -> serde_json::Result<Self> {
        let signature = key.sign(&kind.message(&canonical_of(&body)?));
        Ok(Self {
            body,
            signer,
            signature,
            unit: None,
            sequence: None,
            note: None,
        })
    }

    /// The text a unit's key signs for `body` (`sign_unit`), for a signer that keeps its key in a store of its own.
    pub fn unit_signing_text(body: &T, unit: &Id) -> serde_json::Result<Vec<u8>> {
        Ok(unit_text(unit, &canonical_of(body)?))
    }

    /// Signs `body` with the key of `unit`'s delegation, as `signer` (the delegation's account). It has no mark yet.
    pub fn sign_unit(body: T, unit: Id, signer: Id, key: &AccountKey) -> serde_json::Result<Self> {
        let signature = key.sign(&unit_text(&unit, &canonical_of(&body)?));
        Ok(Self {
            body,
            signer,
            signature,
            unit: Some(unit),
            sequence: None,
            note: None,
        })
    }

    /// Signs `body` with the key of `unit`'s agent-held delegation, as `signer` (the delegation's agent), with a
    /// note of who asked. It has no mark yet.
    pub fn sign_agent_unit(
        body: T,
        unit: Id,
        signer: Id,
        note: Option<String>,
        key: &AccountKey,
    ) -> serde_json::Result<Self> {
        let text = agent_unit_text(&unit, note.as_deref(), &canonical_of(&body)?);
        Ok(Self {
            body,
            signer,
            signature: key.sign(&text),
            unit: Some(unit),
            sequence: None,
            note,
        })
    }

    /// Whether this document is signed by an agent's unit key, `key`, for the unit and with the note it names.
    pub fn verify_agent_unit(&self, key: &PublicKey) -> bool {
        let Some(unit) = &self.unit else {
            return false;
        };
        canonical_of(&self.body)
            .map(|text| {
                key.verify(
                    &agent_unit_text(unit, self.note.as_deref(), &text),
                    &self.signature,
                )
            })
            .unwrap_or(false)
    }

    /// Whether this document is signed by a unit's key, `key`, for the unit it names.
    pub fn verify_unit(&self, key: &PublicKey) -> bool {
        if self.note.is_some() {
            return false;
        }
        let Some(unit) = &self.unit else {
            return false;
        };
        canonical_of(&self.body)
            .map(|text| key.verify(&unit_text(unit, &text), &self.signature))
            .unwrap_or(false)
    }

    /// Signs with a key held elsewhere: `sign` gets the signed text and answers the signature (base64),
    /// or why it could not sign.
    pub fn sign_with<E>(
        kind: Kind,
        body: T,
        signer: Id,
        sign: impl FnOnce(&[u8]) -> Result<String, E>,
    ) -> Result<Result<Self, E>, serde_json::Error> {
        let text = Self::signing_text(kind, &body)?;
        Ok(sign(&text).map(|signature| Self {
            body,
            signer,
            signature,
            unit: None,
            sequence: None,
            note: None,
        }))
    }

    /// The first of two phases, for a key that asks its owner first and is awaited elsewhere (agency#1256): the exact
    /// bytes a key of `kind`'s signer signs for `body`, the kind line and the body's canonical JSON. Nothing of a
    /// private key is involved: the text goes to the key, and its signature comes back to `completed`.
    pub fn signing_text(kind: Kind, body: &T) -> serde_json::Result<Vec<u8>> {
        Ok(kind.message(&canonical_of(body)?))
    }

    /// The second phase: the signed document of `body`, made only when `signature` verifies over
    /// `signing_text(kind, &body)` with `key`. A body, a kind or a key other than the one that signed is refused,
    /// so what a platform key signed is what is sent. Whether `key` may sign for `signer` is the reader's to check.
    ///
    /// `signature` is standard base64 with padding, as `PublicKey::verify` reads it: an Ed25519 signature as its 64
    /// bytes, and a P-256 one as the 64 bytes `r` then `s`, never DER. The Secure Enclave and Android Keystore answer
    /// an ECDSA signature in DER, so their caller converts it to `r || s` first; a DER signature is `Signature` here.
    pub fn completed(
        kind: Kind,
        body: T,
        signer: Id,
        signature: String,
        key: &PublicKey,
    ) -> Result<Self, NotCompleted> {
        let text = Self::signing_text(kind, &body).map_err(|_| NotCompleted::Body)?;
        if !key.verify(&text, &signature) {
            return Err(NotCompleted::Signature);
        }
        Ok(Self {
            body,
            signer,
            signature,
            unit: None,
            sequence: None,
            note: None,
        })
    }

    /// Whether the signature over the body's canonical JSON matches this public key. A document that names a unit or
    /// carries a mark is no document of that kind: it is checked by `verify_unit` alone.
    pub fn verify(&self, kind: Kind, key: &PublicKey) -> bool {
        if self.unit.is_some() || self.sequence.is_some() || self.note.is_some() {
            return false;
        }
        canonical_of(&self.body)
            .map(|text| key.verify(&kind.message(&text), &self.signature))
            .unwrap_or(false)
    }

    /// Fingerprint of the whole signed document (hex SHA-256 of its canonical JSON, 64 characters). Links org
    /// definition versions; it covers `unit` and the mark when a version carries them.
    pub fn digest(&self) -> String {
        let text = serde_json::to_value(self)
            .map(|value| canonical(&value))
            .unwrap_or_default();
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The digest of this document without its mark: what the mark signs.
    pub fn digest_without_sequence(&self) -> String
    where
        T: Clone,
    {
        let mut unmarked = self.clone();
        unmarked.sequence = None;
        unmarked.digest()
    }
}

/// The text signed for a signed read (a GET without a body).
pub fn read_text(method: &str, path: &str, date: &str, account: &Id) -> String {
    format!("{method}\n{path}\n{date}\n{account}")
}

/// The text signed for a signed read that names the node it is made for (kind `ReadFor`): the text of
/// `read_text` and a line with `audience`, the id of that node (`client::node_id`). A signature made over one
/// of the two texts is no signature over the other, since the kind lines differ.
pub fn read_text_for(method: &str, path: &str, date: &str, account: &Id, audience: &str) -> String {
    format!("{}\n{audience}", read_text(method, path, date, account))
}

/// Whether `text` is written as a node id: 32 lowercase hex characters (`client::node_id`).
pub fn is_node_id(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
