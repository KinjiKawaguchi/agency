//! A take-back puts an id back into a delegation's list only when that list named it right before a version of the
//! taken-back key, or of a key below it, removed it, the delegation then having the same agent and key, no later
//! version having it again, and the versions read following each other. A removal by a holder takes the id out of every list, and a take-back of that
//! holder's key puts it back in every list that named it right before, in a delegation beside it too. What the root took
//! out of a list, and what a version the root signed removed, stays out.
//! An id the take-back takes out of the org leaves every list that names it.
//!
//! Assumed: the delegation fixture of `agent_unit_key_vectors` (`ops` delegated to `scout` listing `vendor`, `night`
//! handed on to `watch`), and `verify_successor`, which runs the definition's rules and the check of the difference.
mod common;

use agency_proto::agent_unit_keys::{delegation_of, taken_back, AgentDelegation};
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::signed::{Kind, Signed};
use common::agent_unit_key_vectors::*;
use common::*;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn by_root(current: &SignedOrg, edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(current, AT.into());
    edit(&mut body);
    let next = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(current, &next), Ok(Succession::Root));
    next
}

/// The version of `scout`'s key after `current` that removes `vendor`, taking it out of every list.
fn scout_removes_vendor(current: &SignedOrg) -> SignedOrg {
    let next = agent_signed(current, None, remove_vendor);
    assert_eq!(
        verify_successor(current, &next),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    next
}

/// `vendor` named in the list of `unit`'s delegation in `restored`, and back in the org.
fn relisted(restored: &OrgDefinition, unit: &str) -> (bool, bool) {
    let listed =
        delegation_of(restored, &id(unit)).is_some_and(|one| one.externals.contains(&id("vendor")));
    let is_back = restored.externals.iter().any(|one| one.id == id("vendor"));
    (listed, is_back)
}

#[test]
fn a_take_back_never_relists_what_the_root_took_out_of_the_reach() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let narrowed = by_root(&earlier, |b| b.root.agent_delegations[0].externals.clear());
    let base = by_root(&narrowed, |b| {
        b.externals.retain(|one| one.id != id("vendor"))
    });
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    assert!(
        d.externals.is_empty(),
        "the root left scout no external party"
    );
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        &[narrowed.clone(), base.clone()],
        &d,
    );
    let relisted = delegation_of(&restored, &id("ops")).map(|one| one.externals.clone());
    let is_back = restored.externals.iter().any(|one| one.id == id("vendor"));
    assert_eq!(
        (relisted, is_back),
        (Some(vec![]), false),
        "(scout's external parties after the take-back, whether the root-removed vendor is back)"
    );
}

#[test]
fn a_take_back_relists_what_the_taken_back_key_removed() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let base = scout_removes_vendor(&earlier);
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &d,
    );
    assert_eq!(relisted(&restored, "ops"), (true, true));
    restored.validate().unwrap();
}

#[test]
fn a_take_back_of_another_key_relists_nothing_from_a_removal_this_key_made() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let d = delegation_of(&earlier.body, &id("ops")).unwrap().clone();
    let replaced = AgentDelegation::new(id("ops"), id("scout"), watch_key().public())
        .with_reach(d.units.clone(), d.agents.clone(), vec![])
        .with_ceiling(d.weekly_budget_ceiling_usd);
    let base = scout_removes_vendor(&earlier);
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &replaced,
    );
    assert!(
        !relisted(&restored, "ops").1,
        "a delegation with another key lost nothing to the removal"
    );
    let other_agent = AgentDelegation::new(id("ops"), id("watch"), scout_key().public())
        .with_reach(d.units.clone(), d.agents.clone(), vec![])
        .with_ceiling(d.weekly_budget_ceiling_usd);
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &other_agent,
    );
    assert!(
        !relisted(&restored, "ops").1,
        "a delegation to another agent lost nothing to the removal"
    );
}

#[test]
fn a_take_back_reads_a_removal_only_from_versions_that_follow_each_other() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let renamed = by_root(&earlier, |b| b.label = "Renamed by the root".into());
    let base = scout_removes_vendor(&renamed);
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &d,
    );
    assert_eq!(
        relisted(&restored, "ops"),
        (false, false),
        "with the version between them missing, the removal is not read"
    );
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        &[renamed.clone(), base.clone()],
        &d,
    );
    assert_eq!(relisted(&restored, "ops"), (true, true));
}

#[test]
fn a_take_back_below_relists_nothing_a_key_above_removed() {
    let start = agent_delegated(&root(), &genesis(&root()));
    let earlier = by_root(&start, |b| {
        let night = b
            .root
            .agent_delegations
            .iter_mut()
            .find(|one| one.unit == id("night"))
            .unwrap();
        night.externals = vec![id("vendor")];
    });
    let base = scout_removes_vendor(&earlier);
    let d = delegation_of(&base.body, &id("night")).unwrap().clone();
    assert!(
        d.externals.is_empty(),
        "the removal took vendor out of night's list"
    );
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &d,
    );
    assert_eq!(
        relisted(&restored, "night"),
        (false, false),
        "taking back night does not undo what ops's key removed"
    );
}

