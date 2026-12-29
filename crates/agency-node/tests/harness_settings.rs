//! A team's harness is handed the settings the org's definition gives it (agency#4218): once after the node starts,
//! again when a version changes them, and never for a version that changes nothing of them. The node keeps the
//! version the harness applied, or why it did not.
mod common;

use agency_core::harness_settings::{hand_due, Outcome};
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::runtime::{Describe, RuntimeError};
use agency_proto::team_settings::{AGENT_SETTINGS_FEATURE, APPLY_SETTINGS_OP};
use common::{alice, id};

fn describing(ops: &[&str]) -> Describe {
    Describe {
        runtimes: vec!["agency-runtime/1".into()],
        ops: ops.iter().map(|op| (*op).to_owned()).collect(),
        label: "App".into(),
        version: None,
        features: vec![],
    }
}

fn plan(weekly_budget_usd: u32) -> TeamPlan {
    let allocation = Allocation {
        new_feature: 50,
        improvement: 20,
        maintenance: 20,
        debt: 10,
        incident: 0,
    };
    TeamPlan::new(allocation, weekly_budget_usd)
}

#[tokio::test]
async fn a_change_of_a_teams_settings_reaches_its_harness_and_the_node_keeps_the_version_it_applied(
) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().node_writes.description = Some(Ok(describing(&[
        "describe",
        "view",
        "decide",
        APPLY_SETTINGS_OP,
    ])));
    let node = &alice.node;
    let held = || node.store().load_org(&id("acme")).unwrap().unwrap();

    assert!(hand_due(node).await.is_empty());
    let first = held().body.version;
    {
        let state = memory.lock().unwrap();
        assert_eq!(state.settings_handed.len(), 1, "handed once at the start");
        let handed = &state.settings_handed[0];
        assert_eq!(handed.version(), first);
        assert_eq!(handed.settings.owner, id("alice"));
        assert_eq!(handed.settings.plan, None);
        assert_eq!(
            handed.definition.0,
            held(),
            "with the definition they come from"
        );
    }
    let kept = node.harness_settings().of(&id("acme"), &id("app")).unwrap();
    assert_eq!((kept.version, kept.outcome), (first, Outcome::Applied));

    hand_due(node).await;
    agency_core::orgs::add_team(
        node,
        &id("acme"),
        agency_proto::org::TeamPlace::new(id("web"), "web", node.config().url),
    )
    .unwrap();
    hand_due(node).await;
    assert_eq!(
        memory.lock().unwrap().settings_handed.len(),
        1,
        "neither a second pass nor a version that changes nothing of the team hands them again"
    );

    agency_core::departments::plan_team(node, &id("acme"), &id("app"), Some(plan(300))).unwrap();
    hand_due(node).await;
    let changed = held().body.version;
    let state = memory.lock().unwrap();
    assert_eq!(state.settings_handed.len(), 2);
    assert_eq!(state.settings_handed[1].version(), changed);
    assert_eq!(state.settings_handed[1].settings.plan, Some(plan(300)));
    let kept = node.harness_settings().of(&id("acme"), &id("app")).unwrap();
    assert_eq!((kept.version, kept.outcome), (changed, Outcome::Applied));
}

#[tokio::test]
async fn a_harness_that_cannot_apply_them_says_why_and_the_node_keeps_it() {
    let (alice, memory) = alice().await;
    {
        let mut state = memory.lock().unwrap();
        state.node_writes.description = Some(Ok(describing(&[
            "describe",
            "view",
            "decide",
            APPLY_SETTINGS_OP,
        ])));
        state.refuses_settings = Some(RuntimeError {
            status: 400,
            message: "the definition is not signed by the root key this harness pins".into(),
        });
    }
    let lines = hand_due(&alice.node).await;
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("acme/app"), "{lines:?}");
    let kept = alice
        .node
        .harness_settings()
        .of(&id("acme"), &id("app"))
        .unwrap();
    assert_eq!(
        kept.outcome,
        Outcome::NotApplied {
            reason: "the definition is not signed by the root key this harness pins".into(),
            is_refusal: true,
        }
    );
    hand_due(&alice.node).await;
    assert_eq!(
        memory.lock().unwrap().settings_handed.len(),
        1,
        "a refusal is not asked again at once"
    );
}

