//! An agent-held delegation (agency#2024), for the vectors and the tests: the org in units of `org_vectors` with a unit
//! `ops` that has the agent `scout`, delegated to `scout`'s key, and the versions that key signs.
use super::org_vectors::{org_in_units, org_moved_to_units};
use super::*;
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::org::Person;
use agency_proto::org::Succession;
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::seat::External;
use agency_proto::unit_keys::mark;

pub fn scout_key() -> AccountKey {
    AccountKey::from_seed([0x41; 32])
}

pub fn agent_sequencer() -> AccountKey {
    AccountKey::from_seed([0x42; 32])
}

pub const UNTIL: &str = "2027-01-31T12:00:00Z";

/// The delegation of `ops` to `scout` that `delegated` writes: the agent `scout` in its reach, a budget ceiling of 100
/// dollars, 5 versions an hour, 50 a day, at most 2 removals in a version and 4 in an hour.
pub fn scout_delegation() -> AgentDelegation {
    AgentDelegation::new(id("ops"), id("scout"), scout_key().public())
        .with_until(Some(UNTIL.into()))
        .with_reach(
            vec![id("night")],
            vec![id("scout"), id("watch")],
            vec![id("vendor")],
        )
        .with_ceiling(100)
        .with_limits(5, 50, 2, 4)
}

/// The delegation of `night` to `watch` that `ops`'s holder handed on: the agent `watch` only, within the one above.
pub fn watch_delegation() -> AgentDelegation {
    AgentDelegation::new(id("night"), id("watch"), watch_key().public())
        .with_until(Some(UNTIL.into()))
        .with_under(Some(id("ops")))
        .with_reach(vec![], vec![id("watch")], vec![])
        .with_ceiling(50)
        .with_limits(2, 20, 1, 2)
}

pub fn watch_key() -> AccountKey {
    AccountKey::from_seed([0x44; 32])
}

/// The org in units, with a unit `ops` (no node) and the agent `scout` in it, its unit `night` with the agent `watch`,
/// the members `bob` and `cara` (in `dev`) and `erin` (in `ops`), the external party `vendor` (relayed by `bob`), the sequencer key, `ops` delegated to `scout` and `night`
/// handed on to `watch`.
pub fn agent_delegated(root: &AccountKey, org: &SignedOrg) -> SignedOrg {
    let moved = org_moved_to_units(root, org);
    let in_units = org_in_units(root, &moved);
    let mut body = OrgDefinition::successor_of(&in_units, AT.into());
    body.root.sequencer = Some(agent_sequencer().public());
    body.units_mut().push(OrgUnit::new(id("ops"), "Operations"));
    body.units_mut()
        .push(OrgUnit::new(id("night"), "Night").with_parent(Some(id("ops"))));
    let mut agents = body.agents().to_vec();
    agents.push(Agent::new(id("scout"), "Scout", Some(id("ops"))));
    agents.push(Agent::new(id("watch"), "Watch", Some(id("night"))));
    let mut body = body.with_agents(agents);
    let bob = Person::new(
        id("bob"),
        "Bob",
        id("bob"),
        AccountKey::from_seed([0x45; 32]).public(),
    );
    let bob = body.person_in(bob, Some(id("dev")));
    body.people.push(bob);
    let cara = Person::new(
        id("cara"),
        "Cara",
        id("cara"),
        AccountKey::from_seed([0x46; 32]).public(),
    );
    let cara = body.person_in(cara, Some(id("dev")));
    body.people.push(cara);
    let erin = Person::new(
        id("erin"),
        "Erin",
        id("erin"),
        AccountKey::from_seed([0x47; 32]).public(),
    );
    let erin = body.person_in(erin, Some(id("ops")));
    body.people.push(erin);
    body.externals.push(External {
        id: id("vendor"),
        label: "Vendor".into(),
        ask_about: vec![],
        relays: vec![id("bob")],
        added_by: None,
    });
    body.root.agent_delegations = vec![scout_delegation(), watch_delegation()];
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert_eq!(verify_successor(&in_units, &signed), Ok(Succession::Root));
    signed
}

/// The version after `delegated` that `edit` makes, signed by `scout`'s key with `note` and marked by the sequencer key.
pub fn agent_signed(
    delegated: &SignedOrg,
    note: Option<&str>,
    edit: impl FnOnce(&mut OrgDefinition),
) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(delegated, AT.into());
    edit(&mut body);
    agent_signed_body(body, note)
}

pub fn agent_signed_body(body: OrgDefinition, note: Option<&str>) -> SignedOrg {
    let signed = Signed::sign_agent_unit(
        body,
        id("ops"),
        id("scout"),
        note.map(str::to_owned),
        &scout_key(),
    )
    .unwrap();
    mark(signed, &agent_sequencer())
}

