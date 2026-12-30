//! A direct root operation and an approval by a device are distinct powers.
use super::common::agent_unit::{acme, agent_key, current, nested_org};
use super::common::{alice, id, joined_bob, Running};
use super::{read, Action, Level};
use agency_core::{
    held_approvals, kpi_changes, kpis, recovery, targets, unit_delegations, ErrorKind,
};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::org_permissions::{PermissionLine, PermissionScope};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit, MAX_KPIS};
use agency_proto::root_change::RootAnswer;
use agency_proto::target::{Target, TargetValue};
use agency_proto::timestamp::Date;
use agency_proto::AccountKey;

fn metric(name: &str) -> Kpi {
    Kpi {
        id: id(name),
        label: name.into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Count,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }
}

async fn lines(root: &Running) -> Vec<PermissionLine> {
    let before = current(root);
    let waiting = root.node.store().pending_roots().unwrap();
    let signed = root.root_keys.signed();
    let page = read(root, "person/alice").await;
    assert_eq!(current(root), before);
    assert_eq!(root.node.store().pending_roots().unwrap(), waiting);
    assert_eq!(root.root_keys.signed(), signed);
    assert!(page.groups[3].units.is_none());
    page.groups[3].lines.clone()
}

fn only(lines: &[PermissionLine], action: Action) -> &PermissionLine {
    let found: Vec<_> = lines.iter().filter(|line| line.action == action).collect();
    assert_eq!(found.len(), 1, "{action:?}");
    found[0]
}

#[tokio::test]
async fn only_the_root_account_has_direct_actions_and_only_a_first_recovery_key() {
    let (root, _) = alice().await;
    let _member = joined_bob(&root).await;
    assert!(read(&root, "person/bob").await.groups[3].lines.is_empty());
    let before = lines(&root).await;
    assert_eq!(before.len(), 4);
    assert_eq!(only(&before, Action::SetFirstRecoveryKey).level, Level::Can);
    let words = AccountKey::from_seed([37; 32]);
    recovery::add(&root.node, &acme(), words.public()).unwrap();
    let after = lines(&root).await;
    assert_eq!(
        only(&after, Action::SetFirstRecoveryKey).level,
        Level::Cannot
    );
    let error = recovery::add(
        &root.node,
        &acme(),
        AccountKey::from_seed([47; 32]).public(),
    )
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
    recovery::start(&root.node, &acme(), &words, recovery::Recovering::RootKey)
        .await
        .unwrap();
    assert!(lines(&root).await.is_empty());
}

#[tokio::test]
async fn an_existing_kpi_is_editable_but_a_target_blocks_its_removal() {
    let root = nested_org().await;
    let before = lines(&root).await;
    assert_eq!(only(&before, Action::AddKpi).level, Level::Can);
    kpis::add(&root.node, &acme(), metric("visits")).unwrap();
    let page = lines(&root).await;
    let kpi = id("visits");
    let edited = only(&page, Action::ChangeKpi);
    assert_eq!(edited.level, Level::Can);
    assert_eq!(
        edited.scope,
        PermissionScope::Kpi {
            org: acme(),
            kpi: kpi.clone()
        }
    );
    let edit = kpis::Change {
        label: Some("Daily visits".into()),
        ..Default::default()
    };
    kpis::change(&root.node, &acme(), &kpi, edit).unwrap();
    let target = Target::new(
        kpi.clone(),
        TargetValue::parse("50").unwrap(),
        Date::parse("2027-01-31").unwrap(),
    );
    targets::set(&root.node, &acme(), &id("qa"), target).unwrap();
    assert_eq!(
        only(&lines(&root).await, Action::RemoveKpi).level,
        Level::Cannot
    );
    let error = kpis::remove(&root.node, &acme(), &kpi).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
    targets::clear(&root.node, &acme(), &id("qa"), &kpi).unwrap();
    assert_eq!(
        only(&lines(&root).await, Action::RemoveKpi).level,
        Level::Can
    );
    kpis::remove(&root.node, &acme(), &kpi).unwrap();
    assert!(current(&root).body.kpis.is_empty());
}

