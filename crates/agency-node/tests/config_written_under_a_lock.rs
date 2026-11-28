//! The configuration is written under a lock, from the file as it is (agency#889): a node that serves keeps
//! `config.json` in memory, and a command of the CLI writes the same file in another process, so each change is made
//! to what is on disk, and neither loses the other's.
mod common;

use agency_adapters::files::DataDir;
use agency_adapters::memory::{MemoryDelivery, MemoryRootKeys, MemoryRuntime};
use agency_core::ports::ConfigStore;
use agency_core::Node;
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
                writer
                    .update_config(|config| config.trust(org, "fingerprint".to_owned()))
                    .unwrap();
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
