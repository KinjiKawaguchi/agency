//! What drops a held change: the owner's refusal drops exactly the change it names, and a sign run drops only a
//! change the node read and judged. A file the node could not read decides nothing: the run stops and every change
//! stays held (`pending_root::refuse` and `run_signatures`).
mod common;

use agency_core::invites::{self, join, Joined};
use agency_core::pending_root::{self, sign_held};
use agency_core::ErrorKind;
use agency_proto::Role;
use common::{alice, id, memory_runtime, node, Running};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn held_ids(alice: &Running) -> Vec<String> {
    let waiting = pending_root::waiting(&alice.node).unwrap();
    waiting.into_iter().map(|one| one.id).collect()
}

fn invite_files(alice: &Running) -> BTreeSet<PathBuf> {
    std::fs::read_dir(alice.data_dir().join("invites"))
        .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
        .unwrap_or_default()
}

fn version(alice: &Running) -> u64 {
    let kept = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    kept.body.version
}

/// A join of `account` by a new invite, held for the owner: its link, and the file the node keeps its invite in.
async fn held_join(alice: &Running, account: &str) -> (String, PathBuf) {
    let before = invite_files(alice);
    let link = invites::invite(&alice.node, &id("acme"), None, Role::Member).unwrap();
    let file = invite_files(alice)
        .difference(&before)
        .next()
        .cloned()
        .expect("the invite is kept in a file of its own");
    let joiner = node(account, memory_runtime().0).await;
    let joined = join(&joiner.node, &link, |_| true).await.unwrap();
    assert!(matches!(joined, Joined::Waiting(_)), "{joined:?}");
    (link, file)
}

/// Two joins held, carol's first: the links, the invite files, and the handles in that order.
async fn two_held_joins(alice: &Running) -> ([String; 2], [PathBuf; 2], [String; 2]) {
    alice.root_keys.ask_presence(true);
    let (first, first_file) = held_join(alice, "carol").await;
    let (second, second_file) = held_join(alice, "dave").await;
    let ids: [String; 2] = held_ids(alice).try_into().unwrap();
    ([first, second], [first_file, second_file], ids)
}

/// Property: refusing a held change drops exactly that change. The other stays held and is the one a later run
/// signs, only the refused change's invite is free again, and the refused change is never signed.
#[tokio::test]
async fn refusing_one_of_two_held_changes_drops_that_one_and_keeps_the_other() {
    let (alice, _) = alice().await;
    let ([first, second], _, [carols, daves]) = two_held_joins(&alice).await;

    pending_root::refuse(&alice.node, &daves).unwrap();

    assert_eq!(held_ids(&alice), std::slice::from_ref(&carols));
    let erin = node("erin", memory_runtime().0).await;
    assert!(
        join(&erin.node, &first, |_| true).await.is_err(),
        "carol's invite is still held for her"
    );
    let run = sign_held(&alice.node, &id("acme"), &[carols.clone(), daves])
        .await
        .unwrap();
    let signed: Vec<&str> = run.signed.iter().map(|(one, _)| one.id.as_str()).collect();
    assert_eq!(signed, [carols.as_str()]);
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert!(current.body.member(&id("carol")).is_some());
    assert!(current.body.member(&id("dave")).is_none(), "refused");
    let frank = node("frank", memory_runtime().0).await;
    assert!(
        matches!(
            join(&frank.node, &second, |_| true).await.unwrap(),
            Joined::Waiting(_)
        ),
        "dave's invite is free again"
    );
}

/// Property: a handle that names no held change (unknown, or one already signed) is not found, and the refusal
/// drops nothing.
#[tokio::test]
async fn refusing_a_handle_that_is_not_held_drops_nothing() {
    let (alice, _) = alice().await;
    let (_, _, [carols, daves]) = two_held_joins(&alice).await;

    let unknown = pending_root::refuse(&alice.node, "not-a-handle").unwrap_err();
    assert_eq!(unknown.kind, ErrorKind::NotFound, "{unknown:?}");
    assert_eq!(held_ids(&alice), [carols.clone(), daves.clone()]);

    sign_held(&alice.node, &id("acme"), std::slice::from_ref(&carols))
        .await
        .unwrap();
    let signed = pending_root::refuse(&alice.node, &carols).unwrap_err();
    assert_eq!(signed.kind, ErrorKind::NotFound, "{signed:?}");
    assert_eq!(held_ids(&alice), [daves]);
}

/// Property: a file the node could not read decides nothing about a held change. The run stops with the error, no
/// version is published, and every change stays held, the ones before it in the run too; once the file reads
/// again, the same press signs them all.
#[tokio::test]
async fn a_held_change_whose_check_cannot_read_a_file_stops_the_run_and_keeps_every_change_held() {
    let (alice, _) = alice().await;
    let (_, [_, daves_invite], ids) = two_held_joins(&alice).await;
    let before = version(&alice);
    let kept = std::fs::read(&daves_invite).unwrap();
    std::fs::write(&daves_invite, "{ not an invite").unwrap();

    let stopped = sign_held(&alice.node, &id("acme"), &ids).await.unwrap_err();

    assert_eq!(stopped.kind, ErrorKind::Internal, "{stopped:?}");
    assert_eq!(version(&alice), before, "nothing is published");
    assert_eq!(held_ids(&alice), ids, "both stay held, carol's too");
    std::fs::write(&daves_invite, kept).unwrap();
    let run = sign_held(&alice.node, &id("acme"), &ids).await.unwrap();
    assert_eq!(run.signed.len(), 2);
    assert!(run.dropped.is_empty());
    assert_eq!(version(&alice), before + 2);
}
