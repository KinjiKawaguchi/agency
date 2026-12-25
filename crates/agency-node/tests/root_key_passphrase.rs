//! A root's node whose root key is kept under a passphrase never signs because someone else asked: the key asks at each
//! signing, so the node holds the change for `agency root-sign`, as it does for a key that asks for presence, while a
//! root key that asks nothing keeps signing at once.
mod common;

use agency_core::devices::{add_device, Added};
use agency_core::orgs;
use agency_core::pending_root::{self, sign_held};
use agency_proto::client::DeviceChangeOutcome;
use agency_proto::AccountKey;
use common::{alice, id, joined_bob};

async fn bob_asks_for_a_device(
    alice: &common::Running,
    bob: &common::Running,
) -> Vec<(agency_proto::Id, Added)> {
    let _ = alice;
    let key = AccountKey::generate();
    add_device(&bob.node, "Laptop", &key.public(), None)
        .await
        .unwrap()
}

fn version(alice: &common::Running) -> u64 {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version
}

#[tokio::test]
async fn a_change_waits_for_root_sign_when_the_root_key_asks_for_a_passphrase() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    alice.root_keys.seal_new_keys(true);
    orgs::rotate_root(&alice.node, &id("acme")).unwrap();
    let before = version(&alice);
    assert!(
        alice.root_keys.prompts().is_empty(),
        "the rotation is signed by the old key"
    );

    let added = bob_asks_for_a_device(&alice, &bob).await;
    assert!(
        matches!(&added[..], [(_, Added::Done(result))] if result.outcome == DeviceChangeOutcome::Pending),
        "{added:?}"
    );
    assert!(
        alice.root_keys.prompts().is_empty(),
        "nobody else makes the question appear"
    );
    assert_eq!(version(&alice), before, "nothing was signed");
    assert_eq!(pending_root::waiting(&alice.node).unwrap().len(), 1);

    let held: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    let run = sign_held(&alice.node, &id("acme"), &held).await.unwrap();
    assert_eq!(run.signed.len(), 1);
    assert_eq!(
        alice.root_keys.prompts().len(),
        1,
        "one question for the run"
    );
    assert_eq!(version(&alice), before + 1);
}

#[tokio::test]
async fn a_root_key_that_asks_nothing_signs_a_change_at_once() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    orgs::rotate_root(&alice.node, &id("acme")).unwrap();
    let before = version(&alice);
    let added = bob_asks_for_a_device(&alice, &bob).await;
    assert!(
        matches!(&added[..], [(_, Added::Done(result))] if result.outcome != DeviceChangeOutcome::Pending),
        "{added:?}"
    );
    assert_eq!(version(&alice), before + 1);
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
}

// A rotation never moves a key kept under a passphrase to a plain file without being told to (RED-94), and a flag for a
// passphrase is refused where the keychain keeps the keys.
mod rotation {
    use super::*;
    use agency_adapters::files::DataDir;
    use agency_adapters::root_key_seal::Passphrase;
    use agency_adapters::root_keys::{FileRootKeys, Passphrases};
    use agency_core::config::RootKeyStore;
    use agency_node::passphrase_prompt::{
        choose_for_new_key, choose_for_rotation, plain_new_key_notice, KEYCHAIN_REFUSAL,
    };
    use agency_node::{Opened, Overrides};
    use agency_proto::Id;
    use std::sync::{Arc, Mutex};

    /// A person who keeps the keys that are made now under `new_key`, or under none, and types `typed` at a question.
    struct Typed {
        new_key: Mutex<Option<String>>,
    }

    impl Passphrases for Typed {
        fn for_new_key(&self, _org: &Id) -> Result<Option<Passphrase>, String> {
            Ok(self.new_key.lock().unwrap().clone().map(Passphrase::new))
        }

        fn to_open(&self, _org: &Id, _attempt: u8) -> Result<Passphrase, String> {
            Ok(Passphrase::new("secret".into()))
        }
    }

    struct Held {
        opened: Opened,
        keys_dir: std::path::PathBuf,
        typed: Arc<Typed>,
        /// Alice's node, whose data directory the other node is opened over.
        _alice: common::Running,
        _dir: tempfile::TempDir,
    }

