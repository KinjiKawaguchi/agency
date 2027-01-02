use crate::change_words::{describe, every_change};
use agency_proto::org::Root;
use agency_proto::org_nodes::{
    NodeFundingReader, NodeFundingRules, NodeProof, NodeProofMode, OrgNode,
};
use agency_proto::org_units::OrgUnit;
use agency_proto::{AccountKey, Id, OrgDefinition};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn fingerprint(seed: u8) -> String {
    AccountKey::from_seed([seed; 32]).public().fingerprint()
}

/// acme written in units, describing `nodes`, at `version`.
fn with(nodes: Vec<OrgNode>, version: u64) -> OrgDefinition {
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), AccountKey::from_seed([1; 32]).public()),
        "2026-12-19T00:00:00Z".into(),
    );
    let mut body = agency_proto::org_units::lift(&body)
        .unwrap()
        .with_nodes(nodes);
    body.version = version;
    body
}

fn mac(threshold: Option<u8>, readers: Vec<NodeFundingReader>) -> OrgNode {
    let rules = NodeFundingRules::new()
        .with_seven_day_threshold(threshold)
        .with_readers(readers);
    let says = rules.seven_day_threshold.is_some() || !rules.readers.is_empty();
    OrgNode::new("https://mac.example", "Mac")
        .with_runtime(Some("scrum-harness".into()))
        .with_funding(says.then_some(rules))
}

fn has(said: &[String], words: &str) -> bool {
    said.iter().any(|one| one == words)
}

#[test]
fn a_node_added_is_said_with_each_field_it_sets() {
    let reader = NodeFundingReader::new(id("bob"), fingerprint(2));
    let said = every_change(
        &with(vec![], 1),
        &with(vec![mac(Some(90), vec![reader])], 2),
    );
    for words in [
        "add node https://mac.example (\"Mac\")",
        "run the teams of node https://mac.example with scrum-harness",
        "set the 7-day threshold of node https://mac.example to 90%",
        "let member bob read the funding of node https://mac.example",
    ] {
        assert!(has(&said, words), "{words}: {said:?}");
    }
}

#[test]
fn a_change_of_a_threshold_a_reader_or_a_name_is_said_and_a_removal_too() {
    let bob = |seed| NodeFundingReader::new(id("bob"), fingerprint(seed));
    let carol = NodeFundingReader::new(id("carol"), fingerprint(3));
    let before = with(vec![mac(Some(80), vec![bob(2), carol])], 1);
    let renamed = OrgNode::new("https://mac.example", "Studio")
        .with_runtime(None)
        .with_funding(Some(NodeFundingRules::new().with_readers(vec![bob(4)])));
    let said = every_change(&before, &with(vec![renamed], 2));
    for words in [
        "rename node https://mac.example from \"Mac\" to \"Studio\"",
        "clear the runtime of node https://mac.example",
        "clear the 7-day threshold of node https://mac.example",
        "pin another key of member bob to read the funding of node https://mac.example",
        "stop member carol reading the funding of node https://mac.example",
    ] {
        assert!(has(&said, words), "{words}: {said:?}");
    }
    let said = every_change(&before, &with(vec![], 2));
    assert!(has(&said, "remove node https://mac.example"), "{said:?}");
}

#[test]
fn an_unchanged_node_says_nothing_even_of_its_readers() {
    let readers = vec![
        NodeFundingReader::new(id("bob"), fingerprint(2)),
        NodeFundingReader::new(id("carol"), fingerprint(3)),
    ];
    let node = mac(Some(80), readers);
    assert!(every_change(&with(vec![node.clone()], 1), &with(vec![node], 2)).is_empty());
}

#[test]
fn a_threshold_changed_among_many_changes_is_still_named() {
    let before = with(vec![mac(Some(80), vec![])], 1);
    let mut after = with(vec![mac(Some(95), vec![])], 2);
    for n in 0..8 {
        after
            .units_mut()
            .push(OrgUnit::new(id(&format!("u{n}")), "U"));
    }
    let said = describe(Some(&before), &after);
    assert!(
        said.contains("set the 7-day threshold of node https://mac.example to 95%"),
        "{said}"
    );
}

#[test]
fn a_proof_asked_changed_or_dropped_is_said_with_each_key_in_full() {
    let key = |seed: u8| AccountKey::from_seed([seed; 32]).public();
    let asked = |mode, seeds: &[u8]| {
        let proof = NodeProof::new(mode, seeds.iter().map(|seed| key(*seed)).collect());
        with(vec![mac(None, vec![]).with_proof(Some(proof))], 1)
    };
    let none = with(vec![mac(None, vec![])], 1);
    let [first, second] = [2, 3].map(|seed| key(seed).encoded());
    let node = "node https://mac.example";

    let said = every_change(&none, &asked(NodeProofMode::Warn, &[2]));
    assert_eq!(
        said,
        [
            format!("ask the teams of {node} for the node's proof (warn)"),
            format!("take key {first} for the proof of {node}"),
        ]
    );
    let said = every_change(
        &asked(NodeProofMode::Warn, &[2]),
        &asked(NodeProofMode::Require, &[3]),
    );
    assert_eq!(
        said,
        [
            format!("ask the teams of {node} for the node's proof (require)"),
            format!("take key {second} for the proof of {node}"),
            format!("no longer take key {first} for the proof of {node}"),
        ]
    );
    let said = every_change(&asked(NodeProofMode::Require, &[3]), &none);
    assert_eq!(
        said,
        [format!(
            "stop asking the teams of {node} for the node's proof"
        )]
    );
}

#[test]
fn a_team_that_stops_being_asked_for_its_nodes_proof_says_so() {
    let proof = NodeProof::new(
        NodeProofMode::Require,
        vec![AccountKey::from_seed([2; 32]).public()],
    );
    let placed = |nodes: Vec<OrgNode>, at: &str| {
        let mut body = with(nodes, 1);
        body.units_mut()
            .push(OrgUnit::new(id("night"), "Night").with_team(at));
        body
    };
    let asked = vec![mac(None, vec![]).with_proof(Some(proof))];
    let before = placed(asked.clone(), "https://mac.example");
    let said = every_change(&before, &placed(asked.clone(), "https://other.example"));
    assert!(
        has(&said, "stop asking team night for a node's proof"),
        "{said:?}"
    );
    let said = every_change(&before, &placed(vec![], "https://mac.example"));
    assert!(
        has(&said, "stop asking team night for a node's proof"),
        "{said:?}"
    );
    let said = every_change(&placed(asked.clone(), "https://other.example"), &before);
    assert!(
        has(&said, "ask team night for its node's proof (require)"),
        "{said:?}"
    );
}
