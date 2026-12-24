//! The runtime's ops for messages to agents: what the node sends (`message`, `conversation`) and what it takes back
//! (`ConversationFeed`, checked before any of it is kept). `testdata/conversation.sample.json` is the harness's too.
use agency_proto::conversation::{
    ConversationEntryKind, ConversationFeed, HandedDefinition, RuntimeMessage,
};
use agency_proto::runtime::{Describe, RuntimeCall};
use agency_proto::view::{PersonKind, PersonStatus};
use agency_proto::{AccountKey, Kind, RuntimeRequest, Signed, Timestamp};
use serde_json::{json, Value};
mod common;
use common::*;

fn sample() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/conversation.sample.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn feed(value: Value) -> ConversationFeed {
    serde_json::from_value(value).unwrap()
}

fn check(value: Value) -> Result<(), String> {
    feed(value).check(&id("acme"), &id("app"), 100)
}

fn with_entry(entry: Value) -> Value {
    let mut value = sample();
    value["entries"] = json!([entry]);
    value
}

#[test]
fn the_sample_is_a_good_answer_of_every_kind() {
    let sample = feed(sample());
    assert_eq!(sample.check(&id("acme"), &id("app"), 100), Ok(()));
    let kinds: Vec<_> = sample.known_entries().map(|entry| entry.kind).collect();
    assert_eq!(
        kinds,
        [
            ConversationEntryKind::Delivered,
            ConversationEntryKind::Reply,
            ConversationEntryKind::Delivered,
            ConversationEntryKind::Held,
            ConversationEntryKind::Expired,
            ConversationEntryKind::Refused
        ]
    );
}

#[test]
fn another_teams_feed_is_refused() {
    assert!(feed(sample()).check(&id("acme"), &id("web"), 100).is_err());
    assert!(feed(sample()).check(&id("other"), &id("app"), 100).is_err());
}

#[test]
fn more_entries_than_asked_are_refused() {
    assert!(feed(sample()).check(&id("acme"), &id("app"), 5).is_err());
    assert_eq!(feed(sample()).check(&id("acme"), &id("app"), 6), Ok(()));
}

#[test]
fn entries_out_of_order_or_twice_are_refused() {
    let mut late_first = sample();
    late_first["entries"].as_array_mut().unwrap().swap(0, 4);
    assert_eq!(check(late_first), Err("entries out of order".into()));
    let mut twice = sample();
    twice["entries"][1]["id"] = json!("c-0001");
    assert!(check(twice).is_err());
}

#[test]
fn a_reply_with_a_control_or_hidden_character_is_refused() {
    let reply = |text: &str| {
        with_entry(
            json!({ "id": "c-9", "at": "2026-11-29T12:00:00Z", "kind": "reply", "member": "owner",
        "participant": "lead", "inReplyTo": ["a0b1c2d3e4f5061728394a5b6c7d8e9f"], "text": text }),
        )
    };
    assert_eq!(check(reply("fine\nthanks")), Ok(()));
    assert!(check(reply("a\u{1b}[2Jb")).is_err());
    assert!(check(reply("a\u{202e}b")).is_err());
    assert!(check(reply("")).is_err());
    assert!(check(reply(&"a".repeat(4001))).is_err());
}

#[test]
fn a_reply_answers_one_to_twenty_messages_and_carries_no_message_of_its_own() {
    let reply = |answered: Vec<&str>| {
        with_entry(
            json!({ "id": "c-9", "at": "2026-11-29T12:00:00Z", "kind": "reply", "member": "owner",
        "participant": "lead", "inReplyTo": answered, "text": "ok" }),
        )
    };
    assert!(check(reply(vec![])).is_err());
    assert_eq!(
        check(reply(vec!["a0b1c2d3e4f5061728394a5b6c7d8e9f"; 20])),
        Ok(())
    );
    assert!(check(reply(vec!["a0b1c2d3e4f5061728394a5b6c7d8e9f"; 21])).is_err());
    let mut both = reply(vec!["a0b1c2d3e4f5061728394a5b6c7d8e9f"]);
    both["entries"][0]["message"] = json!("a0b1c2d3e4f5061728394a5b6c7d8e9f");
    assert!(check(both).is_err());
}

