//! Builders of the vectors of the org's nodes (agency#4633): a version that describes them, and versions every node
//! refuses for their form.
#![allow(dead_code)]
use super::*;
use agency_proto::keys::PublicKey;
use agency_proto::org_nodes::{
    NodeFundingReader, NodeFundingRules, NodeProof, NodeProofMode, OrgNode,
};

/// The version after `orgInUnits` that describes the node `https://host.example`: its label, the runtime it runs teams
/// with, a 7-day threshold of 90, and the member `owner` as one who may read its funding, signed by the root key.
pub fn org_with_nodes(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    let signed = Signed::sign(Kind::Org, with_node(in_units, node()), id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// Three versions after `orgInUnits`, each signed by the root key, that every node refuses: an origin with a path, a
/// threshold of 0, and a reader whose key is no fingerprint.
pub fn org_with_refused_nodes(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    let refused = |one: OrgNode, reason: &str| {
        let body = with_node(in_units, one);
        let why = body.validate().unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
        let why = verify_successor(in_units, &signed).unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
    };
    let funding = |rules: NodeFundingRules| node().with_funding(Some(rules));
    serde_json::json!({
        "originWithPath": refused(
            OrgNode::new("https://host.example/agency", "Host"),
            "an origin is https://",
        ),
        "thresholdOfZero": refused(
            funding(NodeFundingRules::new().with_seven_day_threshold(Some(0))),
            "a 7-day threshold is a percent from 1 to 100",
        ),
        "readerKeyNoFingerprint": refused(
            funding(NodeFundingRules::new().with_readers(vec![NodeFundingReader::new(id("owner"), "alice")])),
            "is not a fingerprint",
        ),
    })
}

fn node() -> OrgNode {
    let reader = NodeFundingReader::new(
        id("owner"),
        AccountKey::from_seed([1; 32]).public().fingerprint(),
    );
    OrgNode::new("https://host.example", "Host")
        .with_runtime(Some("scrum-harness".into()))
        .with_funding(Some(
            NodeFundingRules::new()
                .with_seven_day_threshold(Some(90))
                .with_readers(vec![reader]),
        ))
}

fn with_node(in_units: &SignedOrg, node: OrgNode) -> OrgDefinition {
    OrgDefinition::successor_of(in_units, AT.into()).with_nodes(vec![node])
}

/// The version after `orgInUnits` that asks the teams of the node `https://host.example` for its proof, with the key it
/// has and the one that replaces it, signed by the root key.
pub fn org_with_node_proof(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    let body = with_node(in_units, proved(vec![proof_key(0x61), proof_key(0x62)]));
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// Four versions after `orgInUnits`, each signed by the root key, that every node refuses: a proof with no key, one key
/// twice, three keys, and the root's key.
pub fn org_with_refused_node_proofs(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    let refused = |keys: Vec<PublicKey>, reason: &str| {
        let body = with_node(in_units, proved(keys));
        let why = body.validate().unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
        let why = verify_successor(in_units, &signed).unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
    };
    let [first, second, third] = [0x61, 0x62, 0x63].map(proof_key);
    serde_json::json!({
        "noKey": refused(vec![], "a proof names 1 to 2 keys"),
        "keyTwice": refused(vec![first.clone(), first.clone()], "a proof names a key twice"),
        "threeKeys": refused(vec![first, second, third], "a proof names 1 to 2 keys"),
        "rootKey": refused(vec![root.public()], "a proof key is"),
    })
}

fn proof_key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn proved(keys: Vec<PublicKey>) -> OrgNode {
    OrgNode::new("https://host.example", "Host")
        .with_proof(Some(NodeProof::new(NodeProofMode::Warn, keys)))
}
