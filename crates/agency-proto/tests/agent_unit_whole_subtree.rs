//! A delegation whose reach is the whole subtree, and the lists a removal shortens (agency#4597). The properties:
//! - a delegation with `wholeSubtree` reaches, in each version, every unit below its unit and every agent in it or
//!   below, so what the root adds or moves in later is in reach with no new delegation, and what leaves the subtree is
//!   out of it;
//! - a version that removes what a delegation's list names takes it out of that list and every other in the same step,
//!   and changes the lists no more: a version of the holder's key may shorten its own list and those above it only by
//!   what it removes, and doing so to a delegation below is no new delegation;
//! - a take-back brings back what a removal of the holder's key took out of a list, with its place in the list.
//!
//! Assumed: the delegation fixture of `agent_unit_key_vectors` (`ops` delegated to `scout`, `night` handed on to
//! `watch`), and `verify_successor`, which runs the definition's rules and the check of the difference.
mod common;

use agency_proto::about::Capability;
use agency_proto::agent_unit_keys::{
    check_agent_change, delegation_of, taken_back, without_removed, AgentDelegation,
};
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::signed::{Kind, Signed};
use common::agent_unit_key_vectors::*;
use common::*;
use proptest::prelude::*;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

/// `ops` delegated to `scout` with the ids listed.
fn listed() -> SignedOrg {
    static LISTED: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    LISTED
        .get_or_init(|| agent_delegated(&root(), &genesis(&root())))
        .clone()
}

/// `ops` delegated to `scout` with the whole subtree.
fn whole() -> SignedOrg {
    static WHOLE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    WHOLE
        .get_or_init(|| whole_delegated(&root(), &listed()))
        .clone()
}

fn root_after(current: &SignedOrg, edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(current, AT.into());
    edit(&mut body);
    Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap()
}

fn taken_root(current: &SignedOrg, edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let next = root_after(current, edit);
    if let Err(error) = verify_successor(current, &next) {
        panic!("the root's version is refused: {error}");
    }
    next
}

fn agent_in(body: &mut OrgDefinition, agent: &str, unit: &str) {
    let mut agents = body.agents().to_vec();
    agents.push(Agent::new(id(agent), agent, Some(id(unit))));
    *body = body.clone().with_agents(agents);
}

fn unit_under(body: &mut OrgDefinition, unit: &str, parent: &str) {
    body.units_mut()
        .push(OrgUnit::new(id(unit), unit).with_parent(Some(id(parent))));
}

/// `body` without the agents `gone`, their ids retired and taken out of every list, as a version of the holder writes it.
fn remove_agents(body: &mut OrgDefinition, gone: &[agency_proto::Id]) {
    let kept: Vec<Agent> = body
        .agents()
        .iter()
        .filter(|one| !gone.contains(&one.id))
        .cloned()
        .collect();
    let mut retired = body.retired_agents().to_vec();
    retired.extend(gone.iter().cloned());
    let before = body.clone();
    *body = without_removed(
        &before,
        body.clone().with_agents(kept).with_retired_agents(retired),
    );
}

fn move_agent(body: &mut OrgDefinition, agent: &str, unit: &str) {
    let agents = body
        .agents()
        .iter()
        .map(|one| {
            let mut one = one.clone();
            if one.id == id(agent) {
                one.unit = Some(id(unit));
            }
            one
        })
        .collect();
    *body = body.clone().with_agents(agents);
}

fn holder(
    current: &SignedOrg,
    edit: impl FnOnce(&mut OrgDefinition),
) -> Result<Succession, String> {
    verify_successor(current, &agent_signed(current, None, edit))
}

fn as_holder() -> Result<Succession, String> {
    Ok(Succession::AgentUnit { unit: id("ops") })
}

/// The root's version after `current` that adds the unit `late` below `ops` and the agent `runner` in it.
fn grown(current: &SignedOrg) -> SignedOrg {
    taken_root(current, |b| {
        unit_under(b, "late", "ops");
        agent_in(b, "runner", "late");
    })
}

#[test]
fn what_the_root_adds_below_later_is_in_the_whole_reach_and_outside_a_list() {
    let after_whole = grown(&whole());
    assert_eq!(
        holder(&after_whole, |b| remove_agents(b, &[id("runner")])),
        as_holder(),
        "an agent added below later is the key's to remove, with no new delegation"
    );
    let rename_late = |b: &mut OrgDefinition| {
        let late = b.units_mut().iter_mut().find(|one| one.id == id("late"));
        late.expect("the root added it").label = "Later".into();
    };
    assert_eq!(
        holder(&after_whole, rename_late),
        as_holder(),
        "a unit added below later is the key's to rename"
    );
    assert!(holder(&grown(&listed()), rename_late).is_err());
    let after_listed = grown(&listed());
    assert!(
        holder(&after_listed, |b| remove_agents(b, &[id("runner")])).is_err(),
        "a listed reach keeps its list: what the root adds later is outside it"
    );
}

