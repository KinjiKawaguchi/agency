//! The delegation chain, subtree and budget.
use super::*;

#[tokio::test]
async fn budget_total_and_existing_units_follow_the_grant() {
    let root = nested_org().await;
    let grant = AgentDelegation::new(id("dev"), id("scout"), agent_key().public())
        .with_whole_subtree(vec![])
        .with_ceiling(5);
    unit_delegations::set_agent_delegation(&root.node, &acme(), grant).unwrap();
    for (usd, status) in [(4, 200), (5, 200), (6, 400)] {
        let page = change(&root, "agent/scout").await;
        let [PermissionUnit::AgentKey {
            units,
            agents,
            whole_subtree,
            weekly_budget_limit_usd: limit,
            ..
        }] = page.units.as_deref().unwrap()
        else {
            panic!()
        };
        assert!(*whole_subtree);
        assert_eq!(units, &[id("qa")]);
        assert_eq!(agents, &[id("tester")]);
        assert_eq!(*limit, 5);
        let action = if u64::from(usd) > *limit {
            Action::ExceedBudgetLimit
        } else {
            Action::SetWeeklyBudget
        };
        let version = agent_version(&root, |body| {
            let qa = body
                .units_mut()
                .iter_mut()
                .find(|one| one.id == id("qa"))
                .unwrap();
            *qa = qa.clone().with_weekly_budget_usd(Some(usd));
        });
        submit(&root, version, level(&page, action, 0), status).await;
    }
}

fn hand_on(root: &Running) -> (AccountKey, String) {
    let end = clock::format(root.node.now() + Duration::hours(1));
    let dev = AgentDelegation::new(id("dev"), id("scout"), agent_key().public())
        .with_until(Some(end.clone()))
        .with_reach(vec![id("qa")], vec![id("scout"), id("tester")], vec![]);
    unit_delegations::set_agent_delegation(&root.node, &acme(), dev).unwrap();
    let key = AccountKey::from_seed([84; 32]);
    let qa = AgentDelegation::new(id("qa"), id("tester"), key.public())
        .with_under(Some(id("dev")))
        .with_until(Some(end.clone()))
        .with_reach(vec![], vec![id("tester")], vec![]);
    unit_delegations::set_agent_delegation(&root.node, &acme(), qa).unwrap();
    (key, end)
}

#[tokio::test]
async fn the_parent_end_and_suspension_apply_to_a_handed_on_unit() {
    let root = nested_org().await;
    let (key, end) = hand_on(&root);
    let version = |name: &str| {
        let mut next = OrgDefinition::successor_of(&current(&root), root.node.now_text());
        next.units_mut().push(
            OrgUnit::new(id(name), name)
                .with_parent(Some(id("qa")))
                .with_added_by(Some(id("tester"))),
        );
        Signed::sign_agent_unit(next, id("qa"), id("tester"), None, &key).unwrap()
    };
    let allowed = change(&root, "agent/tester").await;
    assert_eq!(
        serde_json::to_value(&allowed).unwrap()["units"][0]["until"],
        end
    );
    unit_delegations::suspend(&root.node, &acme(), &id("dev"), true).unwrap();
    let blocked = change(&root, "agent/tester").await;
    assert_eq!(blocked.lines[0].rule, Rule::UnitSuspended);
    submit(
        &root,
        version("tools"),
        level(&blocked, Action::SignUnitVersion, 0),
        403,
    )
    .await;
    unit_delegations::suspend(&root.node, &acme(), &id("dev"), false).unwrap();
    root.clock.advance(Duration::hours(1));
    let edge = change(&root, "agent/tester").await;
    submit(
        &root,
        version("tools"),
        level(&edge, Action::EditWithinReach, 0),
        200,
    )
    .await;
    root.clock.advance(Duration::seconds(1));
    let expired = change(&root, "agent/tester").await;
    assert_eq!(expired.lines[0].rule, Rule::DelegationExpired);
    submit(
        &root,
        version("next"),
        level(&expired, Action::SignUnitVersion, 0),
        400,
    )
    .await;
}

async fn person_grant(root: &Running) -> (AccountKey, PermissionGroup) {
    use agency_proto::unit_keys::Delegation;
    let key = AccountKey::from_seed([19; 32]);
    let grant = Delegation {
        unit: id("dev"),
        account: id("bob"),
        public_key: key.public(),
        units: 2,
        agents: 2,
    };
    unit_delegations::set_delegation(&root.node, &acme(), grant).unwrap();
    let page = change(root, "person/bob").await;
    let [PermissionUnit::PersonKey {
        unit_quota,
        agent_quota,
        departments,
        agents,
        ..
    }] = page.units.as_deref().unwrap()
    else {
        panic!()
    };
    assert_eq!((*unit_quota, *agent_quota), (2, 2));
    assert_eq!(departments, &[id("qa")]);
    assert_eq!(agents, &[id("scout"), id("tester")]);
    assert_eq!(page.lines.len(), 2);
    (key, page)
}

