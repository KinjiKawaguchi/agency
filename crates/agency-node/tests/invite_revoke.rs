//! The owner withdraws an invite before it is used (agency#2977): a join with it is refused from then on, the owner
//! lists the invites that are still open to know what to withdraw, and an invite that was used, withdrawn, or has ended
//! is not among them. It is the root key's node that keeps the invites, so it alone withdraws one.
mod common;

use agency_core::invites::{invite, join, open_invites, withdraw_invite, Joined};
use agency_core::{pending_root, ErrorKind};
use agency_proto::invite::{code_digest, Invite};
use agency_proto::{Id, Role};
use common::{agency_in, alice, id, joined_bob, memory_runtime, node};

fn acme() -> Id {
    id("acme")
}

fn code_of(link: &str) -> String {
    Invite::parse(link).unwrap().code
}

#[tokio::test]
async fn a_withdrawn_invite_refuses_the_join_and_leaves_the_other_invites_alone() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let other = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;

    withdraw_invite(&alice.node, &acme(), &code_of(&link))
        .await
        .unwrap();
    let refused = join(&bob.node, &link, |_| true).await;
    assert!(refused.is_err(), "a withdrawn invite: {refused:?}");
    let org = alice.node.store().load_org(&acme()).unwrap().unwrap();
    assert!(org.body.member(&id("bob")).is_none(), "bob did not get in");

    let joined = join(&bob.node, &other, |_| true).await.unwrap();
    assert!(matches!(joined, Joined::Member(_)), "{joined:?}");
}

#[tokio::test]
async fn the_owner_lists_the_open_invites_and_withdraws_one_by_its_id() {
    let (alice, _) = alice().await;
    let first = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    alice.clock.advance(agency_proto::clock::Duration::hours(1));
    let second = invite(&alice.node, &acme(), None, Role::Answerer).unwrap();
    let listed = open_invites(&alice.node, &acme()).unwrap();
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!(
        listed[0].role,
        Role::Member,
        "the one that ends first comes first"
    );
    assert_eq!(listed[1].role, Role::Answerer);
    assert!(listed
        .iter()
        .all(|one| one.id.len() == 12 && one.id.chars().all(|c| c.is_ascii_hexdigit())));
    assert!(listed[0].id != listed[1].id);

    let gone = withdraw_invite(&alice.node, &acme(), &listed[1].id)
        .await
        .unwrap();
    assert_eq!(gone.invite, listed[1]);
    assert_eq!(gone.held_join, None);
    let left = open_invites(&alice.node, &acme()).unwrap();
    assert_eq!(left, vec![listed[0].clone()]);

    let bob = node("bob", memory_runtime().0).await;
    bob.clock.advance(agency_proto::clock::Duration::hours(1));
    assert!(
        join(&bob.node, &second, |_| true).await.is_err(),
        "the one by its id is withdrawn"
    );
    join(&bob.node, &first, |_| true).await.unwrap();
    assert!(
        open_invites(&alice.node, &acme()).unwrap().is_empty(),
        "an invite that was used is not open"
    );
}

/// The listing is ordered by when the invites end, not by the order the files are read in: with eight invites a
/// directory order that happens to be that order is one in forty thousand.
#[tokio::test]
async fn the_open_invites_come_soonest_to_end_first() {
    let (alice, _) = alice().await;
    for _ in 0..8 {
        invite(&alice.node, &acme(), None, Role::Member).unwrap();
        alice
            .clock
            .advance(agency_proto::clock::Duration::minutes(1));
    }
    let listed = open_invites(&alice.node, &acme()).unwrap();
    assert_eq!(listed.len(), 8);
    assert!(
        listed
            .windows(2)
            .all(|pair| pair[0].expires_at < pair[1].expires_at),
        "{listed:?}"
    );
}

