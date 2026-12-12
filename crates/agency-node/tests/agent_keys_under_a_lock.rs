//! Agent key grants are changed under a lock (docs/data.md, `agent-keys.lock`): `agency agent-key add` and `revoke`
//! read the grants, change them and write them back, and the node that serves writes them too, so a change made
//! meanwhile by another holder is never lost. A revoke that another writer wrote over would leave the key granted.
mod common;

use agency_adapters::files::DataDir;
use agency_core::agent_keys::{self, AgentKeyGrant, NewGrant, DEFAULT_DAYS};
use agency_core::ports::AgentKeyStore;
use agency_proto::clock::OffsetDateTime;
use agency_proto::{AccountKey, PublicKey};
use common::{alice, id, Running};
use std::thread::JoinHandle;
use std::time::Duration;

fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn new(seed: u8) -> NewGrant {
    NewGrant {
        org: id("acme"),
        team: id("app"),
        participant: "dev".into(),
        public_key: key(seed),
        days: DEFAULT_DAYS,
        callers: Vec::new(),
    }
}

fn grants(alice: &Running) -> Vec<AgentKeyGrant> {
    DataDir::new(alice.data_dir()).agent_keys().unwrap()
}

/// Has `change` (run on its own thread) wait while another holder keeps the lock and writes `meanwhile`, then checks
/// that it is done once the holder lets go: what it wrote keeps the holder's change.
fn waits_for_the_holder<T: Send + 'static>(
    alice: &Running,
    change: impl FnOnce(DataDir) -> T + Send + 'static,
    meanwhile: impl FnOnce(&DataDir),
) -> T {
    let store = DataDir::new(alice.data_dir());
    let held = store
        .lock_agent_keys(true)
        .unwrap()
        .expect("the holder takes it");
    let before = grants(alice);
    let other = DataDir::new(alice.data_dir());
    let changing: JoinHandle<T> = std::thread::spawn(move || change(other));
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        !changing.is_finished(),
        "the change waits for the holder of the lock"
    );
    assert_eq!(grants(alice), before, "and has written nothing yet");
    meanwhile(&store);
    drop(held);
    changing.join().unwrap()
}

#[tokio::test]
async fn a_grant_and_a_revoke_wait_for_another_holder_of_the_lock_and_keep_its_change() {
    let (alice, _) = alice().await;
    let now = OffsetDateTime::now_utc();
    let store = DataDir::new(alice.data_dir());
    agent_keys::add_grant(&store, new(1), now).unwrap();

    let fingerprint = key(1).fingerprint();
    let added = waits_for_the_holder(
        &alice,
        move |store| agent_keys::add_grant(&store, new(2), now),
        |store| {
            let (revoked, _) =
                agent_keys::revoke(&store.agent_keys().unwrap(), &fingerprint, now).unwrap();
            store.save_agent_keys(&revoked).unwrap();
        },
    );
    assert!(added.is_ok(), "{added:?}");
    let kept = grants(&alice);
    assert_eq!(kept.len(), 2);
    assert!(
        kept[0].revoked_at.is_some(),
        "the revoke written meanwhile is kept"
    );

    let fingerprint = key(2).fingerprint();
    let revoked = waits_for_the_holder(
        &alice,
        move |store| agent_keys::revoke_grant(&store, &fingerprint, now),
        |store| {
            let config = agency_core::ports::ConfigStore::load_config(store).unwrap();
            let (added, _) =
                agent_keys::add(&config, None, &store.agent_keys().unwrap(), new(3), now).unwrap();
            store.save_agent_keys(&added).unwrap();
        },
    );
    assert!(revoked.is_ok(), "{revoked:?}");
    let kept = grants(&alice);
    assert_eq!(kept.len(), 3, "the grant added meanwhile is kept");
    assert!(kept[1].revoked_at.is_some() && kept[2].revoked_at.is_none());
}
