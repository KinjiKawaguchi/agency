//! The federation read of a node's funding (docs/protocol.md, "Funding"): the readers its owner lists, as
//! `(org, member, key)`, read each source's usage and a value keyed for them; everyone else gets the stranger's 404.
mod common;

use agency_adapters::peers::read_headers;
use agency_core::config::{FundingConfig, UsageCollector};
use agency_core::federation_config::FundingReader;
use agency_core::invites::{self, join};
use agency_core::read_auth::{sign_read, ReadAuth};
use agency_core::{node_accounts, orgs, routes, Error};
use agency_proto::client::FundingKind;
use agency_proto::clock::Duration;
use agency_proto::funding::{account_for, subscription_hash, NodeFunding};
use agency_proto::org::Role;
use agency_proto::org_units::lift;
use agency_proto::{AccountKey, Id};
use common::{alice, id, joined_bob, memory_runtime, node, Running};
use reqwest::{Client, StatusCode};
use serde_json::Value;

const ACCOUNT: &str = "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e5";

/// Sends `auth` as a read of alice's funding of `org`.
async fn send(alice: &Running, org: &str, auth: &ReadAuth) -> (StatusCode, Value) {
    let mut request = Client::new().get(format!("{}/fed/v1/orgs/{org}/funding", alice.url()));
    for (name, value) in read_headers(auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// A read of alice's funding of `org`, signed by `key` as `account`. The clock moves on a second first, so that no
/// two reads of a test are the same text with the same signature.
async fn read(alice: &Running, key: &AccountKey, account: &Id, org: &str) -> (StatusCode, Value) {
    alice.clock.advance(Duration::seconds(1));
    let auth = sign_read(
        key,
        account,
        "GET",
        &routes::funding(&id(org)),
        alice.node.now(),
    );
    send(alice, org, &auth).await
}

/// Gives alice's node one source its collector keeps, whose usage file holds the windows and the account's hash, and
/// one with no file;
/// returns the file, which must outlive the test.
fn with_funding(alice: &Running) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    let kept = subscription_hash("claude", ACCOUNT);
    std::fs::write(
        file.path(),
        format!(r#"{{"five_hour":{{"utilization":41.6,"resets_at":"2026-11-24T15:00:00Z"}},"subscription":"{kept}"}}"#),
    )
    .unwrap();
    let max = FundingConfig {
        id: id("max"),
        label: "Max".into(),
        kind: FundingKind::Subscription,
        usage_file: Some(file.path().into()),
        // The node's own collector keeps the file, so its account counts; a test node never starts the collector.
        collector: Some(UsageCollector::Claude {
            config_dir: None,
            renew: false,
            command: None,
        }),
        seven_day_threshold: Some(70),
    };
    let api = FundingConfig {
        id: id("api"),
        label: "API".into(),
        kind: FundingKind::ApiKey,
        usage_file: None,
        collector: None,
        seven_day_threshold: None,
    };
    alice
        .node
        .update_config(|config| config.funding = vec![max, api])
        .unwrap();
    file
}

fn allow(alice: &Running, org: &str, member: &str, key: &AccountKey) {
    let reader = FundingReader::new(id(org), id(member), key.public().fingerprint());
    alice
        .node
        .update_config(|config| config.federation.funding_readers.push(reader))
        .unwrap();
}

/// What a stranger gets: the same status and body as a read with no signature at all.
async fn strangers(alice: &Running) -> (StatusCode, Value) {
    let unsigned = Client::new()
        .get(format!("{}/fed/v1/orgs/acme/funding", alice.url()))
        .send()
        .await
        .unwrap();
    let status = unsigned.status();
    (status, unsigned.json().await.unwrap_or(Value::Null))
}

/// A second account named `bob` on a node of its own, a member of alice's org `other`.
async fn bob_of_other(alice: &Running) -> Running {
    orgs::create(&alice.node, id("other"), "Other".into()).unwrap();
    let other_bob = node("bob", memory_runtime().0).await;
    let link = invites::invite(&alice.node, &id("other"), None, Role::Member).unwrap();
    join(&other_bob.node, &link, |definition| {
        definition.label == "Other"
    })
    .await
    .unwrap();
    other_bob
}

#[tokio::test]
async fn a_listed_reader_gets_each_sources_usage_and_a_value_keyed_for_them_and_nothing_of_the_config(
) {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let file = with_funding(&alice);
    allow(&alice, "acme", "bob", bob.node.key());
    let (status, answer) = read(&alice, bob.node.key(), &id("bob"), "acme").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let funding: NodeFunding = serde_json::from_value(answer.clone()).unwrap();
    let kept = subscription_hash("claude", ACCOUNT);
    let for_bob = account_for(&bob.node.key().public(), &kept).unwrap();
    assert_eq!(
        answer,
        serde_json::json!({ "sources": [
            { "id": "max", "label": "Max", "kind": "subscription", "windows": [{ "name": "fiveHour", "lengthHours": 5, "utilization": 42, "resetsAt": "2026-11-24T15:00:00Z" }], "readAt": funding.sources[0].read_at, "account": for_bob },
            { "id": "api", "label": "API", "kind": "apiKey", "windows": [] }
        ]})
    );
    let text = answer.to_string();
    let path = file.path().to_string_lossy().into_owned();
    for config_word in [
        "usageFile",
        "collector",
        "sevenDayThreshold",
        "env",
        path.as_str(),
        kept.as_str(),
        ACCOUNT,
    ] {
        assert!(!text.contains(config_word), "{config_word} in {text}");
    }
    assert_ne!(
        Some(for_bob),
        account_for(&alice.node.key().public(), &kept),
        "keyed for the reader: another reader's value differs"
    );
}

#[tokio::test]
async fn everyone_but_the_pinned_reader_gets_the_strangers_404() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let _file = with_funding(&alice);
    let stranger = strangers(&alice).await;
    assert_eq!(stranger.0, StatusCode::NOT_FOUND);

    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await,
        stranger,
        "no one is listed: no one is answered"
    );

    let other_key = AccountKey::from_seed([0x44; 32]);
    allow(&alice, "acme", "bob", &other_key);
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await,
        stranger,
        "the listed member signing with a key other than the pinned one"
    );

    let other_bob = bob_of_other(&alice).await;
    allow(&alice, "acme", "bob", bob.node.key());
    assert_eq!(
        read(&alice, other_bob.node.key(), &id("bob"), "other").await,
        stranger,
        "an account of the same id in another org on this node"
    );
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await.0,
        StatusCode::OK,
        "while the pinned reader is answered"
    );
}

