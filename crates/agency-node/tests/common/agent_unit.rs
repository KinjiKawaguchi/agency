//! The org the tests of an agent's unit key start from: alice's org in units, and one unit delegated to an agent.
use super::{id, joined_bob, put_org_in_units, Running};
use agency_core::unit_delegations;
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::clock::{self, Duration};
use agency_proto::org::SignedOrg;
use agency_proto::{AccountKey, Id};
use serde_json::json;

pub fn acme() -> Id {
    id("acme")
}

pub fn agent_key() -> AccountKey {
    AccountKey::from_seed([0x71; 32])
}

pub fn current(running: &Running) -> SignedOrg {
    running.node.store().load_org(&acme()).unwrap().unwrap()
}

/// The units a key of which `running`'s node keeps suspended.
#[allow(dead_code)]
pub fn suspended_units(running: &Running) -> Vec<Id> {
    let kept = running.node.store().suspended_unit_keys(&acme()).unwrap();
    kept.into_iter().map(|one| one.unit).collect()
}

/// alice's org in units, with the unit `dev` and the agent `scout` in it, delegated to scout's key (`per_hour` marks an
/// hour).
pub async fn delegated(per_hour: u32) -> Running {
    delegated_with(per_hour, 0, 0).await
}

/// As `delegated`, with the removals a version and an hour may hold.
pub async fn delegated_with(per_hour: u32, per_version: u32, removals_per_hour: u32) -> Running {
    delegated_pair(per_hour, per_version, removals_per_hour)
        .await
        .0
}

/// As `delegated_with`, and bob's node, which has joined and holds every version of the org.
pub async fn delegated_pair(
    per_hour: u32,
    per_version: u32,
    removals_per_hour: u32,
) -> (Running, Running) {
    delegated_pair_limited(|delegation| {
        delegation.with_limits(per_hour, 50, per_version, removals_per_hour)
    })
    .await
}

/// As `delegated_on_two_nodes`, with a weekly budget ceiling of `ceiling` dollars for the subtree.
pub async fn delegated_with_ceiling(ceiling: u32) -> (Running, Running) {
    delegated_pair_limited(|delegation| delegation.with_limits(5, 50, 0, 10).with_ceiling(ceiling))
        .await
}

/// alice's org delegated as `delegated` does, with no limit on counts at all (agency#4216).
pub async fn delegated_without_limits() -> Running {
    delegated_pair_limited(|delegation| delegation).await.0
}

/// alice's org delegated as `delegated` does, with only these limits of versions an hour and a day (`None`: no limit).
#[allow(dead_code)]
pub async fn delegated_with_rates(
    per_hour: Option<u32>,
    per_day: Option<u32>,
) -> (Running, Running) {
    delegated_pair_limited(|delegation| {
        delegation.with_optional_limits(per_hour, per_day, Some(0), Some(10))
    })
    .await
}

/// As `delegated_pair`, with the limits `limited` gives the delegation.
async fn delegated_pair_limited(
    limited: impl FnOnce(AgentDelegation) -> AgentDelegation,
) -> (Running, Running) {
    let (alice, _) = super::alice().await;
    delegated_over(alice, limited).await
}

/// As `delegated_pair_limited`, over `alice`, as `super::alice` gives it.
pub async fn delegated_over(
    alice: Running,
    limited: impl FnOnce(AgentDelegation) -> AgentDelegation,
) -> (Running, Running) {
    let bob = joined_bob(&alice).await;
    put_org_in_units(
        &alice,
        json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "bob" },
        ]),
        json!([{ "id": "scout", "label": "Scout", "unit": "dev" }]),
        &[("alice", "top"), ("bob", "dev")],
        "top",
    );
    agency_core::unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let until = clock::format(alice.node.now() + Duration::days(30));
    let delegation = limited(
        AgentDelegation::new(id("dev"), id("scout"), agent_key().public())
            .with_until(Some(until))
            .with_reach(vec![], vec![id("scout")], vec![]),
    );
    unit_delegations::set_agent_delegation(&alice.node, &acme(), delegation).unwrap();
    take_from(&alice, &bob).await;
    (alice, bob)
}

/// alice's org in units with the sequencer key and no delegation yet: `top`, `dev` below it (the agent `scout` in it)
/// and `qa` below `dev` (the agent `tester`).
pub async fn nested_org() -> Running {
    let (alice, _) = super::alice().await;
    let _bob = joined_bob(&alice).await;
    put_org_in_units(
        &alice,
        json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "bob" },
            { "id": "qa", "label": "QA", "parent": "dev" },
        ]),
        json!([
            { "id": "scout", "label": "Scout", "unit": "dev" },
            { "id": "tester", "label": "Tester", "unit": "qa" },
        ]),
        &[("alice", "top"), ("bob", "dev")],
        "top",
    );
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    alice
}

/// Gives bob's node every version of alice's org it lacks (the one in units is the test's own: bob's node is given it as
/// it is, and takes the others).
pub async fn take_from(alice: &Running, bob: &Running) {
    let mut version = current(bob).body.version;
    while let Some(doc) = alice
        .node
        .store()
        .load_org_version(&acme(), version + 1)
        .unwrap()
    {
        if doc.body.is_in_units() && !current(bob).body.is_in_units() {
            bob.replace_kept_version(&doc);
        } else {
            agency_core::orgs::receive(&bob.node, doc).await.unwrap();
        }
        version += 1;
    }
}

/// `delegated_pair` with no limit on removals in an hour beyond a version's.
pub async fn delegated_on_two_nodes(
    per_hour: u32,
    removals_per_version: u32,
) -> (Running, Running) {
    delegated_pair(per_hour, removals_per_version, 10).await
}