/// An agent `helper`, a unit `batch` it works in and an external party `courier`, all in `ops`'s reach and added by
/// `scout`.
pub fn add_helper(body: &mut OrgDefinition) {
    let mut agents = body.agents().to_vec();
    agents.push(
        Agent::new(id("helper"), "Helper", Some(id("batch"))).with_added_by(Some(id("scout"))),
    );
    *body = body.clone().with_agents(agents);
    body.units_mut().push(
        OrgUnit::new(id("batch"), "Batch")
            .with_parent(Some(id("ops")))
            .with_added_by(Some(id("scout"))),
    );
    body.externals.push(External {
        id: id("courier"),
        label: "Courier".into(),
        ask_about: vec![],
        relays: vec![id("erin")],
        added_by: Some(id("scout")),
    });
}

/// The version that takes `helper` away again: its id is retired.
pub fn remove_helper(body: &mut OrgDefinition) {
    let agents: Vec<Agent> = body
        .agents()
        .iter()
        .filter(|one| one.id != id("helper"))
        .cloned()
        .collect();
    body.units_mut().retain(|one| one.id != id("batch"));
    body.externals.retain(|one| one.id != id("courier"));
    let mut retired = body.retired_agents().to_vec();
    retired.push(id("helper"));
    *body = body
        .clone()
        .with_agents(agents)
        .with_retired_agents(retired);
}

/// `night`, a unit in the reach, given a team on `node`.
fn place_night(body: &mut agency_proto::org::OrgDefinition, node: &str) {
    let night = body
        .units_mut()
        .iter_mut()
        .find(|one| one.id == id("night"));
    let night = night.expect("the fixture has the unit night");
    *night = night.clone().with_team(node);
}

