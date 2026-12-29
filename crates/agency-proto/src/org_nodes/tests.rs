use super::*;
use crate::org::Root;
use crate::AccountKey;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn key() -> String {
    AccountKey::from_seed([3; 32]).public().fingerprint()
}

fn node() -> OrgNode {
    OrgNode::new("https://mac.example", "Mac")
        .with_runtime(Some("scrum-harness".into()))
        .with_funding(Some(
            NodeFundingRules::new()
                .with_seven_day_threshold(Some(90))
                .with_readers(vec![NodeFundingReader::new(id("bob"), key())]),
        ))
}

fn in_units(nodes: Vec<OrgNode>) -> OrgDefinition {
    let departments = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), AccountKey::from_seed([1; 32]).public()),
        "2026-12-01T00:00:00Z".into(),
    );
    crate::org_units::lift(&departments)
        .unwrap()
        .with_nodes(nodes)
}

#[test]
fn a_node_with_every_field_in_its_form_is_taken() {
    assert_eq!(check_node(&node()), Ok(()));
    assert_eq!(
        check_node(&OrgNode::new("http://127.0.0.1:8080", "Here")),
        Ok(())
    );
    assert!(in_units(vec![node()]).validate().is_ok());
}

#[test]
fn an_origin_is_written_one_way() {
    for origin in [
        "https://Mac.example",
        "https://mac.example/",
        "https://mac.example:443",
        "http://mac.example",
        "https://mac.example/path",
        "mac.example",
    ] {
        assert!(
            check_node(&OrgNode::new(origin, "Mac")).is_err(),
            "{origin}"
        );
    }
}

#[test]
fn a_node_is_described_once() {
    let twice = in_units(vec![node(), OrgNode::new("https://mac.example", "Other")]);
    assert!(twice.validate().unwrap_err().contains("appears twice"));
}

#[test]
fn a_label_a_runtime_a_threshold_and_a_reader_are_each_in_their_form() {
    let bad = [
        OrgNode::new("https://mac.example", ""),
        OrgNode::new("https://mac.example", "Mac\u{202e}"),
        node().with_runtime(Some("Scrum".into())),
        node().with_runtime(Some("1scrum".into())),
        node().with_runtime(Some("a".repeat(MAX_RUNTIME_BYTES + 1))),
        node().with_funding(Some(NodeFundingRules::new())),
        node().with_funding(Some(
            NodeFundingRules::new().with_seven_day_threshold(Some(0)),
        )),
        node().with_funding(Some(
            NodeFundingRules::new().with_seven_day_threshold(Some(101)),
        )),
        node().with_funding(Some(
            NodeFundingRules::new().with_readers(vec![NodeFundingReader::new(id("bob"), "ABC")]),
        )),
        node().with_funding(Some(NodeFundingRules::new().with_readers(vec![
            NodeFundingReader::new(id("bob"), key()),
            NodeFundingReader::new(id("bob"), key()),
        ]))),
    ];
    for one in bad {
        assert!(check_node(&one).is_err(), "{one:?}");
    }
    assert!(check_runtime(&"a".repeat(MAX_RUNTIME_BYTES)).is_ok());
    for threshold in [1, 100] {
        let edge = node().with_funding(Some(
            NodeFundingRules::new().with_seven_day_threshold(Some(threshold)),
        ));
        assert_eq!(check_node(&edge), Ok(()));
    }
}

#[test]
fn an_org_describes_at_most_its_bound_of_nodes_and_readers() {
    let nodes = |count: usize| {
        (0..count)
            .map(|n| OrgNode::new(format!("https://n{n}.example"), "N"))
            .collect::<Vec<_>>()
    };
    assert!(in_units(nodes(MAX_NODES)).validate().is_ok());
    assert!(in_units(nodes(MAX_NODES + 1)).validate().is_err());
    let readers = |count: usize| {
        let readers = (0..count)
            .map(|n| NodeFundingReader::new(id(&format!("m{n}")), key()))
            .collect();
        node().with_funding(Some(NodeFundingRules::new().with_readers(readers)))
    };
    assert_eq!(check_node(&readers(MAX_FUNDING_READERS)), Ok(()));
    assert!(check_node(&readers(MAX_FUNDING_READERS + 1)).is_err());
}

#[test]
fn a_definition_with_departments_describes_no_node() {
    let mut departments = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), AccountKey::from_seed([1; 32]).public()),
        "2026-12-01T00:00:00Z".into(),
    );
    departments.nodes = vec![node()];
    assert!(departments.validate().unwrap_err().contains("nodes"));
}

#[test]
fn the_json_of_a_node_leaves_out_what_the_org_does_not_say() {
    let bare = serde_json::to_value(OrgNode::new("https://mac.example", "Mac")).unwrap();
    assert_eq!(
        bare,
        serde_json::json!({ "origin": "https://mac.example", "label": "Mac" })
    );
    assert!(serde_json::to_value(in_units(vec![]))
        .unwrap()
        .get("nodes")
        .is_none());
}

#[test]
fn a_readers_key_is_32_lowercase_hex_digits_and_nothing_else() {
    let read_by = |key: String| {
        let reader = NodeFundingReader::new(id("bob"), key);
        node().with_funding(Some(NodeFundingRules::new().with_readers(vec![reader])))
    };
    assert_eq!(check_node(&read_by("0123456789abcdef".repeat(2))), Ok(()));
    for bad in [
        "g".repeat(32),
        "A".repeat(32),
        "a".repeat(31),
        "a".repeat(33),
    ] {
        assert!(check_node(&read_by(bad.clone())).is_err(), "{bad}");
    }
}
