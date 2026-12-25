//! A member's node that missed an org's versions catches up from the root's node it joined through (agency#1077). In
//! an org whose root's node runs no team, the root sends a version only to the nodes that run the org's teams, and a
//! member's node reads newer versions only from a team's node: a node that joined early saw neither the later joins
//! nor, once it was given a team, the versions between its own and the one that placed the team.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::invites::{invite, join, Joined};
use agency_core::orgs;
use agency_core::outbox::deliver_due;
use agency_core::views::refresh;
use agency_proto::org::{OrgDefinition, SignedOrg, TeamPlace};
use agency_proto::{Kind, Role, Signed};
use common::{alice, id, memory_runtime, node, Running};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// An org of alice's whose root's node runs no team of it, so that no member's node has a team node to read it from.
fn beta(alice: &Running) {
    orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
}

async fn joined_beta(alice: &Running, name: &str) -> Running {
    let (runtime, _) = memory_runtime();
    let member = node(name, runtime).await;
    let link = invite(&alice.node, &id("beta"), None, Role::Member).unwrap();
    let joined = join(&member.node, &link, |_| true).await.unwrap();
    assert!(matches!(joined, Joined::Member(_)), "{joined:?}");
    member
}

fn version(running: &Running) -> u64 {
    running
        .node
        .store()
        .load_org(&id("beta"))
        .unwrap()
        .unwrap()
        .body
        .version
}

/// Has `member` run the team `team` of beta, and returns where it is.
fn host(member: &Running, team: &str) -> TeamPlace {
    member
        .node
        .update_config(|config| {
            let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("beta"), id(team), id("alice"), runtime));
        })
        .unwrap();
    TeamPlace::new(id(team), team, member.url())
}

#[tokio::test]
async fn member_nodes_that_missed_versions_take_the_one_that_places_their_teams() {
    let (alice, _) = alice().await;
    beta(&alice);
    let mut members = vec![];
    for index in 0..5 {
        members.push(joined_beta(&alice, &format!("n{index}")).await);
    }
    assert!(
        version(&members[0]) < version(&alice) - 1,
        "the first to join missed the later joins"
    );
    let places: Vec<TeamPlace> = members
        .iter()
        .enumerate()
        .map(|(index, member)| host(member, &format!("t{index}")))
        .collect();
    orgs::amend(&alice.node, &id("beta"), |body| {
        body.teams_mut().extend(places);
        Ok(())
    })
    .unwrap();

    deliver_due(&alice.node).await.unwrap();
    for member in &members {
        assert_eq!(version(member), version(&alice), "{}", member.url());
    }
    refresh(&alice.node).await.unwrap();
    for index in 0..5 {
        let replica = alice
            .node
            .store()
            .load_replica(&id("beta"), &id(&format!("t{index}")))
            .unwrap()
            .unwrap();
        assert!(replica.error.is_none(), "t{index}: {:?}", replica.error);
        assert!(replica.view.is_some(), "t{index} was read");
    }
}

#[tokio::test]
async fn a_member_node_that_runs_no_team_follows_the_versions_from_the_root() {
    let (alice, _) = alice().await;
    beta(&alice);
    let first = joined_beta(&alice, "n0").await;
    let _second = joined_beta(&alice, "n1").await;
    assert_eq!(version(&first) + 1, version(&alice));

    refresh(&first.node).await.unwrap();
    assert_eq!(version(&first), version(&alice));
}

/// The next version after `doc` as `signer` signs it with `key`, `ahead` versions on.
fn forged(doc: &SignedOrg, ahead: u64, signer: &Running) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(doc, doc.body.at.clone());
    body.version = doc.body.version + ahead;
    body.label = "Not alice's".into();
    Signed::sign(Kind::Org, body, signer.node.account(), signer.node.key()).unwrap()
}

#[tokio::test]
async fn a_version_ahead_that_the_root_did_not_sign_reads_nothing_from_the_root() {
    let (alice, _) = alice().await;
    beta(&alice);
    let first = joined_beta(&alice, "n0").await;
    let second = joined_beta(&alice, "n1").await;
    let behind = version(&first);
    let latest = alice.node.store().load_org(&id("beta")).unwrap().unwrap();

    let posted = reqwest::Client::new()
        .post(format!("{}/fed/v1/orgs/beta/definition", first.url()))
        .json(&forged(&latest, 1, &second))
        .send()
        .await
        .unwrap();
    assert!(posted.status().is_client_error(), "{}", posted.status());
    assert_eq!(
        version(&first),
        behind,
        "a version the root did not sign is no reason to read the root's node"
    );
}

/// A listener in the place of the root's node that counts the connections made to it and closes each at once, as a
/// root's node that is down would leave them unanswered.
fn counting_root() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let count = Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            counted.fetch_add(1, Ordering::SeqCst);
            drop(stream);
        }
    });
    (origin, count)
}

