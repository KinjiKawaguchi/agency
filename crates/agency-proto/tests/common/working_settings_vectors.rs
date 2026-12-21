//! Builders of the vectors of a team's working settings (agency#5253): a version that says them, and versions every
//! node refuses for their form.
#![allow(dead_code)]
use super::*;
use agency_proto::working_settings::WorkingSettings;

/// The version after `orgInUnits` that gives the team `ios` working settings, signed by the root key.
pub fn org_with_working_settings(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    let body = with_working_settings(in_units, sections());
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// Three versions after `orgInUnits`, each signed by the root key, that every node refuses: a section with a number that
/// has a fraction, one that holds a null, and a section whose name starts with a capital.
pub fn org_with_refused_working_settings(
    root: &AccountKey,
    in_units: &SignedOrg,
) -> serde_json::Value {
    let refused = |settings: WorkingSettings, reason: &str| {
        let body = with_working_settings(in_units, settings);
        let why = body.validate().unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
        let why = verify_successor(in_units, &signed).unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
    };
    let one =
        |name: &str, value: serde_json::Value| WorkingSettings::from([(name.to_owned(), value)]);
    serde_json::json!({
        "fraction": refused(
            one("thresholds", serde_json::json!({ "ratio": 0.5 })),
            "a number is a whole one",
        ),
        "null": refused(
            one("alerts", serde_json::json!([null])),
            "a value holds no null",
        ),
        "nameInCapitals": refused(
            one("Dispatch", serde_json::json!("pull")),
            "a section's name is",
        ),
    })
}

fn sections() -> WorkingSettings {
    WorkingSettings::from([
        (
            "alerts".to_owned(),
            serde_json::json!({ "afterHours": 4, "channel": "ops" }),
        ),
        (
            "dispatch".to_owned(),
            serde_json::json!({ "mode": "pull", "reviewers": 2 }),
        ),
        ("storyPoints".to_owned(), serde_json::json!([1, 2, 3, 5, 8])),
        ("ticket-sessions".to_owned(), serde_json::json!(true)),
    ])
}

fn with_working_settings(in_units: &SignedOrg, settings: WorkingSettings) -> OrgDefinition {
    let mut body = OrgDefinition::successor_of(in_units, AT.into());
    for unit in body.units_mut() {
        if unit.id == id("ios") {
            *unit = unit.clone().with_working_settings(settings.clone());
        }
    }
    body
}
