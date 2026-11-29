//! The configuration is written under a lock, from the file as it is (agency#889): a node that serves keeps
//! `config.json` in memory, and a command of the CLI writes the same file in another process, so each change is made
//! to what is on disk, and neither loses the other's.
mod common;

use agency_adapters::files::DataDir;
use agency_adapters::memory::{MemoryDelivery, MemoryRootKeys, MemoryRuntime};
use agency_core::ports::ConfigStore;
use agency_core::{ErrorKind, Node};
use agency_node::Overrides;
use agency_proto::Id;
use common::{alice, id, Running};
use std::sync::Arc;

/// A second node on the data directory of `running`: what a command of the CLI is while the first one serves.
fn the_cli_on(running: &Running) -> Arc<Node> {
    agency_node::open(
        DataDir::new(running.data_dir()),
        Overrides {
            runtime: Some(Arc::new(MemoryRuntime::default())),
            delivery: Some(Arc::new(MemoryDelivery::default())),
            root_keys: Some(Arc::new(MemoryRootKeys::default())),
            ..Overrides::default()
        },
    )
    .expect("the data directory opens")
    .node
}

fn on_disk(running: &Running) -> agency_core::config::NodeConfig {
    DataDir::new(running.data_dir()).load_config().unwrap()
}

#[tokio::test]
async fn a_change_the_cli_wrote_while_the_node_runs_is_kept_by_the_nodes_next_write() {
    let (alice, _) = alice().await;
    let cli = the_cli_on(&alice);

    // The command writes one field; the node serves on, with the copy it read at its start.
    cli.update_config(|config| config.account.label = "Written by the CLI".into())
        .unwrap();
    assert_ne!(
        alice.node.config().account.label,
        "Written by the CLI",
        "the node has not seen it yet"
    );

    // The node writes another field, and its write is made to the file as it is.
    alice
        .node
        .update_config(|config| config.trust(id("zeta"), "fingerprint-of-zeta".to_owned()))
        .unwrap();

    let file = on_disk(&alice);
    assert_eq!(
        file.account.label, "Written by the CLI",
        "the CLI's change survives"
    );
    assert!(
        file.trusted_fingerprint(&id("zeta")).is_some(),
        "and so does the node's"
    );
    assert_eq!(
        alice.node.config().account.label,
        "Written by the CLI",
        "the node takes the file's change up with its own"
    );
}

#[tokio::test]
async fn the_nodes_change_survives_a_cli_write_that_follows_it() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.trust(id("zeta"), "fingerprint-of-zeta".to_owned()))
        .unwrap();
    // A command that started after the node's write reads it.
    let cli = the_cli_on(&alice);
    cli.update_config(|config| config.account.label = "Written by the CLI".into())
        .unwrap();
    let file = on_disk(&alice);
    assert!(file.trusted_fingerprint(&id("zeta")).is_some());
    assert_eq!(file.account.label, "Written by the CLI");
}

/// How many times a writer below tries, and its first wait between tries, which doubles each time.
const TRIES: u32 = 8;
const FIRST_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// Trusts `org` through `writer`, trying again on `Unavailable` as a client of the node that serves does with its 503:
/// that node tries the lock for a couple of seconds only, which a busy machine can use up while the other writer
/// holds it. Every other error fails, and so do `TRIES` answers of `Unavailable` in a row.
fn trust_trying_again(writer: &Node, org: &Id) {
    let mut wait = FIRST_WAIT;
    for _ in 0..TRIES {
        match writer.update_config(|config| config.trust(org.clone(), "fingerprint".to_owned())) {
            Err(error) if error.kind == ErrorKind::Unavailable => {
                std::thread::sleep(wait);
                wait *= 2;
            }
            written => return written.unwrap(),
        }
    }
    panic!("{org}: the configuration's lock was taken for each of {TRIES} tries");
}

#[tokio::test]
async fn writers_in_two_threads_never_lose_each_others_changes() {
    let (alice, _) = alice().await;
    let cli = the_cli_on(&alice);
    let node = alice.node.clone();
    let rounds = 40;
    let write = |writer: Arc<Node>, prefix: &'static str| {
        std::thread::spawn(move || {
            for n in 0..rounds {
                let org: Id = Id::parse(&format!("{prefix}{n}")).unwrap();
                trust_trying_again(&writer, &org);
            }
        })
    };
    let (one, other) = (write(node, "node"), write(cli, "cli"));
    one.join().unwrap();
    other.join().unwrap();

    let file = on_disk(&alice);
    for prefix in ["node", "cli"] {
        for n in 0..rounds {
            let org: Id = Id::parse(&format!("{prefix}{n}")).unwrap();
            assert!(
                file.trusted_fingerprint(&org).is_some(),
                "{prefix}{n} was written and is gone"
            );
        }
    }
}

// More than one thread: the write below hands its thread over while it waits, and the reads must go on.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_node_that_serves_does_not_stall_on_a_holder_of_the_lock_that_is_alive() {
    let (alice, _) = alice().await;
    let held = DataDir::new(alice.data_dir())
        .lock_config(true)
        .unwrap()
        .expect("a command takes it");

    let node = alice.node.clone();
    let started = std::time::Instant::now();
    let writing = tokio::spawn(async move {
        node.update_config(|config| config.trust(id("zeta"), "fingerprint-of-zeta".to_owned()))
    });

    // While it tries, a read is answered at once.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let me = common::get(&alice, "/api/me")
        .timeout(std::time::Duration::from_secs(1))
        .send()
        .await
        .expect("a read is answered while a write waits for the lock");
    assert!(me.status().is_success(), "{}", me.status());

    let refused = tokio::time::timeout(std::time::Duration::from_secs(8), writing)
        .await
        .expect("the write gives up, it does not wait for the holder")
        .unwrap()
        .unwrap_err();
    assert_eq!(
        refused.kind,
        agency_core::ErrorKind::Unavailable,
        "{refused:?}"
    );
    assert!(
        started.elapsed() < std::time::Duration::from_secs(6),
        "about two seconds, not the holder's time: {:?}",
        started.elapsed()
    );
    assert!(on_disk(&alice).trusted_fingerprint(&id("zeta")).is_none());

    drop(held);
    alice
        .node
        .update_config(|config| config.trust(id("zeta"), "fingerprint-of-zeta".to_owned()))
        .unwrap();
    assert!(on_disk(&alice).trusted_fingerprint(&id("zeta")).is_some());
}

#[tokio::test]
async fn a_command_of_the_cli_waits_for_the_holder_and_then_writes() {
    let (alice, _) = alice().await;
    let cli = the_cli_on(&alice);
    let held = DataDir::new(alice.data_dir())
        .lock_config(true)
        .unwrap()
        .expect("another command takes it");
    let writing = std::thread::spawn(move || {
        let started = std::time::Instant::now();
        cli.update_config(|config| config.account.label = "Written after the wait".into())
            .unwrap();
        started.elapsed()
    });
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(
        !writing.is_finished(),
        "the command waits while the lock is held"
    );
    drop(held);
    let waited = writing.join().unwrap();
    assert!(
        waited >= std::time::Duration::from_millis(350),
        "{waited:?}"
    );
    assert_eq!(on_disk(&alice).account.label, "Written after the wait");
}

#[cfg(unix)]
#[tokio::test]
async fn the_lock_file_is_made_for_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| config.account.label = "Alice".into())
        .unwrap();
    let mode = std::fs::metadata(alice.data_dir().join("config.lock"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "{mode:o}");
}
