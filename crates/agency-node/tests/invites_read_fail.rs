//! The invites are read whole or the read fails (agency#2905): an invite that is there and cannot be read is never
//! taken for none, never left out of the owner's list, never written over, and decides no join.
mod common;

use agency_core::invites::{invite, join, open_invites, withdraw_invite};
use agency_core::{orgs, pending_root, ErrorKind};
use agency_proto::invite::{code_digest, Invite};
use agency_proto::{Id, Role};
use common::{agency_in, alice, id, memory_runtime, node, Running};
use std::path::PathBuf;

const BROKEN: &str = "{ not an invite";

fn acme() -> Id {
    id("acme")
}

fn code_of(link: &str) -> String {
    Invite::parse(link).unwrap().code
}

fn invite_file(alice: &Running, link: &str) -> PathBuf {
    let name = format!("{}.json", code_digest(&code_of(link)));
    alice.data_dir().join("invites").join(name)
}

fn break_invite(alice: &Running, link: &str) -> PathBuf {
    let path = invite_file(alice, link);
    std::fs::write(&path, BROKEN).unwrap();
    path
}

fn says_it_could_not_be_read(error: &agency_core::Error) {
    assert_eq!(error.kind, ErrorKind::Internal, "{error:?}");
    assert!(error.message.contains("could not be read"), "{error:?}");
    assert!(
        !error.message.contains("not an invite"),
        "what it holds is not in it: {error:?}"
    );
}

#[tokio::test]
async fn a_join_with_an_invite_that_cannot_be_read_fails_and_changes_nothing() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let path = break_invite(&alice, &link);
    let before = alice.node.store().load_org(&acme()).unwrap().unwrap();
    let bob = node("bob", memory_runtime().0).await;

    let refused = join(&bob.node, &link, |_| true).await.unwrap_err();
    assert!(
        refused.to_string().contains("could not be read"),
        "the reason, not an unknown code: {refused}"
    );
    assert_eq!(
        alice.node.store().load_org(&acme()).unwrap().unwrap(),
        before,
        "no one was added"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        BROKEN,
        "the invite was not written over"
    );
}

#[tokio::test]
async fn the_definition_read_with_an_invite_code_fails_while_that_invite_cannot_be_read() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    break_invite(&alice, &link);
    let error = orgs::read_definition(
        &alice.node,
        &acme(),
        Some(&code_of(&link)),
        &Default::default(),
        "/",
    )
    .unwrap_err();
    says_it_could_not_be_read(&error);
}

#[tokio::test]
async fn the_owners_list_and_a_withdrawal_fail_while_one_invite_cannot_be_read() {
    let (alice, _) = alice().await;
    let kept = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let path = break_invite(&alice, &link);

    says_it_could_not_be_read(&open_invites(&alice.node, &acme()).unwrap_err());
    says_it_could_not_be_read(
        &withdraw_invite(&alice.node, &acme(), &code_of(&link))
            .await
            .unwrap_err(),
    );
    let by_id = code_digest(&code_of(&kept))[..12].to_owned();
    says_it_could_not_be_read(
        &withdraw_invite(&alice.node, &acme(), &by_id)
            .await
            .unwrap_err(),
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), BROKEN);
    let record = alice
        .node
        .store()
        .load_invite(&code_digest(&code_of(&kept)))
        .unwrap()
        .unwrap();
    assert!(
        !record.withdrawn,
        "nothing was withdrawn by its id while the list was not whole"
    );
}

/// A signing run takes every held change: one whose invite cannot be read stops the whole run, so that it is neither
/// dropped nor left behind while the others are signed without it.
#[tokio::test]
async fn a_signing_run_stops_and_keeps_every_held_join_while_one_invite_cannot_be_read() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let other = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let carol = node("carol", memory_runtime().0).await;
    join(&bob.node, &link, |_| true).await.unwrap();
    join(&carol.node, &other, |_| true).await.unwrap();
    let held: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    assert_eq!(held.len(), 2);
    let path = break_invite(&alice, &link);
    let before = alice.node.store().load_org(&acme()).unwrap().unwrap();

    let error = pending_root::sign_held(&alice.node, &acme(), &held)
        .await
        .unwrap_err();
    says_it_could_not_be_read(&error);
    assert_eq!(
        pending_root::waiting(&alice.node).unwrap().len(),
        2,
        "both joins are still held, none dropped"
    );
    assert_eq!(
        alice.node.store().load_org(&acme()).unwrap().unwrap(),
        before,
        "nothing was signed, carol's join neither"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        BROKEN,
        "the invite was not given back over it"
    );
    let bobs = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .find(|one| request_code(one) == code_of(&link))
        .unwrap();
    says_it_could_not_be_read(&pending_root::refuse(&alice.node, &bobs.id).unwrap_err());
    assert_eq!(
        pending_root::waiting(&alice.node).unwrap().len(),
        2,
        "a refusal does not drop it either"
    );
}

fn request_code(held: &pending_root::PendingRootChange) -> String {
    match &held.change {
        pending_root::RootChange::Join { request } => request.body.code.clone(),
        other => panic!("a held join: {other:?}"),
    }
}

fn agency(dir: &std::path::Path, args: &[&str]) -> (bool, String, String) {
    let output = agency_in(dir).args(args).output().unwrap();
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `agency invites`, run through the binary: it fails with the file's name rather than listing the others.
#[test]
fn the_command_that_lists_the_invites_fails_while_one_cannot_be_read() {
    let root = tempfile::TempDir::new().unwrap();
    let dir = root.path().join("node");
    let init = [
        "init",
        "--account",
        "alice",
        "--label",
        "alice",
        "--url",
        "http://127.0.0.1:1",
        "--listen",
        "127.0.0.1:1",
    ];
    assert!(agency(&dir, &init).0);
    assert!(agency(&dir, &["org-create", "--org", "acme", "--label", "Acme"]).0);
    let (ok, link, error) = agency(&dir, &["invite", "--org", "acme"]);
    assert!(ok, "{error}");
    assert!(agency(&dir, &["invite", "--org", "acme"]).0);
    let name = format!("{}.json", code_digest(&code_of(link.trim())));
    std::fs::write(dir.join("invites").join(&name), BROKEN).unwrap();

    let (ok, said, error) = agency(&dir, &["invites", "--org", "acme"]);
    assert!(!ok, "{said}");
    assert!(
        error.contains(&name) && error.contains("could not be read"),
        "{error}"
    );
    assert!(
        !said.contains("  ends "),
        "no shorter list is printed: {said}"
    );
}
