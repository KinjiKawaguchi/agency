//! The root's side of an agent's unit key (agency#2024): what a delegation hands over when the delegator names less,
//! taking a delegation away with the ones handed on from it, and the refusal to remove what a delegation names.
mod common;

use agency_core::ports::SuspendedKey;
use agency_core::unit_delegations::{
    remove_delegation, set_agent_delegation, set_delegation, suspend_delegations_of_key, whole_unit,
};
use agency_core::{reorganize, ErrorKind};
use agency_proto::agent_unit_keys::{delegation_of, AgentDelegation};
use agency_proto::unit_keys::Delegation;
use agency_proto::AccountKey;
use common::agent_unit::{acme, current, nested_org};
use common::{id, Running};

fn delegation(unit: &str, agent: &str, seed: u8) -> AgentDelegation {
    AgentDelegation::new(
        id(unit),
        id(agent),
        AccountKey::from_seed([seed; 32]).public(),
    )
}

/// `dev` to `scout`, whole unit, and `qa` to `tester` handed on from it.
fn chain(alice: &Running) {
    let (units, agents) = whole_unit(&current(alice).body, &id("dev"));
    let dev = delegation("dev", "scout", 1).with_reach(units, agents, vec![]);
    set_agent_delegation(&alice.node, &acme(), dev).unwrap();
    let qa = delegation("qa", "tester", 2)
        .with_under(Some(id("dev")))
        .with_reach(vec![], vec![id("tester")], vec![]);
    set_agent_delegation(&alice.node, &acme(), qa).unwrap();
}

fn ids(list: Vec<agency_proto::Id>) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[tokio::test]
async fn a_delegation_that_names_less_than_the_unit_hands_over_the_units_below_it_and_its_agents() {
    let alice = nested_org().await;
    let definition = current(&alice).body;
    let (units, agents) = whole_unit(&definition, &id("dev"));
    assert_eq!(
        (ids(units), ids(agents)),
        (vec!["qa".into()], vec!["scout".into(), "tester".into()])
    );
    let (units, agents) = whole_unit(&definition, &id("qa"));
    assert_eq!((ids(units), ids(agents)), (vec![], vec!["tester".into()]));
    let (units, agents) = whole_unit(&definition, &id("top"));
    assert_eq!(ids(units), vec!["dev", "qa"], "never the unit itself");
    assert_eq!(ids(agents), vec!["scout", "tester"]);
}

#[tokio::test]
async fn taking_a_delegation_away_takes_the_ones_handed_on_from_it_and_no_other() {
    let alice = nested_org().await;
    chain(&alice);
    let doc = remove_delegation(&alice.node, &acme(), &id("qa")).unwrap();
    assert!(delegation_of(&doc.body, &id("qa")).is_none());
    assert!(
        delegation_of(&doc.body, &id("dev")).is_some(),
        "the one above stays"
    );
    chain(&alice);
    let doc = remove_delegation(&alice.node, &acme(), &id("dev")).unwrap();
    assert!(
        doc.body.root.agent_delegations.is_empty(),
        "{:?}",
        doc.body.root.agent_delegations
    );
    let error = remove_delegation(&alice.node, &acme(), &id("dev")).unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound);
}

#[tokio::test]
async fn the_root_cannot_remove_an_agent_that_holds_a_delegation() {
    let alice = nested_org().await;
    chain(&alice);
    let removal = |what: serde_json::Value| serde_json::from_value(what).unwrap();
    for (change, named) in [
        (
            serde_json::json!({ "remove": { "agents": ["scout"] } }),
            "scout",
        ),
        (
            serde_json::json!({ "remove": { "agents": ["tester"] } }),
            "tester",
        ),
    ] {
        let before = current(&alice).body.version;
        let error = reorganize::reorganize(&alice.node, &acme(), &removal(change)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Conflict, "{named}");
        assert!(
            error.message.contains("unit-key-remove"),
            "{}",
            error.message
        );
        assert_eq!(current(&alice).body.version, before, "nothing was signed");
    }
}

