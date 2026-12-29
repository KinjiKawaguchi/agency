//! Agency's own releases are read once for every question about them.
use super::*;
use crate::memory::{ManualClock, MemoryDelivery};
use agency_proto::clock;

#[tokio::test]
async fn the_releases_are_read_once_and_served_from_what_was_read() {
    let memory = MemoryDelivery::default();
    let at = clock::parse("2026-11-10T00:00:00Z").unwrap();
    memory.0.lock().unwrap().published = Some(Ok([("0.2.0".to_owned(), at)].into()));
    let hour = Duration::from_secs(3600);
    let clock = Arc::new(ManualClock::at("2026-11-23T00:00:00Z"));
    let delivery = CachedDelivery::new(memory.clone(), hour, hour, clock);
    for _ in 0..2 {
        let wait = Duration::from_secs(5);
        let read = delivery.releases_published_within(wait).await.unwrap();
        assert_eq!(read.get("0.2.0"), Some(&at));
    }
    assert_eq!(memory.0.lock().unwrap().published_asked, 1);
}
