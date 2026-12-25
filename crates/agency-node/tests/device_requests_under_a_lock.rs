//! Device requests are saved under a lock (docs/data.md, `device-requests.lock`): a request reads the file, adds
//! itself and writes it back, and a command of the CLI does so in another process than the node that serves, so two
//! at once must both be kept.
mod common;

use agency_adapters::files::DataDir;
use agency_adapters::memory::{MemoryDelivery, MemoryRootKeys, MemoryRuntime};
use agency_core::devices::request_device;
use agency_core::ports::DeviceRequestStore;
use agency_core::{ErrorKind, Node};
use agency_node::Overrides;
use agency_proto::client::DeviceRequestInput;
use agency_proto::AccountKey;
use common::{alice, Running};
use std::sync::{Arc, Barrier};

/// A second node on the data directory of `running`, at the same time: what a command of the CLI is while the first
/// one serves.
fn the_cli_on(running: &Running) -> Arc<Node> {
    agency_node::open(
        DataDir::new(running.data_dir()),
        Overrides {
            runtime: Some(Arc::new(MemoryRuntime::default())),
            clock: Some(Arc::new(running.clock.clone())),
            delivery: Some(Arc::new(MemoryDelivery::default())),
            root_keys: Some(Arc::new(MemoryRootKeys::default())),
            ..Overrides::default()
        },
    )
    .expect("the data directory opens")
    .node
}

fn input(seed: u8) -> DeviceRequestInput {
    DeviceRequestInput {
        label: format!("Device {seed}"),
        public_key: AccountKey::from_seed([seed; 32]).public(),
        custody: None,
    }
}

fn kept(running: &Running) -> Vec<String> {
    let mut labels: Vec<String> = DataDir::new(running.data_dir())
        .device_requests()
        .unwrap()
        .into_iter()
        .map(|record| record.label)
        .collect();
    labels.sort();
    labels
}

#[tokio::test]
async fn two_requests_made_at_once_by_the_node_and_by_a_command_are_both_kept() {
    let (alice, _) = alice().await;
    let cli = the_cli_on(&alice);
    let node = alice.node.clone();
    let file = alice.data_dir().join("device-requests.json");
    for round in 0..150u8 {
        let _ = std::fs::remove_file(&file);
        let start = Arc::new(Barrier::new(2));
        let ask = |who: Arc<Node>, seed: u8| {
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                request_device(&who, input(seed)).unwrap();
            })
        };
        let (one, other) = (ask(node.clone(), 10), ask(cli.clone(), 11));
        one.join().unwrap();
        other.join().unwrap();
        assert_eq!(
            kept(&alice),
            ["Device 10", "Device 11"],
            "round {round}: a request was made and is gone"
        );
    }
}

// More than one thread: the request below hands its thread over while it waits, and the reads must go on.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_node_that_serves_does_not_stall_on_a_holder_of_the_lock_that_is_alive() {
    let (alice, _) = alice().await;
    let held = DataDir::new(alice.data_dir())
        .lock_device_requests(true)
        .unwrap()
        .expect("a command takes it");

    let node = alice.node.clone();
    let started = std::time::Instant::now();
    let asking = tokio::spawn(async move { request_device(&node, input(10)) });

    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let me = common::get(&alice, "/api/me")
        .timeout(std::time::Duration::from_secs(1))
        .send()
        .await
        .expect("a read is answered while a request waits for the lock");
    assert!(me.status().is_success(), "{}", me.status());

    let refused = tokio::time::timeout(std::time::Duration::from_secs(8), asking)
        .await
        .expect("the request gives up, it does not wait for the holder")
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Unavailable, "{refused:?}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(6),
        "about two seconds, not the holder's time: {:?}",
        started.elapsed()
    );
    assert!(kept(&alice).is_empty(), "nothing was written");

    drop(held);
    request_device(&alice.node, input(10)).unwrap();
    assert_eq!(kept(&alice), ["Device 10"]);
}

#[tokio::test]
async fn a_command_of_the_cli_waits_for_the_holder_and_then_makes_its_request() {
    let (alice, _) = alice().await;
    let cli = the_cli_on(&alice);
    let held = DataDir::new(alice.data_dir())
        .lock_device_requests(true)
        .unwrap()
        .expect("another command takes it");
    let asking = std::thread::spawn(move || {
        let started = std::time::Instant::now();
        request_device(&cli, input(10)).unwrap();
        started.elapsed()
    });
    // Longer than the node that serves tries for, so that a command that only tried would have given up.
    std::thread::sleep(std::time::Duration::from_millis(3000));
    assert!(
        !asking.is_finished(),
        "the command waits while the lock is held"
    );
    drop(held);
    let waited = asking.join().unwrap();
    assert!(
        waited >= std::time::Duration::from_millis(2900),
        "{waited:?}"
    );
    assert_eq!(kept(&alice), ["Device 10"]);
}

#[cfg(unix)]
#[tokio::test]
async fn the_lock_file_is_made_for_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let (alice, _) = alice().await;
    drop(
        DataDir::new(alice.data_dir())
            .lock_device_requests(true)
            .unwrap(),
    );
    let mode = std::fs::metadata(alice.data_dir().join("device-requests.lock"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o077, 0, "{mode:o}");
}

/// A request file that cannot be read is never taken for no request: a new request fails and does not write over it,
/// and the list of devices, which shows the waiting ones, fails instead of showing none.
#[tokio::test]
async fn a_request_file_that_cannot_be_read_is_not_written_over() {
    let (alice, _) = alice().await;
    let path = alice.data_dir().join("device-requests.json");
    std::fs::write(&path, "{ not requests").unwrap();
    let error = request_device(&alice.node, input(1)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Internal);
    assert!(
        error
            .message
            .starts_with("device-requests.json of this node could not be read"),
        "{}",
        error.message
    );
    assert!(!error.message.contains("not requests"), "{}", error.message);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{ not requests",
        "not written over"
    );
    let listed = agency_core::devices::device_list(&alice.node).unwrap_err();
    assert!(
        listed.message.contains("device-requests.json"),
        "{}",
        listed.message
    );
}
