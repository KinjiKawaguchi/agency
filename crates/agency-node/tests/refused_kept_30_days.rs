//! A refused parcel is kept 30 days after it was refused, then the node deletes it, and only it (agency#3020).
mod common;

use agency_core::outbox::{prune_refused_parcels, REFUSED_KEEP_DAYS};
use agency_proto::clock;
use common::alice;
use std::fs::{self, File};
use std::time::{Duration, SystemTime};

fn write_aged(path: &std::path::Path, age: Duration, now: SystemTime) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "{}").unwrap();
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(now - age)
        .unwrap();
}

#[tokio::test]
async fn the_node_deletes_the_refused_parcels_past_30_days_by_its_own_clock_and_keeps_everything_else(
) {
    let (alice, _) = alice().await;
    let now = SystemTime::from(alice.node.now());
    let day = Duration::from_secs(24 * 3600);
    let limit = day * REFUSED_KEEP_DAYS;
    assert_eq!(REFUSED_KEEP_DAYS, 30);
    let root = alice.data_dir();
    write_aged(
        &root.join("refused/inside.json"),
        limit - Duration::from_secs(1),
        now,
    );
    write_aged(
        &root.join("refused/past.json"),
        limit + Duration::from_secs(1),
        now,
    );
    write_aged(&root.join("outbox/waiting.json"), limit * 10, now);
    assert!(clock::parse(&alice.node.now_text()).is_some());

    prune_refused_parcels(&alice.node).unwrap();

    assert!(root.join("refused/inside.json").exists());
    assert!(!root.join("refused/past.json").exists());
    assert!(
        root.join("outbox/waiting.json").exists(),
        "the outbox is not pruned"
    );
}

#[tokio::test]
async fn the_nodes_daily_pass_deletes_a_refused_parcel_past_30_days() {
    let (alice, _) = alice().await;
    let now = SystemTime::from(alice.node.now());
    let past = alice.data_dir().join("refused/past.json");
    write_aged(&past, Duration::from_secs(31 * 24 * 3600), now);

    agency_node::background::prune_refused(alice.node.clone(), alice.logger()).await;

    assert!(!past.exists());
}
