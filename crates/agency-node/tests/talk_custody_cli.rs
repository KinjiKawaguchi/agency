//! `agency talk-custody`, run through the binary as the owner types it at the root key's node: the team's `talk` in
//! the org's definition is the one setting that says who may write to its agents (docs/talk.md). Keeping to the
//! hardware is signed at once; letting browsers write is held for `agency root-sign` and is not signed by a root key
//! that cannot ask for presence, so the definition still takes the hardware alone.
mod common;

use agency_adapters::files::DataDir;
use agency_proto::org::{Custody, SignedOrg};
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

/// Runs a command that must succeed, and gives what it printed.
fn ran(dir: &Path, args: &[&str]) -> String {
    let done = agency(dir, args);
    assert!(
        done.status.success(),
        "{args:?}: {}{}",
        text(&done.stdout),
        text(&done.stderr)
    );
    text(&done.stdout)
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

/// A node whose org acme is written in units, with its team app placed on this node.
fn in_units(root: &TempDir) -> std::path::PathBuf {
    let dir = root.path().join("node");
    let state = root.path().join("runtime");
    std::fs::create_dir_all(&state).unwrap();
    let url = "https://alice.example";
    ran(
        &dir,
        &[
            "init",
            "--account",
            "alice",
            "--label",
            "Alice",
            "--url",
            url,
            "--listen",
            "127.0.0.1:1",
        ],
    );
    ran(&dir, &["org-create", "--org", "acme", "--label", "Acme"]);
    let state = state.to_string_lossy().into_owned();
    ran(
        &dir,
        &[
            "team-add",
            "--org",
            "acme",
            "--team",
            "app",
            "--label",
            "App",
            "--state-dir",
            &state,
        ],
    );
    ran(&dir, &["org-shape", "--org", "acme", "--plain", "--yes"]);
    dir
}

#[test]
fn keeping_a_team_to_the_hardware_is_signed_at_once_into_the_definition() {
    let root = TempDir::new().unwrap();
    let dir = in_units(&root);
    let before = acme(&dir).body.version;
    let said = ran(
        &dir,
        &[
            "talk-custody",
            "--org",
            "acme",
            "--team",
            "app",
            "--custody",
            "hardware",
        ],
    );
    let after = acme(&dir);
    assert_eq!(after.body.version, before + 1, "{said}");
    assert_eq!(
        after.body.talk_custody(&id("app")),
        Some(vec![Custody::Hardware])
    );
    assert!(
        said.contains(&format!("(version {})", after.body.version)),
        "{said}"
    );
}

#[test]
fn letting_browsers_write_waits_for_the_root_key_and_a_key_that_cannot_ask_for_presence_signs_nothing(
) {
    let root = TempDir::new().unwrap();
    let dir = in_units(&root);
    let before = acme(&dir);
    let said = ran(
        &dir,
        &[
            "talk-custody",
            "--org",
            "acme",
            "--team",
            "app",
            "--custody",
            "hardware,browser",
        ],
    );
    assert!(said.contains("agency root-sign --org acme"), "{said}");
    assert_eq!(acme(&dir), before, "nothing is signed while it waits");
    let signing = ran(&dir, &["root-sign", "--org", "acme"]);
    assert!(signing.contains("Waits, not signed here"), "{signing}");
    let after = acme(&dir);
    assert_eq!(after.body.version, before.body.version, "{signing}");
    assert_ne!(
        after.body.talk_custody(&id("app")),
        Some(vec![Custody::Hardware, Custody::Browser])
    );
}

#[test]
fn a_word_that_is_no_custody_or_an_org_with_no_place_for_the_setting_changes_nothing() {
    let root = TempDir::new().unwrap();
    let dir = in_units(&root);
    let before = acme(&dir);
    for args in [
        ["--team", "app", "--custody", "phone"],
        ["--team", "app", "--custody", "file"],
        ["--team", "web", "--custody", "hardware"],
    ] {
        let done = agency(
            &dir,
            &[&["talk-custody", "--org", "acme"][..], &args[..]].concat(),
        );
        assert!(!done.status.success(), "{args:?}: {}", text(&done.stdout));
    }
    assert_eq!(acme(&dir), before);
}
