//! What a node says about itself: to an app over the Client API, and to a member of an org over a signed
//! federation read. A stranger learns nothing, not even the version.
mod common;

use agency_adapters::files::DataDir;
use agency_adapters::peers::read_headers;
use agency_core::about::{this_node, NODE_VERSION};
use agency_core::config::{Account, NodeConfig};
use agency_core::ports::ConfigStore as _;
use agency_core::read_auth::sign_read;
use agency_core::routes;
use agency_proto::about::{About, Capability};
use agency_proto::{AccountKey, Id};
use common::{alice, body, get, id, joined_bob, Running};
use reqwest::{Client, StatusCode};
use serde_json::Value;

/// A federation read of alice's `about` of `org`, signed by `key` as `account`, for `signed_path`.
async fn federated(
    alice: &Running,
    key: &AccountKey,
    account: &Id,
    org: &str,
    signed_path: &str,
) -> (StatusCode, Value) {
    let auth = sign_read(key, account, "GET", signed_path, alice.node.now());
    let mut request = Client::new().get(format!("{}/fed/v1/orgs/{org}/about", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn an_app_reads_the_release_the_contracts_and_the_capabilities() {
    let (alice, _) = alice().await;
    let (status, answer) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let about: About = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(about, agency_core::about::for_apps(&alice.node));
    assert_eq!(about.build, agency_node::build_info::build());
    assert_eq!(about.node, NODE_VERSION);
    assert_eq!(about.contracts.federation, [1]);
    assert_eq!(about.contracts.client_api.current, 1);
    for one in Capability::ALL {
        assert!(about.lists(one), "{one:?}");
    }
    assert!(
        answer.get("oldestApp").is_none(),
        "no floor is set, so none is said"
    );
}

#[tokio::test]
async fn a_member_reads_it_by_a_signed_read_of_the_org() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let path = routes::about(&id("acme"));
    let (status, answer) = federated(&alice, bob.node.key(), &id("bob"), "acme", &path).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        serde_json::from_value::<About>(answer.clone()).unwrap(),
        this_node()
    );
    assert!(
        answer.get("oldestApp").is_none(),
        "the federation answer has no oldestApp"
    );
    assert!(
        answer.get("build").is_none(),
        "the federation answer never says which commit the node was built from: {answer}"
    );
}

#[tokio::test]
async fn a_stranger_learns_nothing_about_the_node_not_even_its_version() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let path = routes::about(&id("acme"));

    // No signature at all.
    let bare = Client::new()
        .get(format!("{}{path}", alice.url()))
        .send()
        .await
        .unwrap();
    let (bare_status, bare_body) = (bare.status(), bare.text().await.unwrap());
    // A signature by a key that is not the member's, for the member's account.
    let stranger = AccountKey::from_seed([9; 32]);
    let (forged_status, forged) = federated(&alice, &stranger, &id("bob"), "acme", &path).await;
    // A member's signature for another path.
    let other = routes::definition(&id("acme"));
    let (moved_status, _) = federated(&alice, bob.node.key(), &id("bob"), "acme", &other).await;
    // An org this node does not have.
    let missing = routes::about(&id("nope"));
    let (missing_status, missing_body) =
        federated(&alice, bob.node.key(), &id("bob"), "nope", &missing).await;

    for status in [bare_status, forged_status, moved_status, missing_status] {
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    assert!(!bare_body.contains(NODE_VERSION), "{bare_body}");
    assert_eq!(
        forged, missing_body,
        "an org that is not there looks like a read that is refused"
    );
}

#[tokio::test]
async fn a_copy_of_a_read_that_was_already_answered_is_refused() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let path = routes::about(&id("acme"));
    let auth = sign_read(bob.node.key(), &id("bob"), "GET", &path, alice.node.now());
    let send = || {
        let mut request = Client::new().get(format!("{}{path}", alice.url()));
        for (name, value) in read_headers(&auth) {
            request = request.header(name, value);
        }
        request.send()
    };
    assert_eq!(send().await.unwrap().status(), StatusCode::OK);
    assert_eq!(
        send().await.unwrap().status(),
        StatusCode::NOT_FOUND,
        "the same read, sent again"
    );
}

/// Sets the floor of `alice`'s node as the owner writes it into `config.json`.
fn floor(alice: &Running, json: serde_json::Value) {
    let floor: agency_core::app_floor::AppFloor = serde_json::from_value(json).unwrap();
    alice
        .node
        .update_config(|config| config.oldest_app = floor)
        .unwrap();
}

