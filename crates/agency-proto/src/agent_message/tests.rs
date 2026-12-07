use super::*;
use crate::clock;
use crate::EnvelopeId;

fn at(raw: &str) -> time::OffsetDateTime {
    clock::parse(raw).unwrap()
}

fn written(text: &str) -> MessageFromAgent {
    MessageFromAgent {
        id: EnvelopeId::from_bytes([2; 16]),
        org: Id::parse("acme").unwrap(),
        team: Id::parse("app").unwrap(),
        to: "author".into(),
        from_team: Id::parse("web").unwrap(),
        from: "reviewer".into(),
        text: text.into(),
        in_reply_to: None,
        at: "2026-12-01T12:00:00Z".into(),
    }
}

#[test]
fn a_colleagues_question_is_taken() {
    assert_eq!(
        written("Line 40 drops the error.\n\tCan you fix it?").validate(),
        Ok(())
    );
    assert_eq!(written(&"あ".repeat(MAX_TEXT)).validate(), Ok(()));
}

#[test]
fn its_text_follows_the_rules_of_a_members_message() {
    assert!(written("").validate().is_err());
    assert!(written(" \n").validate().is_err());
    assert!(written(&"a".repeat(MAX_TEXT + 1)).validate().is_err());
    for c in ['\u{1b}', '\r', '\u{7f}', '\u{202e}', '\u{200b}'] {
        assert!(written(&format!("a{c}b")).validate().is_err(), "{c:?}");
    }
}

#[test]
fn both_agents_follow_the_talk_with_rule() {
    let mut bad = written("hi");
    bad.to = "..".into();
    assert_eq!(bad.validate(), Err("malformed agent".into()));
    let mut bad = written("hi");
    bad.from = "lead agent".into();
    assert_eq!(bad.validate(), Err("malformed sender".into()));
}

#[test]
fn no_agent_message_is_from_or_to_a_name_the_runtime_keeps() {
    for name in ["owner", "board", "unverified", "rules"] {
        let said = Err(format!(
            "{name} is a name a team's runtime keeps for itself, not an agent's"
        ));
        let mut to = written("hi");
        to.to = name.into();
        assert_eq!(to.validate(), said, "to {name}");
        let mut from = written("hi");
        from.from = name.into();
        assert_eq!(from.validate(), said, "from {name}");
    }
    let mut close = written("hi");
    close.to = "owners".into();
    assert_eq!(close.validate(), Ok(()));
}

#[test]
fn an_agent_of_the_same_team_is_not_written_to_here() {
    let mut own = written("hi");
    own.from_team = own.team.clone();
    assert_eq!(
        own.validate(),
        Err("an agent of the same team is written to through its harness".into())
    );
}

#[test]
fn a_time_is_in_utc() {
    let mut sent = written("hi");
    sent.at = "2026-12-01T21:00:00+09:00".into();
    assert_eq!(sent.validate(), Err("malformed time".into()));
}

#[test]
fn it_lives_an_hour_as_a_members_message() {
    let sent = written("hi");
    assert!(sent.is_fresh(at("2026-12-01T13:00:00Z")));
    assert!(!sent.is_fresh(at("2026-12-01T13:00:01Z")));
    assert!(sent.is_expired(at("2026-12-01T13:00:01Z")));
    assert!(sent.is_fresh(at("2026-12-01T11:55:00Z")));
    assert!(!sent.is_fresh(at("2026-12-01T11:54:59Z")));
    assert_eq!(sent.expires_at(), Some(at("2026-12-01T13:00:00Z")));
}

#[test]
fn unknown_fields_are_refused_and_an_answer_names_its_message() {
    let raw = r#"{"id":"02020202020202020202020202020202","org":"acme","team":"app","to":"author","fromTeam":"web",
                 "from":"reviewer","text":"hi","at":"2026-12-01T12:00:00Z","account":"alice"}"#;
    assert!(serde_json::from_str::<MessageFromAgent>(raw).is_err());
    let answers = r#"{"id":"02020202020202020202020202020202","org":"acme","team":"app","to":"author","fromTeam":"web",
                     "from":"reviewer","text":"hi","at":"2026-12-01T12:00:00Z","inReplyTo":"01010101010101010101010101010101"}"#;
    assert!(serde_json::from_str::<MessageFromAgent>(answers)
        .unwrap()
        .in_reply_to
        .is_some());
}

#[test]
fn the_runtime_is_called_with_the_op_it_lists() {
    let call = crate::RuntimeCall::AgentMessage(Box::new(RuntimeMessageFromAgent {
        message: written("hi"),
        expires_at: Timestamp::parse("2026-12-01T13:00:00Z").unwrap(),
    }));
    let sent = serde_json::to_value(&call).unwrap();
    assert_eq!(sent["op"], AGENT_MESSAGE_OP);
    assert_eq!(sent["message"]["fromTeam"], "web");
    assert_eq!(sent["expiresAt"], "2026-12-01T13:00:00Z");
}

#[test]
fn the_text_hash_is_the_sha256_of_its_bytes_as_they_are_in_lowercase_hex() {
    assert_eq!(
        written("abc").text_sha256(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_ne!(
        written("abc ").text_sha256(),
        written("abc").text_sha256(),
        "nothing is trimmed or changed before the hash"
    );
}
