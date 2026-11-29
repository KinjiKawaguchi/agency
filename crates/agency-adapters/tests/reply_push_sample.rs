//! `testdata/push-reply.sample.json` is what the node sends for an agent's reply, through APNs and Web Push, with the
//! agent's label and with titles hidden. The apps' notification extension and the web's service worker test against
//! it, so this test keeps it what the node writes.
use agency_adapters::{apns, web_push};
use agency_core::notice::{Notice, NoticeKind};
use agency_proto::Id;
use serde_json::{json, Value};

fn reply(label: Option<&str>) -> Notice {
    Notice {
        kind: NoticeKind::Reply {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            talk_with: "lead".into(),
            id: "y-1".into(),
            label: label.map(str::to_owned),
        },
        badge: 2,
    }
}

fn written() -> Value {
    let named = reply(Some("Lead"));
    let hidden = reply(None);
    json!({
        "description": "An agent's reply as the node sends it (docs/protocol.md, \"Push notifications\"): `named` with the agent's label, `hidden` with titles hidden or the label unknown. Never the reply's text. Written by crates/agency-adapters/tests/reply_push_sample.rs.",
        "named": { "apns": apns::payload(&named, None), "webPush": web_push::payload(&named) },
        "hidden": { "apns": apns::payload(&hidden, None), "webPush": web_push::payload(&hidden) },
    })
}

#[test]
fn the_sample_is_what_the_node_sends() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/push-reply.sample.json"
    );
    let expected = written();
    if std::env::var_os("AGENCY_WRITE_SAMPLES").is_some() {
        std::fs::write(
            path,
            serde_json::to_string_pretty(&expected).unwrap() + "\n",
        )
        .unwrap();
    }
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(
        kept, expected,
        "run with AGENCY_WRITE_SAMPLES=1 to write it again"
    );
}

#[test]
fn a_talk_with_that_is_not_a_plain_identifier_is_left_out_and_the_notice_opens_the_talk_page() {
    let mut notice = reply(Some("Lead"));
    if let NoticeKind::Reply { talk_with, .. } = &mut notice.kind {
        *talk_with = "lead/../x".into();
    }
    let plain = json!({ "type": "reply", "org": "acme", "team": "app" });
    assert_eq!(apns::payload(&notice, None)["agency"], plain);
    assert_eq!(web_push::payload(&notice)["agency"], plain);
}

#[test]
fn two_teams_replies_with_the_same_id_never_replace_each_other() {
    let app = reply(Some("Lead"));
    let mut web = reply(Some("Lead"));
    if let NoticeKind::Reply { team, .. } = &mut web.kind {
        *team = Id::parse("web").unwrap();
    }
    assert_ne!(app.collapse_id(), web.collapse_id());
    for notice in [&app, &web] {
        let id = notice.collapse_id();
        assert!(
            id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "{id}"
        );
    }
}
