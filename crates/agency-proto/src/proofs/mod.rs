//! Bounded verification of acceptance gates. Assumptions are in docs/proto-proofs.md.
#![allow(dead_code)] // Stub functions are referenced by Kani attributes.

#[cfg(kani)]
mod agent_unit;
#[cfg(kani)]
mod claim;
#[cfg(kani)]
mod expiry;
mod held_approval;
mod message_body;
mod messages;
#[cfg(kani)]
mod node_proof;
mod root_approval;
#[cfg(kani)]
mod runtime_proof;
#[cfg(kani)]
mod signatures;
#[cfg(kani)]
mod succession;
#[cfg(kani)]
mod unit_root;
#[cfg(kani)]
mod verdict;

use crate::org::{OrgDefinition, Root, SignedOrg};
use crate::{Id, PublicKey, Signed};
use serde::{de::DeserializeOwned, Serialize};

fn id() -> Id {
    Id::parse("a").unwrap()
}

fn key(second: bool) -> PublicKey {
    // Distinct opaque identities, not encoded curve points or production keys.
    super::PublicKey(super::Key::P256([if second { 2 } else { 1 }; 65]))
}

fn document(version: u64, signature: &str, prev: Option<String>) -> SignedOrg {
    let mut body = OrgDefinition::new(id(), "A".into(), Root::new(id(), key(false)), String::new());
    body.version = version;
    body.prev = prev;
    Signed {
        body,
        signer: id(),
        signature: signature.into(),
        unit: None,
        sequence: None,
        note: None,
    }
}

// Digests identify the distinct signatures in this bounded family. SHA-256 is an assumption.
fn digest<T: Serialize + DeserializeOwned>(doc: &Signed<T>) -> String {
    doc.signature.clone()
}

// These proofs concern acceptance gates, not JSON serialization or org well-formedness.
fn canonical<T: Serialize>(_: &T) -> serde_json::Result<String> {
    Ok("{}".into())
}

fn valid_body(_: &OrgDefinition) -> Result<(), String> {
    Ok(())
}

fn valid_shape(_: &OrgDefinition, _: &OrgDefinition) -> Result<(), String> {
    Ok(())
}

// Each signature token verifies under exactly one opaque key identity.
fn crypto(verifier: &PublicKey, _: &[u8], signature: &str) -> bool {
    match signature {
        "r" => verifier == &key(false),
        "u" => verifier == &key(true),
        _ => false,
    }
}

// Error wording is outside the acceptance property.
fn error_text(_: std::fmt::Arguments<'_>) -> String {
    String::new()
}
