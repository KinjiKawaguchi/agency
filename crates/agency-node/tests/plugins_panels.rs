//! The panels of a unit and the marks of an org ("The routes" in docs/protocol.md), from real reads: a panel waits
//! before its first read, shows the kept answer and the state of each rule the node evaluates, is stale after a failed
//! read (the age of three intervals is pinned in `agency_core::plugins::panels`, since a test's sign-in lasts ten
//! minutes), and says the node's own reason when there is nothing to show; a unit shows the panels attached above it;
//! the org's list counts broken and unknown rules and marks a unit only for a broken rule whose attachment says `mark`;
//! and the node lists the capability `plugins`.
mod common;

use agency_core::config::PluginKeyConfig;
use common::plugin_reads::*;
use common::plugins::owner;
use reqwest::Method;
use serde_json::{json, Value};

const PANELS: &str = "/api/orgs/acme/units/app/plugins";
const MARKS: &str = "/api/orgs/acme/plugins";

async fn panels(alice: &common::Running, path: &str) -> Vec<Value> {
    let (status, answer) = owner(alice, Method::GET, path, None).await;
    assert_eq!(status, 200, "{answer}");
    answer["panels"].as_array().unwrap().clone()
}

async fn one_panel(alice: &common::Running) -> Value {
    let all = panels(alice, PANELS).await;
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].clone()
}

#[tokio::test]
async fn a_panel_waits_then_shows_the_answer_and_the_state_of_its_rules() {
    let (alice, _dir) = attached().await;
    let waiting = one_panel(&alice).await;
    assert_eq!(waiting["state"], "waiting");
    assert!(
        waiting.get("parts").is_none() && waiting.get("readAt").is_none(),
        "{waiting}"
    );
    assert_eq!(
        waiting["rules"],
        json!([{ "rule": "critical", "label": "Critical", "kind": "atMost", "unit": "count", "state": "unknown", "limit": "0" }]),
        "nothing read is unknown, never ok"
    );
    alice.read_plugins().await;
    let read = one_panel(&alice).await;
    assert_eq!(
        (
            read["state"].clone(),
            read["unit"].clone(),
            read["everySeconds"].clone()
        ),
        (json!("ok"), json!("app"), json!(300))
    );
    assert_eq!(read["parts"], answer()["parts"]);
    assert!(read["readAt"].is_string(), "{read}");
    assert_eq!(
        (
            read["rules"][0]["state"].clone(),
            read["rules"][0]["measure"].clone()
        ),
        (json!("broken"), json!("2")),
        "2 critical is beyond a limit of 0"
    );
    common::plugins::in_units(&alice, &["web"]);
    assert_eq!(
        owner(&alice, Method::GET, MARKS, None).await.1["attachments"],
        json!([]),
        "an attachment of a unit the definition no longer names is not listed"
    );
}

#[tokio::test]
async fn a_rule_holds_within_its_limit_is_off_without_one_and_unknown_without_its_measure() {
    let (alice, dir) = attached().await;
    let rule = |panel: &Value| panel["rules"][0].clone();
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] }, "limits": [{ "rule": "critical", "limit": "2" }] })).await;
    alice.read_plugins().await;
    assert_eq!(
        rule(&one_panel(&alice).await)["state"],
        "ok",
        "2 is at most 2"
    );
    attach(
        &alice,
        json!({ "settings": { "repos": ["acme/app"] }, "limits": [] }),
    )
    .await;
    alice.read_plugins().await;
    let off = rule(&one_panel(&alice).await);
    assert_eq!(
        (off["state"].clone(), off.get("limit")),
        (json!("off"), None)
    );
    let without = json!({ "parts": [], "measures": [] });
    std::fs::write(dir.path().join("answer.json"), without.to_string()).unwrap();
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    alice.read_plugins().await;
    let unknown = rule(&one_panel(&alice).await);
    assert_eq!(unknown["state"], "unknown");
    assert!(unknown.get("measure").is_none(), "{unknown}");
}

