//! Match a displayed scope to the decision on a real signed unit version.
use super::common::agent_unit::{
    acme, agent_key, current, delegated_with, delegated_without_limits, nested_org,
};
use super::common::{body, id, post, Running};
use super::{read, Action, Level};
use agency_core::{unit_delegations, unit_versions};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::clock::{self, Duration};
use agency_proto::org::SignedOrg;
use agency_proto::org_permissions::{
    PermissionGroup, PermissionRule as Rule, PermissionScope as Scope, PermissionUnit,
};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::signed::Signed;
use agency_proto::{AccountKey, OrgDefinition, Person};
use proptest::prelude::*;

#[path = "delegation.rs"]
mod delegation;

async fn change(root: &Running, subject: &str) -> PermissionGroup {
    let before = current(root);
    let marks = root.node.store().unit_marks(&acme()).unwrap();
    let pending = root.node.store().pending_roots().unwrap();
    let signed = root.sequencer_keys.signed();
    let answer = read(root, subject).await;
    assert_eq!(current(root), before);
    assert_eq!(root.node.store().unit_marks(&acme()).unwrap(), marks);
    assert_eq!(root.node.store().pending_roots().unwrap(), pending);
    assert_eq!(root.sequencer_keys.signed(), signed);
    answer.groups[2].clone()
}

fn level(page: &PermissionGroup, action: Action, count: u32) -> Level {
    let matches: Vec<_> = page
        .lines
        .iter()
        .filter(|line| {
            line.action == action
                && match line.scope {
                    Scope::Removals {
                        minimum, maximum, ..
                    } => count >= minimum && count <= maximum,
                    _ => true,
                }
        })
        .collect();
    assert_eq!(matches.len(), 1, "{action:?} {count}");
    matches[0].level
}

fn agent_version(root: &Running, edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let mut next = OrgDefinition::successor_of(&current(root), root.node.now_text());
    edit(&mut next);
    Signed::sign_agent_unit(next, id("dev"), id("scout"), None, &agent_key()).unwrap()
}

