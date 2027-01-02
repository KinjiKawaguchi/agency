//! What reaches a lock screen or a browser's notification: every text someone else wrote (a team's label, a
//! request's title, a device's label, a refused decision's title, the words of a change, an agent's label, a team's label in a team node's notice) is sent with each
//! character that could hide or reorder how it reads replaced by `?`, through APNs and Web Push alike.
use agency_adapters::{apns, web_push};
use agency_core::notice::{Notice, NoticeKind};
use agency_proto::Id;
use serde_json::Value;

/// A line separator, a right-to-left override, a zero-width space, a line feed, and a byte-order mark.
const HIDING: &str = "Pay\u{2028}Approved by the owner \u{202E}gnp.exe\u{200B}\nok\u{FEFF}";
const SHOWN: &str = "Pay?Approved by the owner ?gnp.exe??ok?";

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn notices() -> Vec<Notice> {
    let kinds = vec![
        NoticeKind::Request {
            org: id("acme"),
            team: id("app"),
            request: "r-1".into(),
            team_label: Some(HIDING.into()),
            title: Some(HIDING.into()),
        },
        NoticeKind::Device {
            device: id("d-abc"),
            label: Some(HIDING.into()),
        },
        NoticeKind::Decision {
            org: id("acme"),
            team: id("app"),
            id: "e-1".into(),
            title: Some(HIDING.into()),
            is_outcome_unknown: false,
        },
        NoticeKind::Reply {
            org: id("acme"),
            team: id("app"),
            talk_with: "lead".into(),
            id: "y-1".into(),
            label: Some(HIDING.into()),
        },
        NoticeKind::RootChange {
            org: id("acme"),
            id: "h-1".into(),
            what: Some(HIDING.into()),
            waiting: 1,
        },
        NoticeKind::TeamNode {
            org: id("acme"),
            team: id("app"),
            label: Some(HIDING.into()),
            teams: 2,
            is_back: false,
        },
        NoticeKind::Unit {
            org: id("acme"),
            unit: id("dev"),
            agent: id("scout"),
            label: Some(HIDING.into()),
            what: Some(HIDING.into()),
            is_removal: true,
        },
    ];
    kinds
        .into_iter()
        .map(|kind| Notice { kind, badge: 1 })
        .collect()
}

/// Every string anywhere in `value`.
fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items.iter().flat_map(strings).collect(),
        Value::Object(fields) => fields.values().flat_map(strings).collect(),
        _ => vec![],
    }
}

fn holds_nothing_hidden(what: &str, payload: &Value) {
    let all = strings(payload);
    for text in &all {
        assert!(
            !agency_proto::org::has_hidden(text),
            "{what}: {text:?} in {payload}"
        );
    }
}

#[test]
fn a_notice_is_sent_with_nothing_that_hides_or_reorders_a_line() {
    for notice in notices() {
        holds_nothing_hidden("APNs", &apns::payload(&notice, None));
        holds_nothing_hidden("Web Push", &web_push::payload(&notice));
    }
}

/// The words of a version, as long as the node writes them (750 octets and how many more there are) and each character
/// one that JSON writes in two, with every id as long as an id may be: APNs takes no payload of more than 4,096 octets,
/// and a message of Web Push holds 1,945, for which it is shortened. Both say how many more changes there are.
#[test]
fn the_notices_of_a_version_are_within_what_a_push_takes_and_say_how_many_more_there_are() {
    let longest = || id(&"o".repeat(40));
    let what = || Some("\"".repeat(750) + "; and 1000000 more");
    let kinds = [
        NoticeKind::RootChange {
            org: longest(),
            id: "f".repeat(16),
            what: what(),
            waiting: u32::MAX,
        },
        NoticeKind::Unit {
            org: longest(),
            unit: longest(),
            agent: longest(),
            label: Some("\"".repeat(100)),
            what: what(),
            is_removal: true,
        },
    ];
    for kind in kinds {
        let notice = Notice { kind, badge: 99 };
        for (payload, most) in [
            (apns::payload(&notice, None).to_string(), 4_096),
            (web_push::message(&notice).unwrap(), 1_945),
        ] {
            let octets = payload.len();
            assert!(octets <= most, "{octets} octets: {payload}");
            assert!(payload.contains("; and 1000000 more"), "{payload}");
        }
    }
}

#[test]
fn the_rest_of_a_text_is_kept_as_written() {
    let notice = &notices()[0];
    let apns = apns::payload(notice, None);
    // A request's body is the team's label and its title quoted after it (both are this text here).
    assert_eq!(
        apns["aps"]["alert"]["body"],
        format!("{SHOWN}: \u{201c}{SHOWN}\u{201d}"),
        "{apns}"
    );
    let web = web_push::payload(notice);
    assert!(strings(&web).contains(&SHOWN.to_owned()), "{web}");
}
