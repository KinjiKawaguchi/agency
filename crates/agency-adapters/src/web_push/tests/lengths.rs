//! The length of a Web Push body says nothing of the notice: every kind, with its texts, without them and at their
//! longest, is sent as a body of one length, and each still reaches the browser whole.
use super::*;

/// A text at its longest in octets: more characters than any is cut to, each of four octets in UTF-8.
fn longest() -> String {
    "\u{1F600}".repeat(TEXT_CHARS + 100)
}

/// Which kind a notice is, by its place in `NoticeKind`: a kind added there fails to compile here until it is in
/// `every_kind`.
fn kind_index(kind: &NoticeKind) -> usize {
    match kind {
        NoticeKind::Request { .. } => 0,
        NoticeKind::Device { .. } => 1,
        NoticeKind::Decision { .. } => 2,
        NoticeKind::Recovery { .. } => 3,
        NoticeKind::RootChange { .. } => 4,
        NoticeKind::Reply { .. } => 5,
        NoticeKind::TeamNode { .. } => 6,
        NoticeKind::Unit { .. } => 7,
        NoticeKind::Rule { .. } => 8,
        NoticeKind::RootApproved { .. } => 9,
    }
}
const KINDS: usize = 10;

/// Each kind of notice with the text it may carry: `None` for none (the node hides titles), else this text in each place.
pub(super) fn every_kind(text: Option<&str>) -> Vec<Notice> {
    let id = |raw: &str| Id::parse(raw).unwrap();
    let text = || text.map(str::to_owned);
    let kinds = vec![
        NoticeKind::Request {
            org: id("acme"),
            team: id("app"),
            request: "r-1".into(),
            team_label: text(),
            title: text(),
        },
        NoticeKind::Device {
            device: id("d-a652124afda7"),
            label: text(),
        },
        NoticeKind::Decision {
            org: id("acme"),
            team: id("app"),
            id: "dec-1".into(),
            title: text(),
            is_outcome_unknown: true,
        },
        NoticeKind::Recovery {
            org: id("acme"),
            started_at: Some("2026-11-26T09:30:00Z".into()),
            takes_effect_at: Some("2026-11-29T09:30:00Z".into()),
        },
        NoticeKind::RootChange {
            org: id("acme"),
            id: "rc-1".into(),
            what: text(),
            waiting: 2,
        },
        NoticeKind::RootApproved {
            org: id("acme"),
            id: "rc-1".into(),
            device: id("d-a652124afda7"),
            version: 12,
            what: text(),
            is_known: true,
        },
        NoticeKind::Reply {
            org: id("acme"),
            team: id("app"),
            talk_with: "agent-1".into(),
            id: "reply-1".into(),
            label: text(),
        },
        NoticeKind::TeamNode {
            org: id("acme"),
            team: id("app"),
            label: text(),
            teams: 3,
            is_back: false,
        },
        NoticeKind::Unit {
            org: id("acme"),
            unit: id("ops"),
            agent: id("bob"),
            label: text(),
            what: text(),
            is_removal: true,
        },
        NoticeKind::Rule {
            org: id("acme"),
            unit: id("ops"),
            plugin: id("budget"),
            rule: id("daily"),
            label: text(),
        },
    ];
    let mut seen: Vec<usize> = kinds.iter().map(kind_index).collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..KINDS).collect::<Vec<_>>(), "each kind once");
    kinds
        .into_iter()
        .map(|kind| Notice { kind, badge: 7 })
        .collect()
}

fn every_notice() -> Vec<Notice> {
    let long = longest();
    [None, Some("Pixel"), Some(long.as_str())]
        .into_iter()
        .flat_map(every_kind)
        .collect()
}

#[test]
fn a_unit_notice_names_its_changes_past_the_length_of_a_title() {
    let what = "w".repeat(TEXT_CHARS * 3);
    let unit = every_kind(Some(&what))
        .into_iter()
        .find(|one| matches!(one.kind, NoticeKind::Unit { .. }))
        .unwrap();
    let body = payload(&unit)["body"].as_str().unwrap().to_owned();
    assert!(body.starts_with(&what), "{body}");
    assert!(body.ends_with("to undo it."), "{body}");
}

#[tokio::test]
async fn every_kind_of_notice_is_sent_as_a_body_of_one_length() {
    let (url, seen) = stand_in().await;
    let browser = Browser::new();
    let subscription = browser.subscription(&format!("{url}/status/201"));
    let sender = web_push();
    let notices = every_notice();
    for notice in &notices {
        sender.send(&subscription, notice).await.unwrap();
    }
    let lengths: Vec<usize> = seen.lock().unwrap().iter().map(|one| one.2.len()).collect();
    assert_eq!(lengths.len(), notices.len());
    assert!(
        lengths.iter().all(|length| *length == ece::BODY_LEN),
        "every body is {} octets: {lengths:?}",
        ece::BODY_LEN
    );
}

/// The padding changes what the push service sees, not what the browser reads: each notice, its texts at their longest
/// included, decrypts to the whole message the worker was told before, none of it shortened.
#[tokio::test]
async fn every_kind_of_notice_reaches_the_browser_whole() {
    let (url, seen) = stand_in().await;
    let browser = Browser::new();
    let subscription = browser.subscription(&format!("{url}/status/201"));
    let sender = web_push();
    let notices = every_notice();
    for notice in &notices {
        sender.send(&subscription, notice).await.unwrap();
    }
    let bodies: Vec<Vec<u8>> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|one| one.2.clone())
        .collect();
    for (notice, body) in notices.iter().zip(&bodies) {
        let read: Value = serde_json::from_slice(&browser.decrypt(body)).unwrap();
        assert_eq!(read, payload(notice), "{notice:?}");
    }
}
