//! A call an agent makes with its agent key (agency#1167, step 2; docs/protocol.md, "Agent keys"): the agent signs the
//! kind line `agency/v1/agent-call` and the canonical JSON of the call's method, its exact request target (path and
//! query, as sent), the SHA-256 of its exact body, its time and the id of the node it is made for. The audience binds
//! a call to one node, the body hash binds a write to its words, and the target binds a read to its query.
use crate::canonical::canonical_of;
use crate::digest::sha256_hex;
use crate::{AccountKey, Kind, PublicKey};
use serde::Serialize;

/// The headers a call carries: the agent key's public half, the signed time, the node it is made for, and the
/// signature.
pub const KEY_HEADER: &str = "x-agency-agent-key";
pub const DATE_HEADER: &str = "x-agency-date";
pub const AUDIENCE_HEADER: &str = "x-agency-audience";
pub const SIGNATURE_HEADER: &str = "x-agency-signature";

/// What the signature covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCall {
    pub method: String,
    /// The request target exactly as sent: the path, and `?` and the query when there is one.
    pub target: String,
    /// The SHA-256 of the exact body, as 64 lowercase hex characters; that of no bytes for a call without one.
    pub body_sha256: String,
    pub date: String,
    /// The id of the node the call is made for (`client::node_id` of its `url`).
    pub audience: String,
}

impl AgentCall {
    pub fn new(method: &str, target: &str, body: &[u8], date: &str, audience: &str) -> Self {
        Self {
            method: method.to_owned(),
            target: target.to_owned(),
            body_sha256: sha256_hex(body),
            date: date.to_owned(),
            audience: audience.to_owned(),
        }
    }

    /// The text the key signs: the kind line and the call's canonical JSON.
    pub fn signed_text(&self) -> Vec<u8> {
        Kind::AgentCall.message(&canonical_of(self).expect("strings are canonical JSON"))
    }

    pub fn sign(&self, key: &AccountKey) -> String {
        key.sign(&self.signed_text())
    }

    /// Whether `signature` is `key`'s over this call. Only an Ed25519 key signs one.
    pub fn is_signed_by(&self, key: &PublicKey, signature: &str) -> bool {
        key.is_ed25519() && key.verify(&self.signed_text(), signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call() -> AgentCall {
        AgentCall::new(
            "GET",
            "/fed/v1/teams/acme/app/agents/dev/agent-messages?limit=5",
            b"",
            "2026-12-03T12:00:00.123Z",
            "02ae509c6b20999646d3c600687ee1bf",
        )
    }

    #[test]
    fn a_signature_covers_the_method_target_body_time_and_audience() {
        let key = AccountKey::from_seed([3; 32]);
        let signature = call().sign(&key);
        assert!(call().is_signed_by(&key.public(), &signature));
        let changed = [
            AgentCall {
                method: "POST".into(),
                ..call()
            },
            AgentCall {
                target: "/fed/v1/teams/acme/app/agents/dev/agent-messages?limit=6".into(),
                ..call()
            },
            AgentCall::new("GET", &call().target, b"{}", &call().date, &call().audience),
            AgentCall {
                date: "2026-12-03T12:00:00.124Z".into(),
                ..call()
            },
            AgentCall {
                audience: "12ae509c6b20999646d3c600687ee1bf".into(),
                ..call()
            },
        ];
        for other in changed {
            assert!(!other.is_signed_by(&key.public(), &signature), "{other:?}");
        }
        assert!(
            !call().is_signed_by(&AccountKey::from_seed([4; 32]).public(), &signature),
            "another key"
        );
        let json = canonical_of(&call()).unwrap();
        assert!(
            key.public()
                .verify(&Kind::AgentCall.message(&json), &signature),
            "the text is the kind line and the canonical JSON"
        );
        assert!(
            !key.public().verify(&Kind::Read.message(&json), &signature),
            "and the kind line keeps it from passing for another kind"
        );
    }
}
