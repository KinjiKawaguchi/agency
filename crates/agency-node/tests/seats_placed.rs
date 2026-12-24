//! Where each answer says a seat is placed (docs/protocol.md, "Org chart", "Members, devices, and open seats" and
//! "The directory for agents"), and who gets the seats on the chart.
mod common;

use agency_core::departments;
use agency_core::directory::directory;
use agency_core::invites::{invite, join};
use agency_core::org_chart::org_chart;
use agency_core::org_members::org_members;
use agency_core::orgs;
use agency_proto::org::Department;
use agency_proto::seat::Seat;
use agency_proto::{Id, Role};
use common::{alice, body, get, id, joined_bob, memory_runtime, node, put_org_in_units, Running};
use serde_json::{json, Value};

fn acme() -> Id {
    id("acme")
}

/// acme in units: `product` holds the team `app` and `spare`, which holds nothing but a seat. The seat `dan` is in
/// the team, `erin` in `spare`, and `fay` in no unit; bob is in the team.
async fn seated() -> Running {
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
            { "id": "spare", "label": "Spare", "parent": "product" },
        ]),
        json!([]),
        &[("alice", "product"), ("bob", "app")],
        "app",
    );
    orgs::amend(&alice.node, &acme(), |definition| {
        let erin = definition.seat_in(Seat::new(id("erin"), "Erin"), Some(id("spare")));
        definition.seats.push(erin);
        definition.seats.push(Seat::new(id("fay"), "Fay"));
        Ok(())
    })
    .unwrap();
    alice
}

/// Each place as `(id, unit)`, in the order given.
fn places<'a>(
    of: impl Iterator<Item = (&'a Id, &'a Option<Id>)>,
) -> Vec<(&'a str, Option<&'a str>)> {
    of.map(|(who, unit)| (who.as_str(), unit.as_ref().map(Id::as_str)))
        .collect()
}

const SEATED: [(&str, Option<&str>); 3] =
    [("dan", Some("app")), ("erin", Some("spare")), ("fay", None)];

#[tokio::test]
async fn the_chart_draws_each_seat_in_its_place_and_counts_it_as_no_one() {
    let alice = seated().await;
    let chart = org_chart(&alice.node, &acme()).await.unwrap();
    let seats = chart.seats.as_ref().unwrap();
    assert_eq!(places(seats.iter().map(|one| (&one.id, &one.unit))), SEATED);
    assert!(chart
        .members
        .iter()
        .all(|member| seats.iter().all(|seat| seat.id != member.id)));
    let spare = chart
        .units
        .iter()
        .find(|one| one.id == id("spare"))
        .unwrap();
    assert_eq!((spare.holds.people, spare.holds.agents), (0, 0));
}

#[tokio::test]
async fn the_members_answer_and_the_directory_say_the_same_unit_and_keep_the_department() {
    let alice = seated().await;
    let members = org_members(&alice.node, &acme()).unwrap();
    let read = directory(&alice.node, &acme()).unwrap();
    assert_eq!(
        places(members.seats.iter().map(|one| (&one.id, &one.unit))),
        SEATED
    );
    assert_eq!(
        places(read.seats.iter().map(|one| (&one.id, &one.unit))),
        SEATED
    );
    let people = [("alice", Some("product")), ("bob", Some("app"))];
    assert_eq!(
        places(members.members.iter().map(|one| (&one.id, &one.unit))),
        people
    );
    assert_eq!(
        places(read.members.iter().map(|one| (&one.id, &one.unit))),
        people
    );
    let departments = [
        ("dan", Some("product")),
        ("erin", Some("spare")),
        ("fay", None),
    ];
    assert_eq!(
        places(members.seats.iter().map(|one| (&one.id, &one.department))),
        departments
    );
    assert_eq!(
        places(read.seats.iter().map(|one| (&one.id, &one.department))),
        departments
    );
}

async fn raw_chart(running: &Running) -> Value {
    let (status, answer) = body(get(running, "/api/orgs/acme/chart").send().await.unwrap()).await;
    assert_eq!(status.as_u16(), 200, "{answer}");
    answer
}

#[tokio::test]
async fn an_org_with_departments_places_a_seat_by_its_department_and_an_answerer_is_told_of_none() {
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
        let seat = definition.seat_in(Seat::new(id("seat-zq"), "Quillon Vex"), Some(id("ops")));
        definition.seats.push(seat);
        Ok(())
    })
    .unwrap();
    let link = invite(&alice.node, &acme(), None, Role::Answerer).unwrap();
    let cara = node("cara", memory_runtime().0).await;
    join(&cara.node, &link, |_| true).await.unwrap();

    let owner = raw_chart(&alice).await;
    assert_eq!(
        owner["seats"],
        json!([{ "id": "seat-zq", "label": "Quillon Vex", "unit": "ops" }])
    );
    let members = org_members(&alice.node, &acme()).unwrap();
    let read = directory(&alice.node, &acme()).unwrap();
    for (department, unit) in [
        (&members.members[0].department, &members.members[0].unit),
        (&members.seats[0].department, &members.seats[0].unit),
        (&read.members[0].department, &read.members[0].unit),
        (&read.seats[0].department, &read.seats[0].unit),
    ] {
        assert_eq!(
            (department, unit),
            (&Some(id("ops")), &None),
            "departments say the place"
        );
    }

    let answerer = raw_chart(&cara).await;
    assert_eq!(answerer.get("seats"), None);
    let text = answerer.to_string();
    assert!(
        !text.contains("seat-zq") && !text.contains("Quillon Vex"),
        "{text}"
    );
}
