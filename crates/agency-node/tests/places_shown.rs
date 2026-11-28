//! The department a member or a seat is shown in by the directory (for agents) and by the members answer (for the
//! owner's client), when the org is written in units: the nearest unit at or above their place that is not a team,
//! one the answer's own departments list, as in an org written with departments (agency#674). A team is not a
//! department there.
mod common;

use agency_core::directory::directory;
use agency_core::org_members::org_members;
use agency_core::{departments, orgs};
use agency_proto::org::Department;
use agency_proto::seat::Seat;
use agency_proto::Id;
use common::{alice, id, joined_bob, put_org_in_units, Running};
use serde_json::json;

fn acme() -> Id {
    id("acme")
}

/// acme in units: `product` holds the team `app` and `studio`; alice is in `product`, bob in the team `app`, and the
/// seat `dan` in the team `app` too.
async fn moved() -> Running {
    let (alice, _) = alice().await;
    let _bob = joined_bob(&alice).await;
    orgs::amend(&alice.node, &acme(), |definition| {
        definition.seats.push(Seat::new(id("dan"), "Dan"));
        Ok(())
    })
    .unwrap();
    let node = alice.url();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": node } },
            { "id": "studio", "label": "Studio", "parent": "product" },
        ]),
        json!([]),
        &[("alice", "product"), ("bob", "app")],
        "app",
    );
    alice
}

#[tokio::test]
async fn the_directory_shows_a_place_in_a_team_as_the_department_above_it() {
    let alice = moved().await;
    let directory = directory(&alice.node, &acme()).unwrap();
    let departments: Vec<&str> = directory
        .departments
        .iter()
        .map(|d| d.id.as_str())
        .collect();
    assert_eq!(
        departments,
        ["product", "studio"],
        "the team is not a department"
    );
    let department_of = |name: &str| {
        directory
            .members
            .iter()
            .find(|one| one.id == id(name))
            .and_then(|one| one.department.clone())
    };
    assert_eq!(department_of("alice"), Some(id("product")));
    assert_eq!(
        department_of("bob"),
        Some(id("product")),
        "bob is in the team app"
    );
    let seat = directory
        .seats
        .iter()
        .find(|one| one.id == id("dan"))
        .unwrap();
    assert_eq!(seat.department, Some(id("product")), "so is the seat");
    for named in directory
        .members
        .iter()
        .filter_map(|one| one.department.as_ref())
        .chain(
            directory
                .seats
                .iter()
                .filter_map(|one| one.department.as_ref()),
        )
    {
        assert!(
            directory.departments.iter().any(|one| &one.id == named),
            "{named} is a department the directory lists"
        );
    }
}

#[tokio::test]
async fn the_members_answer_shows_a_place_in_a_team_as_the_department_above_it() {
    let alice = moved().await;
    let answer = org_members(&alice.node, &acme()).unwrap();
    let department_of = |name: &str| {
        answer
            .members
            .iter()
            .find(|one| one.id == id(name))
            .and_then(|one| one.department.clone())
    };
    assert_eq!(department_of("alice"), Some(id("product")));
    assert_eq!(
        department_of("bob"),
        Some(id("product")),
        "bob is in the team app"
    );
    let seat = answer.seats.iter().find(|one| one.id == id("dan")).unwrap();
    assert_eq!(seat.department, Some(id("product")));
}

#[tokio::test]
async fn an_org_with_departments_shows_each_place_as_it_is_written() {
    let (alice, _) = alice().await;
    departments::add(
        &alice.node,
        &acme(),
        Department {
            id: id("ops"),
            label: "Operations".into(),
            parent: None,
            head: None,
        },
    )
    .unwrap();
    orgs::amend(&alice.node, &acme(), |definition| {
        let owner = definition.people[0].clone();
        definition.people[0] = definition.person_in(owner, Some(id("ops")));
        let seat = definition.seat_in(Seat::new(id("dan"), "Dan"), Some(id("ops")));
        definition.seats.push(seat);
        Ok(())
    })
    .unwrap();
    let directory = directory(&alice.node, &acme()).unwrap();
    assert_eq!(directory.members[0].department, Some(id("ops")));
    assert_eq!(directory.seats[0].department, Some(id("ops")));
    let members = org_members(&alice.node, &acme()).unwrap();
    assert_eq!(members.members[0].department, Some(id("ops")));
}
