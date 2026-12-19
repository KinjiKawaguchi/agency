//! Builders of the vectors of the org's nodes (agency#4633): a version that describes them, and versions every node
//! refuses for their form.
#![allow(dead_code)]
use super::*;
use agency_proto::org_nodes::{NodeFundingReader, NodeFundingRules, OrgNode};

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