    /// A node over alice's data directory whose root keys are files under a temporary directory.
    async fn holding_files() -> Held {
        let (alice, _) = alice().await;
        let dir = tempfile::tempdir().unwrap();
        let keys_dir = dir.path().join("root-keys");
        let typed = Arc::new(Typed {
            new_key: Mutex::new(None),
        });
        let keys = FileRootKeys::new(&keys_dir).asking(typed.clone());
        let opened = agency_node::open(
            DataDir::new(alice.data_dir()),
            Overrides {
                runtime: Some(common::memory_runtime().0),
                clock: Some(Arc::new(alice.clock.clone())),
                root_keys: Some(Arc::new(keys)),
                ..Overrides::default()
            },
        )
        .unwrap();
        Held {
            opened,
            keys_dir,
            typed,
            _alice: alice,
            _dir: dir,
        }
    }

    fn make_org(held: &Held, name: &str, under: Option<&str>) -> Id {
        *held.typed.new_key.lock().unwrap() = under.map(str::to_owned);
        orgs::create(&held.opened.node, id(name), name.to_uppercase()).unwrap();
        id(name)
    }

    fn files(dir: &std::path::Path) -> usize {
        std::fs::read_dir(dir)
            .map(|orgs| {
                orgs.flatten()
                    .map(|org| std::fs::read_dir(org.path()).map_or(0, |files| files.count()))
                    .sum()
            })
            .unwrap_or(0)
    }

    #[tokio::test]
    async fn a_rotation_of_a_key_kept_under_a_passphrase_is_refused_unless_it_is_told_which_way() {
        let held = holding_files().await;
        let beta = make_org(&held, "beta", Some("secret"));
        let node = &held.opened.node;
        assert!(node.root_key_asks(&beta).unwrap());
        let version = node.store().load_org(&beta).unwrap().unwrap().body.version;
        let made = files(&held.keys_dir);

        let refused = choose_for_rotation(node, &beta, false, false).unwrap_err();
        assert!(
            refused.contains("--passphrase") && refused.contains("--no-passphrase"),
            "{refused}"
        );
        assert_eq!(
            node.store().load_org(&beta).unwrap().unwrap().body.version,
            version,
            "no new version"
        );
        assert_eq!(files(&held.keys_dir), made, "no new key file");

        assert!(
            choose_for_rotation(node, &beta, true, false).is_ok(),
            "--passphrase"
        );
        assert!(
            choose_for_rotation(node, &beta, false, true).is_ok(),
            "--no-passphrase"
        );
    }

    #[tokio::test]
    async fn a_rotation_of_a_plain_key_asks_for_no_flag() {
        let held = holding_files().await;
        let gamma = make_org(&held, "gamma", None);
        assert!(!held.opened.node.root_key_asks(&gamma).unwrap());
        assert!(choose_for_rotation(&held.opened.node, &gamma, false, false).is_ok());
        assert!(choose_for_rotation(&held.opened.node, &gamma, false, true).is_ok());
    }

    #[tokio::test]
    async fn a_passphrase_is_refused_where_the_keychain_keeps_the_keys_and_a_plain_notice_is_for_files(
    ) {
        let held = holding_files().await;
        let beta = make_org(&held, "beta", Some("secret"));
        let node = &held.opened.node;
        assert!(
            plain_new_key_notice(node, false).is_some(),
            "files, no flag"
        );
        assert_eq!(plain_new_key_notice(node, true), None);

        node.update_config(|config| config.root_keys = RootKeyStore::Keychain)
            .unwrap();
        assert_eq!(
            choose_for_new_key(node, true).unwrap_err(),
            KEYCHAIN_REFUSAL
        );
        assert!(choose_for_new_key(node, false).is_ok());
        assert_eq!(
            choose_for_rotation(node, &beta, true, false).unwrap_err(),
            KEYCHAIN_REFUSAL
        );
        assert!(
            choose_for_rotation(node, &beta, false, false).is_ok(),
            "the keychain asks anyway; a rotation there needs no flag"
        );
        assert_eq!(
            plain_new_key_notice(node, false),
            None,
            "the keychain keeps no plain file"
        );
    }
}