/// The vectors: the delegated version, the version `scout`'s key signed (an agent added, with a note), the version after
/// it that removes the agent, a version that sets a team's node in the reach, and a version that adds a member (arming:
/// the owner's version only, so refused here).
pub fn agent_unit_keys_vectors(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let as_vector = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signer": doc.signer, "signature": doc.signature, "unit": doc.unit, "sequence": doc.sequence, "note": doc.note, "digest": doc.digest() });
    let delegated = agent_delegated(root, org);
    let added = agent_signed(&delegated, Some("a helper for the nightly run"), add_helper);
    assert_eq!(
        verify_successor(&delegated, &added),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    let removed = agent_signed(&added, None, remove_helper);
    assert_eq!(
        verify_successor(&added, &removed),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    let node_set = agent_signed(&delegated, None, |body| {
        let night = body
            .units_mut()
            .iter_mut()
            .find(|one| one.id == id("night"));
        let night = night.expect("the fixture has the unit night");
        *night = night.clone().with_team("https://host.example");
    });
    assert_eq!(
        verify_successor(&delegated, &node_set),
        Ok(Succession::AgentUnit { unit: id("ops") }),
        "a team's node in the reach is the key's to set, on a node that runs a team of the org"
    );
    let node_outside = agent_signed(&delegated, None, |body| {
        place_night(body, "https://night.example")
    });
    assert!(
        verify_successor(&delegated, &node_outside)
            .unwrap_err()
            .contains("never does this"),
        "a node that runs no team of the org is the owner's to place"
    );
    let node_near = agent_signed(&delegated, None, |body| {
        place_night(body, "https://host.example:8443")
    });
    assert!(
        verify_successor(&delegated, &node_near)
            .unwrap_err()
            .contains("never does this"),
        "another port is another node"
    );
    let armed = agent_signed(&delegated, None, |body| {
        let key = AccountKey::from_seed([0x43; 32]).public();
        let person = agency_proto::org::Person::new(id("dana"), "Dana", id("dana"), key);
        let person = body.person_in(person, Some(id("ops")));
        body.people.push(person);
    });
    assert!(verify_successor(&delegated, &armed)
        .unwrap_err()
        .contains("never does this"));
    serde_json::json!({
        "agentPublicKey": scout_key().public().encoded(),
        "sequencerPublicKey": agent_sequencer().public().encoded(),
        "delegated": as_vector(&delegated),
        "agentAdded": as_vector(&added),
        "agentRemoved": as_vector(&removed),
        "agentNodeSet": as_vector(&node_set),
        "armingRefused": as_vector(&armed),
        "agentNodeOutsideRefused": as_vector(&node_outside),
        "agentNodeOtherPortRefused": as_vector(&node_near),
    })
}

/// The label fold: what each text folds to, so that every node folds alike.
pub fn label_fold_vectors() -> serde_json::Value {
    let cases = [
        "Owner",
        "0wner",
        "Оwner",
        "ΟWNER",
        "ow ner",
        "Alice",
        "AIice",
        "Ａｌｉｃｅ",
        "scout-2",
        "Scout 2",
        "日本語",
        "ｒｏｏｔ",
        "R00T",
    ];
    let rows: Vec<serde_json::Value> = cases
        .iter()
        .map(|text| serde_json::json!({ "text": text, "folded": agency_proto::label_fold::fold(text) }))
        .collect();
    let table: Vec<String> = agency_proto::label_fold::LOOKALIKES
        .iter()
        .map(|(from, to)| format!("{from}{to}"))
        .collect();
    let spaces: Vec<String> = agency_proto::label_fold::SPACES
        .iter()
        .map(|space| format!("U+{:04X}", u32::from(*space)))
        .collect();
    serde_json::json!({ "lookalikes": table, "spaces": spaces, "folds": rows })
}

/// The vectors of a delegation with no limits on counts (agency#4216): the root's version after `delegated` that leaves
/// out every limit of `ops`'s delegation and sets `night`'s past what a node without `agentUnitLimitsOptional` takes,
/// and a version `scout`'s key signs after it.
pub fn agent_unit_limits_optional_vectors(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let as_vector = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signer": doc.signer, "signature": doc.signature, "unit": doc.unit, "sequence": doc.sequence, "digest": doc.digest() });
    let delegated = agent_delegated(root, org);
    let mut body = OrgDefinition::successor_of(&delegated, AT.into());
    body.root.agent_delegations = vec![
        scout_delegation().with_optional_limits(None, None, None, None),
        watch_delegation().with_limits(31, 201, 51, 101),
    ];
    let unlimited = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert_eq!(
        verify_successor(&delegated, &unlimited),
        Ok(Succession::Root)
    );
    let added = agent_signed(&unlimited, None, add_helper);
    assert_eq!(
        verify_successor(&unlimited, &added),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    serde_json::json!({
        "unlimited": as_vector(&unlimited),
        "agentAdded": as_vector(&added),
    })
}

/// `ops`'s delegation reaching the whole subtree, with `vendor` handed over, and `night` handed on as before.
pub fn scout_whole_delegation() -> AgentDelegation {
    scout_delegation().with_whole_subtree(vec![id("vendor")])
}

/// The root's version after `delegated` that makes `ops`'s delegation reach its whole subtree.
pub fn whole_delegated(root: &AccountKey, delegated: &SignedOrg) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(delegated, AT.into());
    body.root.agent_delegations = vec![scout_whole_delegation(), watch_delegation()];
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert_eq!(verify_successor(delegated, &signed), Ok(Succession::Root));
    signed
}

/// `body` without the external party `vendor`, in every list too: what a version that removes it writes.
pub fn remove_vendor(body: &mut OrgDefinition) {
    let before = body.clone();
    body.externals.retain(|one| one.id != id("vendor"));
    *body = agency_proto::agent_unit_keys::without_removed(&before, body.clone());
}

/// The vectors of a delegation of the whole subtree (agency#4597): the root's version that sets it, the root's version
/// after it that adds the unit `late` below `ops` with the agent `runner`, the version `scout`'s key signs after that
/// renaming `runner` (in reach with no new delegation), and, with the listed reach of `delegated`, a version of
/// `scout`'s key that removes the listed `vendor` and takes it out of the list in the same step.
pub fn agent_unit_whole_subtree_vectors(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let as_vector = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signer": doc.signer, "signature": doc.signature, "unit": doc.unit, "sequence": doc.sequence, "digest": doc.digest() });
    let delegated = agent_delegated(root, org);
    let whole = whole_delegated(root, &delegated);
    let mut body = OrgDefinition::successor_of(&whole, AT.into());
    body.units_mut()
        .push(OrgUnit::new(id("late"), "Late").with_parent(Some(id("ops"))));
    let mut agents = body.agents().to_vec();
    agents.push(Agent::new(id("runner"), "Runner", Some(id("late"))));
    let body = body.with_agents(agents);
    let grown = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert_eq!(verify_successor(&whole, &grown), Ok(Succession::Root));
    let renamed = agent_signed(&grown, None, |body| {
        let agents = body
            .agents()
            .iter()
            .map(|one| {
                let mut one = one.clone();
                if one.id == id("runner") {
                    one.label = "Late runner".into();
                }
                one
            })
            .collect();
        *body = body.clone().with_agents(agents);
    });
    assert_eq!(
        verify_successor(&grown, &renamed),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    let listed_removed = agent_signed(&delegated, None, remove_vendor);
    assert_eq!(
        verify_successor(&delegated, &listed_removed),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    serde_json::json!({
        "whole": as_vector(&whole),
        "grown": as_vector(&grown),
        "agentRenamedLater": as_vector(&renamed),
        "listedRemoved": as_vector(&listed_removed),
    })
}