#[tokio::test]
async fn an_invite_that_has_ended_is_not_open_and_cannot_be_withdrawn() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    alice.clock.advance(agency_proto::clock::Duration::days(8));
    assert!(open_invites(&alice.node, &acme()).unwrap().is_empty());
    let refused = withdraw_invite(&alice.node, &acme(), &code_of(&link))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused:?}");
}

#[tokio::test]
async fn what_is_not_an_open_invite_of_the_org_is_not_withdrawn() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let code = code_of(&link);
    let id_of = open_invites(&alice.node, &acme()).unwrap()[0].id.clone();
    for unknown in ["no-such-code", "abc", "0123456789ab", ""] {
        let refused = withdraw_invite(&alice.node, &acme(), unknown)
            .await
            .unwrap_err();
        assert_eq!(
            refused.kind,
            ErrorKind::NotFound,
            "{unknown:?}: {refused:?}"
        );
    }
    // An invite of another org is not named by this org's owner.
    agency_core::orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
    let elsewhere = invite(&alice.node, &id("beta"), None, Role::Member).unwrap();
    let refused = withdraw_invite(&alice.node, &acme(), &code_of(&elsewhere))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused:?}");
    assert_eq!(open_invites(&alice.node, &id("beta")).unwrap().len(), 1);

    withdraw_invite(&alice.node, &acme(), &code).await.unwrap();
    let again = withdraw_invite(&alice.node, &acme(), &code)
        .await
        .unwrap_err();
    assert_eq!(
        again.kind,
        ErrorKind::NotFound,
        "already withdrawn: {again:?}"
    );
    let by_id = withdraw_invite(&alice.node, &acme(), &id_of)
        .await
        .unwrap_err();
    assert_eq!(by_id.kind, ErrorKind::NotFound, "{by_id:?}");

    let used = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    join(&bob.node, &used, |_| true).await.unwrap();
    let refused = withdraw_invite(&alice.node, &acme(), &code_of(&used))
        .await
        .unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::NotFound,
        "an invite that was used: {refused:?}"
    );
}

#[tokio::test]
async fn an_id_that_two_invites_share_names_neither_and_only_the_root_withdraws() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let digest = code_digest(&code_of(&link));
    let record = alice.node.store().load_invite(&digest).unwrap().unwrap();
    for ending in ["1", "2"] {
        let shared = format!("abcdef00000000{ending}");
        alice.node.store().save_invite(&shared, &record).unwrap();
    }
    let short = withdraw_invite(&alice.node, &acme(), "abcdef0")
        .await
        .unwrap_err();
    assert_eq!(
        short.kind,
        ErrorKind::NotFound,
        "seven characters name nothing: {short:?}"
    );
    let refused = withdraw_invite(&alice.node, &acme(), "abcdef00")
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    assert_eq!(
        open_invites(&alice.node, &acme()).unwrap().len(),
        3,
        "none was withdrawn"
    );
    withdraw_invite(&alice.node, &acme(), "ABCDEF000000001")
        .await
        .unwrap();
    assert_eq!(open_invites(&alice.node, &acme()).unwrap().len(), 2);

    let bob = joined_bob(&alice).await;
    let refused = withdraw_invite(&bob.node, &acme(), &code_of(&link))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden, "{refused:?}");
}

#[tokio::test]
async fn a_record_says_it_was_withdrawn_only_when_it_was() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let digest = code_digest(&code_of(&link));
    let kept = |alice: &common::Running| {
        serde_json::to_value(alice.node.store().load_invite(&digest).unwrap().unwrap()).unwrap()
    };
    assert!(
        kept(&alice).get("withdrawn").is_none(),
        "a record never withdrawn reads and writes as it always has"
    );
    let mut older = kept(&alice);
    older.as_object_mut().unwrap().remove("withdrawn");
    assert!(
        !serde_json::from_value::<agency_core::invites::InviteRecord>(older)
            .unwrap()
            .withdrawn
    );
    withdraw_invite(&alice.node, &acme(), &code_of(&link))
        .await
        .unwrap();
    assert_eq!(kept(&alice)["withdrawn"], serde_json::json!(true));
}

