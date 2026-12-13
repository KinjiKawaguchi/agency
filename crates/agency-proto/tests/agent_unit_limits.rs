//! The limits on counts of an agent-held delegation (agency#4216). The owner decided (12/11) that a delegation carries
//! none unless the one who delegates sets them. The properties:
//! - a delegation with any limits, each left out or set, is taken unless a limit that is set lets no version through
//!   (`perHour` or `perDay` of 0, or `perDay` under `perHour`);
//! - a delegation a node without `agentUnitLimitsOptional` would refuse (a limit left out, or past 30, 200, 50 or
//!   100) uses that capability, so the root's node never writes it while such a node is in the org;
//! - a delegation handed on keeps each limit within the one above, none counting as more than any.
//!
//! Assumed: the delegation fixture of `agent_unit_key_vectors` (`ops` delegated to `scout`, `night` handed on to
//! `watch`), and that `check_before_signing` refuses a version whose capability a node of the org does not list.
mod common;

use agency_proto::about::Capability;
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg};
use common::agent_unit_key_vectors::*;
use common::*;
use proptest::prelude::*;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn base() -> SignedOrg {
    static BASE: std::sync::OnceLock<SignedOrg> = std::sync::OnceLock::new();
    BASE.get_or_init(|| agent_delegated(&root(), &genesis(&root())))
        .clone()
}

fn root_version(edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    edit(&mut body);
    agency_proto::signed::Signed::sign(agency_proto::signed::Kind::Org, body, id("alice"), &root())
        .unwrap()
}

fn refused_root_version(edit: impl FnOnce(&mut OrgDefinition)) -> String {
    verify_successor(&base(), &root_version(edit)).unwrap_err()
}

fn taken_root_version(edit: impl FnOnce(&mut OrgDefinition)) {
    if let Err(error) = verify_successor(&base(), &root_version(edit)) {
        panic!("the root's version is refused: {error}");
    }
}

type Limits = (Option<u32>, Option<u32>, Option<u32>, Option<u32>);

fn limited(
    delegation: AgentDelegation,
    (hour, day, version, removals_hour): Limits,
) -> AgentDelegation {
    delegation.with_optional_limits(hour, day, version, removals_hour)
}

/// The rule a node without `agentUnitLimitsOptional` keeps: every limit set, at least one version an hour, a day not
/// under the hour, and none past 30, 200, 50 and 100.
fn bounded_rule((hour, day, version, removals_hour): Limits) -> bool {
    match (hour, day, version, removals_hour) {
        (Some(hour), Some(day), Some(version), Some(removals_hour)) => {
            (1..=30).contains(&hour)
                && (hour..=200).contains(&day)
                && version <= 50
                && removals_hour <= 100
        }
        _ => false,
    }
}

fn limit() -> impl Strategy<Value = Option<u32>> {
    prop_oneof![
        Just(None),
        (0u32..=3).prop_map(Some),
        (28u32..=32).prop_map(Some),
        (48u32..=52).prop_map(Some),
        (98u32..=102).prop_map(Some),
        (198u32..=202).prop_map(Some),
        any::<u32>().prop_map(Some),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn a_delegation_is_taken_with_any_limits_and_one_an_older_node_refuses_uses_the_capability(
        limits in (limit(), limit(), limit(), limit())
    ) {
        let doc = root_version(|b| b.root.agent_delegations = vec![limited(scout_delegation(), limits)]);
        let (hour, day, _, _) = limits;
        let lets_a_version_through = hour.is_none_or(|hour| hour >= 1)
            && day.is_none_or(|day| day >= hour.unwrap_or(1).max(1));
        let taken = verify_successor(&base(), &doc);
        prop_assert_eq!(taken.is_ok(), lets_a_version_through, "{:?}: {:?}", limits, taken);
        let uses = Capability::used_by(&doc.body).contains(&Capability::AgentUnitLimitsOptional);
        if taken.is_ok() {
            prop_assert_eq!(uses, !bounded_rule(limits), "{:?}", limits);
        }
    }

    #[test]
    fn a_delegation_handed_on_is_taken_exactly_when_each_limit_is_within_the_one_above(
        above in (limit(), limit(), limit(), limit()),
        below in (limit(), limit(), limit(), limit()),
    ) {
        let usable = |(hour, day, _, _): Limits| {
            hour.is_none_or(|hour| hour >= 1) && day.is_none_or(|day| day >= hour.unwrap_or(1).max(1))
        };
        prop_assume!(usable(above) && usable(below));
        let doc = root_version(|b| {
            b.root.agent_delegations = vec![
                limited(scout_delegation(), above),
                limited(watch_delegation(), below),
            ];
        });
        let within = |child: Option<u32>, parent: Option<u32>| {
            parent.is_none_or(|parent| child.is_some_and(|child| child <= parent))
        };
        let is_within = within(below.0, above.0)
            && within(below.1, above.1)
            && within(below.2, above.2)
            && within(below.3, above.3);
        let taken = verify_successor(&base(), &doc);
        prop_assert_eq!(taken.is_ok(), is_within, "{:?} under {:?}: {:?}", below, above, taken);
    }
}

#[test]
fn a_delegation_handed_on_has_no_limit_where_the_one_above_has_none_and_keeps_within_one_it_has() {
    let unlimited = || scout_delegation().with_optional_limits(None, None, None, None);
    taken_root_version(|b| {
        b.root.agent_delegations[0] = unlimited();
        b.root.agent_delegations[1] =
            watch_delegation().with_optional_limits(None, None, None, None);
    });
    taken_root_version(|b| {
        b.root.agent_delegations[0] = unlimited();
        b.root.agent_delegations[1] = watch_delegation().with_limits(500, 5000, 500, 500);
    });
    let each_left_out = [
        (None, Some(20), Some(1), Some(2)),
        (Some(2), None, Some(1), Some(2)),
        (Some(2), Some(20), None, Some(2)),
        (Some(2), Some(20), Some(1), None),
    ];
    for limits in each_left_out {
        let wider = move |b: &mut OrgDefinition| {
            b.root.agent_delegations[1] = limited(watch_delegation(), limits);
        };
        assert!(
            refused_root_version(wider).contains("wider"),
            "no limit under a limit: {limits:?}"
        );
    }
    let past = |b: &mut OrgDefinition| {
        b.root.agent_delegations[1] = watch_delegation().with_limits(2, 20, 3, 2);
    };
    assert!(refused_root_version(past).contains("wider"));
}
