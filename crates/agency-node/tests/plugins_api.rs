//! The owner's plugin routes ("Plugins" in docs/protocol.md), through the node's real admission behind Access: what is
//! available comes from `config.json` alone and a request names a plugin by its id and nothing else; the switches and
//! the attachments are the owner's alone, kept in the data directory across a restart; a plugin with keys takes no
//! settings over the API; and an attachment of a unit the definition dropped is kept and not listed.
mod common;

use agency_core::claims;
use agency_core::config::{PluginConfig, PluginKeyConfig};
use agency_core::seats;
use agency_proto::seat::Seat;
use common::guests::{call, with_guest, CAROL};
use common::{id, put_org_in_units, Running};
use reqwest::Method;
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";
const DAN: &str = "dan@example.com";
/// The variable of the keyed plugin's key: set in this process to `SET_VALUE`, just long enough to be passed.
const SET_KEY: &str = "AGENCY_PLUGINS_API_TEST_TOKEN";
const SET_VALUE: &str = "k3y-8chr";
/// A variable set one character too short to be passed.
const SHORT_KEY: &str = "AGENCY_PLUGINS_API_TEST_SHORT";
const SHORT_VALUE: &str = "k3y-7ch";
/// A variable no test sets.
const UNSET_KEY: &str = "AGENCY_PLUGINS_API_TEST_UNSET";

/// Alice's node behind Access with carol as a guest, dan as a claimant (a link for his seat), the org `acme` in the
/// units `product`, `app` and `ops`, and two plugins of `config.json`: `uptime` with no keys and `deps` with three.
async fn with_plugins() -> Running {
    let (alice, _) = with_guest().await;
    let seat = Seat::new(id("dan"), "Dan (legal)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &id("acme"), seat).unwrap();
    claims::seat_invite(&alice.node, &id("acme"), id("dan"), DAN).unwrap();
    in_units(&alice, &["app", "ops"]);
    // SAFETY: no other test of this binary reads or writes these variables, and each test sets the same values.
    unsafe {
        std::env::set_var(SET_KEY, SET_VALUE);
        std::env::set_var(SHORT_KEY, SHORT_VALUE);
    };
    alice
        .node
        .update_config(|config| {
            config.plugins = vec![
                PluginConfig::command(
                    id("uptime"),
                    "Uptime",
                    "Whether an address answers",
                    vec!["/usr/local/bin/uptime-plugin".into()],
                ),
                PluginConfig::command(
                    id("deps"),
                    "Dependency alerts",
                    "The open alerts of the listed repositories",
                    vec!["/usr/local/bin/deps-plugin".into(), "--quiet".into()],
                )
                .with_keys(vec![
                    PluginKeyConfig::new("Repository token", SET_KEY),
                    PluginKeyConfig::new("Second token", UNSET_KEY),
                    PluginKeyConfig::new("Short token", SHORT_KEY),
                ]),
            ]
        })
        .unwrap();
    alice
}

/// The org in units: `product` at the top with alice, and `units` under it.
fn in_units(alice: &Running, units: &[&str]) {
    let mut written = vec![json!({ "id": "product", "label": "Product", "head": "alice" })];
    written.extend(units.iter().map(|unit| {
        let team = (*unit == "app").then(|| json!({ "node": alice.url() }));
        let mut one = json!({ "id": unit, "label": unit, "parent": "product" });
        if let Some(team) = team {
            one["team"] = team;
        }
        one
    }));
    put_org_in_units(
        alice,
        json!(written),
        json!([]),
        &[("alice", "product")],
        "product",
    );
}

/// The owner's call. A write with no body of its own (`on`, `off`) carries `{}`, since every write is JSON.
async fn owner(alice: &Running, method: Method, path: &str, body: Option<Value>) -> (u16, Value) {
    let body = body.or_else(|| (method == Method::POST).then(|| json!({})));
    call(alice, method, path, OWNER, body).await
}

fn entry<'a>(list: &'a Value, plugin: &str) -> &'a Value {
    list["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == plugin)
        .unwrap()
}