fn agency(dir: &std::path::Path, args: &[&str]) -> (bool, String, String) {
    let output = agency_in(dir).args(args).output().unwrap();
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The commands, run through the binary as the owner types them: `agency invites` lists what is open and
/// `agency invite-revoke` withdraws one by its id or its code.
#[test]
fn the_commands_list_the_open_invites_and_withdraw_one() {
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
    let (ok, link, error) = agency(&dir, &["invite", "--org", "acme", "--role", "answerer"]);
    assert!(ok, "{error}");
    let (ok, other, _) = agency(&dir, &["invite", "--org", "acme"]);
    assert!(ok);

    let (ok, said, error) = agency(&dir, &["invites", "--org", "acme"]);
    assert!(ok, "{error}");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "{said}");
    let answerer = lines
        .iter()
        .find(|line| line.contains("  answerer  "))
        .expect("the answerer's invite");
    let (id, rest) = answerer.split_once("  ").unwrap();
    assert_eq!(id.len(), 12, "{said}");
    assert!(
        rest.starts_with("answerer  no department  ends 20"),
        "{said}"
    );

    let (ok, said, error) = agency(&dir, &["invite-revoke", "--org", "acme", id]);
    assert!(ok, "{error}");
    assert!(
        said.contains(&format!("Withdrew the invite {id}")),
        "{said}"
    );
    let (ok, said, _) = agency(&dir, &["invites", "--org", "acme"]);
    assert!(ok);
    assert_eq!(said.lines().count(), 1, "{said}");
    let (ok, _, error) = agency(&dir, &["invite-revoke", "--org", "acme", id]);
    assert!(!ok);
    assert!(error.contains("no open invite"), "{error}");

    // By its code: the link names it, and the record under its digest is marked.
    let code = code_of(other.trim());
    let (ok, _, error) = agency(&dir, &["invite-revoke", "--org", "acme", &code]);
    assert!(ok, "{error}");
    assert_eq!(
        agency(&dir, &["invites", "--org", "acme"]).1,
        "No open invites.\n"
    );
    let opened = agency_node::open(
        agency_adapters::files::DataDir::new(dir.clone()),
        agency_node::Overrides {
            root_keys: Some(std::sync::Arc::new(
                agency_adapters::memory::MemoryRootKeys::default(),
            )),
            ..agency_node::Overrides::default()
        },
    )
    .unwrap();
    for text in [link.trim(), other.trim()] {
        let record = opened
            .node
            .store()
            .load_invite(&code_digest(&code_of(text)))
            .unwrap()
            .unwrap();
        assert!(record.withdrawn, "{text}");
    }
}

/// An invite's code is base64url, so one in 64 begins with "-": the command takes it as the code it is withdrawing,
/// never as an option it does not know.
#[test]
fn a_code_that_begins_with_a_hyphen_is_the_invite_and_not_an_option() {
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
    let (ok, _, error) = agency(
        &dir,
        &["invite-revoke", "--org", "acme", "-9AAAAAAAAAAAAAAAAAAAAA"],
    );
    assert!(!ok);
    assert!(
        error.contains("no open invite"),
        "the command answered, not the parser: {error}"
    );
}