#[tokio::test]
async fn the_pinned_reader_reading_in_another_org_they_share_gets_the_strangers_404() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let _file = with_funding(&alice);
    orgs::create(&alice.node, id("other"), "Other".into()).unwrap();
    let link = invites::invite(&alice.node, &id("other"), None, Role::Member).unwrap();
    join(&bob.node, &link, |definition| definition.label == "Other")
        .await
        .unwrap();
    allow(&alice, "acme", "bob", bob.node.key());
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "other").await,
        strangers(&alice).await,
        "bob, with his pinned key, in an org the entry does not name"
    );
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await.0,
        StatusCode::OK,
        "and the next try, in the pinned org, is answered"
    );
}

#[tokio::test]
async fn an_answerer_and_a_copy_of_an_answered_read_get_the_strangers_404() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let _file = with_funding(&alice);
    allow(&alice, "acme", "bob", bob.node.key());
    let stranger = strangers(&alice).await;

    let auth = sign_read(
        bob.node.key(),
        &id("bob"),
        "GET",
        &routes::funding(&id("acme")),
        alice.node.now(),
    );
    assert_eq!(send(&alice, "acme", &auth).await.0, StatusCode::OK);
    assert_eq!(send(&alice, "acme", &auth).await, stranger, "a copy");

    let carol = node("carol", memory_runtime().0).await;
    let link = invites::invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    join(&carol.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    allow(&alice, "acme", "carol", carol.node.key());
    assert_eq!(
        read(&alice, carol.node.key(), &id("carol"), "acme").await,
        stranger,
        "an answerer, even listed"
    );
}

#[tokio::test]
async fn an_account_that_only_hosts_teams_gets_the_strangers_404_even_listed() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let _file = with_funding(&alice);
    allow(&alice, "acme", "bob", bob.node.key());
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await.0,
        StatusCode::OK
    );
    orgs::amend(&alice.node, &id("acme"), |body| {
        *body = lift(body).map_err(Error::bad_request)?;
        Ok(())
    })
    .unwrap();
    node_accounts::set_node(&alice.node, &id("acme"), &id("bob"), true).unwrap();
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await,
        strangers(&alice).await,
        "bob only hosts teams now"
    );
}

