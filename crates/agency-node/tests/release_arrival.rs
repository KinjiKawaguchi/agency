//! How long a release took to reach the nodes of an owner ("Release arrival" of docs/protocol.md): what each node says
//! of its releases, which nodes count as the owner's, and the number that comes of it. Two real nodes over HTTP; all
//! times are made up.
mod common;

use agency_core::about::NODE_VERSION;
use agency_core::peer_about::read_origin;
use agency_core::ports::ArrivalDay;
use agency_core::releases::release_arrivals;
use agency_core::views::refresh;
use agency_proto::clock::{self, Duration};
use agency_proto::Date;
use common::{alice, id, joined_bob, Running};

/// Both nodes' clocks move on together: a node refuses a signed read whose time is far from its own.
fn pass(alice: &Running, bob: &Running, by: Duration) {
    alice.clock.advance(by);
    bob.clock.advance(by);
}

/// On 2026-11-25: bob's node ran this release from 13:00, alice's from 14:00, and GitHub published it at 12:00. Then
/// a day passes. With `bob_owns`, the team on alice's node is bob's, so alice's node is one of bob's.
async fn a_day_after_a_release(bob_owns: bool) -> (Running, Running) {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    if bob_owns {
        alice
            .node
            .update_config(|config| config.teams[0].owner = id("bob"))
            .unwrap();
    }
    pass(&alice, &bob, Duration::hours(25));
    refresh(&bob.node).await.unwrap();
    pass(&alice, &bob, Duration::hours(1));
    refresh(&alice.node).await.unwrap();
    read_origin(&bob.node, &id("acme"), &alice.url())
        .await
        .unwrap();
    refresh(&bob.node).await.unwrap();
    let at = clock::parse("2026-11-25T12:00:00Z").unwrap();
    bob.delivery.0.lock().unwrap().published = Some(Ok([(NODE_VERSION.into(), at)].into()));
    pass(&alice, &bob, Duration::hours(24));
    (alice, bob)
}

fn arrived_after(hours: u64) -> Option<Vec<ArrivalDay>> {
    Some(vec![ArrivalDay {
        date: Date::parse("2026-11-25").unwrap(),
        seconds: hours * 3600,
        releases: 1,
    }])
}

#[tokio::test]
async fn the_owners_other_node_counts_with_what_its_about_says_it_ran() {
    let (_alice, bob) = a_day_after_a_release(true).await;
    let found = release_arrivals(&bob.node, &id("acme")).await;
    assert_eq!(found, arrived_after(2));
    // The date is kept: GitHub is not asked again for a release it has dated.
    assert_eq!(release_arrivals(&bob.node, &id("acme")).await, found);
    assert_eq!(bob.delivery.0.lock().unwrap().published_asked, 1);
}

#[tokio::test]
async fn a_node_that_runs_only_teams_of_others_does_not_count() {
    let (_alice, bob) = a_day_after_a_release(false).await;
    let found = release_arrivals(&bob.node, &id("acme")).await;
    assert_eq!(found, arrived_after(1));
}

#[tokio::test]
async fn dates_that_cannot_be_read_give_no_number_at_all() {
    let (_alice, bob) = a_day_after_a_release(true).await;
    bob.delivery.0.lock().unwrap().published = Some(Err("GitHub did not answer".into()));
    assert_eq!(release_arrivals(&bob.node, &id("acme")).await, None);
}

#[tokio::test]
async fn a_node_is_said_to_have_run_only_on_the_days_it_was_read() {
    let (mut alice, bob) = a_day_after_a_release(true).await;
    alice.stop().await;
    // The pass says alice's node did not answer; what it keeps of the releases is what matters here.
    let _ = refresh(&bob.node).await;
    let book = bob.node.store().release_book().unwrap();
    let days: Vec<&String> = book.others[&alice.url()].days.iter().collect();
    assert_eq!(days, ["2026-11-25"]);
    assert!(book.own.days.contains("2026-11-26"), "{:?}", book.own.days);
}
