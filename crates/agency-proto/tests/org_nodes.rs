//! The org's nodes (agency#4633). The properties:
//! - only the root key changes `nodes`: a version signed by a person's unit key, or by an agent's key, that adds,
//!   changes or removes a node, in any field, is refused, whatever else it changes;
//! - the root key changes them in any way the form allows, and such a version uses `orgNodes`;
//! - a 7-day threshold is taken exactly from 1 to 100, and a runtime exactly in its form.
//!
//! Assumed: the delegation fixtures of `agent_unit_key_vectors` (`ops` delegated to the agent `scout`) and
//! `unit_key_vectors` (`dev` delegated to alice's key), and that the root's node signs nothing a node of the org lacks
//! the capability for.
mod common;

use agency_proto::about::Capability;
use agency_proto::agent_unit_keys::check_agent_change;
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_nodes::{
    check_runtime, NodeFundingReader, NodeFundingRules, NodeProof, NodeProofMode, OrgNode,
};
use agency_proto::signed::{Kind, Signed};
use common::agent_unit_key_vectors::{agent_delegated, scout_delegation};
use common::unit_key_vectors::{delegated, unit_signed};
use common::*;
use proptest::prelude::*;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn fingerprint(seed: u8) -> String {
    AccountKey::from_seed([seed; 32]).public().fingerprint()
}

/// A base signed by the root after `before`, describing `nodes`.
fn described(before: &SignedOrg, nodes: Vec<OrgNode>) -> SignedOrg {
    let body = OrgDefinition::successor_of(before, AT.into()).with_nodes(nodes);
    let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(before, &signed), Ok(Succession::Root));
    signed
}

fn the_mac() -> OrgNode {
    OrgNode::new("https://mac.example", "Mac").with_funding(Some(
        NodeFundingRules::new().with_seven_day_threshold(Some(80)),
    ))
}

/// The person-held fixture, describing the Mac.
fn person_base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| described(&delegated(&root(), &genesis(&root())), vec![the_mac()]))
        .clone()
}

/// The agent-held fixture, describing the Mac.
fn agent_base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| {
        described(
            &agent_delegated(&root(), &genesis(&root())),
            vec![the_mac()],
        )
    })
    .clone()
}

fn node() -> impl Strategy<Value = OrgNode> {
    let funding = (
        prop::option::of(1u8..=100),
        prop::collection::vec(
            (prop::sample::select(vec!["owner", "bob", "carol"]), 2u8..5),
            0..3,
        ),
    )
        .prop_map(|(threshold, readers)| {
            let mut seen = std::collections::HashSet::new();
            let readers = readers
                .into_iter()
                .filter(|(member, _)| seen.insert(*member))
                .map(|(member, seed)| NodeFundingReader::new(id(member), fingerprint(seed)))
                .collect();
            NodeFundingRules::new()
                .with_seven_day_threshold(threshold)
                .with_readers(readers)
        })
        .prop_filter("says something", |rules| {
            rules.seven_day_threshold.is_some() || !rules.readers.is_empty()
        });
    (
        prop::sample::select(vec![
            "https://mac.example",
            "https://freccia.example",
            "http://localhost:8080",
        ]),
        "[A-Za-z][A-Za-z ]{0,15}",
        prop::option::of(prop::sample::select(vec!["scrum-harness", "codex-runner"])),
        prop::option::of(funding),
        prop::option::of(proof()),
    )
        .prop_map(|(origin, label, runtime, funding, proof)| {
            OrgNode::new(origin, label)
                .with_runtime(runtime.map(Into::into))
                .with_funding(funding)
                .with_proof(proof)
        })
}

/// A proof in its form, with keys that stand for nothing else in the fixtures.
fn proof() -> impl Strategy<Value = NodeProof> {
    let mode = prop::sample::select(vec![NodeProofMode::Warn, NodeProofMode::Require]);
    let seeds = prop::sample::subsequence(vec![0xa1u8, 0xa2, 0xa3], 1..=2);
    (mode, seeds).prop_map(|(mode, seeds)| {
        let keys = seeds
            .into_iter()
            .map(|seed| AccountKey::from_seed([seed; 32]).public())
            .collect();
        NodeProof::new(mode, keys)
    })
}