#[test]
fn a_delivered_or_held_entry_carries_no_text() {
    let mut delivered = sample();
    delivered["entries"][0]["text"] = json!("the message again");
    assert!(check(delivered).is_err());
    let mut held = sample();
    held["entries"][3]["text"] = json!("ghp_secret");
    assert!(check(held).is_err());
    let mut no_message = sample();
    no_message["entries"][4]
        .as_object_mut()
        .unwrap()
        .remove("message");
    assert!(check(no_message).is_err());
}

#[test]
fn a_refused_entry_names_its_message_and_at_most_one_word_why() {
    let refused = |because: Option<&str>| {
        let mut entry = json!({ "id": "c-9", "at": "2026-11-29T12:00:00Z", "kind": "refused", "member": "owner",
            "participant": "lead", "message": "a0b1c2d3e4f5061728394a5b6c7d8e9f" });
        if let Some(because) = because {
            entry["refusedBecause"] = json!(because);
        }
        with_entry(entry)
    };
    assert_eq!(check(refused(None)), Ok(()));
    assert_eq!(check(refused(Some("custody"))), Ok(()));
    assert_eq!(
        check(refused(Some("anything"))),
        Ok(()),
        "a word the reader does not know is the reader's to leave out"
    );
    assert_eq!(check(refused(Some(&"a".repeat(32)))), Ok(()));
    for sentence in [
        "",
        "Custody",
        "your key is in a file",
        "custody\n",
        "a-b",
        &"a".repeat(33),
    ] {
        assert!(check(refused(Some(sentence))).is_err(), "{sentence:?}");
    }
    let mut no_message = refused(Some("custody"));
    no_message["entries"][0]
        .as_object_mut()
        .unwrap()
        .remove("message");
    assert!(check(no_message).is_err());
    let mut with_text = refused(Some("custody"));
    with_text["entries"][0]["text"] = json!("the runtime's words");
    assert!(check(with_text).is_err());
    let mut delivered_with_reason = sample();
    delivered_with_reason["entries"][0]["refusedBecause"] = json!("custody");
    assert!(
        check(delivered_with_reason).is_err(),
        "only a refusal has a reason"
    );
}

#[test]
fn malformed_ids_agents_and_cursors_are_refused() {
    let mut bad_id = sample();
    bad_id["entries"][0]["id"] = json!("C 1");
    assert!(check(bad_id).is_err());
    let mut bad_agent = sample();
    bad_agent["entries"][0]["participant"] = json!("app#12");
    assert!(check(bad_agent).is_err());
    let mut bad_cursor = sample();
    bad_cursor["cursor"] = json!("c 5");
    assert!(check(bad_cursor).is_err());
    let mut empty_cursor = sample();
    empty_cursor["cursor"] = json!("");
    assert!(check(empty_cursor).is_err());
}

#[test]
fn an_entry_of_a_kind_the_node_does_not_know_is_left_out_not_refused() {
    let mut newer = sample();
    newer["entries"].as_array_mut().unwrap().push(
        json!({ "id": "c-0007", "at": "2026-11-29T14:30:01Z", "kind": "read",
        "member": "owner", "participant": "lead" }),
    );
    let newer = feed(newer);
    assert_eq!(newer.check(&id("acme"), &id("app"), 100), Ok(()));
    assert_eq!(newer.known_entries().count(), 6);
}

fn agent(talk_with: Option<&str>, kind: PersonKind) -> PersonStatus {
    let mut person: PersonStatus = serde_json::from_value(
        json!({ "id": "lead", "label": "Lead", "kind": "agent", "role": "lead",
        "state": "idle", "status": "", "holding": [] }),
    )
    .unwrap();
    person.kind = kind;
    person.talk_with = talk_with.map(str::to_owned);
    person
}

