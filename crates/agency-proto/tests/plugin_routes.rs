//! The plugin routes' answers and body ("The routes" under "Plugins" in docs/protocol.md).
use agency_proto::plugin::{OnBroken, OrgPlugins, PluginAttachInput, PluginList, UnitPlugins};
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../testdata/plugins.sample.json");

#[test]
fn the_sample_answers_round_trip_and_leave_out_what_has_no_value() {
    let sample: Value = serde_json::from_str(SAMPLE).unwrap();
    let list: PluginList = serde_json::from_value(sample["list"].clone()).unwrap();
    let org: OrgPlugins = serde_json::from_value(sample["org"].clone()).unwrap();
    let unit: UnitPlugins = serde_json::from_value(sample["unit"].clone()).unwrap();
    assert_eq!(serde_json::to_value(&list).unwrap(), sample["list"]);
    assert_eq!(serde_json::to_value(&org).unwrap(), sample["org"]);
    assert_eq!(serde_json::to_value(&unit).unwrap(), sample["unit"]);
    // The own panel of the unit gives back what a save needs, a panel attached above it none of it.
    assert_eq!(
        unit.panels[0].on_broken.as_deref(),
        Some(&[OnBroken::Mark][..])
    );
    assert_eq!(
        unit.panels[0].limits.as_deref(),
        Some(&[][..]),
        "the limit in force is the rule's default, not the owner's"
    );
    assert!(unit.panels[0].settings.is_some());
    assert!(
        unit.panels[1].on_broken.is_none()
            && unit.panels[1].limits.is_none()
            && unit.panels[1].settings.is_none()
    );
    // A plugin the node could not tell the keys of has no `keys`, which is not an empty list.
    assert!(list.plugins[2].keys.is_none());
    assert_eq!(list.plugins[0].keys.as_deref(), Some(&[][..]));
}

#[test]
fn a_key_of_a_plugin_entry_has_no_member_that_could_hold_a_value() {
    let sample: Value = serde_json::from_str(SAMPLE).unwrap();
    let list: PluginList = serde_json::from_value(sample["list"].clone()).unwrap();
    let key = serde_json::to_value(&list.plugins[1].keys.as_ref().unwrap()[0]).unwrap();
    let members: Vec<&String> = key.as_object().unwrap().keys().collect();
    assert_eq!(members, ["isSet", "name"]);
}

fn attach(body: Value) -> Result<PluginAttachInput, serde_json::Error> {
    serde_json::from_value(body)
}

#[test]
fn an_attachment_refuses_an_unknown_member_and_an_unknown_on_broken_word() {
    let full = json!({
        "settings": { "url": "https://status.example.com", "tries": 3, "repos": ["acme/app"] },
        "limits": [{ "rule": "slow", "limit": "2.5" }],
        "onBroken": ["mark"],
        "everySeconds": 900
    });
    assert_eq!(
        serde_json::to_value(attach(full.clone()).unwrap()).unwrap(),
        full
    );
    assert!(attach(json!({})).is_ok(), "all members may be left out");

    let refused = [
        json!({ "command": ["sh", "-c", "id"] }),
        json!({ "env": { "PATH": "/tmp" } }),
        json!({ "onBroken": ["page"] }),
        json!({ "limits": [{ "rule": "slow", "limit": 2.5 }] }),
        json!({ "limits": [{ "rule": "slow", "limit": "2.5", "by": "plugin" }] }),
        json!({ "settings": { "url": 1.5 } }),
    ];
    for body in refused {
        assert!(attach(body.clone()).is_err(), "{body}");
    }
    // The words of the protocol read; a node that does not list `ruleActions` refuses them itself (400).
    assert!(attach(json!({ "onBroken": ["mark", "notify", "request"] })).is_ok());
}

#[test]
fn an_org_attachment_without_marked_reads_as_none_and_none_is_left_out() {
    let old = json!({ "org": "acme", "attachments": [{ "unit": "app", "plugin": "uptime", "state": "ok", "broken": 1, "unknown": 0 }] });
    let read: OrgPlugins = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(read.attachments[0].marked, None);
    assert_eq!(serde_json::to_value(&read).unwrap(), old);
}