/// Nodes as a version may describe them: each origin once, and never the base's own list (so the version changes them).
fn other_nodes() -> impl Strategy<Value = Vec<OrgNode>> {
    prop::collection::vec(node(), 0..3)
        .prop_map(|nodes| {
            let mut seen = std::collections::HashSet::new();
            nodes
                .into_iter()
                .filter(|one| seen.insert(one.origin.clone()))
                .collect::<Vec<_>>()
        })
        .prop_filter("a change of the nodes", |nodes| nodes != &vec![the_mac()])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_persons_unit_key_changes_no_node(nodes in other_nodes()) {
        let next = unit_signed(&person_base(), |body| {
            *body = body.clone().with_nodes(nodes.clone());
        });
        prop_assert!(next.body.validate().is_ok());
        let why = verify_successor(&person_base(), &next).unwrap_err();
        prop_assert!(why.contains("changes only what is below that unit"), "refused for another cause: {}", why);
    }

    #[test]
    fn an_agents_key_changes_no_node(nodes in other_nodes()) {
        let before = agent_base().body;
        let after = OrgDefinition::successor_of(&agent_base(), AT.into()).with_nodes(nodes);
        prop_assert!(after.validate().is_ok());
        let why = check_agent_change(&before, &after, &scout_delegation()).unwrap_err();
        prop_assert!(why.contains("changes only what is in its reach"), "refused for another cause: {}", why);
    }

    #[test]
    fn the_root_key_changes_the_nodes_in_any_way_the_form_allows(nodes in other_nodes()) {
        let body = OrgDefinition::successor_of(&agent_base(), AT.into()).with_nodes(nodes.clone());
        prop_assert_eq!(Capability::used_by(&body).contains(&Capability::OrgNodes), !nodes.is_empty());
        let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
        prop_assert_eq!(verify_successor(&agent_base(), &signed), Ok(Succession::Root));
    }

    #[test]
    fn a_threshold_is_taken_exactly_from_1_to_100(threshold in any::<u8>()) {
        let one = the_mac().with_funding(Some(NodeFundingRules::new().with_seven_day_threshold(Some(threshold))));
        let taken = OrgDefinition::successor_of(&agent_base(), AT.into()).with_nodes(vec![one]).validate().is_ok();
        prop_assert_eq!(taken, (1..=100).contains(&threshold));
    }

    #[test]
    fn a_runtime_is_taken_exactly_in_its_form(runtime in "[a-zA-Z0-9_ -]{0,45}") {
        let expected = (1..=40).contains(&runtime.len())
            && runtime.as_bytes()[0].is_ascii_lowercase()
            && runtime.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        prop_assert_eq!(check_runtime(&runtime).is_ok(), expected);
    }
}

#[test]
fn an_agents_key_that_changes_what_is_in_its_reach_is_still_taken_beside_the_nodes() {
    // The base's nodes stand: renaming the agent `watch`, in `scout`'s reach, goes through, so the refusals above are
    // the nodes'.
    let before = agent_base().body;
    let body = OrgDefinition::successor_of(&agent_base(), AT.into());
    let agents = body
        .agents()
        .iter()
        .map(|agent| {
            let mut agent = agent.clone();
            if agent.id == id("watch") {
                agent.label = "Night watch".into();
            }
            agent
        })
        .collect();
    let after = body.with_agents(agents);
    assert_eq!(after.nodes(), &[the_mac()][..]);
    let taken = check_agent_change(&before, &after, &scout_delegation());
    assert!(taken.is_ok(), "{taken:?}");
}

#[test]
fn a_unit_key_that_changes_its_own_subtree_is_still_taken_beside_the_nodes() {
    // The base's nodes stand: a unit key's ordinary change goes through, so the refusals above are the nodes'.
    let next = unit_signed(&person_base(), |body| {
        body.units_mut().push(
            agency_proto::org_units::OrgUnit::new(id("qa"), "QA").with_parent(Some(id("dev"))),
        );
    });
    assert!(verify_successor(&person_base(), &next).is_ok());
}

/// The Mac's entry naming another runtime than the base's, and nothing else changed.
fn the_mac_running(runtime: &str) -> Vec<OrgNode> {
    vec![the_mac().with_runtime(Some(runtime.to_owned()))]
}

#[test]
fn a_unit_key_never_changes_the_runtime_a_node_runs() {
    let next = unit_signed(&person_base(), |body| {
        *body = body.clone().with_nodes(the_mac_running("codex-runner"));
    });
    let why = verify_successor(&person_base(), &next).unwrap_err();
    assert!(
        why.contains("changes only what is below that unit"),
        "refused for another cause: {why}"
    );
}

#[test]
fn an_agents_key_never_changes_the_runtime_a_node_runs() {
    let before = agent_base().body;
    let after = OrgDefinition::successor_of(&agent_base(), AT.into())
        .with_nodes(the_mac_running("codex-runner"));
    let why = check_agent_change(&before, &after, &scout_delegation()).unwrap_err();
    assert!(
        why.contains("changes only what is in its reach"),
        "refused for another cause: {why}"
    );
}
