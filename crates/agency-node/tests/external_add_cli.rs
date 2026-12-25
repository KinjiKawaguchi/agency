//! `agency external-add`, run through the binary as the owner types it: the external party is in the org afterwards,
//! in a version the root key signed, that no key of an agent added.
mod common;

use agency_adapters::files::DataDir;
use agency_proto::org::SignedOrg;
use common::id;
use std::path::Path;
use std::process::Output;
use tempfile::TempDir;

fn agency(dir: &Path, args: &[&str]) -> Output {
    common::agency_in(dir).args(args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn acme(dir: &Path) -> SignedOrg {
    agency_node::open(
        DataDir::new(dir.to_path_buf()),
        agency_node::Overrides::default(),
    )
    .unwrap()
    .node
    .store()
    .load_org(&id("acme"))
    .unwrap()
    .unwrap()
}

#[test]
fn an_external_party_added_by_the_command_is_in_the_next_version_of_the_org() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("node");
    let init = agency(
        &dir,
        &[
            "init",
            "--account",
            "alice",
            "--label",
            "alice",
            "--url",
            "http://127.0.0.1:1",
            "--listen",
            "127.0.0.1:1",
        ],
    );
    assert!(init.status.success(), "{}", text(&init.stderr));
    let created = agency(&dir, &["org-create", "--org", "acme", "--label", "Acme"]);
    assert!(created.status.success(), "{}", text(&created.stderr));
    let before = acme(&dir);
    assert!(before.body.externals.is_empty());

    let added = agency(
        &dir,
        &[
            "external-add",
            "--org",
            "acme",
            "--external",
            "courier",
            "--label",
            "Courier",
            "--ask-about",
            "deliveries",
            "--answered-by",
            "alice",
        ],
    );
    assert!(added.status.success(), "{}", text(&added.stderr));
    assert!(
        text(&added.stdout).contains("Added external party courier to org acme"),
        "{}",
        text(&added.stdout)
    );

    let after = acme(&dir);
    assert_eq!(after.body.version, before.body.version + 1);
    assert_eq!(after.unit, None, "the root key signed it");
    let [courier] = after.body.externals.as_slice() else {
        panic!("one external party: {:?}", after.body.externals);
    };
    assert_eq!(courier.id, id("courier"));
    assert_eq!(courier.label, "Courier");
    assert_eq!(courier.ask_about, ["deliveries"]);
    assert_eq!(courier.relays, [id("alice")]);
    assert_eq!(courier.added_by, None, "no agent's key added it");
}