#[test]
fn what_leaves_the_subtree_leaves_the_whole_reach() {
    let after_whole = grown(&whole());
    assert!(
        holder(&after_whole, |b| move_agent(b, "runner", "dev")).is_err(),
        "the holder moves no agent out of the subtree"
    );
    let moved_out = taken_root(&after_whole, |b| move_agent(b, "runner", "dev"));
    assert!(
        holder(&moved_out, |b| remove_agents(b, &[id("runner")])).is_err(),
        "an agent the root moved out is outside the reach"
    );
    let moved_in = taken_root(&whole(), |b| agent_in(b, "lead2", "dev"));
    let moved_in = taken_root(&moved_in, |b| move_agent(b, "lead2", "night"));
    assert_eq!(
        holder(&moved_in, |b| remove_agents(b, &[id("lead2")])),
        as_holder(),
        "an agent the root moved in is inside it"
    );
}

#[test]
fn the_root_removes_what_the_whole_reach_holds_with_no_new_delegation() {
    let after_whole = grown(&whole());
    let removed = taken_root(&after_whole, |b| {
        remove_agents(b, &[id("runner")]);
        b.units_mut().retain(|one| one.id != id("late"));
    });
    assert_eq!(
        delegation_of(&removed.body, &id("ops")),
        delegation_of(&after_whole.body, &id("ops"))
    );
}

#[test]
fn a_whole_reach_names_no_unit_or_agent_and_uses_its_capability() {
    let mut both = scout_whole_delegation();
    both.agents = vec![id("scout")];
    let refused = verify_successor(
        &listed(),
        &root_after(&listed(), |b| {
            b.root.agent_delegations = vec![both, watch_delegation()]
        }),
    );
    assert!(refused.unwrap_err().contains("beside the whole subtree"));
    let uses = |doc: &SignedOrg| {
        Capability::used_by(&doc.body).contains(&Capability::AgentUnitWholeSubtree)
    };
    assert!(uses(&whole()));
    assert!(!uses(&listed()));
}

#[test]
fn a_whole_delegation_handed_on_from_a_listed_one_stays_inside_the_list_as_the_subtree_grows() {
    let whole_watch = AgentDelegation::new(id("night"), id("watch"), watch_key().public())
        .with_until(Some(UNTIL.into()))
        .with_under(Some(id("ops")))
        .with_whole_subtree(vec![])
        .with_ceiling(50)
        .with_limits(2, 20, 1, 2);
    let handed_on = taken_root(&listed(), |b| {
        b.root.agent_delegations = vec![scout_delegation(), whole_watch.clone()]
    });
    let wider = root_after(&handed_on, |b| agent_in(b, "owl", "night"));
    assert!(
        verify_successor(&handed_on, &wider)
            .unwrap_err()
            .contains("wider"),
        "an agent below the one handed on that the list above does not name"
    );
    let under_whole = taken_root(&whole(), |b| {
        b.root.agent_delegations = vec![scout_whole_delegation(), whole_watch]
    });
    taken_root(&under_whole, |b| agent_in(b, "owl", "night"));
}

#[test]
fn a_removal_takes_what_it_removes_out_of_the_lists_and_no_more() {
    let vendor_gone = |b: &mut OrgDefinition| b.externals.retain(|one| one.id != id("vendor"));
    assert!(
        holder(&listed(), vendor_gone).is_err(),
        "a list that still names what is gone"
    );
    let mut stale = OrgDefinition::successor_of(&listed(), AT.into());
    vendor_gone(&mut stale);
    assert!(
        check_agent_change(&listed().body, &stale, &scout_delegation()).is_err(),
        "the check of the difference refuses it too, not only the rules of the definition"
    );
    assert_eq!(holder(&listed(), remove_vendor), as_holder());
    assert!(
        holder(&listed(), |b| {
            remove_vendor(b);
            b.root.agent_delegations[0]
                .agents
                .retain(|one| one != &id("watch"));
        })
        .is_err(),
        "the holder narrows its own list by nothing but what it removes"
    );
}