/// With a root key that asks for the owner's presence, a join holds the invite it uses. Withdrawing it then marks the
/// invite as withdrawn and names the held join, which stays held: refusing it does not give the invite back.
#[tokio::test]
async fn an_invite_a_held_join_uses_is_withdrawn_and_stays_withdrawn_when_that_join_is_refused() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let joined = join(&bob.node, &link, |_| true).await.unwrap();
    assert!(matches!(joined, Joined::Waiting(_)), "{joined:?}");
    let held = agency_core::pending_root::waiting(&alice.node).unwrap();
    assert_eq!(held.len(), 1);

    let done = withdraw_invite(&alice.node, &acme(), &code_of(&link))
        .await
        .unwrap();
    assert_eq!(
        done.held_join.as_deref(),
        Some(held[0].id.as_str()),
        "{done:?}"
    );
    assert_eq!(
        agency_core::pending_root::waiting(&alice.node)
            .unwrap()
            .len(),
        1,
        "revoke signs and drops nothing"
    );
    let again = withdraw_invite(&alice.node, &acme(), &code_of(&link))
        .await
        .unwrap_err();
    assert_eq!(
        again.kind,
        ErrorKind::NotFound,
        "already withdrawn: {again:?}"
    );

    agency_core::pending_root::refuse(&alice.node, &held[0].id).unwrap();
    assert!(
        open_invites(&alice.node, &acme()).unwrap().is_empty(),
        "the refused join did not give the invite back"
    );
    let carol = node("carol", memory_runtime().0).await;
    let refused = join(&carol.node, &link, |_| true).await;
    assert!(
        refused.is_err(),
        "a second join with the withdrawn code: {refused:?}"
    );
}

/// A held join of another org's invite, or one that is not held at all, is not named by a withdrawal.
#[tokio::test]
async fn a_withdrawal_of_an_open_invite_names_no_held_join_even_when_another_invite_is_held() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let held_link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let open_link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    join(&bob.node, &held_link, |_| true).await.unwrap();
    let done = withdraw_invite(&alice.node, &acme(), &code_of(&open_link))
        .await
        .unwrap();
    assert_eq!(done.held_join, None, "{done:?}");
}

/// An invite that a held join of another org uses is not this org's to withdraw.
#[tokio::test]
async fn the_owner_of_one_org_does_not_withdraw_the_invite_a_held_join_of_another_org_uses() {
    let (alice, _) = alice().await;
    agency_core::orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
    alice.root_keys.ask_presence(true);
    let link = invite(&alice.node, &id("beta"), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let joined = join(&bob.node, &link, |_| true).await.unwrap();
    assert!(matches!(joined, Joined::Waiting(_)), "{joined:?}");

    let refused = withdraw_invite(&alice.node, &acme(), &code_of(&link))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused:?}");
    let digest = code_digest(&code_of(&link));
    assert!(
        !alice
            .node
            .store()
            .load_invite(&digest)
            .unwrap()
            .unwrap()
            .withdrawn,
        "beta's invite is as it was"
    );
}

/// A later `agency root-sign` signs every change that waits, so a held join whose invite was withdrawn is not signed
/// with them: it is dropped as a refusal would drop it, and the run says why.
#[tokio::test]
async fn a_signing_run_drops_a_held_join_whose_invite_was_withdrawn_and_signs_the_others() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let withdrawn_link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let other_link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    let carol = node("carol", memory_runtime().0).await;
    join(&bob.node, &withdrawn_link, |_| true).await.unwrap();
    join(&carol.node, &other_link, |_| true).await.unwrap();
    withdraw_invite(&alice.node, &acme(), &code_of(&withdrawn_link))
        .await
        .unwrap();

    let held: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    assert_eq!(held.len(), 2);
    let run = pending_root::sign_held(&alice.node, &acme(), &held)
        .await
        .unwrap();
    assert_eq!(run.signed.len(), 1, "only carol's join is signed");
    assert_eq!(run.dropped.len(), 1, "{:?}", run.dropped);
    assert!(
        run.dropped[0].1.contains("withdrawn"),
        "the run says why: {:?}",
        run.dropped
    );
    let org = alice.node.store().load_org(&acme()).unwrap().unwrap();
    assert!(
        org.body.member(&id("bob")).is_none(),
        "bob was not admitted"
    );
    assert!(org.body.member(&id("carol")).is_some());
    assert!(
        pending_root::waiting(&alice.node).unwrap().is_empty(),
        "gone from waiting"
    );
    let again = join(&bob.node, &withdrawn_link, |_| true).await;
    assert!(again.is_err(), "the invite stays withdrawn: {again:?}");
}
