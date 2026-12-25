//! The org's chart, as the node works it out (`GET /api/orgs/<org>/chart`): the units, the people and agents in
//! them, who reports to whom, and what waits in each team, for an org written with departments and for one
//! written in units. A guest does not read it, and it is the same answer for any viewer who may.
mod common;

use agency_core::invites::{invite, join};
use agency_core::orgs;
use agency_proto::org::{Department, TeamPlace};
use agency_proto::org_chart::{ChartMemberKind, OrgChart};
use agency_proto::view::PersonStatus;
use agency_proto::Role;
use common::guests::{call, with_guest, CAROL};
use common::{alice, body, get, id, joined_bob, memory_runtime, node, put_org_in_units, Running};
use reqwest::Method;
use serde_json::{json, Value};

async fn chart_of(running: &Running) -> (u16, Value) {
    let (status, answer) = body(get(running, "/api/orgs/acme/chart").send().await.unwrap()).await;
    (status.as_u16(), answer)
}

async fn read_chart(running: &Running) -> OrgChart {
    let (status, answer) = chart_of(running).await;
    assert_eq!(status, 200, "{answer}");
    let chart: OrgChart = serde_json::from_value(answer).unwrap();
    assert_eq!(
        chart.check(),
        Ok(()),
        "a chart the node answers is one a screen can draw"
    );
    chart
}

fn lead(name: &str) -> PersonStatus {
    serde_json::from_value(json!({
        "id": name, "label": name, "kind": "agent", "role": "lead", "state": "idle",
        "status": "idle", "holding": []
    }))
    .unwrap()
}

#[tokio::test]
async fn an_org_written_with_departments_has_its_chart_with_the_team_in_its_department() {
    let (alice, _) = alice().await;
    orgs::amend(&alice.node, &id("acme"), |definition| {
        definition.departments_mut().push(Department {
            id: id("product"),
            label: "Product".into(),
            parent: None,
            head: Some(id("alice")),
        });
        definition.teams_mut()[0].department = Some(id("product"));
        let owner = definition.people[0].clone();
        definition.people[0] = definition.person_in(owner, Some(id("product")));
        Ok(())
    })
    .unwrap();
    let chart = read_chart(&alice).await;
    assert_eq!(chart.shape, Some(1), "an org written with departments");
    let units: Vec<(&str, Option<&str>)> = chart
        .units
        .iter()
        .map(|unit| (unit.id.as_str(), unit.parent.as_ref().map(|id| id.as_str())))
        .collect();
    assert_eq!(
        units,
        [("product", None), ("app", Some("product"))],
        "a parent first"
    );
    let app = &chart.units[1];
    assert!(app.team.is_some() && chart.units[0].team.is_none());
    assert_eq!(
        app.waiting,
        Some(1),
        "the request that waits in the team's view"
    );
    assert_eq!(
        chart.units[0].waiting,
        Some(1),
        "and in the department that holds it"
    );
    assert_eq!(
        chart.head,
        Some(id("alice")),
        "the root's person heads the org"
    );
    let alice_member = &chart.members[0];
    assert_eq!(alice_member.reports_to, None);
    assert_eq!(alice_member.heads, [id("product")]);
    assert_eq!(chart.units[0].holds.people, 1);
}

#[tokio::test]
async fn an_org_in_units_has_agents_heads_and_who_reports_to_whom_worked_out() {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    let node = alice.url();
    put_org_in_units(
        &alice,
        json!([
            { "id": "studio", "label": "Studio", "parent": "product" },
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "head": "app-lead", "team": { "node": node } },
        ]),
        json!([{ "id": "app-lead", "label": "App lead", "unit": "app" }]),
        &[("alice", "product"), ("bob", "app")],
        "studio",
    );
    let chart = read_chart(&alice).await;
    assert_eq!(chart.shape, Some(2), "an org written in units");
    let order: Vec<&str> = chart.units.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(
        order,
        ["product", "studio", "app"],
        "a unit listed before its parent comes after it"
    );
    let member = |name: &str| chart.members.iter().find(|one| one.id == id(name)).unwrap();
    assert_eq!(member("app-lead").kind, ChartMemberKind::Agent);
    assert_eq!(member("app-lead").reports_to, Some(id("alice")));
    assert_eq!(
        member("bob").reports_to,
        Some(id("app-lead")),
        "the head of the team they are in"
    );
    assert_eq!(member("alice").reports_to, None);
    assert_eq!(member("bob").team, Some(id("app")), "a person in a team");
    assert_eq!(member("app-lead").team, Some(id("app")), "an agent in one");
    assert_eq!(member("alice").team, None, "a person in a unit with none");
    assert_eq!(
        chart.units[0].holds.agents, 1,
        "the agent is held by the unit above, too"
    );
}

