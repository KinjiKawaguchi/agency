//! Bounded verification of acceptance gates. Assumptions are in docs/proto-proofs.md.
#![allow(dead_code)] // Stub functions are referenced by Kani attributes.

mod signatures;
mod succession;

use crate::org::{OrgDefinition, Root, SignedOrg};
use crate::{Id, PublicKey, Signed};
use serde::{de::DeserializeOwned, Serialize};

fn id() -> Id {
    Id::parse("a").unwrap()
}

fn key() -> PublicKey {
    // Opaque key for the abstract verification verdict, never a production key.
    super::PublicKey(super::Key::Ed25519(ed25519_dalek::VerifyingKey::default()))
}

fn document(version: u64, signature: &str, prev: Option<String>) -> SignedOrg {
    let mut body = OrgDefinition::new(id(), "A".into(), Root::new(id(), key()), String::new());
    body.version = version;
    body.prev = prev;
    Signed {
        body,
        signer: id(),
        signature: signature.into(),
        unit: None,
        sequence: None,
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

// An abstract crypto verdict: 'r' is valid, 'u' is a signature by a different key.
fn crypto(_: &PublicKey, _: &[u8], signature: &str) -> bool {
    signature == "r"
}

// Error wording is outside the acceptance property.
fn error_text(_: std::fmt::Arguments<'_>) -> String {
    String::new()
}