#[tokio::test]
async fn the_list_is_config_json_in_its_order_and_names_each_key_with_whether_it_is_set_and_nothing_else(
) {
    let alice = with_plugins().await;
    let (status, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(status, 200, "{list}");
    let ids: Vec<&str> = list["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["uptime", "deps"]);
    let deps = entry(&list, "deps");
    assert_eq!(deps["provider"], "command");
    assert_eq!(deps["isOn"], false);
    assert_eq!(
        deps["keys"],
        json!([
            { "name": "Repository token", "isSet": true },
            { "name": "Second token", "isSet": false },
            { "name": "Short token", "isSet": false }
        ]),
        "set means set and long enough to be passed"
    );
    // Not described yet: no version, no settings and no rules, never made up.
    assert!(deps.get("version").is_none(), "{deps}");
    assert_eq!(
        (deps["settings"].clone(), deps["rules"].clone()),
        (json!([]), json!([]))
    );
    assert_eq!(
        entry(&list, "uptime")["keys"],
        json!([]),
        "a plugin with no keys has none"
    );
    // The machine's words for running it never leave the node: no argv, no variable name, no key's value.
    let text = list.to_string();
    for word in [
        "deps-plugin",
        "--quiet",
        "\"env\"",
        SET_KEY,
        UNSET_KEY,
        SHORT_KEY,
        SET_VALUE,
        SHORT_VALUE,
        "timeoutSeconds",
    ] {
        assert!(!text.contains(word), "{word} in {text}");
    }
}

#[tokio::test]
async fn a_switch_is_kept_across_a_restart_is_undone_by_its_opposite_and_a_second_press_changes_nothing(
) {
    let mut alice = with_plugins().await;
    let (status, on) = owner(&alice, Method::POST, "/api/plugins/uptime/on", None).await;
    assert_eq!((status, on["isOn"].clone()), (200, json!(true)), "{on}");
    let (status, again) = owner(&alice, Method::POST, "/api/plugins/uptime/on", None).await;
    assert_eq!(
        (status, again),
        (200, on),
        "a second press answers the same"
    );
    alice.restart().await;
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(
        entry(&list, "uptime")["isOn"],
        true,
        "kept across a restart"
    );
    assert_eq!(
        entry(&list, "deps")["isOn"],
        false,
        "the other is untouched"
    );
    let (status, off) = owner(&alice, Method::POST, "/api/plugins/uptime/off", None).await;
    assert_eq!((status, off["isOn"].clone()), (200, json!(false)));
    for path in [
        "/api/plugins/nothing/on",
        "/api/plugins/nothing/off",
        "/api/plugins/Bad%20Id/on",
    ] {
        assert_eq!(
            owner(&alice, Method::POST, path, None).await.0,
            404,
            "{path}"
        );
    }
}

#[tokio::test]
async fn an_attachment_is_made_replaced_and_removed_and_names_a_plugin_only_by_its_id() {
    let alice = with_plugins().await;
    let path = "/api/orgs/acme/units/app/plugins/uptime";
    let (status, made) = owner(&alice, Method::PUT, path, Some(json!({}))).await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(
        made,
        json!({ "org": "acme", "unit": "app", "plugin": "uptime", "settings": {}, "limits": [], "onBroken": [], "everySeconds": 3600 }),
        "onBroken is [] and everySeconds 3,600 when left out"
    );
    let (status, replaced) = owner(
        &alice,
        Method::PUT,
        path,
        Some(json!({ "onBroken": ["mark"], "everySeconds": 300 })),
    )
    .await;
    assert_eq!(
        (
            status,
            replaced["everySeconds"].clone(),
            replaced["onBroken"].clone()
        ),
        (200, json!(300), json!(["mark"]))
    );
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(
        entry(&list, "uptime")["attachedTo"],
        json!([{ "org": "acme", "unit": "app" }]),
        "one, replaced"
    );

    // Only an id names a plugin: no member of the body can give a command, an argument, an environment or a path.
    for body in [
        json!({ "command": ["sh", "-c", "id"] }),
        json!({ "args": ["--all"] }),
        json!({ "env": { "PATH": "/tmp" } }),
        json!({ "path": "/tmp/plugin" }),
        json!({ "keys": [{ "name": "k", "env": "HOME" }] }),
    ] {
        assert_eq!(
            owner(&alice, Method::PUT, path, Some(body.clone())).await.0,
            400,
            "{body}"
        );
    }
    // A path is never a plugin: an encoded separator is refused before any route is chosen.
    assert_eq!(
        owner(
            &alice,
            Method::PUT,
            "/api/orgs/acme/units/app/plugins/%2Fbin%2Fsh",
            Some(json!({}))
        )
        .await
        .0,
        400
    );
    assert_eq!(
        owner(
            &alice,
            Method::PUT,
            "/api/orgs/acme/units/app/plugins/bin.sh",
            Some(json!({}))
        )
        .await
        .0,
        404
    );

    assert_eq!(owner(&alice, Method::DELETE, path, None).await.0, 204);
    assert_eq!(
        owner(&alice, Method::DELETE, path, None).await.0,
        204,
        "also when not attached"
    );
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(entry(&list, "uptime")["attachedTo"], json!([]));
}

#[tokio::test]
async fn an_attachment_is_refused_what_the_text_refuses() {
    let alice = with_plugins().await;
    let at = |unit: &str, plugin: &str| format!("/api/orgs/acme/units/{unit}/plugins/{plugin}");
    let refused = [
        (
            at("app", "deps"),
            json!({ "settings": { "repos": ["acme/app"] } }),
            400,
            "settings of a plugin with keys",
        ),
        (
            at("app", "deps"),
            json!({ "settings": {} }),
            400,
            "even none, for a plugin with keys",
        ),
        (
            at("app", "uptime"),
            json!({ "settings": { "url": "https://example.com" } }),
            400,
            "settings before the plugin described them",
        ),
        (
            at("app", "uptime"),
            json!({ "limits": [{ "rule": "slow", "limit": "2" }] }),
            400,
            "a limit before the plugin described its rules",
        ),
        (
            at("app", "uptime"),
            json!({ "onBroken": ["notify"] }),
            400,
            "a reserved word",
        ),
        (
            at("app", "uptime"),
            json!({ "everySeconds": 299 }),
            400,
            "under 300",
        ),
        (
            at("app", "uptime"),
            json!({ "everySeconds": 86_401 }),
            400,
            "over 86,400",
        ),
        (
            at("nowhere", "uptime"),
            json!({}),
            404,
            "a unit the definition does not name",
        ),
        (
            at("app", "nothing"),
            json!({}),
            404,
            "a plugin that is not available",
        ),
        (
            "/api/orgs/other/units/app/plugins/uptime".into(),
            json!({}),
            404,
            "an org that is not the account's",
        ),
    ];
    for (path, body, status, what) in refused {
        let (got, answer) = owner(&alice, Method::PUT, &path, Some(body)).await;
        assert_eq!(got, status, "{what}: {answer}");
    }
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    for plugin in ["deps", "uptime"] {
        assert_eq!(
            entry(&list, plugin)["attachedTo"],
            json!([]),
            "nothing refused was kept: {plugin}"
        );
    }
    assert!(
        owner(&alice, Method::PUT, &at("app", "deps"), Some(json!({})))
            .await
            .0
            == 200,
        "a plugin with keys, no settings"
    );
    for every_seconds in [300, 86_400] {
        let (status, made) = owner(
            &alice,
            Method::PUT,
            &at("app", "uptime"),
            Some(json!({ "everySeconds": every_seconds })),
        )
        .await;
        assert_eq!(
            (status, made["everySeconds"].clone()),
            (200, json!(every_seconds))
        );
    }
    assert_eq!(
        owner(&alice, Method::DELETE, &at("nowhere", "uptime"), None)
            .await
            .0,
        404
    );
    assert_eq!(
        owner(&alice, Method::DELETE, &at("app", "nothing"), None)
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn an_org_holds_at_most_a_hundred_attachments() {
    let alice = with_plugins().await;
    let units: Vec<String> = (0..100).map(|n| format!("u{n}")).collect();
    in_units(
        &alice,
        &units
            .iter()
            .map(String::as_str)
            .chain(["app"])
            .collect::<Vec<_>>(),
    );
    for unit in &units {
        let path = format!("/api/orgs/acme/units/{unit}/plugins/uptime");
        assert_eq!(
            owner(&alice, Method::PUT, &path, Some(json!({}))).await.0,
            200,
            "{unit}"
        );
    }
    let (status, answer) = owner(
        &alice,
        Method::PUT,
        "/api/orgs/acme/units/app/plugins/uptime",
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 409, "the 101st: {answer}");
    let replaced = owner(
        &alice,
        Method::PUT,
        "/api/orgs/acme/units/u0/plugins/uptime",
        Some(json!({ "everySeconds": 900 })),
    )
    .await;
    assert_eq!(replaced.0, 200, "replacing one is not one more");
}

#[tokio::test]
async fn an_attachment_of_a_unit_the_definition_dropped_is_kept_and_not_listed() {
    let alice = with_plugins().await;
    let path = "/api/orgs/acme/units/ops/plugins/uptime";
    assert_eq!(
        owner(
            &alice,
            Method::PUT,
            path,
            Some(json!({ "everySeconds": 900 }))
        )
        .await
        .0,
        200
    );
    in_units(&alice, &["app"]);
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(
        entry(&list, "uptime")["attachedTo"],
        json!([]),
        "not listed while the unit is gone"
    );
    in_units(&alice, &["app", "ops"]);
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(
        entry(&list, "uptime")["attachedTo"],
        json!([{ "org": "acme", "unit": "ops" }]),
        "kept: it comes back with the unit"
    );
}

#[tokio::test]
async fn a_guest_and_a_claimant_are_refused_every_plugin_route_a_read_too() {
    let alice = with_plugins().await;
    let routes = [
        (Method::GET, "/api/plugins"),
        (Method::POST, "/api/plugins/uptime/on"),
        (Method::POST, "/api/plugins/uptime/off"),
        (Method::PUT, "/api/orgs/acme/units/app/plugins/uptime"),
        (Method::DELETE, "/api/orgs/acme/units/app/plugins/uptime"),
    ];
    for who in [CAROL, DAN] {
        for (method, path) in &routes {
            let body = (*method != Method::GET && *method != Method::DELETE).then(|| json!({}));
            let (status, answer) = call(&alice, method.clone(), path, who, body).await;
            assert_eq!(status, 403, "{who} {method} {path}: {answer}");
        }
    }
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(
        entry(&list, "uptime")["isOn"],
        false,
        "nothing a refused call asked for was done"
    );
    assert_eq!(entry(&list, "uptime")["attachedTo"], json!([]));
}