#[tokio::test]
async fn a_panel_with_nothing_to_show_says_why_and_a_failure_after_a_good_answer_leaves_it_stale() {
    let (alice, dir) = attached().await;
    set_mode(dir.path(), "fail");
    alice.read_plugins().await;
    let failed = one_panel(&alice).await;
    assert_eq!(
        (failed["state"].clone(), failed["reason"].clone()),
        (json!("unreadable"), json!("failed"))
    );
    assert!(failed.get("parts").is_none(), "{failed}");
    set_mode(dir.path(), "ok");
    later(&alice, 300);
    alice.read_plugins().await;
    assert_eq!(one_panel(&alice).await["state"], "ok");
    set_mode(dir.path(), "bad");
    later(&alice, 300);
    alice.read_plugins().await;
    let stale = one_panel(&alice).await;
    assert_eq!(
        (stale["state"].clone(), stale.get("reason")),
        (json!("stale"), None)
    );
    assert_eq!(stale["parts"], answer()["parts"]);
}

#[tokio::test]
async fn settings_the_plugin_no_longer_takes_make_the_panel_unreadable_until_it_is_attached_again()
{
    let (alice, dir) = attached().await;
    alice.read_plugins().await;
    std::fs::write(
        dir.path().join("describe.json"),
        described(false).to_string(),
    )
    .unwrap();
    let changed = deps(dir.path()).with_timeout_seconds(2);
    alice
        .node
        .update_config(|config| *config = config.clone().with_plugins(vec![changed]))
        .unwrap();
    later(&alice, 300);
    alice.read_plugins().await;
    let changed = one_panel(&alice).await;
    assert_eq!(
        (changed["state"].clone(), changed["reason"].clone()),
        (json!("unreadable"), json!("settingsChanged"))
    );
    assert_eq!(changed["rules"][0]["state"], "unknown");
}

#[tokio::test]
async fn a_unit_shows_the_panels_attached_above_it_and_the_org_marks_each_shown_attachment() {
    let (alice, _dir) = with_plugin(deps).await;
    let above = "/api/orgs/acme/units/product/plugins/deps";
    let body = json!({ "settings": { "repos": ["acme/app"] }, "limits": [{ "rule": "critical", "limit": "0" }] });
    assert_eq!(owner(&alice, Method::PUT, above, Some(body)).await.0, 200);
    alice.read_plugins().await;
    let panel = one_panel(&alice).await;
    assert_eq!(
        (panel["unit"].clone(), panel["state"].clone()),
        (json!("product"), json!("ok"))
    );
    let (status, marks) = owner(&alice, Method::GET, MARKS, None).await;
    assert_eq!(status, 200, "{marks}");
    assert_eq!(
        marks,
        json!({ "org": "acme", "attachments": [{ "unit": "product", "plugin": "deps", "state": "ok", "broken": 1, "unknown": 0, "marked": false }] })
    );
    owner(&alice, Method::POST, "/api/plugins/deps/off", None).await;
    assert_eq!(
        panels(&alice, PANELS).await,
        Vec::<Value>::new(),
        "an off plugin is not drawn"
    );
    assert_eq!(
        owner(&alice, Method::GET, MARKS, None).await.1["attachments"],
        json!([])
    );
}

/// The answer holds 2 critical. With every `onBroken` the owner can send (left out, none, `mark`) and a limit that the
/// 2 breaks or keeps, the org marks the unit exactly when a rule is broken and `onBroken` holds `mark`; the counts stay
/// the panel's either way.
#[tokio::test]
async fn the_org_marks_a_unit_only_for_a_broken_rule_whose_attachment_says_mark() {
    for (on_broken, limit, is_broken, is_marked) in [
        (None, "0", true, false),
        (Some(json!([])), "0", true, false),
        (Some(json!(["mark"])), "0", true, true),
        (None, "5", false, false),
        (Some(json!(["mark"])), "5", false, false),
    ] {
        let (alice, _dir) = with_plugin(deps).await;
        let mut body = json!({ "settings": { "repos": ["acme/app"] }, "limits": [{ "rule": "critical", "limit": limit }] });
        if let Some(on_broken) = &on_broken {
            body["onBroken"] = on_broken.clone();
        }
        let (status, made) = owner(&alice, Method::PUT, ATTACHED, Some(body)).await;
        assert_eq!(status, 200, "{made}");
        alice.read_plugins().await;
        let (status, marks) = owner(&alice, Method::GET, MARKS, None).await;
        assert_eq!(status, 200, "{marks}");
        let one = &marks["attachments"][0];
        let case = format!("onBroken {on_broken:?}, limit {limit}");
        assert_eq!(one["broken"], json!(u32::from(is_broken)), "{case}");
        assert_eq!(one["marked"], json!(is_marked), "{case}");
    }
}