#[tokio::test]
async fn a_revoked_grants_key_suspends_the_delegations_it_is_the_key_of_on_the_root_node_only() {
    let alice = nested_org().await;
    chain(&alice);
    let other = AccountKey::from_seed([9; 32]).public();
    assert!(suspend_delegations_of_key(&alice.node, &other)
        .unwrap()
        .is_empty());
    assert!(alice
        .node
        .store()
        .suspended_unit_keys(&acme())
        .unwrap()
        .is_empty());
    let key = AccountKey::from_seed([2; 32]).public();
    let held = suspend_delegations_of_key(&alice.node, &key).unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(
        (
            held[0].unit.as_str(),
            held[0].agent.as_str(),
            held[0].is_suspended
        ),
        ("qa", "tester", true)
    );
    assert_eq!(
        alice.node.store().suspended_unit_keys(&acme()).unwrap(),
        [SuspendedKey::new(id("qa"), key)]
    );
}

#[tokio::test]
async fn a_unit_a_persons_key_holds_is_not_delegated_to_an_agent() {
    let alice = nested_org().await;
    let person = Delegation {
        unit: id("dev"),
        account: id("bob"),
        public_key: AccountKey::from_seed([7; 32]).public(),
        units: 4,
        agents: 4,
    };
    set_delegation(&alice.node, &acme(), person).unwrap();
    let error =
        set_agent_delegation(&alice.node, &acme(), delegation("dev", "scout", 1)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
}

#[tokio::test]
async fn the_holder_is_not_removed_while_other_agents_remain() {
    let alice = nested_org().await;
    let (units, agents) = whole_unit(&current(&alice).body, &id("dev"));
    let dev = delegation("dev", "scout", 1).with_reach(units, agents, vec![]);
    set_agent_delegation(&alice.node, &acme(), dev).unwrap();
    let removal = serde_json::from_value(serde_json::json!({ "remove": { "agents": ["scout"] } }));
    let error = reorganize::reorganize(&alice.node, &acme(), &removal.unwrap()).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "tester is still there");
    assert!(
        error.message.contains("unit-key-remove"),
        "the way out is named: {}",
        error.message
    );
}

#[tokio::test]
async fn a_unit_an_agent_holds_is_not_removed_either() {
    let alice = nested_org().await;
    chain(&alice);
    let change = serde_json::json!({
        "agents": [{ "id": "tester", "label": "Tester", "unit": "dev" }],
        "remove": { "units": ["qa"] }
    });
    let error = reorganize::reorganize(
        &alice.node,
        &acme(),
        &serde_json::from_value(change).unwrap(),
    )
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
    assert!(
        error.message.contains("unit-key-remove"),
        "{}",
        error.message
    );
}

#[tokio::test]
async fn a_unit_key_in_an_org_with_no_sequencer_key_is_refused_with_the_command_that_makes_one() {
    let (alice, _) = common::alice().await;
    let _bob = common::joined_bob(&alice).await;
    common::put_org_in_units(
        &alice,
        serde_json::json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "bob" },
        ]),
        serde_json::json!([{ "id": "scout", "label": "Scout", "unit": "dev" }]),
        &[("alice", "top"), ("bob", "dev")],
        "top",
    );
    let person = Delegation {
        unit: id("dev"),
        account: id("bob"),
        public_key: AccountKey::from_seed([7; 32]).public(),
        units: 4,
        agents: 4,
    };
    let refusals = [
        set_delegation(&alice.node, &acme(), person).unwrap_err(),
        set_agent_delegation(&alice.node, &acme(), delegation("dev", "scout", 1)).unwrap_err(),
    ];
    for error in refusals {
        assert_eq!(error.kind, ErrorKind::Conflict);
        assert!(
            error
                .message
                .contains("run `agency sequencer-key-set --org acme` first"),
            "{}",
            error.message
        );
    }
}