async fn post(member: &Running, doc: &SignedOrg) -> reqwest::StatusCode {
    reqwest::Client::new()
        .post(format!("{}/fed/v1/orgs/beta/definition", member.url()))
        .json(doc)
        .send()
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn reposts_of_a_version_whose_catch_up_failed_read_the_root_once_a_wait() {
    let (alice, _) = alice().await;
    beta(&alice);
    let first = joined_beta(&alice, "n0").await;
    for name in ["n1", "n2"] {
        joined_beta(&alice, name).await;
    }
    let latest = alice.node.store().load_org(&id("beta")).unwrap().unwrap();
    assert!(version(&first) + 1 < latest.body.version);
    let (root, reads) = counting_root();
    first
        .node
        .update_config(|config| {
            for trusted in config
                .trusted
                .iter_mut()
                .filter(|one| one.org == id("beta"))
            {
                trusted.root_node = Some(root.clone());
            }
        })
        .unwrap();

    assert_eq!(post(&first, &latest).await, 503, "the root's node is down");
    let once = reads.load(Ordering::SeqCst);
    assert!(once > 0, "the first post read the root's node");
    assert_eq!(post(&first, &latest).await, 503, "try later, as before");
    assert_eq!(
        reads.load(Ordering::SeqCst),
        once,
        "a repost within the wait reads nothing"
    );
    first.clock.advance(agency_proto::clock::Duration::seconds(
        agency_core::node::CATCH_UP_WAIT_SECONDS,
    ));
    assert_eq!(post(&first, &latest).await, 503);
    assert!(
        reads.load(Ordering::SeqCst) > once,
        "after the wait, the root's node is read again"
    );
}

#[tokio::test]
async fn a_node_with_a_team_node_to_read_from_does_not_wait_for_the_roots_node() {
    let (mut alice, _) = alice().await;
    beta(&alice);
    let first = joined_beta(&alice, "n0").await;
    let second = joined_beta(&alice, "n1").await;
    let place = host(&second, "t1");
    orgs::amend(&alice.node, &id("beta"), |body| {
        body.teams_mut().push(place);
        Ok(())
    })
    .unwrap();
    deliver_due(&alice.node).await.unwrap();
    // The first node runs no team, so the root sends it nothing: it learns of the team from the root's node.
    refresh(&first.node).await.unwrap();
    assert_eq!(version(&first), version(&alice));

    orgs::amend(&alice.node, &id("beta"), |body| {
        body.label = "Beta, renamed".into();
        Ok(())
    })
    .unwrap();
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(
        version(&second),
        version(&alice),
        "the node that runs a team was sent it"
    );
    assert!(
        version(&first) < version(&alice),
        "the one that runs none was not"
    );

    alice.stop().await;
    refresh(&first.node).await.unwrap();
    assert_eq!(
        version(&first),
        version(&second),
        "read from the node that runs a team of the org, with the root's node down"
    );
}

/// Drops what alice's node still has queued for `member`, as if it had never been told.
fn leave_untold(alice: &Running, member: &Running) {
    for parcel in agency_core::outbox::pending(&alice.node).unwrap() {
        if parcel.to == member.url() {
            alice.node.store().remove_parcel(&parcel.id).unwrap();
        }
    }
}

#[tokio::test]
async fn a_team_node_that_serves_an_old_definition_is_no_end_of_what_a_member_node_learns() {
    let (alice, _) = alice().await;
    beta(&alice);
    let stale = joined_beta(&alice, "n0").await;
    let current = joined_beta(&alice, "n1").await;
    let carol = joined_beta(&alice, "n2").await;
    // The stale node's team comes first in the definition's order: it is the one a node with no team asks first.
    let places = vec![host(&stale, "app"), host(&current, "web")];
    orgs::amend(&alice.node, &id("beta"), |body| {
        body.teams_mut().extend(places);
        Ok(())
    })
    .unwrap();
    deliver_due(&alice.node).await.unwrap();
    let placed = version(&alice);
    assert_eq!(version(&stale), placed);
    // The member node that runs no team takes the version that places the teams, so that it knows where they are.
    refresh(&carol.node).await.unwrap();
    assert_eq!(version(&carol), placed);

    for label in ["Beta 2", "Beta 3", "Beta 4"] {
        orgs::amend(&alice.node, &id("beta"), |body| {
            body.label = label.into();
            Ok(())
        })
        .unwrap();
    }
    leave_untold(&alice, &stale);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(version(&stale), placed, "the stale node was told nothing");
    assert_eq!(version(&current), version(&alice));
    // Signed reads made in one second are refused as copies, and a clock moved alone makes reads come from the future.
    for running in [&alice, &stale, &current, &carol] {
        running
            .clock
            .advance(agency_proto::clock::Duration::seconds(5));
    }

    refresh(&carol.node).await.unwrap();
    assert_eq!(
        version(&carol),
        version(&alice),
        "the root's node is asked when the team node has nothing newer"
    );
}

#[tokio::test]
async fn a_team_node_that_does_not_answer_is_no_end_of_what_a_member_node_learns() {
    let (alice, _) = alice().await;
    beta(&alice);
    let mut away = joined_beta(&alice, "n0").await;
    let carol = joined_beta(&alice, "n1").await;
    let place = host(&away, "app");
    orgs::amend(&alice.node, &id("beta"), |body| {
        body.teams_mut().push(place);
        Ok(())
    })
    .unwrap();
    refresh(&carol.node).await.unwrap();
    assert_eq!(
        version(&carol),
        version(&alice),
        "it knows where the team is"
    );
    orgs::amend(&alice.node, &id("beta"), |body| {
        body.label = "Beta 2".into();
        Ok(())
    })
    .unwrap();
    away.stop().await;
    for running in [&alice, &carol] {
        running
            .clock
            .advance(agency_proto::clock::Duration::seconds(5));
    }

    refresh(&carol.node).await.unwrap();
    assert_eq!(
        version(&carol),
        version(&alice),
        "the root's node is asked when the team node fails"
    );
}