fn plan(root: &Running) {
    use agency_proto::org::{Allocation, TeamPlan};
    let allocation = Allocation {
        new_feature: 40,
        improvement: 20,
        maintenance: 20,
        debt: 15,
        incident: 5,
    };
    agency_core::departments::plan_team(
        &root.node,
        &acme(),
        &id("app"),
        Some(TeamPlan::new(allocation, 500)),
    )
    .unwrap();
}

#[tokio::test]
async fn a_team_aim_blocks_removal_and_the_last_free_kpi_slot_is_not_reserved() {
    let (root, _) = alice().await;
    agency_core::orgs::amend(&root.node, &acme(), |body| {
        body.kpis = (1..MAX_KPIS).map(|n| metric(&format!("kpi{n}"))).collect();
        Ok(())
    })
    .unwrap();
    let before = lines(&root).await;
    assert_eq!(only(&before, Action::AddKpi).level, Level::Can);
    kpis::add(&root.node, &acme(), metric("visits")).unwrap();
    let full = lines(&root).await;
    assert_eq!(only(&full, Action::AddKpi).level, Level::Cannot);
    assert!(kpis::add(&root.node, &acme(), metric("extra")).is_err());
    plan(&root);
    let team = id("app");
    kpis::aim(&root.node, &acme(), &team, "app#1".into(), &id("visits")).unwrap();
    let page = lines(&root).await;
    let blocked: Vec<_> = page
        .iter()
        .filter(|line| line.action == Action::RemoveKpi && line.level == Level::Cannot)
        .collect();
    assert_eq!(blocked.len(), 1);
    assert_eq!(
        blocked[0].scope,
        PermissionScope::Kpi {
            org: acme(),
            kpi: id("visits")
        }
    );
    assert_eq!(
        kpis::remove(&root.node, &acme(), &id("visits"))
            .unwrap_err()
            .kind,
        ErrorKind::Conflict
    );
}

#[tokio::test]
async fn removing_the_parent_delegation_ends_its_chain() {
    let root = nested_org().await;
    let dev = AgentDelegation::new(id("dev"), id("scout"), agent_key().public()).with_reach(
        vec![id("qa")],
        vec![id("scout"), id("tester")],
        vec![],
    );
    unit_delegations::set_agent_delegation(&root.node, &acme(), dev).unwrap();
    let qa = AgentDelegation::new(
        id("qa"),
        id("tester"),
        AccountKey::from_seed([51; 32]).public(),
    )
    .with_under(Some(id("dev")))
    .with_reach(vec![], vec![id("tester")], vec![]);
    unit_delegations::set_agent_delegation(&root.node, &acme(), qa).unwrap();
    assert!(read(&root, "agent/scout").await.groups[3].lines.is_empty());
    let page = lines(&root).await;
    let found: Vec<_> = page
        .iter()
        .filter(|line| line.action == Action::RemoveDelegation)
        .collect();
    assert_eq!(found.len(), 2);
    assert_eq!(
        found[0].scope,
        PermissionScope::Delegation {
            unit: id("dev"),
            also_removes: vec![id("qa")]
        }
    );
    assert_eq!(
        found[1].scope,
        PermissionScope::Delegation {
            unit: id("qa"),
            also_removes: vec![]
        }
    );
    assert!(found.iter().all(|line| line.level == Level::Can));
    unit_delegations::remove_delegation(&root.node, &acme(), &id("dev")).unwrap();
    assert!(current(&root).body.root.agent_delegations.is_empty());
    assert!(!lines(&root)
        .await
        .iter()
        .any(|line| line.action == Action::RemoveDelegation));
}

#[tokio::test]
async fn a_held_kpi_cannot_be_approved_by_any_device_even_with_approvals_on() {
    let (root, _) = alice().await;
    root.root_keys.ask_presence(true);
    let RootAnswer::Pending(held) =
        kpi_changes::request(&root.node, &acme(), metric("visits")).unwrap()
    else {
        panic!()
    };
    root.root_keys.ask_presence(false);
    held_approvals::set(&root.node, &acme(), true).unwrap();
    let page = lines(&root).await;
    assert_eq!(only(&page, Action::ApproveHeldKpi).level, Level::Cannot);
    let error = held_approvals::terms(&root.node, &acme(), &held.pending).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden);
    assert!(current(&root).body.kpis.is_empty());
    assert!(!serde_json::to_string(&page)
        .unwrap()
        .contains(&held.pending));
}