#[test]
fn only_an_agent_with_a_well_formed_talk_with_is_offered() {
    assert_eq!(
        agent(Some("lead"), PersonKind::Agent).talk_target(),
        Some("lead")
    );
    assert_eq!(agent(Some("lead"), PersonKind::Human).talk_target(), None);
    assert_eq!(
        agent(Some("app#lead"), PersonKind::Agent).talk_target(),
        None
    );
    assert_eq!(agent(None, PersonKind::Agent).talk_target(), None);
    for path_breaking in ["..", ".", "lead.2", "-lead"] {
        assert_eq!(
            agent(Some(path_breaking), PersonKind::Agent).talk_target(),
            None,
            "{path_breaking} would be resolved or cut in a client's URL path"
        );
    }
    let wire = serde_json::to_value(agent(Some("lead"), PersonKind::Agent)).unwrap();
    assert_eq!(wire["talkWith"], "lead");
    assert!(serde_json::to_value(agent(None, PersonKind::Agent))
        .unwrap()
        .get("talkWith")
        .is_none());
}

#[test]
fn a_runtime_takes_messages_only_when_it_lists_both_ops() {
    let describe = |ops: &[&str]| Describe {
        runtimes: vec!["agency-runtime/1".into()],
        ops: ops.iter().map(|op| op.to_string()).collect(),
        label: "app".into(),
        version: None,
        features: vec![],
    };
    assert!(describe(&["describe", "view", "decide", "message", "conversation"]).takes_messages());
    assert!(!describe(&["describe", "view", "decide", "message"]).takes_messages());
    assert!(!describe(&["describe", "view", "decide", "conversation"]).takes_messages());
}

#[test]
fn the_node_sends_the_signed_message_and_the_definition_to_the_runtime() {
    let root = AccountKey::from_seed([7u8; 32]);
    let device = AccountKey::from_seed([9u8; 32]);
    let signed = Signed::sign(Kind::Message, message(), id("laptop"), &device).unwrap();
    let call = RuntimeCall::Message(Box::new(RuntimeMessage {
        signed,
        definition: genesis(&root),
        by: id("owner"),
        by_participant: "owner".into(),
        by_label: "Alice".into(),
        expires_at: Timestamp::parse("2026-11-24T13:00:00Z").unwrap(),
    }));
    let wire =
        serde_json::to_value(RuntimeRequest::new(id("acme"), id("app"), call.clone())).unwrap();
    assert_eq!(wire["op"], "message");
    assert_eq!(wire["signed"]["signer"], "laptop");
    assert_eq!(wire["signed"]["body"]["to"], "lead");
    assert_eq!(wire["definition"]["body"]["org"], "acme");
    assert_eq!(wire["byParticipant"], "owner");
    assert_eq!(wire["expiresAt"], "2026-11-24T13:00:00Z");
    let read: RuntimeRequest = serde_json::from_value(wire).unwrap();
    assert_eq!(read.call, call);
}

#[test]
fn the_node_asks_for_the_feed_after_a_cursor_and_may_wait() {
    let call = RuntimeCall::Conversation {
        after: Some("c5".into()),
        limit: 100,
        wait_seconds: Some(15),
    };
    let wire = serde_json::to_value(RuntimeRequest::new(id("acme"), id("app"), call)).unwrap();
    assert_eq!(
        wire,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "conversation", "after": "c5", "limit": 100, "waitSeconds": 15 })
    );
    let first = RuntimeCall::Conversation {
        after: None,
        limit: 500,
        wait_seconds: None,
    };
    let wire = serde_json::to_value(RuntimeRequest::new(id("acme"), id("app"), first)).unwrap();
    assert!(wire.get("after").is_none() && wire.get("waitSeconds").is_none());
}