#[tokio::test]
async fn what_waits_in_a_unit_is_known_only_when_every_team_in_it_was_read() {
    let (alice, _) = alice().await;
    let node = alice.url();
    // A second team, on another node that this node has not read a view of.
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "web", "http://127.0.0.1:9"),
    )
    .unwrap();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": node } },
            { "id": "web", "label": "Web", "parent": "product", "team": { "node": "http://127.0.0.1:9" } },
        ]),
        json!([]),
        &[],
        "product",
    );
    let chart = read_chart(&alice).await;
    let waiting = |name: &str| {
        chart
            .units
            .iter()
            .find(|one| one.id == id(name))
            .unwrap()
            .waiting
    };
    assert_eq!(waiting("app"), Some(1), "a team on this node");
    assert_eq!(
        waiting("web"),
        None,
        "a team whose view this node has not read: not known, never 0"
    );
    assert_eq!(
        waiting("product"),
        None,
        "so the unit that holds both has no number either"
    );
}

#[tokio::test]
async fn the_runtimes_lead_is_said_only_when_it_is_not_the_units_head() {
    let (alice, memory) = alice().await;
    let _bob = joined_bob(&alice).await;
    let node = alice.url();
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("planner".into(), id("bob"));
        })
        .unwrap();
    memory.lock().unwrap().people = vec![lead("planner")];
    let put = |head: &str| {
        put_org_in_units(
            &alice,
            json!([
                { "id": "product", "label": "Product", "head": "alice" },
                { "id": "app", "label": "App", "parent": "product", "head": head, "team": { "node": node } },
            ]),
            json!([]),
            &[("alice", "product"), ("bob", "app")],
            "product",
        );
    };
    put("alice");
    let chart = read_chart(&alice).await;
    let said = chart.units[1]
        .runtime_lead
        .clone()
        .expect("the runtime names another lead");
    assert_eq!(
        (said.name.as_str(), said.party),
        ("planner", Some(id("bob")))
    );
    put("bob");
    assert_eq!(
        read_chart(&alice).await.units[1].runtime_lead,
        None,
        "the unit's head is the lead the runtime names"
    );
    // A name that hides or reorders text is printed as the org prints others': with `?`.
    memory.lock().unwrap().people = vec![lead("pla\u{202e}nner")];
    put("alice");
    let said = read_chart(&alice).await.units[1]
        .runtime_lead
        .clone()
        .unwrap();
    assert_eq!(said.name, "pla?nner");
    assert_eq!(said.party, None, "no one the org knows by that name");
}

#[tokio::test]
async fn a_department_and_a_team_of_one_id_have_no_chart_until_one_is_renamed() {
    let (alice, _) = alice().await;
    orgs::amend(&alice.node, &id("acme"), |definition| {
        definition.departments_mut().push(Department {
            id: id("app"),
            label: "App department".into(),
            parent: None,
            head: None,
        });
        Ok(())
    })
    .unwrap();
    let (status, answer) = chart_of(&alice).await;
    assert_eq!(status, 409, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains("listed twice"),
        "{answer}"
    );
}

#[tokio::test]
async fn an_org_the_account_is_not_in_has_none_and_a_guest_does_not_read_it() {
    let (alice, _) = alice().await;
    let (status, _) = body(get(&alice, "/api/orgs/other/chart").send().await.unwrap()).await;
    assert_eq!(status.as_u16(), 404);
    let (alice, _) = with_guest().await;
    assert_eq!(chart_of(&alice).await.0, 200, "the owner reads it");
    let (status, answer) = call(&alice, Method::GET, "/api/orgs/acme/chart", CAROL, None).await;
    assert_eq!(status, 403, "a guest: {answer}");
}

#[tokio::test]
async fn an_account_that_only_hosts_teams_is_no_one_on_the_chart() {
    let (alice, _) = alice().await;
    orgs::amend(&alice.node, &id("acme"), |definition| {
        let key = agency_proto::AccountKey::from_seed([0x44; 32]).public();
        definition.people.push(agency_proto::org::Person::new(
            id("web-node"),
            "Web node",
            id("web-node"),
            key,
        ));
        Ok(())
    })
    .unwrap();
    put_org_in_units(
        &alice,
        json!([{ "id": "product", "label": "Product", "head": "alice" }]),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    let chart = read_chart(&alice).await;
    let names: Vec<&str> = chart.members.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(names, ["alice"], "the node account is not drawn");
    assert_eq!(chart.units[0].holds.people, 1, "and is not counted");
}

#[tokio::test]
async fn a_person_in_a_unit_under_a_team_is_in_that_team_and_one_above_it_is_in_none() {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    let node = alice.url();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": node } },
            { "id": "ios", "label": "iOS", "parent": "app" },
        ]),
        json!([]),
        &[("alice", "product"), ("bob", "ios")],
        "product",
    );
    let chart = read_chart(&alice).await;
    let team = |name: &str| {
        let member = chart.members.iter().find(|one| one.id == id(name));
        member.unwrap().team.clone()
    };
    assert_eq!(
        team("bob"),
        Some(id("app")),
        "the nearest team above their unit"
    );
    assert_eq!(team("alice"), None, "a department above the team");
}

