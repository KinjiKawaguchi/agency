//! The member, seat and directory commands on an org that moved to units (agency#674): a member's or a seat's place
//! is its `unit` there, never its `department`, so each command reads and writes the field of the definition's shape,
//! and a version it signs is one the definition's own rules take.
mod common;

use agency_core::directory::directory;
use agency_core::invites::{invite, invite_for_seat, join, Joined};
use agency_core::members::remove_member_to_seat;
use agency_core::org_members::org_members;
use agency_core::seats::{self, SeatChange};
use agency_core::{departments, orgs, Error, ErrorKind};
use agency_proto::org::{Department, Device, Role, SignedOrg};
use agency_proto::org_units::{lift, Agent};
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Id, Timestamp};
use common::{alice, id, memory_runtime, node, Running};

fn acme() -> Id {
    id("acme")
}

fn ops() -> Option<Id> {
    Some(id("ops"))
}

fn current(alice: &Running) -> SignedOrg {
    alice.node.store().load_org(&acme()).unwrap()
}

/// Alice's org with the department `ops`, moved to units by the version the root signs: its lift.
async fn moved() -> Running {
    let (alice, _) = alice().await;
    move_with_ops(&alice);
    alice
}

/// Adds the department `ops` to acme on `alice` and moves the org to units.
fn move_with_ops(alice: &Running) {
    let department = Department {
        id: id("ops"),
        label: "Operations".into(),
        parent: None,
        head: None,
    };
    departments::add(&alice.node, &acme(), department).unwrap();
    orgs::amend(&alice.node, &acme(), |body| {
        *body = lift(body).map_err(Error::bad_request)?;
        Ok(())
    })
    .unwrap();
    assert!(current(alice).body.is_in_units());
}

