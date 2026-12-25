//! The plans of several teams set in one version with one signature: one presence prompt for five teams, all or none, and
//! the command line that takes them as `--plan` arguments or as what `agency plan-suggest --json` prints.
mod common;

use agency_core::departments::{plan_team, plan_teams};
use agency_core::error::ErrorKind;
use agency_core::orgs;
use agency_proto::org::{Allocation, TeamPlace, TeamPlan};
use agency_proto::Id;
use common::{alice, id, Running};

fn plan(new_feature: u32, weekly_budget_usd: u32) -> TeamPlan {
    TeamPlan::new(
        Allocation {
            new_feature,
            improvement: 100 - new_feature,
            maintenance: 0,
            debt: 0,
            incident: 0,
        },
        weekly_budget_usd,
    )
}

const TEAMS: [&str; 5] = ["app", "web", "ops", "docs", "data"];

/// Alice's org with five teams (`app` is hers already; the others are places on her node).
async fn with_five_teams() -> Running {
    let (alice, _) = alice().await;
    for name in &TEAMS[1..] {
        orgs::add_team(
            &alice.node,
            &id("acme"),
            TeamPlace::new(id(name), *name, alice.node.url()),
        )
        .unwrap();
    }
    alice
}

fn plan_of(alice: &Running, team: &str) -> Option<TeamPlan> {
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    doc.body.team(&id(team)).unwrap().plan
}

fn all_five() -> Vec<(Id, Option<TeamPlan>)> {
    TEAMS
        .iter()
        .enumerate()
        .map(|(at, name)| (id(name), Some(plan(10 * (at as u32 + 1), 100 + at as u32))))
        .collect()
}

#[tokio::test]
async fn five_teams_are_signed_in_one_version_with_one_presence_prompt() {
    let alice = with_five_teams().await;
    alice.root_keys.ask_presence(true);
    let before = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    let (doc, set) = plan_teams(&alice.node, &id("acme"), all_five()).unwrap();
    assert_eq!(set.changed.len(), 5);
    assert!(set.unchanged.is_empty());
    assert_eq!(
        alice.root_keys.prompts().len(),
        1,
        "one Touch ID for five plans"
    );
    assert_eq!(doc.body.version, before + 1, "one version");
    for (at, name) in TEAMS.iter().enumerate() {
        assert_eq!(
            plan_of(&alice, name),
            Some(plan(10 * (at as u32 + 1), 100 + at as u32)),
            "{name}"
        );
    }

    // The same five, one at a time, are one prompt each.
    let other = with_five_teams().await;
    other.root_keys.ask_presence(true);
    for (team, plan) in all_five() {
        plan_team(&other.node, &id("acme"), &team, plan).unwrap();
    }
    assert_eq!(other.root_keys.prompts().len(), 5);
}

#[tokio::test]
async fn the_plans_are_set_together_or_not_at_all() {
    let alice = with_five_teams().await;
    let before = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    // A plan that does not add up, a team that is not there, a team named twice, and an empty list: each refuses all.
    let mut broken = all_five();
    broken[3].1 = Some(TeamPlan::new(
        Allocation {
            new_feature: 60,
            improvement: 60,
            maintenance: 0,
            debt: 0,
            incident: 0,
        },
        50,
    ));
    let refused = plan_teams(&alice.node, &id("acme"), broken).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.message.contains("docs") && refused.message.contains("120"),
        "{}",
        refused.message
    );

    let mut missing = all_five();
    missing.push((id("nowhere"), Some(plan(50, 10))));
    assert_eq!(
        plan_teams(&alice.node, &id("acme"), missing)
            .unwrap_err()
            .kind,
        ErrorKind::NotFound
    );
    let mut twice = all_five();
    twice.push((id("app"), Some(plan(40, 10))));
    assert_eq!(
        plan_teams(&alice.node, &id("acme"), twice)
            .unwrap_err()
            .kind,
        ErrorKind::BadRequest
    );
    assert_eq!(
        plan_teams(&alice.node, &id("acme"), vec![])
            .unwrap_err()
            .kind,
        ErrorKind::BadRequest
    );
    for name in TEAMS {
        assert_eq!(plan_of(&alice, name), None, "{name}: none was set");
    }
    assert_eq!(
        alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version,
        before,
        "no version was signed"
    );
}

#[tokio::test]
async fn a_team_that_already_has_the_plan_is_left_and_named_and_all_of_them_is_a_conflict() {
    let alice = with_five_teams().await;
    plan_team(&alice.node, &id("acme"), &id("app"), Some(plan(30, 50))).unwrap();
    let (_, set) = plan_teams(
        &alice.node,
        &id("acme"),
        vec![
            (id("app"), Some(plan(30, 50))),
            (id("web"), Some(plan(20, 60))),
        ],
    )
    .unwrap();
    assert_eq!(
        (set.changed, set.unchanged),
        (vec![id("web")], vec![id("app")])
    );
    let again = plan_teams(
        &alice.node,
        &id("acme"),
        vec![
            (id("app"), Some(plan(30, 50))),
            (id("web"), Some(plan(20, 60))),
        ],
    )
    .unwrap_err();
    assert_eq!(again.kind, ErrorKind::Conflict);
}

/// The aims of a team's plan are changed with `kpis::aim`, not with a plan: a batch that sets a new plan for a team that
/// has an aim keeps the aim, and the same plans again are not a change (no version is signed for them).
#[tokio::test]
async fn a_batch_keeps_the_aims_of_a_team_and_the_same_batch_again_is_a_conflict() {
    use agency_core::kpis;
    use agency_proto::outcome::{Currency, GoodWhen, Kpi, KpiKind, KpiUnit};
    let alice = with_five_teams().await;
    let org = id("acme");
    kpis::add(
        &alice.node,
        &org,
        Kpi {
            id: id("revenue"),
            label: "Revenue".into(),
            kind: KpiKind::Business,
            unit: KpiUnit::Money {
                currency: Currency::parse("JPY").unwrap(),
            },
            good_when: GoodWhen::Higher,
            shown_to_teams: false,
        },
    )
    .unwrap();
    plan_team(&alice.node, &org, &id("app"), Some(plan(30, 50))).unwrap();
    kpis::aim(
        &alice.node,
        &org,
        &id("app"),
        "app#1".into(),
        &id("revenue"),
    )
    .unwrap();
    let aims = plan_of(&alice, "app").unwrap().aims;
    assert_eq!(aims.len(), 1, "the team has an aim");

    let batch = || {
        vec![
            (id("app"), Some(plan(40, 70))),
            (id("web"), Some(plan(20, 60))),
        ]
    };
    let (_, set) = plan_teams(&alice.node, &org, batch()).unwrap();
    assert_eq!(set.changed, vec![id("app"), id("web")]);
    let app = plan_of(&alice, "app").unwrap();
    assert_eq!(
        (app.allocation.new_feature, app.weekly_budget_usd),
        (40, 70),
        "the new plan is set"
    );
    assert_eq!(app.aims, aims, "and the aim of the team is kept");

    let before = alice
        .node
        .store()
        .load_org(&org)
        .unwrap()
        .unwrap()
        .body
        .version;
    let again = plan_teams(&alice.node, &org, batch()).unwrap_err();
    assert_eq!(
        again.kind,
        ErrorKind::Conflict,
        "the same plans are no change, aims or not"
    );
    assert_eq!(
        alice
            .node
            .store()
            .load_org(&org)
            .unwrap()
            .unwrap()
            .body
            .version,
        before,
        "and sign no version"
    );
    assert_eq!(plan_of(&alice, "app").unwrap().aims, aims);
}