/// Signs a version of acme, written in units, whose entry for alice's node names `readers` as those who may read its
/// funding, and makes acme alice's home org.
fn sign_readers(alice: &Running, readers: Vec<agency_proto::org_nodes::NodeFundingReader>) {
    use agency_proto::org_nodes::{NodeFundingRules, OrgNode};
    let origin = agency_proto::client::home_node_origin(&alice.node.config().url).unwrap();
    let entry = OrgNode::new(origin, "Alice's")
        .with_funding(Some(NodeFundingRules::new().with_readers(readers)));
    orgs::amend(&alice.node, &id("acme"), |body| {
        let lifted = if body.is_in_units() {
            body.clone()
        } else {
            lift(body).map_err(Error::bad_request)?
        };
        *body = lifted.with_nodes(vec![entry]);
        Ok(())
    })
    .unwrap();
    alice
        .node
        .update_config(|config| config.home_org = Some(id("acme")))
        .unwrap();
}

#[tokio::test]
async fn in_the_home_org_the_signed_readers_narrow_the_local_list_and_another_org_keeps_its_own() {
    use agency_proto::org_nodes::NodeFundingReader;
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let _file = with_funding(&alice);
    orgs::create(&alice.node, id("other"), "Other".into()).unwrap();
    let link = invites::invite(&alice.node, &id("other"), None, Role::Member).unwrap();
    join(&bob.node, &link, |definition| definition.label == "Other")
        .await
        .unwrap();
    allow(&alice, "acme", "bob", bob.node.key());
    allow(&alice, "other", "bob", bob.node.key());
    let stranger = strangers(&alice).await;

    // The home org names bob with another key: bob, listed locally with his own, is refused there.
    let other_key = AccountKey::from_seed([0x44; 32]).public().fingerprint();
    sign_readers(&alice, vec![NodeFundingReader::new(id("bob"), other_key)]);
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await,
        stranger,
        "only in config.json, as the signed list has him"
    );
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "other").await.0,
        StatusCode::OK,
        "another org's read is decided by the local list alone"
    );

    // The home org names bob with his key: both lists have him.
    let bobs = bob.node.key().public().fingerprint();
    sign_readers(
        &alice,
        vec![NodeFundingReader::new(id("bob"), bobs.clone())],
    );
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await.0,
        StatusCode::OK
    );

    // Taken out of the local list, he is refused though the definition names him: the signed list never adds a reader.
    alice
        .node
        .update_config(|config| {
            config
                .federation
                .funding_readers
                .retain(|reader| reader.org != id("acme"))
        })
        .unwrap();
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await,
        stranger,
        "only in the definition"
    );
}

#[tokio::test]
async fn a_home_definition_that_does_not_parse_refuses_a_locally_listed_reader() {
    use agency_proto::org_nodes::NodeFundingReader;
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let _file = with_funding(&alice);
    allow(&alice, "acme", "bob", bob.node.key());
    sign_readers(
        &alice,
        vec![NodeFundingReader::new(
            id("bob"),
            bob.node.key().public().fingerprint(),
        )],
    );
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await.0,
        StatusCode::OK,
        "the control: both lists have bob while the definition can be read"
    );
    // The stranger's answer while the definition can be read, so that the one after is compared with it, not with
    // itself.
    let stranger = strangers(&alice).await;
    assert_eq!(stranger.0, StatusCode::NOT_FOUND);
    let home = alice.data_dir().join("orgs").join("acme.json");
    std::fs::write(&home, b"{ not a definition").unwrap();
    assert_eq!(
        read(&alice, bob.node.key(), &id("bob"), "acme").await,
        stranger,
        "the signed readers are unknown: never answered from the local list alone"
    );
    assert_eq!(
        strangers(&alice).await,
        stranger,
        "and a stranger learns nothing of the stored state"
    );
}

#[tokio::test]
async fn a_home_org_the_node_keeps_no_definition_of_is_said_once_at_start() {
    use agency_core::own_node::warning_at_start;
    let (alice, _) = alice().await;
    let config = |home: &str| alice.node.config().with_home_org(Some(id(home)));
    assert_eq!(
        warning_at_start(&alice.node.config(), alice.node.store()),
        None,
        "no homeOrg"
    );
    assert_eq!(
        warning_at_start(&config("acme"), alice.node.store()),
        None,
        "a kept home org"
    );
    let said = warning_at_start(&config("gone"), alice.node.store()).unwrap();
    assert!(
        said.contains("homeOrg is gone") && said.contains("local funding readers"),
        "{said}"
    );
    let mut no_origin = config("acme");
    no_origin.url = "not an origin".into();
    let said = warning_at_start(&no_origin, alice.node.store()).unwrap();
    assert!(said.contains("no origin"), "{said}");
}