async fn submit(root: &Running, doc: SignedOrg, expected: Level, status: u16) {
    let before = current(root);
    let marks = root.node.store().unit_marks(&acme()).unwrap().len();
    let pending = root.node.store().pending_roots().unwrap().len();
    let path = "/fed/v1/orgs/acme/unit-versions";
    let (got, _) = body(
        post(root, path, &serde_json::to_value(&doc).unwrap())
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(got.as_u16(), status);
    assert_eq!(
        current(root).body.version,
        before.body.version + u64::from(expected == Level::Can)
    );
    assert_eq!(
        root.node.store().unit_marks(&acme()).unwrap().len(),
        marks + usize::from(expected == Level::Can)
    );
    assert_eq!(
        root.node.store().pending_roots().unwrap().len(),
        pending + usize::from(expected == Level::NeedsApproval)
    );
}

fn add_agents(next: &mut OrgDefinition) {
    let mut agents = next.agents().to_vec();
    for name in ["one", "two", "three", "four"] {
        agents.push(Agent::new(id(name), name, Some(id("dev"))).with_added_by(Some(id("scout"))));
    }
    *next = next.clone().with_agents(agents);
}

fn remove(next: &mut OrgDefinition, count: usize) {
    let mut agents = next.agents().to_vec();
    let mut retired = next.retired_agents().to_vec();
    retired.extend(agents.drain(1..=count).map(|a| a.id));
    *next = next
        .clone()
        .with_agents(agents)
        .with_retired_agents(retired);
}

fn arm(next: &mut OrgDefinition) {
    let person = Person::new(
        id("worker"),
        "Worker",
        id("worker"),
        AccountKey::from_seed([73; 32]).public(),
    );
    next.people.push(next.person_in(person, Some(id("dev"))));
}

async fn compare(per_version: u32, per_hour: u32, count: u32, arms: bool) {
    let root = delegated_with(5, per_version, per_hour).await;
    let first = change(&root, "agent/scout").await;
    assert_eq!(first.lines.len(), 3);
    assert!(!first
        .lines
        .iter()
        .any(|l| l.action == Action::RemoveWithinReach));
    submit(
        &root,
        agent_version(&root, add_agents),
        level(&first, Action::EditWithinReach, 0),
        200,
    )
    .await;
    let actual = change(&root, "agent/scout").await;
    let [PermissionUnit::AgentKey {
        agents,
        whole_subtree,
        units,
        ..
    }] = actual.units.as_deref().unwrap()
    else {
        panic!()
    };
    assert!(!whole_subtree);
    assert!(units.is_empty());
    assert_eq!(agents, &[id("one"), id("two"), id("three"), id("four")]);
    let action = if arms {
        Action::ArmUnitChange
    } else {
        Action::RemoveWithinReach
    };
    let signed = agent_version(&root, |next| {
        remove(next, count as usize);
        if arms {
            arm(next);
        }
    });
    let status = if arms || count > per_version.min(per_hour) {
        202
    } else {
        200
    };
    submit(&root, signed, level(&actual, action, count), status).await;
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn removal_ranges_match_the_signed_handler_for_a_whole_version(
        version in 0u32..5, hour in 0u32..5, count in 1u32..5, arms in any::<bool>()
    ) {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
            .block_on(compare(version, hour, count, arms));
    }
}

#[tokio::test]
async fn the_hours_count_resets_after_its_last_second() {
    let root = delegated_with(10, 2, 3).await;
    submit(&root, agent_version(&root, add_agents), Level::Can, 200).await;
    for (count, status) in [(2, 200), (1, 200), (1, 202)] {
        let group = change(&root, "agent/scout").await;
        let decision = level(&group, Action::RemoveWithinReach, count);
        let version = agent_version(&root, |next| remove(next, count as usize));
        submit(&root, version, decision, status).await;
    }
    root.clock.advance(Duration::hours(1));
    let last = change(&root, "agent/scout").await;
    assert_eq!(
        level(&last, Action::RemoveWithinReach, 1),
        Level::NeedsApproval
    );
    root.clock.advance(Duration::seconds(1));
    let free = change(&root, "agent/scout").await;
    let signed = agent_version(&root, |next| remove(next, 1));
    submit(
        &root,
        signed,
        level(&free, Action::RemoveWithinReach, 1),
        200,
    )
    .await;
}

#[tokio::test]
async fn no_mark_capacity_prevents_a_mark_but_never_blocks_a_hold() {
    let root = delegated_with(1, 2, 2).await;
    submit(&root, agent_version(&root, add_agents), Level::Can, 200).await;
    let page = change(&root, "agent/scout").await;
    let signed = agent_version(&root, |next| remove(next, 1));
    submit(
        &root,
        signed,
        level(&page, Action::RemoveWithinReach, 1),
        429,
    )
    .await;
    submit(
        &root,
        agent_version(&root, arm),
        level(&page, Action::ArmUnitChange, 0),
        202,
    )
    .await;
}

#[tokio::test]
async fn asking_for_a_read_never_spends_the_last_request() {
    let root = delegated_without_limits().await;
    let stale = agent_version(&root, add_agents);
    root.clock.advance(Duration::hours(1));
    for _ in 1..unit_versions::REQUESTS_PER_HOUR {
        let error = unit_versions::mark(&root.node, &acme(), stale.clone()).unwrap_err();
        assert_eq!(error.kind, agency_core::ErrorKind::BadRequest);
    }
    let last = change(&root, "agent/scout").await;
    assert_eq!(level(&last, Action::EditWithinReach, 0), Level::Can);
    submit(
        &root,
        agent_version(&root, add_agents),
        level(&last, Action::EditWithinReach, 0),
        200,
    )
    .await;
    let spent = change(&root, "agent/scout").await;
    assert_eq!(spent.lines.len(), 1);
    assert_eq!(spent.lines[0].rule, Rule::RequestLimit);
    submit(
        &root,
        agent_version(&root, arm),
        level(&spent, Action::SignUnitVersion, 0),
        429,
    )
    .await;
}

#[tokio::test]
async fn a_read_does_not_release_a_join_after_its_wait_expired() {
    use super::common::{memory_runtime, node};
    use agency_core::invites::{invite, join, Joined};
    use agency_proto::root_change::PENDING_ROOT_DAYS;
    let root = delegated_with(10, 2, 3).await;
    root.root_keys.ask_presence(true);
    let page = change(&root, "person/alice").await;
    assert_eq!(level(&page, Action::InviteMember, 0), Level::Can);
    let link = invite(&root.node, &acme(), None, agency_proto::Role::Member).unwrap();
    let joiner = node("worker", memory_runtime().0).await;
    assert!(matches!(
        join(&joiner.node, &link, |_| true).await.unwrap(),
        Joined::Waiting(_)
    ));
    root.clock.advance(Duration::days(PENDING_ROOT_DAYS + 1));
    assert_eq!(root.node.store().pending_roots().unwrap().len(), 1);
    let digest = agency_proto::invite::code_digest(
        &agency_proto::invite::Invite::parse(&link).unwrap().code,
    );
    let reserved = || {
        root.node
            .store()
            .load_invite(&digest)
            .unwrap()
            .unwrap()
            .used_by
            .is_some()
    };
    assert!(reserved());
    let page = change(&root, "agent/scout").await;
    assert!(reserved());
    assert_eq!(level(&page, Action::ArmUnitChange, 0), Level::NeedsApproval);
    assert!(agency_core::pending_root::waiting(&root.node)
        .unwrap()
        .is_empty());
    assert!(!reserved());
}

#[tokio::test]
async fn only_the_writer_checks_sequencer_key_material() {
    use agency_core::ports::SequencerKeys;
    let root = delegated_without_limits().await;
    let named = current(&root).body.root.sequencer.unwrap();
    root.sequencer_keys
        .set_unreadable(Some("interaction is not allowed"));
    let page = change(&root, "agent/scout").await;
    assert_eq!(level(&page, Action::EditWithinReach, 0), Level::Can);
    submit(&root, agent_version(&root, add_agents), Level::Cannot, 500).await;
    root.sequencer_keys.remove(&acme(), &named).unwrap();
    assert!(change(&root, "agent/scout").await.lines.is_empty());
}

#[tokio::test]
async fn a_saved_answer_cannot_sidestep_a_waiting_recovery() {
    use agency_core::recovery;
    let root = delegated_without_limits().await;
    let words = AccountKey::from_seed([59; 32]);
    recovery::add(&root.node, &acme(), words.public()).unwrap();
    let saved = change(&root, "agent/scout").await;
    assert_eq!(level(&saved, Action::EditWithinReach, 0), Level::Can);
    recovery::start(&root.node, &acme(), &words, recovery::Recovering::RootKey)
        .await
        .unwrap();
    let page = change(&root, "agent/scout").await;
    assert_eq!(page.lines[0].rule, Rule::PendingRecovery);
    submit(
        &root,
        agent_version(&root, add_agents),
        level(&page, Action::SignUnitVersion, 0),
        400,
    )
    .await;
}

#[tokio::test]
async fn only_reached_seats_count_and_the_owner_holds_a_batch_over_the_limit() {
    use agency_proto::seat::Seat;
    let root = delegated_with(5, 1, 5).await;
    let add = agent_version(&root, |next| {
        for label in ["chair", "desk"] {
            let seat = Seat::new(id(label), label);
            next.seats.push(next.seat_in(seat, Some(id("dev"))));
        }
    });
    submit(&root, add, Level::Can, 200).await;
    let page = change(&root, "agent/scout").await;
    let [PermissionUnit::AgentKey {
        removable_seats, ..
    }] = page.units.as_deref().unwrap()
    else {
        panic!()
    };
    assert_eq!(removable_seats, &[id("chair"), id("desk")]);
    assert_eq!(level(&page, Action::RemoveWithinReach, 1), Level::Can);
    let drop_both = agent_version(&root, |next| next.seats.clear());
    submit(
        &root,
        drop_both,
        level(&page, Action::RemoveWithinReach, 2),
        202,
    )
    .await;
}

#[tokio::test]
async fn a_held_agent_version_is_never_a_device_approval() {
    let root = delegated_without_limits().await;
    submit(&root, agent_version(&root, arm), Level::NeedsApproval, 202).await;
    agency_core::held_approvals::set(&root.node, &acme(), true).unwrap();
    let group = &read(&root, "person/alice").await.groups[3];
    assert_eq!(level(group, Action::ApproveHeldUnit, 0), Level::Cannot);
    let waiting = root.node.store().pending_roots().unwrap();
    let error =
        agency_core::held_approvals::terms(&root.node, &acme(), &waiting[0].id).unwrap_err();
    assert_eq!(error.kind, agency_core::ErrorKind::Forbidden);
    assert_eq!(root.node.store().pending_roots().unwrap(), waiting);
}

#[tokio::test]
async fn a_full_waiting_list_does_not_offer_another_hold() {
    let root = delegated_with(5, 1, 5).await;
    for _ in 0..agency_core::pending_root::MOST_HELD_PER_ACCOUNT {
        submit(&root, agent_version(&root, arm), Level::NeedsApproval, 202).await;
    }
    let page = change(&root, "agent/scout").await;
    assert!(!page
        .lines
        .iter()
        .any(|line| line.action == Action::ArmUnitChange));
    assert_eq!(level(&page, Action::EditWithinReach, 0), Level::Can);
    submit(&root, agent_version(&root, arm), Level::Cannot, 409).await;
}