#[test]
fn a_removal_that_shortens_a_list_below_is_no_new_delegation() {
    let named = taken_root(&listed(), |b| {
        agent_in(b, "owl", "night");
        b.root.agent_delegations[0].agents.push(id("owl"));
        b.root.agent_delegations[1].agents.push(id("owl"));
    });
    let next = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut body = OrgDefinition::successor_of(&named, AT.into());
        edit(&mut body);
        check_agent_change(
            &named.body,
            &body,
            &delegation_of(&named.body, &id("ops")).unwrap().clone(),
        )
    };
    let removed = next(&|b| remove_agents(b, &[id("owl")])).unwrap();
    assert!(removed.arming.is_empty(), "{:?}", removed.arming);
    assert_eq!(removed.removals, 1);
    let narrowed = next(&|b| {
        b.root.agent_delegations[1]
            .agents
            .retain(|one| one != &id("owl"))
    })
    .unwrap();
    assert!(
        !narrowed.arming.is_empty(),
        "a list below changed with nothing removed is a delegation set"
    );
}

#[test]
fn a_take_back_puts_back_what_a_removal_took_out_of_a_list() {
    let removed = agent_signed(&listed(), None, remove_vendor);
    assert_eq!(verify_successor(&listed(), &removed), as_holder());
    let d = delegation_of(&removed.body, &id("ops")).unwrap().clone();
    assert!(!d.externals.contains(&id("vendor")));
    let restored = taken_back(
        removed.body.clone(),
        &listed().body,
        std::slice::from_ref(&removed),
        &d,
    );
    assert!(restored.externals.iter().any(|one| one.id == id("vendor")));
    assert_eq!(
        delegation_of(&restored, &id("ops")).map(|one| &one.externals),
        Some(&vec![id("vendor")])
    );
    restored.validate().unwrap();
}

/// A subtree grown below `ops` by the root: each unit's parent is `ops` or a unit made before it, and each agent is in
/// one of them.
fn tree() -> impl Strategy<Value = (Vec<usize>, Vec<usize>)> {
    (1usize..=5).prop_flat_map(|units| {
        let parents: Vec<BoxedStrategy<usize>> = (0..units).map(|n| (0..=n).boxed()).collect();
        (parents, proptest::collection::vec(0..units, 0..=6))
    })
}

fn grown_tree(current: &SignedOrg, parents: &[usize], agents: &[usize]) -> SignedOrg {
    taken_root(current, |b| {
        for (n, parent) in parents.iter().enumerate() {
            let parent = if *parent == 0 {
                "ops".to_owned()
            } else {
                format!("u{}", parent - 1)
            };
            unit_under(b, &format!("u{n}"), &parent);
        }
        for (n, unit) in agents.iter().enumerate() {
            agent_in(b, &format!("a{n}"), &format!("u{unit}"));
        }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]
    #[test]
    fn a_whole_reach_is_the_subtree_of_the_version_and_a_list_is_what_it_names(
        (parents, agents) in tree(),
        removing in proptest::collection::vec(any::<bool>(), 6),
        moves_out in any::<bool>(),
    ) {
        let gone: Vec<agency_proto::Id> = (0..agents.len())
            .filter(|n| removing[*n])
            .map(|n| id(&format!("a{n}")))
            .collect();
        let edit = |b: &mut OrgDefinition| {
            remove_agents(b, &gone);
            if moves_out && !agents.is_empty() && !removing[0] {
                move_agent(b, "a0", "dev");
            }
        };
        let is_moved_out = moves_out && !agents.is_empty() && !removing[0];
        let after_whole = grown_tree(&whole(), &parents, &agents);
        prop_assert_eq!(holder(&after_whole, edit).is_ok(), !is_moved_out);
        let after_listed = grown_tree(&listed(), &parents, &agents);
        let is_anything = !gone.is_empty() || is_moved_out;
        prop_assert_eq!(holder(&after_listed, edit).is_ok(), !is_anything);
    }
}

#[test]
fn setting_the_reach_again_replaces_the_one_before() {
    let key = scout_key().public();
    let named = AgentDelegation::new(id("ops"), id("scout"), key.clone())
        .with_whole_subtree(vec![id("vendor")])
        .with_reach(vec![id("night")], vec![id("watch")], vec![]);
    assert_eq!(
        (
            named.whole_subtree,
            named.units,
            named.agents,
            named.externals
        ),
        (false, vec![id("night")], vec![id("watch")], vec![]),
        "a reach named after the whole subtree no longer reaches the whole subtree"
    );
    let whole = AgentDelegation::new(id("ops"), id("scout"), key)
        .with_reach(vec![id("night")], vec![id("watch")], vec![id("vendor")])
        .with_whole_subtree(vec![]);
    assert_eq!(
        (
            whole.whole_subtree,
            whole.units,
            whole.agents,
            whole.externals
        ),
        (true, vec![], vec![], vec![]),
        "the whole subtree after a named reach keeps none of its lists"
    );
}