#[tokio::test]
async fn the_org_s_head_in_a_unit_another_person_heads_reports_to_no_one_and_the_chart_is_drawn() {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    // Alice is the root's person, so she heads the org; she sits in `product`, which bob heads.
    put_org_in_units(
        &alice,
        json!([{ "id": "product", "label": "Product", "head": "bob" }]),
        json!([]),
        &[("alice", "product"), ("bob", "product")],
        "product",
    );
    let chart = read_chart(&alice).await;
    assert_eq!(chart.head, Some(id("alice")));
    let member = |name: &str| chart.members.iter().find(|one| one.id == id(name)).unwrap();
    assert_eq!(
        member("alice").reports_to,
        None,
        "the org's head, wherever they sit"
    );
    assert_eq!(
        member("bob").reports_to,
        Some(id("alice")),
        "the head of the unit reports to the org's head"
    );
}

#[tokio::test]
async fn the_viewer_is_the_member_the_account_is_never_the_head_nor_a_label_that_matches() {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    let owner_label = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .people[0]
        .label
        .clone();
    orgs::amend(&alice.node, &id("acme"), |definition| {
        // Someone else carries the owner's label, and someone else heads the org.
        let at = definition
            .people
            .iter()
            .position(|one| one.id == id("bob"))
            .unwrap();
        definition.people[at].label = owner_label.clone();
        Ok(())
    })
    .unwrap();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "studio", "label": "Studio" },
        ]),
        json!([]),
        &[("alice", "product"), ("bob", "studio")],
        "studio",
    );
    orgs::amend(&alice.node, &id("acme"), |definition| {
        *definition = definition.clone().with_head(Some(id("bob")));
        Ok(())
    })
    .unwrap();
    let chart = read_chart(&alice).await;
    assert_eq!(chart.head, Some(id("bob")), "bob heads the org");
    assert_eq!(chart.viewer, Some(id("alice")), "the reader is the account");
    let same_label = chart
        .members
        .iter()
        .filter(|one| one.label == owner_label)
        .count();
    assert_eq!(same_label, 2, "two members answer to the owner's label");
}

#[tokio::test]
async fn a_unit_s_targets_are_on_the_chart_with_the_kpis_they_name_and_no_other() {
    let (alice, _) = alice().await;
    orgs::amend(&alice.node, &id("acme"), |definition| {
        definition.kpis = serde_json::from_value(json!([
            { "id": "revenue", "label": "Revenue", "kind": "business", "unit": "money", "currency": "JPY", "goodWhen": "higher" },
            { "id": "churn", "label": "Churn", "kind": "business", "unit": "percent", "goodWhen": "lower" },
            { "id": "activation", "label": "Activation", "kind": "product", "unit": "percent", "goodWhen": "higher" },
        ]))
        .unwrap();
        Ok(())
    })
    .unwrap();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice",
              "targets": [{ "kpi": "revenue", "value": "1200000", "by": "2027-12-31" }] },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() },
              "targets": [{ "kpi": "activation", "value": "41.5", "by": "2027-03-31" }] },
        ]),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    let chart = read_chart(&alice).await;
    let unit = |name: &str| chart.units.iter().find(|one| one.id == id(name)).unwrap();
    let said = |name: &str| serde_json::to_value(&unit(name).targets).unwrap();
    assert_eq!(
        said("product"),
        json!([{ "kpi": "revenue", "value": "1200000", "by": "2027-12-31" }])
    );
    assert_eq!(
        said("app"),
        json!([{ "kpi": "activation", "value": "41.5", "by": "2027-03-31" }]),
        "a unit's own, never the one above it"
    );
    let kpis: Vec<_> = chart.kpis.iter().map(|kpi| kpi.id.as_str()).collect();
    assert_eq!(
        kpis,
        ["revenue", "activation"],
        "the KPIs targets name, in the definition's order, and not churn, which none names"
    );
}

/// What the wire says of a member's `role`, by member id: the text, or `None` where the field is left out.
fn roles_of(answer: &Value) -> Vec<(String, Option<String>)> {
    answer["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| {
            (
                member["id"].as_str().unwrap().to_owned(),
                member
                    .get("role")
                    .map(|role| role.as_str().unwrap().to_owned()),
            )
        })
        .collect()
}

#[tokio::test]
async fn a_person_s_role_is_on_the_chart_as_the_definition_has_it_and_an_agent_has_none() {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    let carol = node("carol", memory_runtime().0).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    join(&carol.node, &link, |_| true).await.unwrap();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "head": "app-lead", "team": { "node": alice.url() } },
        ]),
        json!([{ "id": "app-lead", "label": "App lead", "unit": "app" }]),
        &[("alice", "product"), ("bob", "app")],
        "app",
    );
    let (status, answer) = chart_of(&alice).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        roles_of(&answer),
        [
            ("alice".to_owned(), Some("member".to_owned())),
            ("bob".to_owned(), Some("member".to_owned())),
            ("carol".to_owned(), Some("answerer".to_owned())),
            ("app-lead".to_owned(), None),
        ],
        "each person says the role the definition gives them, an agent has none, and none is a default"
    );
    let chart = read_chart(&alice).await;
    let role = |name: &str| {
        chart
            .members
            .iter()
            .find(|one| one.id == id(name))
            .unwrap()
            .role
    };
    assert_eq!(role("alice"), Some(Role::Member));
    assert_eq!(role("carol"), Some(Role::Answerer));
    assert_eq!(role("app-lead"), None);
}