#[tokio::test]
async fn a_unit_shows_a_panel_attached_two_units_above_it() {
    let (alice, _dir) = with_plugin(deps).await;
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "mobile", "label": "Mobile", "parent": "product" },
        { "id": "app", "label": "App", "parent": "mobile", "team": { "node": alice.url() } }
    ]);
    common::put_org_in_units(&alice, units, json!([]), &[("alice", "product")], "product");
    let top = "/api/orgs/acme/units/product/plugins/deps";
    let body = json!({ "settings": { "repos": ["acme/app"] } });
    assert_eq!(owner(&alice, Method::PUT, top, Some(body)).await.0, 200);
    assert_eq!(one_panel(&alice).await["unit"], "product");
}

#[tokio::test]
async fn an_org_or_a_unit_the_node_does_not_have_is_404_and_the_node_lists_the_capability() {
    let (alice, _) = common::guests::with_guest().await;
    let (status, answer) = owner(&alice, Method::GET, MARKS, None).await;
    assert_eq!(status, 404, "an org not written in units: {answer}");
    let (alice, _dir) = attached().await;
    for path in [
        "/api/orgs/nope/plugins",
        "/api/orgs/nope/units/app/plugins",
        "/api/orgs/acme/units/nope/plugins",
    ] {
        assert_eq!(
            owner(&alice, Method::GET, path, None).await.0,
            404,
            "{path}"
        );
    }
    let (_, about) = owner(&alice, Method::GET, "/api/about", None).await;
    let listed = about["capabilities"].as_array().unwrap();
    assert!(listed.contains(&json!("plugins")), "{about}");
}

const PRODUCT: &str = "/api/orgs/acme/units/product/plugins";

/// What `PUT` took, as the panel of the unit's own attachment gives it back, so that a save of the 設定 sheet drops nothing.
#[tokio::test]
async fn the_panel_of_a_units_own_attachment_gives_back_what_put_took_and_one_above_gives_none() {
    let (alice, _dir) = with_plugin(deps).await;
    let body = json!({
        "settings": { "repos": ["acme/app"] },
        "limits": [{ "rule": "critical", "limit": "3" }],
        "onBroken": ["mark"],
        "everySeconds": 600
    });
    let own = "/api/orgs/acme/units/product/plugins/deps";
    assert_eq!(owner(&alice, Method::PUT, own, Some(body)).await.0, 200);
    let product = panels(&alice, PRODUCT).await;
    assert_eq!(product.len(), 1);
    assert_eq!(product[0]["onBroken"], json!(["mark"]));
    assert_eq!(
        product[0]["limits"],
        json!([{ "rule": "critical", "limit": "3" }])
    );
    assert_eq!(product[0]["settings"], json!({ "repos": ["acme/app"] }));
    let below = one_panel(&alice).await;
    assert_eq!(below["unit"], "product");
    for member in ["onBroken", "limits", "settings"] {
        assert!(
            below.get(member).is_none(),
            "{member} on a panel above: {below}"
        );
    }
}

#[tokio::test]
async fn an_own_panel_says_none_as_empty_lists() {
    let (alice, _dir) = with_plugin(deps).await;
    let body = json!({ "settings": { "repos": ["acme/app"] } });
    let path = "/api/orgs/acme/units/app/plugins/deps";
    assert_eq!(owner(&alice, Method::PUT, path, Some(body)).await.0, 200);
    let panel = one_panel(&alice).await;
    assert_eq!(panel["onBroken"], json!([]));
    assert_eq!(panel["limits"], json!([]), "no limit of the owner's");
    assert_eq!(
        panel["rules"][0]["state"], "off",
        "no limit of the owner's and none by default"
    );
}

#[tokio::test]
async fn the_settings_of_a_plugin_with_keys_are_never_in_a_panel() {
    // SAFETY: no other test of this binary reads or writes this variable, and each test sets the same value.
    unsafe { std::env::set_var(KEY_ENV, KEY_VALUE) };
    let keyed = |dir: &std::path::Path| {
        let settings = serde_json::from_value(json!({ "repos": ["acme/keyed"] })).unwrap();
        deps(dir)
            .with_keys(vec![PluginKeyConfig::new("Token", KEY_ENV)])
            .with_settings(settings)
    };
    let (alice, _dir) = with_plugin(keyed).await;
    attach(&alice, json!({ "onBroken": ["mark"] })).await;
    let panel = one_panel(&alice).await;
    assert_eq!(panel["onBroken"], json!(["mark"]));
    assert!(panel.get("settings").is_none(), "{panel}");
    assert!(!panel.to_string().contains("acme/keyed"), "{panel}");
}