#[test]
fn a_take_back_never_relists_what_the_root_removed_while_the_list_named_it() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let base = by_root(&earlier, |b| {
        b.externals.retain(|one| one.id != id("vendor"));
        for one in &mut b.root.agent_delegations {
            one.externals.retain(|x| *x != id("vendor"));
        }
    });
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &d,
    );
    assert_eq!(
        relisted(&restored, "ops"),
        (false, false),
        "a removal the root signed stays out, though the list named it right before"
    );
}

#[test]
fn a_take_back_puts_what_the_key_removed_back_in_a_list_beside_it_too() {
    let start = agent_delegated(&root(), &genesis(&root()));
    let earlier = by_root(&start, |b| {
        b.units_mut().push(OrgUnit::new(id("desk"), "Desk"));
        let mut agents = b.agents().to_vec();
        agents.push(Agent::new(id("clerk"), "Clerk", Some(id("desk"))));
        *b = b.clone().with_agents(agents);
        let clerk_key = AccountKey::from_seed([0x48; 32]).public();
        let desk = AgentDelegation::new(id("desk"), id("clerk"), clerk_key)
            .with_reach(vec![], vec![id("clerk")], vec![id("vendor")])
            .with_ceiling(10);
        b.root.agent_delegations.push(desk);
    });
    let base = scout_removes_vendor(&earlier);
    assert_eq!(
        relisted(&base.body, "desk"),
        (false, false),
        "the removal took vendor out of desk's list"
    );
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &d,
    );
    assert_eq!(relisted(&restored, "ops"), (true, true));
    assert_eq!(
        relisted(&restored, "desk"),
        (true, true),
        "the take-back of scout's key puts vendor back in desk's list too"
    );
    restored.validate().unwrap();
}

#[test]
fn a_take_back_never_relists_what_the_root_added_again_unlisted_and_then_removed() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let vendor = earlier
        .body
        .externals
        .iter()
        .find(|one| one.id == id("vendor"))
        .unwrap()
        .clone();
    let removed = scout_removes_vendor(&earlier);
    let added = by_root(&removed, |b| b.externals.push(vendor.clone()));
    let kept = delegation_of(&added.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        added.body.clone(),
        &earlier.body,
        &[removed.clone(), added.clone()],
        &kept,
    );
    assert!(
        !delegation_of(&restored, &id("ops"))
            .unwrap()
            .externals
            .contains(&id("vendor")),
        "with vendor added again unlisted, the take-back leaves it unlisted"
    );
    let base = by_root(&added, |b| b.externals.retain(|one| one.id != id("vendor")));
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        &[removed.clone(), added.clone(), base.clone()],
        &d,
    );
    assert_eq!(
        relisted(&restored, "ops"),
        (false, false),
        "the root's own removal of vendor, after it added vendor again unlisted, gives scout no more"
    );
}

#[test]
fn a_take_back_puts_back_nothing_lost_before_a_version_it_cannot_read() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let vendor = earlier
        .body
        .externals
        .iter()
        .find(|one| one.id == id("vendor"))
        .unwrap()
        .clone();
    let removed = scout_removes_vendor(&earlier);
    let added = by_root(&removed, |b| b.externals.push(vendor.clone()));
    let base = by_root(&added, |b| b.externals.retain(|one| one.id != id("vendor")));
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        &[removed.clone(), base.clone()],
        &d,
    );
    assert_eq!(
        relisted(&restored, "ops"),
        (false, false),
        "with the root's version that added vendor again missing, the holder's removal is not undone"
    );
}

#[test]
fn what_the_key_removed_stays_lost_through_later_versions_that_do_not_have_it() {
    let earlier = agent_delegated(&root(), &genesis(&root()));
    let removed = scout_removes_vendor(&earlier);
    let base = by_root(&removed, |b| b.label = "Renamed by the root".into());
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        &[removed.clone(), base.clone()],
        &d,
    );
    assert_eq!(relisted(&restored, "ops"), (true, true));
}

/// The re-add case of `vendor`, for a listed agent and a listed unit: the holder's key removes it, the root adds it again
/// unlisted and then removes it, and a take-back gives the holder no more.
fn without(b: &mut OrgDefinition, edit: impl FnOnce(&mut OrgDefinition)) {
    let before = b.clone();
    edit(b);
    *b = agency_proto::agent_unit_keys::without_removed(&before, b.clone());
}