#[test]
fn a_delivered_entry_answers_nothing_and_a_held_one_names_no_message() {
    let mut delivered = sample();
    delivered["entries"][0]["inReplyTo"] = json!(["0123456789abcdef0123456789abcdef"]);
    assert!(check(delivered).is_err());
    let mut held = sample();
    held["entries"][3]["message"] = json!("0123456789abcdef0123456789abcdef");
    assert!(check(held).is_err());
}

#[test]
fn two_entries_of_one_second_are_in_order() {
    let mut same = sample();
    same["entries"][1]["at"] = same["entries"][0]["at"].clone();
    assert_eq!(
        check(same),
        Ok(()),
        "a delivery and its reply can share a second"
    );
}

#[test]
fn a_cursor_is_at_most_128_characters() {
    let mut longest = sample();
    longest["cursor"] = json!("c".repeat(128));
    assert_eq!(check(longest), Ok(()));
    let mut over = sample();
    over["cursor"] = json!("c".repeat(129));
    assert!(check(over).is_err());
}

#[test]
fn a_feed_never_holds_more_than_500_entries_whatever_limit_was_asked() {
    let mut big = sample();
    let one = big["entries"][0].clone();
    big["entries"] = Value::Array(
        (0..501)
            .map(|n| {
                let mut entry = one.clone();
                entry["id"] = json!(format!("c-{n}"));
                entry
            })
            .collect(),
    );
    let big = feed(big);
    assert!(big.check(&id("acme"), &id("app"), 1000).is_err());
    let mut five_hundred = big.clone();
    five_hundred.entries.truncate(500);
    assert_eq!(five_hundred.check(&id("acme"), &id("app"), 1000), Ok(()));
}

#[test]
fn a_talk_with_beyond_the_names_limit_fails_the_view() {
    let mut view: agency_proto::TeamView = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/teamview.sample.json"
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(view.check_limits(), Ok(()));
    view.people[0].talk_with = Some("a".repeat(300));
    assert!(view.check_limits().is_err());
}

#[test]
fn the_conversation_call_keeps_to_its_ranges() {
    let call = |limit, wait| match RuntimeCall::conversation(None, limit, wait) {
        RuntimeCall::Conversation {
            limit,
            wait_seconds,
            ..
        } => (limit, wait_seconds),
        other => panic!("{other:?}"),
    };
    assert_eq!(call(0, 0), (1, None));
    assert_eq!(call(100, 15), (100, Some(15)));
    assert_eq!(call(10_000, 60), (500, Some(15)));
}

#[test]
fn a_view_carries_the_definition_only_when_the_node_gives_one() {
    let root = AccountKey::from_seed([7u8; 32]);
    let plain = RuntimeCall::View {
        team_turn: true,
        definition: None,
        as_of: None,
        figures: None,
        needs_members_below: None,
        tickets_elsewhere: None,
        tickets_elsewhere_left_out: None,
    };
    let wire =
        serde_json::to_value(RuntimeRequest::new(id("acme"), id("app"), plain.clone())).unwrap();
    assert_eq!(wire["op"], "view");
    assert!(wire.get("definition").is_none(), "{wire}");
    // What a node wrote before it handed the definition over is still read: `definition` is optional.
    let before: RuntimeRequest = serde_json::from_value(wire).unwrap();
    assert_eq!(before.call, plain);

    let handed = RuntimeCall::View {
        team_turn: false,
        definition: Some(Box::new(HandedDefinition(genesis(&root)))),
        as_of: None,
        figures: None,
        needs_members_below: None,
        tickets_elsewhere: None,
        tickets_elsewhere_left_out: None,
    };
    let wire =
        serde_json::to_value(RuntimeRequest::new(id("acme"), id("app"), handed.clone())).unwrap();
    assert_eq!(wire["definition"]["body"]["org"], "acme");
    assert!(wire.get("teamTurn").is_none(), "{wire}");
    let read: RuntimeRequest = serde_json::from_value(wire).unwrap();
    assert_eq!(read.call, handed);
}
