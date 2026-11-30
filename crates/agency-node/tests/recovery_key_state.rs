//! Whether an org has a recovery key, as `/api/me` tells the owner's settings screen: whether one is set, and when
//! the version that set it was signed. Never the key, its fingerprint or its words.
mod common;

use agency_proto::AccountKey;
use common::{alice, body, get, id};
use reqwest::StatusCode;

#[tokio::test]
async fn the_owner_reads_that_the_org_has_a_recovery_key_and_since_when_and_nothing_of_the_key() {
    let (alice, _) = alice().await;
    let (status, me) = body(get(&alice, "/api/me").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        me["orgs"][0]["recoveryKey"],
        serde_json::json!({ "isSet": false })
    );

    let words = AccountKey::generate();
    let doc = agency_core::recovery::add(&alice.node, &id("acme"), words.public()).unwrap();
    let (_, me) = body(get(&alice, "/api/me").send().await.unwrap()).await;
    let state = &me["orgs"][0]["recoveryKey"];
    assert_eq!(state["isSet"], true, "{me}");
    assert_eq!(
        state["madeAt"],
        doc.body.at.as_str(),
        "the version that set it"
    );

    let text = me.to_string();
    for secret in [words.public().encoded(), words.public().fingerprint()] {
        assert!(!text.contains(&secret), "nothing of the key: {text}");
    }
}
