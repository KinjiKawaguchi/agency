//! Accounts that only host teams (agency#683): the root marks a member of an org written in units as `kind: node`.
//! Such a member keeps its account key and is no one on the org's chart: it is not listed among the people, in the
//! directory or in what an older client reads; a request addressed to it goes to the team's owner; and the
//! definition's own rules refuse it a device and the root's account.
mod common;

use agency_core::change_words::every_change;
use agency_core::directory::directory;
use agency_core::invites::{invite, join, Joined};
use agency_core::node_accounts::set_node;
use agency_core::org_members::org_members;
use agency_core::views::answerers;
use agency_core::{orgs, Error, ErrorKind};
use agency_proto::org::{Role, SignedOrg};
use agency_proto::org_units::lift;
use agency_proto::Id;
use common::{alice, device, id, memory_runtime, node, Running};

fn acme() -> Id {
    id("acme")
}

fn current(alice: &Running) -> SignedOrg {
    alice.node.store().load_org(&acme()).unwrap().unwrap()
}

fn move_to_units(alice: &Running) {
    orgs::amend(&alice.node, &acme(), |body| {
        *body = lift(body).map_err(Error::bad_request)?;
        Ok(())
    })
    .unwrap();
}

/// Alice's org in units, with bob joined as a member: bob's account is the one to mark.
async fn with_bob() -> (Running, Running) {
    let (alice, _) = alice().await;
    move_to_units(&alice);
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let joined = join(&bob.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    assert!(matches!(joined, Joined::Member(_)), "{joined:?}");
    (alice, bob)
}

#[tokio::test]
async fn a_member_marked_as_a_node_is_said_and_listed_apart_from_the_people() {
    let (alice, _bob) = with_bob().await;
    let before = current(&alice).body;
    let doc = set_node(&alice.node, &acme(), &id("bob"), true).unwrap();
    let bob = doc.body.member(&id("bob")).unwrap();
    assert!(bob.is_node());
    assert_eq!(
        every_change(&before, &doc.body),
        ["make bob an account that only hosts teams"]
    );

    let members = org_members(&alice.node, &acme()).unwrap();
    assert!(members.members.iter().all(|one| one.id != id("bob")));
    assert_eq!(members.nodes.len(), 1);
    assert_eq!(
        (&members.nodes[0].id, &members.nodes[0].account),
        (&id("bob"), &id("bob"))
    );

    let read = directory(&alice.node, &acme()).unwrap();
    assert!(read.members.iter().all(|one| one.id != id("bob")));

    let shown = doc.body.to_departments_and_teams();
    assert!(
        shown.people.iter().all(|one| one.id != id("bob")),
        "an older client lists no node account among the people"
    );
    assert!(shown.validate().is_ok());

    let back = set_node(&alice.node, &acme(), &id("bob"), false).unwrap();
    assert!(!back.body.member(&id("bob")).unwrap().is_node());
    assert_eq!(every_change(&doc.body, &back.body), ["make bob a person"]);
}

#[tokio::test]
async fn a_request_addressed_to_a_node_account_goes_to_the_teams_owner() {
    let (alice, _bob) = with_bob().await;
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("reviewer".into(), id("bob"));
            config.teams[0].people.insert("lead".into(), id("alice"));
        })
        .unwrap();
    let doc = set_node(&alice.node, &acme(), &id("bob"), true).unwrap();
    let config = alice.node.config();
    let hosted = &config.teams[0];
    let addressee = hosted.addressee(Some("reviewer"));
    assert_eq!(answerers(&doc.body, hosted, addressee), [&id("alice")]);
    let warned = orgs::addressees_that_sign_nothing(&alice.node).unwrap();
    assert_eq!(warned.len(), 1);
    assert_eq!(
        (warned[0].name.as_str(), &warned[0].id),
        ("reviewer", &id("bob"))
    );
}

#[tokio::test]
async fn an_account_with_a_device_or_the_roots_account_is_not_a_node() {
    let (alice, bob) = with_bob().await;
    device(&bob).await;
    let refused = set_node(&alice.node, &acme(), &id("bob"), true).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest, "{refused:?}");
    assert!(refused.message.contains("device"), "{}", refused.message);

    let root = current(&alice).body.root.account.clone();
    let person = current(&alice)
        .body
        .people
        .iter()
        .find(|one| one.account == root)
        .unwrap()
        .id
        .clone();
    // The root's person owns the team here too, which is refused on its own; bob owns it for this case.
    alice
        .node
        .update_config(|config| {
            let team = config.teams.remove(0);
            let owned = agency_core::config::HostedTeam::new(
                team.org.clone(),
                team.team.clone(),
                id("bob"),
                team.runtime.clone(),
            );
            config.teams.insert(0, owned);
        })
        .unwrap();
    let refused = set_node(&alice.node, &acme(), &person, true).unwrap_err();
    assert!(refused.message.contains("root"), "{}", refused.message);
}