#[test]
fn a_take_back_never_relists_an_agent_the_root_added_again_unlisted_and_then_removed() {
    let start = agent_delegated(&root(), &genesis(&root()));
    let helper = Agent::new(id("helper"), "Helper", Some(id("ops")));
    let with_helper = |b: &mut OrgDefinition| {
        let mut agents = b.agents().to_vec();
        agents.push(helper.clone());
        *b = b.clone().with_agents(agents);
    };
    let no_helper = |b: &mut OrgDefinition| {
        let agents: Vec<_> = b
            .agents()
            .iter()
            .filter(|one| one.id != id("helper"))
            .cloned()
            .collect();
        *b = b.clone().with_agents(agents);
    };
    let earlier = by_root(&start, |b| {
        with_helper(b);
        b.root
            .agent_delegations
            .iter_mut()
            .find(|one| one.unit == id("ops"))
            .unwrap()
            .agents
            .push(id("helper"));
    });
    let removed = agent_signed(&earlier, None, |b| {
        without(b, no_helper);
        let mut retired = b.retired_agents().to_vec();
        retired.push(id("helper"));
        *b = b.clone().with_retired_agents(retired);
    });
    assert_eq!(
        verify_successor(&earlier, &removed),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    let unretired = by_root(&removed, |b| *b = b.clone().with_retired_agents(vec![]));
    let added = by_root(&unretired, with_helper);
    let base = by_root(&added, |b| {
        no_helper(b);
        *b = b.clone().with_retired_agents(vec![id("helper")]);
    });
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        &[removed, unretired, added.clone(), base.clone()],
        &d,
    );
    let listed = delegation_of(&restored, &id("ops"))
        .unwrap()
        .agents
        .contains(&id("helper"));
    let is_back = restored.agents().iter().any(|one| one.id == id("helper"));
    assert_eq!(
        (listed, is_back),
        (false, false),
        "(helper listed for scout, helper back)"
    );
}

#[test]
fn a_take_back_never_relists_a_unit_the_root_added_again_unlisted_and_then_removed() {
    let earlier = by_root(&agent_delegated(&root(), &genesis(&root())), |b| {
        b.units_mut()
            .push(OrgUnit::new(id("spare"), "Spare").with_parent(Some(id("ops"))));
        b.root
            .agent_delegations
            .iter_mut()
            .find(|one| one.unit == id("ops"))
            .unwrap()
            .units
            .push(id("spare"));
    });
    let no_spare = |b: &mut OrgDefinition| b.units_mut().retain(|one| one.id != id("spare"));
    let removed = agent_signed(&earlier, None, |b| without(b, no_spare));
    assert_eq!(
        verify_successor(&earlier, &removed),
        Ok(Succession::AgentUnit { unit: id("ops") })
    );
    let added = by_root(&removed, |b| {
        b.units_mut()
            .push(OrgUnit::new(id("spare"), "Spare").with_parent(Some(id("ops"))))
    });
    let base = by_root(&added, no_spare);
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        &[removed, added.clone(), base.clone()],
        &d,
    );
    let listed = delegation_of(&restored, &id("ops"))
        .unwrap()
        .units
        .contains(&id("spare"));
    let is_back = restored
        .clone()
        .units_mut()
        .iter()
        .any(|one| one.id == id("spare"));
    assert_eq!(
        (listed, is_back),
        (false, false),
        "(spare listed for scout, spare back)"
    );
}

#[test]
fn a_take_back_takes_what_it_removes_out_of_every_list_that_names_it() {
    let start = agent_delegated(&root(), &genesis(&root()));
    let earlier = by_root(&start, |b| {
        b.units_mut().push(OrgUnit::new(id("desk"), "Desk"));
        let mut agents = b.agents().to_vec();
        agents.push(Agent::new(id("clerk"), "Clerk", Some(id("desk"))));
        *b = b.clone().with_agents(agents);
        let clerk_key = AccountKey::from_seed([0x48; 32]).public();
        let desk = AgentDelegation::new(id("desk"), id("clerk"), clerk_key)
            .with_reach(vec![], vec![id("clerk")], vec![])
            .with_ceiling(10);
        b.root.agent_delegations.push(desk);
    });
    let base = by_root(&earlier, |b| {
        let mut supplier = b
            .externals
            .iter()
            .find(|one| one.id == id("vendor"))
            .unwrap()
            .clone();
        supplier.id = id("supplier");
        b.externals.push(supplier);
        for one in &mut b.root.agent_delegations {
            one.externals.push(id("supplier"));
        }
    });
    let d = delegation_of(&base.body, &id("ops")).unwrap().clone();
    let restored = taken_back(
        base.body.clone(),
        &earlier.body,
        std::slice::from_ref(&base),
        &d,
    );
    assert!(
        !restored
            .externals
            .iter()
            .any(|one| one.id == id("supplier")),
        "supplier was not in the org in the earlier version"
    );
    let names_supplier = |unit: &str| {
        delegation_of(&restored, &id(unit)).map(|one| one.externals.contains(&id("supplier")))
    };
    assert_eq!(
        (names_supplier("ops"), names_supplier("desk")),
        (Some(false), Some(false)),
        "the take-back takes supplier out of scout's list and out of desk's list beside it"
    );
    restored.validate().unwrap();
}