#[tokio::test]
async fn the_account_holding_a_unit_key_has_subtree_quotas_and_no_right_to_rename_the_unit() {
    let root = nested_org().await;
    let (key, page) = person_grant(&root).await;
    let version = |edit: fn(&mut OrgDefinition)| {
        let mut next = OrgDefinition::successor_of(&current(&root), root.node.now_text());
        edit(&mut next);
        Signed::sign_unit(next, id("dev"), id("bob"), &key).unwrap()
    };
    let rename = |next: &mut OrgDefinition| {
        next.units_mut()
            .iter_mut()
            .find(|one| one.id == id("dev"))
            .unwrap()
            .label = "Branch".into();
    };
    submit(
        &root,
        version(rename),
        level(&page, Action::ChangeDelegatedUnit, 0),
        400,
    )
    .await;
    let add = |next: &mut OrgDefinition| {
        next.units_mut()
            .push(OrgUnit::new(id("tools"), "Tools").with_parent(Some(id("dev"))));
    };
    submit(
        &root,
        version(add),
        level(&page, Action::EditSubtree, 0),
        200,
    )
    .await;
    let extra = |next: &mut OrgDefinition| {
        next.units_mut()
            .push(OrgUnit::new(id("more"), "More").with_parent(Some(id("dev"))));
    };
    submit(&root, version(extra), Level::Cannot, 400).await;
    unit_delegations::remove_delegation(&root.node, &acme(), &id("dev")).unwrap();
    assert!(change(&root, "person/bob").await.lines.is_empty());
    submit(&root, version(add), Level::Cannot, 404).await;
}

#[tokio::test]
async fn a_named_reach_excludes_the_holder_and_an_unnamed_department() {
    let root = nested_org().await;
    let d = AgentDelegation::new(id("dev"), id("scout"), agent_key().public()).with_reach(
        vec![],
        vec![id("scout")],
        vec![],
    );
    unit_delegations::set_agent_delegation(&root.node, &acme(), d).unwrap();
    let page = change(&root, "agent/scout").await;
    let [PermissionUnit::AgentKey {
        units,
        agents,
        additional_units,
        additional_agents,
        ..
    }] = page.units.as_deref().unwrap()
    else {
        panic!()
    };
    assert!(units.is_empty() && agents.is_empty());
    assert_eq!((*additional_units, *additional_agents), (50, 200));
    assert!(!page.lines.iter().any(|line| matches!(
        line.action,
        Action::SetWeeklyBudget | Action::ExceedBudgetLimit | Action::RemoveWithinReach
    )));
    for unit in ["qa", "dev"] {
        let version = agent_version(&root, |next| {
            next.units_mut()
                .iter_mut()
                .find(|one| one.id == id(unit))
                .unwrap()
                .label = "Branch".into();
        });
        submit(&root, version, Level::Cannot, 400).await;
    }
    assert_eq!(level(&page, Action::ChangeDelegatedUnit, 0), Level::Cannot);
    let version = agent_version(&root, |next| {
        let mut agents = next.agents().to_vec();
        agents
            .iter_mut()
            .find(|one| one.id == id("scout"))
            .unwrap()
            .label = "Branch".into();
        *next = next.clone().with_agents(agents);
    });
    submit(&root, version, Level::Cannot, 400).await;
}

#[tokio::test]
async fn lowering_a_ceiling_does_not_force_a_budget_cut_in_one_version() {
    let root = nested_org().await;
    let grant = AgentDelegation::new(id("dev"), id("scout"), agent_key().public())
        .with_whole_subtree(vec![]);
    let set_ceiling = |usd| {
        unit_delegations::set_agent_delegation(
            &root.node,
            &acme(),
            grant.clone().with_ceiling(usd),
        )
        .unwrap();
    };
    let set = |usd| {
        agent_version(&root, |body| {
            let qa = body
                .units_mut()
                .iter_mut()
                .find(|one| one.id == id("qa"))
                .unwrap();
            *qa = qa.clone().with_weekly_budget_usd(Some(usd));
        })
    };
    set_ceiling(10);
    submit(&root, set(9), Level::Can, 200).await;
    set_ceiling(5);
    let page = change(&root, "agent/scout").await;
    let [PermissionUnit::AgentKey {
        weekly_budget_ceiling_usd: ceiling,
        weekly_budget_limit_usd: limit,
        ..
    }] = page.units.as_deref().unwrap()
    else {
        panic!()
    };
    assert_eq!((*ceiling, *limit), (5, 9));
    submit(
        &root,
        set(10),
        level(&page, Action::ExceedBudgetLimit, 0),
        400,
    )
    .await;
    submit(&root, set(8), level(&page, Action::SetWeeklyBudget, 0), 200).await;
}