#[tokio::test]
async fn an_org_with_departments_has_no_node_accounts_and_a_second_mark_is_refused() {
    let (alice, _) = alice().await;
    let refused = set_node(&alice.node, &acme(), &id("alice"), true).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.message.contains("move it to units"),
        "{}",
        refused.message
    );

    let (alice, _bob) = with_bob().await;
    set_node(&alice.node, &acme(), &id("bob"), true).unwrap();
    let twice = set_node(&alice.node, &acme(), &id("bob"), true).unwrap_err();
    assert_eq!(twice.kind, ErrorKind::Conflict);
    let nobody = set_node(&alice.node, &acme(), &id("zed"), true).unwrap_err();
    assert_eq!(nobody.kind, ErrorKind::NotFound);
}

#[tokio::test]
async fn a_request_addressed_to_an_agent_goes_to_the_teams_owner() {
    use agency_proto::org_units::Agent;
    let (alice, _bob) = with_bob().await;
    let doc = orgs::amend(&alice.node, &acme(), |body| {
        *body = body
            .clone()
            .with_agents(vec![Agent::new(id("planner"), "Planner", None)]);
        Ok(())
    })
    .unwrap();
    alice
        .node
        .update_config(|config| {
            config.teams[0]
                .people
                .insert("planner".into(), id("planner"));
            config.teams[0].people.insert("reviewer".into(), id("bob"));
        })
        .unwrap();
    let config = alice.node.config();
    let hosted = &config.teams[0];
    assert_eq!(
        answerers(&doc.body, hosted, hosted.addressee(Some("planner"))),
        [&id("alice")]
    );
    assert_eq!(
        answerers(&doc.body, hosted, hosted.addressee(Some("reviewer"))),
        [&id("bob")],
        "a person stays the addressee"
    );
    let warned = orgs::addressees_that_sign_nothing(&alice.node).unwrap();
    let names: Vec<&str> = warned.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["planner"]);
}

#[tokio::test]
async fn a_member_added_as_a_node_account_is_said_as_one() {
    let (alice, _) = alice().await;
    move_to_units(&alice);
    let before = current(&alice).body;
    let key = agency_proto::AccountKey::from_seed([0x21; 32]).public();
    let doc = orgs::amend(&alice.node, &acme(), |body| {
        let mut host = agency_proto::Person::new(id("host"), "Host", id("host"), key);
        host.kind = Some(agency_proto::org_units::MemberKind::Node);
        body.people.push(host);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        every_change(&before, &doc.body),
        ["add member host (\"Host\") as an account that only hosts teams"]
    );
}

#[tokio::test]
async fn the_owner_of_a_team_here_is_not_made_a_node_account_and_one_elsewhere_is_warned_of() {
    let (alice, _bob) = with_bob().await;
    alice
        .node
        .update_config(|config| {
            let at = 0;
            let team = config.teams.remove(at);
            let owned = agency_core::config::HostedTeam::new(
                team.org.clone(),
                team.team.clone(),
                id("bob"),
                team.runtime.clone(),
            );
            config.teams.insert(at, owned);
        })
        .unwrap();
    let refused = set_node(&alice.node, &acme(), &id("bob"), true).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("owns team acme/app"),
        "{}",
        refused.message
    );
    assert!(current(&alice)
        .body
        .member(&id("bob"))
        .is_some_and(|bob| !bob.is_node()));
    assert!(
        orgs::teams_owned_by_node_accounts(&alice.node)
            .unwrap()
            .is_empty(),
        "a person owning a team is no warning"
    );

    // The same org as another node has it, where the mark came from the root: the warning names the team.
    orgs::amend(&alice.node, &acme(), |body| {
        let bob = body
            .people
            .iter_mut()
            .find(|one| one.id == id("bob"))
            .unwrap();
        bob.kind = Some(agency_proto::org_units::MemberKind::Node);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        orgs::teams_owned_by_node_accounts(&alice.node).unwrap(),
        [(acme(), id("app"), id("bob"))]
    );
}
