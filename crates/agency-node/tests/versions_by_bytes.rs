//! Catch-up of large definitions (agency#684, the red team's readings): the versions route answers up to 1 MiB of
//! encoded versions and at least one, so a node reads any chain whose versions it can read at all; and the root's
//! node signs no version that another node could not read (another node reads at most 2 MiB of an answer).
mod common;

use agency_adapters::peers::read_headers;
use agency_core::invites::{invite, join};
use agency_core::orgs::{self, MAX_VERSION_BYTES, VERSIONS_ANSWER_BYTES};
use agency_core::read_auth::sign_read;
use agency_core::{routes, ErrorKind};
use agency_proto::org::{Person, Role, Versions};
use agency_proto::wire::encoded_len;
use agency_proto::{AccountKey, Id};
use common::{alice, id, memory_runtime, node, Running};

fn acme() -> Id {
    id("acme")
}

/// The root signs a version with `count` more members, numbered from `from`.
fn add_people(alice: &Running, from: usize, count: usize) -> agency_core::Result<u64> {
    orgs::amend(&alice.node, &acme(), |body| {
        for n in from..from + count {
            let mut seed = [0u8; 32];
            seed[..8].copy_from_slice(&(n as u64).to_le_bytes());
            seed[31] = 0x5a;
            let key = AccountKey::from_seed(seed).public();
            let who = id(&format!("p{n}"));
            body.people
                .push(Person::new(who.clone(), format!("P {n}"), who, key));
        }
        Ok(())
    })
    .map(|doc| doc.body.version)
}

/// What the versions route answers bob, a member, after `after`.
async fn versions_after(alice: &Running, bob: &Running, after: u64) -> Versions {
    let path = routes::versions(&acme(), after);
    let auth = sign_read(bob.node.key(), &id("bob"), "GET", &path, alice.node.now());
    let mut request = reqwest::Client::new().get(format!("{}{path}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    assert!(response.status().is_success(), "{}", response.status());
    response.json().await.unwrap()
}

fn bytes(versions: &Versions) -> usize {
    versions.versions.iter().map(encoded_len).sum()
}

#[tokio::test]
async fn an_answer_holds_at_most_a_mebibyte_of_versions_and_always_one() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    join(&bob.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    let before = alice
        .node
        .store()
        .load_org(&acme())
        .unwrap()
        .unwrap()
        .body
        .version;
    let half = add_people(&alice, 0, 4000).unwrap();
    let large = add_people(&alice, 4000, 4500).unwrap();

    let first = versions_after(&alice, &bob, before).await;
    assert_eq!(first.versions.len(), 1, "the second would pass the bound");
    assert_eq!(first.versions[0].body.version, half);
    assert!(bytes(&first) <= VERSIONS_ANSWER_BYTES);

    let second = versions_after(&alice, &bob, half).await;
    assert_eq!(second.versions.len(), 1);
    assert_eq!(second.versions[0].body.version, large);
    assert!(
        bytes(&second) > VERSIONS_ANSWER_BYTES,
        "a version larger than the bound is still answered, alone"
    );
}

#[tokio::test]
async fn the_root_signs_no_version_another_node_could_not_read() {
    let (alice, _) = alice().await;
    let before = alice
        .node
        .store()
        .load_org(&acme())
        .unwrap()
        .unwrap()
        .body
        .version;
    let refused = add_people(&alice, 0, 13_000).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest, "{refused:?}");
    assert!(
        refused.message.contains(&MAX_VERSION_BYTES.to_string()),
        "{}",
        refused.message
    );
    assert_eq!(
        alice
            .node
            .store()
            .load_org(&acme())
            .unwrap()
            .unwrap()
            .body
            .version,
        before,
        "nothing was signed"
    );
}

#[tokio::test]
async fn a_version_of_a_mebibyte_is_pushed_to_a_member_and_taken() {
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    join(&bob.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    let pushed = add_people(&alice, 0, 7500).unwrap();
    let doc = alice
        .node
        .store()
        .load_org_version(&acme(), pushed)
        .unwrap();
    let size = encoded_len(&doc);
    assert!(size > 900 * 1024, "about a mebibyte: {size}");

    let response = reqwest::Client::new()
        .post(format!("{}/fed/v1/orgs/acme/definition", bob.url()))
        .json(&doc)
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success(), "{}", response.status());
    assert_eq!(
        bob.node
            .store()
            .load_org(&acme())
            .unwrap()
            .unwrap()
            .body
            .version,
        pushed,
        "bob follows by the push alone"
    );
}

/// The status the versions route answers bob, a member, after `after`.
async fn status_after(alice: &Running, bob: &Running, after: u64) -> u16 {
    let path = routes::versions(&acme(), after);
    let auth = sign_read(bob.node.key(), &id("bob"), "GET", &path, alice.node.now());
    let mut request = reqwest::Client::new().get(format!("{}{path}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    request.send().await.unwrap().status().as_u16()
}

#[tokio::test]
async fn a_version_this_node_kept_and_cannot_read_is_an_error_and_one_it_did_not_keep_is_not_found()
{
    let (alice, _) = alice().await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let bob = node("bob", memory_runtime().0).await;
    join(&bob.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    let before = alice
        .node
        .store()
        .load_org(&acme())
        .unwrap()
        .unwrap()
        .body
        .version;
    add_people(&alice, 0, 2).unwrap();
    let path = alice
        .data_dir()
        .join("orgs/acme.history")
        .join(format!("{:06}.json", before + 1));
    let kept = std::fs::read(&path).unwrap();
    assert_eq!(status_after(&alice, &bob, before).await, 200);

    // A signed read is taken once, so each asks at its own time.
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(1));
    std::fs::write(&path, "{ not a version").unwrap();
    assert_eq!(status_after(&alice, &bob, before).await, 500);
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(1));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(status_after(&alice, &bob, before).await, 404);
    std::fs::write(&path, kept).unwrap();
}