#[tokio::test]
async fn a_harness_that_answers_another_version_did_not_apply_the_one_handed() {
    let (alice, memory) = alice().await;
    {
        let mut state = memory.lock().unwrap();
        state.node_writes.description = Some(Ok(describing(&[
            "describe",
            "view",
            "decide",
            APPLY_SETTINGS_OP,
        ])));
        state.answers_applied = Some(1);
    }
    let lines = hand_due(&alice.node).await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    let kept = alice
        .node
        .harness_settings()
        .of(&id("acme"), &id("app"))
        .unwrap();
    assert_eq!(
        kept.outcome,
        Outcome::NotApplied {
            reason: format!(
                "the harness answered that it applied version 1 when it was handed version {}",
                kept.version
            ),
            is_refusal: false,
        }
    );
}

#[tokio::test]
async fn a_harness_that_does_not_take_them_is_never_run_for_them() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().node_writes.description =
        Some(Ok(describing(&["describe", "view", "decide"])));
    assert!(
        hand_due(&alice.node).await.is_empty(),
        "an older harness is no fault"
    );
    assert!(memory.lock().unwrap().settings_handed.is_empty());
    let kept = alice
        .node
        .harness_settings()
        .of(&id("acme"), &id("app"))
        .unwrap();
    assert_eq!(kept.outcome, Outcome::NotTaken);
}

#[tokio::test]
async fn the_started_node_hands_a_teams_harness_its_settings_unasked() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().node_writes.description = Some(Ok(describing(&[
        "describe",
        "view",
        "decide",
        APPLY_SETTINGS_OP,
    ])));

    agency_node::background::start(
        alice.node.clone(),
        alice.logger(),
        agency_node::background::Schedule::default(),
    );

    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while memory.lock().unwrap().settings_handed.is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the node hands the settings on its own");
}

/// Signs a version of acme written in units, whose team `app` works by `practices`.
fn give_app_practices(node: &agency_core::node::Node, practices: &str) {
    agency_core::orgs::amend(node, &id("acme"), |body| {
        let app = agency_proto::org_units::OrgUnit::new(id("app"), "app")
            .with_team(node.config().url)
            .with_practices(Some(practices.to_owned()));
        *body = agency_proto::org_units::lift(body)
            .unwrap()
            .with_units(vec![app]);
        Ok(())
    })
    .unwrap();
}

#[tokio::test]
async fn the_teams_practices_reach_only_a_harness_that_lists_agent_settings() {
    let (alice, memory) = alice().await;
    let node = &alice.node;
    give_app_practices(node, "One pull request for each ticket.");
    memory.lock().unwrap().node_writes.description = Some(Ok(describing(&[
        "describe",
        "view",
        "decide",
        APPLY_SETTINGS_OP,
    ])));
    hand_due(node).await;
    assert_eq!(
        memory.lock().unwrap().settings_handed[0].settings.practices,
        None,
        "a harness that does not list the feature is handed the settings without them"
    );

    let mut takes = describing(&["describe", "view", "decide", APPLY_SETTINGS_OP]);
    takes.features = vec![AGENT_SETTINGS_FEATURE.to_owned()];
    memory.lock().unwrap().node_writes.description = Some(Ok(takes));
    hand_due(node).await;
    let state = memory.lock().unwrap();
    assert_eq!(
        state.settings_handed.len(),
        2,
        "a harness that starts listing it is handed them"
    );
    assert_eq!(
        state.settings_handed[1].settings.practices.as_deref(),
        Some("One pull request for each ticket.")
    );
}
