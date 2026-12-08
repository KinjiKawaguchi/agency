//! What a broken rule's notice carries to an iPhone and to a browser ("When a rule breaks" and "Push notifications" in
//! docs/protocol.md): the facts an app opens it with (`type: "rule"`, the org, the unit and the plugin by id) and the
//! unit's label for the app to word, and never the rule, a measure, a limit or a part of a read.
use agency_adapters::{apns, web_push};
use agency_core::notice::{Notice, NoticeKind};
use agency_proto::Id;
use serde_json::{json, Value};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// The rule's id is one no other field has, so that its absence from a payload is seen.
fn notice(label: Option<&str>) -> Notice {
    Notice {
        kind: NoticeKind::Rule {
            org: id("acme"),
            unit: id("app"),
            plugin: id("deps"),
            rule: id("critical-zx"),
            label: label.map(String::from),
        },
        badge: 1,
    }
}

fn facts() -> Value {
    json!({ "type": "rule", "org": "acme", "unit": "app", "plugin": "deps" })
}

#[test]
fn an_iphone_gets_the_facts_and_the_units_label_for_the_app_to_word() {
    let sent = apns::payload(&notice(Some("App")), None);
    assert_eq!(sent["agency"], facts());
    assert_eq!(
        sent["aps"]["alert"],
        json!({ "loc-key": "PUSH_RULE_BROKEN", "loc-args": ["App"] })
    );
    assert_eq!(sent["aps"]["thread-id"], "rule/acme/app");
}

#[test]
fn a_node_that_hides_titles_sends_no_label() {
    let sent = apns::payload(&notice(None), None);
    assert_eq!(
        sent["aps"]["alert"],
        json!({ "loc-key": "PUSH_RULE_BROKEN_HIDDEN" })
    );
    assert_eq!(sent["agency"], facts());
}

#[test]
fn a_browser_gets_the_same_facts_and_the_label_as_its_detail() {
    let sent = web_push::payload(&notice(Some("App")));
    assert_eq!(sent["agency"], facts());
    assert_eq!(sent["detail"], "App");
}

#[test]
fn no_payload_names_the_rule() {
    for sent in [
        apns::payload(&notice(Some("App")), None),
        web_push::payload(&notice(Some("App"))),
    ] {
        assert!(!sent.to_string().contains("critical-zx"), "{sent}");
    }
}

/// The collapse id is of the unit's plugin, as the payload is: two rules of one plugin replace each other's notice, and
/// nothing in it is of the rule.
#[test]
fn the_collapse_id_is_of_the_plugin_and_carries_nothing_of_the_rule() {
    let one = notice(Some("App")).collapse_id();
    let expected = agency_proto::digest::sha256_hex(b"rule/acme/app/deps");
    assert_eq!(one, expected[..32]);
    let of = |plugin: &str, rule: &str| Notice {
        kind: NoticeKind::Rule {
            org: id("acme"),
            unit: id("app"),
            plugin: id(plugin),
            rule: id(rule),
            label: None,
        },
        badge: 0,
    };
    assert_eq!(
        one,
        of("deps", "high").collapse_id(),
        "another rule of the plugin"
    );
    assert_ne!(
        one,
        of("licenses", "critical-zx").collapse_id(),
        "another plugin"
    );
}
