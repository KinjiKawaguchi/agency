use super::*;
use crate::config::Account;
use crate::federation_config::{FederationConfig, FundingReader};
use agency_proto::client::FundingKind;
use agency_proto::org::Root;
use agency_proto::org_nodes::{NodeFundingReader, NodeFundingRules};
use agency_proto::AccountKey;
use proptest::prelude::*;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn key(seed: u8) -> String {
    AccountKey::from_seed([seed; 32]).public().fingerprint()
}

fn source(name: &str, threshold: Option<u32>) -> FundingConfig {
    FundingConfig {
        id: id(name),
        label: name.into(),
        kind: FundingKind::Subscription,
        usage_file: None,
        collector: None,
        seven_day_threshold: threshold,
    }
}

/// The node `https://mac.example`, at home in `acme`, with two sources and `bob` and `carol` as local readers in `acme`
/// and `bob` in `beta`.
fn config() -> NodeConfig {
    let account = Account {
        id: id("alice"),
        label: "Alice".into(),
    };
    let mut config = NodeConfig::new(
        "https://Mac.example:443/",
        "127.0.0.1:4400",
        account,
        "scrum",
    )
    .with_home_org(Some(id("acme")))
    .with_federation(FederationConfig::default());
    config.funding = vec![source("one", Some(70)), source("two", None)];
    config.federation.funding_readers = vec![
        FundingReader::new(id("acme"), id("bob"), key(2)),
        FundingReader::new(id("acme"), id("carol"), key(3)),
        FundingReader::new(id("beta"), id("bob"), key(2)),
    ];
    config
}

fn entry(threshold: Option<u8>, readers: Vec<NodeFundingReader>) -> OrgNode {
    OrgNode::new("https://mac.example", "Mac").with_funding(Some(
        NodeFundingRules::new()
            .with_seven_day_threshold(threshold)
            .with_readers(readers),
    ))
}

fn org(name: &str, nodes: Vec<OrgNode>) -> OrgDefinition {
    let body = OrgDefinition::new(
        id(name),
        "Org".into(),
        Root::new(id("alice"), AccountKey::from_seed([1; 32]).public()),
        "2026-12-19T00:00:00Z".into(),
    );
    agency_proto::org_units::lift(&body)
        .unwrap()
        .with_nodes(nodes)
}

#[test]
fn the_entry_is_taken_from_the_home_org_alone_by_this_nodes_origin() {
    let mine = entry(Some(90), vec![]);
    assert_eq!(
        own_entry(&config(), &org("acme", vec![mine.clone()])),
        Some(mine.clone())
    );
    assert_eq!(
        own_entry(&config(), &org("beta", vec![mine.clone()])),
        None,
        "another org's entry for this node is ignored"
    );
    let other = OrgNode::new("https://studio.example", "Studio");
    assert_eq!(own_entry(&config(), &org("acme", vec![other])), None);
    let homeless = config().with_home_org(None);
    assert_eq!(own_entry(&homeless, &org("acme", vec![mine])), None);
}

#[test]
fn the_signed_threshold_applies_to_every_source_only_when_the_entry_has_one() {
    let thresholds = |entry: Option<&OrgNode>| {
        funding_sources(&config(), entry)
            .into_iter()
            .map(|source| source.seven_day_threshold)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        thresholds(Some(&entry(Some(95), vec![]))),
        vec![Some(95), Some(95)]
    );
    let readers_only = entry(None, vec![NodeFundingReader::new(id("bob"), key(2))]);
    assert_eq!(thresholds(Some(&readers_only)), vec![Some(70), None]);
    assert_eq!(thresholds(None), vec![Some(70), None]);
}

#[test]
fn the_signed_readers_narrow_the_local_list_in_the_home_org_and_never_add_to_it() {
    let signed = entry(
        None,
        vec![
            NodeFundingReader::new(id("bob"), key(2)),
            NodeFundingReader::new(id("dave"), key(4)),
        ],
    );
    let may = |org: &str, member: &str, seed: u8| {
        may_read_funding(&config(), Some(&signed), &id(org), &id(member), &key(seed))
    };
    assert!(may("acme", "bob", 2), "in both lists");
    assert!(!may("acme", "carol", 3), "only in config.json: refused");
    assert!(!may("acme", "dave", 4), "only in the definition: refused");
    assert!(!may("acme", "bob", 9), "another key");
    assert!(
        may("beta", "bob", 2),
        "another org keeps its own local readers"
    );
    assert!(
        may_read_funding(&config(), None, &id("acme"), &id("carol"), &key(3)),
        "no entry: the local list alone"
    );
}

proptest! {
    /// Whatever the lists, a read is answered exactly when the local list has it, and, in the home org with signed
    /// readers, the signed list has it too.
    #[test]
    fn a_read_is_answered_exactly_when_both_lists_that_apply_have_it(
        signed in prop::collection::vec((0usize..3, 2u8..4), 0..3),
        org in prop::sample::select(vec!["acme", "beta"]),
        member in 0usize..3,
        seed in 2u8..4,
    ) {
        let members = ["bob", "carol", "dave"];
        let mut seen = std::collections::HashSet::new();
        let readers: Vec<_> = signed
            .into_iter()
            .filter(|(who, _)| seen.insert(*who))
            .map(|(who, seed)| NodeFundingReader::new(id(members[who]), key(seed)))
            .collect();
        let has_signed = !readers.is_empty();
        let in_signed = readers.iter().any(|one| one.member == id(members[member]) && one.key == key(seed));
        let node = entry(None, readers);
        let in_local = config()
            .federation
            .funding_readers
            .iter()
            .any(|one| one.is(&id(org), &id(members[member]), &key(seed)));
        let expected = in_local && (org != "acme" || !has_signed || in_signed);
        prop_assert_eq!(
            may_read_funding(&config(), Some(&node), &id(org), &id(members[member]), &key(seed)),
            expected
        );
    }
}