/// bob, joined through `link`.
async fn joined_through(alice: &Running, link: &str) -> Running {
    let bob = node("bob", memory_runtime().0).await;
    let joined = join(&bob.node, link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    assert!(matches!(joined, Joined::Member(_)), "{joined:?}");
    let _ = alice;
    bob
}

#[tokio::test]
async fn a_member_who_joins_into_a_department_is_in_its_unit() {
    let alice = moved().await;
    let link = invite(&alice.node, &acme(), ops(), Role::Member).unwrap();
    joined_through(&alice, &link).await;
    let body = current(&alice).body;
    let bob = body.member(&id("bob")).unwrap();
    assert_eq!(body.unit_of(bob), ops());
    let written = serde_json::to_value(bob).unwrap();
    assert_eq!(written["unit"], "ops");
    assert!(written["department"].is_null(), "{written}");
}

#[tokio::test]
async fn a_seat_is_added_moved_and_taken_in_its_unit() {
    let alice = moved().await;
    let carol = Seat::new(id("carol"), "Carol (finance)").with_ask_about(vec!["invoices".into()]);
    seats::add_seat_in(&alice.node, &acme(), carol, ops()).unwrap();
    let body = current(&alice).body;
    assert_eq!(body.seat_unit(&body.seats[0]), ops());

    let out = SeatChange {
        department: Some(None),
        ..SeatChange::default()
    };
    seats::change_seat(&alice.node, &acme(), &id("carol"), out).unwrap();
    let body = current(&alice).body;
    assert_eq!(body.seat_unit(&body.seats[0]), None);
    let back = SeatChange {
        department: Some(ops()),
        ..SeatChange::default()
    };
    seats::change_seat(&alice.node, &acme(), &id("carol"), back).unwrap();

    let link = invite_for_seat(&alice.node, &acme(), id("carol"), Role::Member).unwrap();
    joined_through(&alice, &link).await;
    let body = current(&alice).body;
    assert!(body.seats.is_empty(), "the seat is taken");
    let bob = body.member(&id("bob")).unwrap();
    assert_eq!(bob.formerly, [id("carol")]);
    assert_eq!(body.unit_of(bob), ops(), "the seat's unit");
}

#[tokio::test]
async fn a_member_turned_back_into_a_seat_keeps_their_unit() {
    let alice = moved().await;
    let link = invite(&alice.node, &acme(), ops(), Role::Member).unwrap();
    joined_through(&alice, &link).await;
    let doc = remove_member_to_seat(&alice.node, &acme(), &id("bob"), &[])
        .unwrap()
        .doc;
    let seat = doc
        .body
        .seats
        .iter()
        .find(|one| one.id == id("bob"))
        .unwrap();
    assert_eq!(doc.body.seat_unit(seat), ops());
}

#[tokio::test]
async fn a_seat_taken_before_the_move_comes_back_in_the_unit_it_had() {
    let (alice, _) = alice().await;
    let department = Department {
        id: id("ops"),
        label: "Operations".into(),
        parent: None,
        head: None,
    };
    departments::add(&alice.node, &acme(), department).unwrap();
    let carol = Seat::new(id("carol"), "Carol (finance)");
    seats::add_seat_in(&alice.node, &acme(), carol, ops()).unwrap();
    let link = invite_for_seat(&alice.node, &acme(), id("carol"), Role::Member).unwrap();
    joined_through(&alice, &link).await;
    orgs::amend(&alice.node, &acme(), |body| {
        *body = lift(body).map_err(Error::bad_request)?;
        Ok(())
    })
    .unwrap();

    let doc = remove_member_to_seat(&alice.node, &acme(), &id("bob"), &[])
        .unwrap()
        .doc;
    let seat = doc
        .body
        .seats
        .iter()
        .find(|one| one.id == id("carol"))
        .unwrap();
    assert_eq!(
        doc.body.seat_unit(seat),
        ops(),
        "read from the version with departments that had it, written as a unit"
    );
}

#[tokio::test]
async fn a_department_that_holds_a_member_is_not_removed_and_an_empty_one_is() {
    let alice = moved().await;
    let link = invite(&alice.node, &acme(), ops(), Role::Member).unwrap();
    joined_through(&alice, &link).await;
    let refused = departments::remove(&alice.node, &acme(), &id("ops")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused.message.contains("member bob"),
        "{}",
        refused.message
    );

    remove_member_to_seat(&alice.node, &acme(), &id("bob"), &[]).unwrap();
    seats::remove_seat(&alice.node, &acme(), &id("bob")).unwrap();
    departments::remove(&alice.node, &acme(), &id("ops")).unwrap();
    let body = current(&alice).body;
    assert!(
        body.units().all(|unit| unit.id != id("ops")),
        "the unit is gone"
    );
}

#[tokio::test]
async fn the_directory_and_the_members_say_the_unit() {
    let alice = moved().await;
    let link = invite(&alice.node, &acme(), ops(), Role::Member).unwrap();
    joined_through(&alice, &link).await;
    seats::add_seat_in(&alice.node, &acme(), Seat::new(id("carol"), "Carol"), ops()).unwrap();

    let read = directory(&alice.node, &acme()).unwrap();
    let bob = read.members.iter().find(|one| one.id == id("bob")).unwrap();
    assert_eq!(bob.department, ops());
    let carol = read.seats.iter().find(|one| one.id == id("carol")).unwrap();
    assert_eq!(carol.department, ops());

    let members = org_members(&alice.node, &acme()).unwrap();
    let bob = members
        .members
        .iter()
        .find(|one| one.id == id("bob"))
        .unwrap();
    assert_eq!(bob.department, ops());
    assert_eq!(members.seats[0].department, ops());
}

#[tokio::test]
async fn a_seat_claimed_as_a_hosted_member_keeps_its_unit() {
    let (alice, _) = common::access::behind_access_with_runtime(None).await;
    move_with_ops(&alice);
    let carol = Seat::new(id("carol"), "Carol (finance)");
    seats::add_seat_in(&alice.node, &acme(), carol, ops()).unwrap();
    let key = AccountKey::from_seed([0x81; 32]);
    let laptop = Device {
        id: key.public().device_id(),
        label: "Laptop".into(),
        public_key: key.public(),
        added_at: Timestamp::parse(&alice.node.now_text()).unwrap(),
    };
    let doc = seats::host_seat(
        &alice.node,
        &acme(),
        &id("carol"),
        laptop,
        common::guests::CAROL,
    )
    .unwrap();
    let carol = doc.body.member(&id("carol")).unwrap();
    assert!(carol.is_hosted());
    assert_eq!(doc.body.unit_of(carol), ops());
    let written = serde_json::to_value(carol).unwrap();
    assert!(written["department"].is_null(), "{written}");
}

#[tokio::test]
async fn a_unit_an_agent_is_in_is_not_removed_and_the_refusal_names_the_agent() {
    let alice = moved().await;
    orgs::amend(&alice.node, &acme(), |body| {
        let agents = vec![Agent::new(id("planner"), "Planner", ops())];
        *body = body.clone().with_agents(agents);
        Ok(())
    })
    .unwrap();
    let refused = departments::remove(&alice.node, &acme(), &id("ops")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("agent planner"),
        "{}",
        refused.message
    );
}

#[tokio::test]
async fn a_seat_whose_unit_is_gone_comes_back_in_no_unit() {
    let alice = moved().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    joined_through(&alice, &link).await;
    seats::add_seat_in(
        &alice.node,
        &acme(),
        Seat::new(id("dan"), "Dan (ops)"),
        ops(),
    )
    .unwrap();
    seats::merge_seat(&alice.node, &acme(), &id("dan"), &id("bob")).unwrap();
    departments::remove(&alice.node, &acme(), &id("ops")).unwrap();

    let doc = remove_member_to_seat(&alice.node, &acme(), &id("bob"), &[])
        .unwrap()
        .doc;
    let dan = doc
        .body
        .seats
        .iter()
        .find(|one| one.id == id("dan"))
        .unwrap();
    assert_eq!(
        doc.body.seat_unit(dan),
        None,
        "the unit is gone from the org"
    );
}