#[tokio::test]
async fn the_floor_the_owner_sets_reaches_the_apps_of_the_owner_and_of_a_guest_and_no_other_node() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, _) = with_guest().await;
    floor(
        &alice,
        serde_json::json!({ "ios": "0.4.0", "macos": "0.4.1" }),
    );

    let (status, owner) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{owner}");
    assert_eq!(
        owner["oldestApp"],
        serde_json::json!({ "ios": "0.4.0", "macos": "0.4.1" })
    );
    let (status, guest) = call(&alice, reqwest::Method::GET, "/api/about", CAROL, None).await;
    assert_eq!(status, 200, "{guest}");
    assert_eq!(
        guest["oldestApp"], owner["oldestApp"],
        "a guest's app reads it too"
    );

    let bob = joined_bob(&alice).await;
    let path = routes::about(&id("acme"));
    let (status, peer) = federated(&alice, bob.node.key(), &id("bob"), "acme", &path).await;
    assert_eq!(status, StatusCode::OK, "{peer}");
    assert!(
        peer.get("oldestApp").is_none(),
        "a peer never reads it: {peer}"
    );
}

#[test]
fn the_floor_is_in_config_json_only_when_set_and_is_read_back_from_it() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().join("node"));
    let account = Account {
        id: id("alice"),
        label: "Alice".into(),
    };
    let mut config = NodeConfig::new("http://127.0.0.1:4400", "127.0.0.1:4400", account, "scrum");
    data.save_config(&config).unwrap();
    let text = std::fs::read_to_string(data.config_path()).unwrap();
    assert!(!text.contains("oldestApp"), "no floor, no setting: {text}");

    config.oldest_app =
        serde_json::from_value(serde_json::json!({ "ios": "0.4.0", "android": "1.0.2" })).unwrap();
    data.save_config(&config).unwrap();
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(data.config_path()).unwrap()).unwrap();
    assert_eq!(
        written["oldestApp"],
        serde_json::json!({ "ios": "0.4.0", "android": "1.0.2" })
    );
    assert_eq!(data.load_config().unwrap().oldest_app, config.oldest_app);
}

#[test]
fn a_floor_that_does_not_read_stops_the_node_and_says_what_is_wrong() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().join("node"));
    data.create_key().unwrap();
    let account = Account {
        id: id("alice"),
        label: "Alice".into(),
    };
    let mut config = NodeConfig::new("http://127.0.0.1:1", "127.0.0.1:1", account, "scrum");
    config.oldest_app = serde_json::from_value(serde_json::json!({ "ios": "0.4" })).unwrap();
    data.save_config(&config).unwrap();
    let error = match agency_node::open(data, agency_node::Overrides::default()) {
        Ok(_) => panic!("the node started"),
        Err(error) => error,
    };
    assert_eq!(
        error.to_string(),
        "oldestApp gives ios 0.4, which is not MAJOR.MINOR.PATCH"
    );
}

#[tokio::test]
async fn a_floor_written_into_config_json_while_the_node_runs_reaches_no_app_unless_it_reads() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, _) = with_guest().await;
    let path = alice.data_dir().join("config.json");
    let write_floor = |floor: Value| {
        let mut config: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        config["oldestApp"] = floor;
        std::fs::write(&path, serde_json::to_string(&config).unwrap()).unwrap();
        alice.node.update_config(|_| {}).unwrap();
    };
    write_floor(serde_json::json!({ "ios": "0.4", "windows": "x" }));
    let (_, owner) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert!(owner.get("oldestApp").is_none(), "{owner}");
    let (_, guest) = call(&alice, reqwest::Method::GET, "/api/about", CAROL, None).await;
    assert!(guest.get("oldestApp").is_none(), "{guest}");

    write_floor(serde_json::json!({ "ios": "0.4.0" }));
    let (_, owner) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(owner["oldestApp"], serde_json::json!({ "ios": "0.4.0" }));
}

#[tokio::test]
async fn behind_access_the_owner_and_a_guest_read_where_to_sign_out_and_no_other_node_does() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, _) = with_guest().await;
    assert!(
        alice.node.config().access.is_some(),
        "the node is behind Access"
    );

    let (status, owner) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{owner}");
    assert_eq!(owner["signOut"], "/cdn-cgi/access/logout");
    let (status, guest) = call(&alice, reqwest::Method::GET, "/api/about", CAROL, None).await;
    assert_eq!(status, 200, "{guest}");
    assert_eq!(
        guest["signOut"], owner["signOut"],
        "a guest's app reads it too"
    );

    let bob = joined_bob(&alice).await;
    let path = routes::about(&id("acme"));
    let (status, peer) = federated(&alice, bob.node.key(), &id("bob"), "acme", &path).await;
    assert_eq!(status, StatusCode::OK, "{peer}");
    assert!(
        peer.get("signOut").is_none(),
        "a peer never reads it: {peer}"
    );
}

#[tokio::test]
async fn a_node_with_no_sign_in_from_outside_lists_sign_out_and_says_none() {
    let (alice, _) = alice().await;
    assert!(alice.node.config().access.is_none() && alice.node.config().oidc.is_none());
    let (status, answer) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let about: About = serde_json::from_value(answer.clone()).unwrap();
    assert!(
        about.lists(Capability::SignOut),
        "so that a client tells none from an older node that does not say"
    );
    assert!(answer.get("signOut").is_none(), "{answer}");
}
