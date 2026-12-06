//! What an agent's version notice carries to an iPhone and to a browser: the facts an app opens it with (`type: "unit"`,
//! the org, unit and agent by id, whether it removes something) and the node's own words as the title and body, for a
//! client that does not know the kind.
use agency_adapters::{apns, web_push};
use agency_core::notice::{Notice, NoticeKind};
use agency_proto::Id;
use serde_json::{json, Value};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn notice(is_removal: bool, hidden: bool) -> Notice {
    Notice {
        kind: NoticeKind::Unit {
            org: id("acme"),
            unit: id("dev"),
            agent: id("scout"),
            label: (!hidden).then(|| "Scout".to_owned()),
            what: (!hidden).then(|| "add agent w1".to_owned()),
            is_removal,
        },
        badge: 2,
    }
}

fn facts() -> Value {
    json!({ "type": "unit", "org": "acme", "unit": "dev", "agent": "scout" })
}

#[test]
fn an_iphone_gets_the_facts_and_the_nodes_words() {
    let sent = apns::payload(&notice(false, false), None);
    let mut expected = facts();
    expected["isRemoval"] = json!(false);
    assert_eq!(sent["agency"], expected);
    assert_eq!(sent["aps"]["alert"]["title"], "Scout changed dev of acme");
    assert!(sent["aps"]["alert"]["body"]
        .as_str()
        .unwrap()
        .starts_with("add agent w1. "));
    assert_eq!(sent["aps"]["thread-id"], "unit/acme/dev");
    let removal = apns::payload(&notice(true, false), None);
    assert_eq!(removal["agency"]["isRemoval"], json!(true));
    assert_eq!(
        removal["aps"]["alert"]["title"],
        "Scout removed something below dev of acme"
    );
}

#[test]
fn a_browser_gets_the_same_facts_title_and_body() {
    let sent = web_push::payload(&notice(true, false));
    let mut expected = facts();
    expected["isRemoval"] = json!(true);
    assert_eq!(sent["agency"], expected);
    assert_eq!(sent["title"], "Scout removed something below dev of acme");
    assert!(sent["body"].as_str().unwrap().starts_with("add agent w1. "));
}

#[test]
fn a_node_that_hides_titles_sends_the_agent_by_id_and_no_changes() {
    let sent = apns::payload(&notice(false, true), None);
    assert_eq!(sent["aps"]["alert"]["title"], "scout changed dev of acme");
    let body = sent["aps"]["alert"]["body"].as_str().unwrap();
    assert!(body.starts_with("See `agency audit`"), "{body}");
    assert!(!body.contains("w1"), "{body}");
}
