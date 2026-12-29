//! What a machine that slept has kept is as old as the node's clock says, not as young as the clock that stood still.
use super::*;
use crate::memory::{ManualClock, MemoryDelivery};
use agency_proto::clock::{self, Duration as Span};

const HOUR: Duration = Duration::from_secs(3600);

fn cached(stale_for: Duration) -> (CachedDelivery<MemoryDelivery>, MemoryDelivery, ManualClock) {
    let memory = MemoryDelivery::default();
    {
        let mut state = memory.0.lock().unwrap();
        state.facts = Some(Ok(DeliveryFacts::default()));
        state.issues = Some(Ok(OpenIssues::default()));
    }
    let clock = ManualClock::at("2026-11-23T23:00:00Z");
    let delivery = CachedDelivery::new(
        memory.clone(),
        Duration::from_secs(600),
        stale_for,
        Arc::new(clock.clone()),
    );
    (delivery, memory, clock)
}

fn app() -> DeliverySite {
    DeliverySite::new(vec!["acme/app".into()])
}

fn since() -> OffsetDateTime {
    clock::parse("2026-11-10T00:00:00Z").unwrap()
}

#[tokio::test]
async fn what_was_read_before_a_sleep_is_as_old_as_the_sleep_was_long() {
    let (delivery, _, clock) = cached(24 * HOUR);
    delivery.facts(&app(), since()).await.unwrap();
    clock.advance(Span::hours(9));
    let served = delivery.facts(&app(), since()).await.unwrap();
    assert!(served.age.unwrap() >= 9 * HOUR, "{:?}", served.age);
}

#[tokio::test]
async fn what_a_sleep_made_too_old_to_serve_is_read_again() {
    let (delivery, memory, clock) = cached(HOUR);
    delivery.facts(&app(), since()).await.unwrap();
    let site = app();
    let issues = || delivery.open_issues_within(&site, since(), HOUR);
    issues().await.unwrap();
    clock.advance(Span::hours(9));
    let facts = delivery.facts(&app(), since()).await.unwrap();
    assert!(facts.age.unwrap() < HOUR, "{:?}", facts.age);
    issues().await.unwrap();
    let state = memory.0.lock().unwrap();
    assert_eq!((state.asked.len(), state.issues_asked.len()), (2, 2));
}

#[tokio::test]
async fn a_clock_set_back_makes_nothing_younger() {
    let (delivery, _, clock) = cached(24 * HOUR);
    delivery.facts(&app(), since()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    clock.advance(Span::hours(-1));
    let served = delivery.facts(&app(), since()).await.unwrap();
    assert!(
        served.age.unwrap() >= Duration::from_millis(30),
        "{:?}",
        served.age
    );
}

#[tokio::test]
async fn a_read_is_as_old_as_its_beginning() {
    let (delivery, memory, clock) = cached(24 * HOUR);
    memory.0.lock().unwrap().delay = Duration::from_millis(200);
    let asked = app();
    let (read, ()) = tokio::join!(delivery.facts(&asked, since()), async {
        // The machine sleeps while the read is under way.
        tokio::time::sleep(Duration::from_millis(30)).await;
        clock.advance(Span::hours(1));
    });
    let age = read.unwrap().age;
    assert!(age.unwrap() >= HOUR, "{age:?}");
}
