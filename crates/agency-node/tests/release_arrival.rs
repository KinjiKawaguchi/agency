//! How long a release took to reach the nodes of an owner ("Release arrival" of docs/protocol.md): what each node says
//! of its releases, which nodes count as the owner's, and the number that comes of it. Two real nodes over HTTP; all
//! times are made up.
mod common;

use agency_core::about::NODE_VERSION;
use agency_core::peer_about::read_origin;
use agency_core::plugins::node_numbers;
use agency_core::ports::{ArrivalDay, ReleaseArrivals};
use agency_core::releases::release_arrivals;
use agency_core::views::refresh;
use agency_proto::clock::{self, Duration};
use agency_proto::Date;
use common::plugins::in_units;
use common::{alice, id, joined_bob, Running};

/// Both nodes' clocks move on together: a node refuses a signed read whose time is far from its own.
fn pass(alice: &Running, bob: &Running, by: Duration) {
    alice.clock.advance(by);
    bob.clock.advance(by);
}

/// On 2026-11-25: bob's node ran this release from 13:00, alice's from 14:00, and GitHub published it at 12:00. Then
/// a day passes and bob's node reads alice's again. With `bob_owns`, the team on alice's node is bob's, so alice's
/// node is one of bob's.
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
    refresh(&bob.node).await.unwrap();
    (alice, bob)
}

fn one_day(hours: u64) -> Vec<ArrivalDay> {
    vec![ArrivalDay {
        date: Date::parse("2026-11-25").unwrap(),
        seconds: hours * 3600,
        releases: 1,
    }]
}

fn arrived_after(hours: u64) -> Option<ReleaseArrivals> {
    Some(ReleaseArrivals::Read(one_day(hours)))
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
    pass(&alice, &bob, Duration::hours(24));
    alice.stop().await;
    // The pass says alice's node did not answer; what it keeps of the releases is what matters here.
    let _ = refresh(&bob.node).await;
    let book = bob.node.store().release_book().unwrap();
    let days: Vec<&String> = book.others[&alice.url()].days.iter().collect();
    assert_eq!(days, ["2026-11-25", "2026-11-26"]);
    assert!(book.own.days.contains("2026-11-27"), "{:?}", book.own.days);
}

#[tokio::test]
async fn a_team_whose_kept_view_cannot_be_read_gives_no_number() {
    let (_alice, bob) = a_day_after_a_release(true).await;
    let kept = bob.data_dir().join("replicas/acme/app.json");
    assert!(kept.exists());
    std::fs::write(kept, "{ not json").unwrap();
    assert_eq!(release_arrivals(&bob.node, &id("acme")).await, None);
}

#[tokio::test]
async fn only_a_top_unit_is_told_how_long_releases_took() {
    let (alice, _) = alice().await;
    in_units(&alice, &["app"]);
    let at = clock::parse("2026-11-24T11:00:00Z").unwrap();
    alice.delivery.0.lock().unwrap().published = Some(Ok([(NODE_VERSION.into(), at)].into()));
    refresh(&alice.node).await.unwrap();
    alice.clock.advance(Duration::hours(24));
    refresh(&alice.node).await.unwrap();
    let told = |unit: &'static str| {
        let node = alice.node.clone();
        async move { node_numbers::release_arrivals(&node, &id("acme"), &id(unit)).await }
    };
    let top = told("product").await.unwrap();
    assert!(
        matches!(&top, ReleaseArrivals::Read(days) if days.len() == 1),
        "{top:?}"
    );
    assert_eq!(told("app").await.unwrap(), ReleaseArrivals::NotTheTopUnit);
}

#[tokio::test]
async fn a_node_of_the_owner_not_read_for_a_whole_day_is_said_to_hold_days_back() {
    let (mut alice, bob) = a_day_after_a_release(true).await;
    alice.stop().await;
    pass(&alice, &bob, Duration::hours(24));
    let _ = refresh(&bob.node).await;
    let found = release_arrivals(&bob.node, &id("acme")).await;
    assert_eq!(found, arrived_after(2), "read yesterday");
    pass(&alice, &bob, Duration::hours(24));
    let _ = refresh(&bob.node).await;
    let found = release_arrivals(&bob.node, &id("acme")).await;
    assert_eq!(found, Some(ReleaseArrivals::Held(one_day(2))));
}

#[tokio::test]
async fn a_node_of_the_owner_never_read_holds_every_day_back() {
    let (_alice, bob) = a_day_after_a_release(true).await;
    let mut book = bob.node.store().release_book().unwrap();
    book.others.clear();
    bob.node.store().save_release_book(&book).unwrap();
    let found = release_arrivals(&bob.node, &id("acme")).await;
    assert_eq!(found, Some(ReleaseArrivals::Held(vec![])));
}
