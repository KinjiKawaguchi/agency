use super::*;
use crate::runtime::{RuntimeCall, RuntimeRequest};
use serde_json::json;

fn question(title: &str) -> Ask {
    Ask {
        to: None,
        kind: AskKind::Question,
        title: title.into(),
        context: "Why it matters.\nTwo lines.".into(),
        document: None,
        options: vec![],
        issue: None,
        blocks: vec![],
        explanation: None,
    }
}

fn option(key: &str) -> AskOption {
    AskOption {
        key: key.into(),
        text: format!("Option {key}"),
        is_recommended: false,
        detail: None,
    }
}

#[test]
fn a_question_within_the_limits_passes_and_each_limit_is_the_harness_one() {
    assert_eq!(question("May I merge?").check(), Ok(()));
    assert!(question(&"x".repeat(limits::TITLE)).check().is_ok());
    assert!(question(&"x".repeat(limits::TITLE + 1)).check().is_err());
    let mut long = question("t");
    long.context = "x".repeat(limits::CONTEXT + 1);
    assert!(long.check().is_err());
    let mut document = question("t");
    document.document = Some("x".repeat(limits::DOCUMENT + 1));
    assert!(document.check().is_err());
    assert!(question("  ").check().is_err(), "a title is never empty");
}

#[test]
fn a_proposal_offers_two_to_eight_options_of_distinct_keys() {
    let mut proposal = question("Which one?");
    proposal.kind = AskKind::Proposal;
    proposal.options = vec![option("a")];
    assert!(proposal.check().unwrap_err().contains("at least 2"));
    proposal.options.push(option("b"));
    assert_eq!(proposal.check(), Ok(()));
    proposal.options.push(option("b"));
    assert!(proposal.check().unwrap_err().contains("same key"));
    proposal.options = (0..=limits::OPTIONS)
        .map(|n| option(&n.to_string()))
        .collect();
    assert!(proposal.check().is_err());
    let mut long_key = option(&"k".repeat(limits::KEY + 1));
    long_key.detail = Some("d".into());
    proposal.options = vec![long_key, option("b")];
    assert!(proposal.check().is_err());
}

#[test]
fn a_hidden_character_is_refused_and_a_line_break_only_where_text_has_lines() {
    assert!(question("right\u{202E}left").check().is_err());
    assert!(
        question("two\nlines").check().is_err(),
        "a title is one line"
    );
    let mut hidden = question("t");
    hidden.context = "zero\u{200B}width".into();
    assert!(hidden.check().is_err());
    let reply = AgentReply {
        request: "r-1".into(),
        text: "Done.\n\tAs asked.".into(),
    };
    assert_eq!(reply.check(), Ok(()));
    let bell = AgentReply {
        request: "r-1".into(),
        text: "ring\u{7}".into(),
    };
    assert!(bell.check().is_err());
}

#[test]
fn issue_is_a_repo_and_a_number_and_blocks_are_at_most_twenty_short_names() {
    for good in ["agency#12", "acme/app#7", "a.b_c-d#1"] {
        assert!(is_issue_label(good), "{good}");
    }
    for bad in [
        "agency",
        "#12",
        "agency#",
        "agency#x1",
        "a/b/c#1",
        "a b#1",
        "acme/#1",
        // A part that is a path step is no name, as in any repository name.
        "..#1",
        ".#1",
        "../app#1",
        "acme/..#1",
        "./app#1",
        "acme/.#1",
    ] {
        assert!(!is_issue_label(bad), "{bad}");
    }
    // The repository of `owner/name` is the one rule of every repository name, its length included.
    let longest = format!("{}/{}#1", "o".repeat(39), "n".repeat(100));
    assert!(is_issue_label(&longest));
    assert!(!is_issue_label(&format!(
        "{}/{}#1",
        "o".repeat(40),
        "n".repeat(100)
    )));
    let mut ask = question("t");
    ask.issue = Some("agency".into());
    assert!(ask.check().is_err());
    ask.issue = Some("agency#1167".into());
    ask.blocks = vec!["x".repeat(limits::BLOCK)];
    assert_eq!(ask.check(), Ok(()));
    ask.blocks = vec!["x".repeat(limits::BLOCK + 1)];
    assert!(ask.check().is_err());
    ask.blocks = vec!["x".into(); limits::BLOCKS + 1];
    assert!(ask.check().is_err());
}

#[test]
fn replies_are_one_to_four_thousand_characters() {
    let answer = |text: &str| AgentTalkReply {
        in_reply_to: EnvelopeId::from_bytes([0xaa; 16]),
        text: text.into(),
    };
    assert!(answer("").check().is_err());
    assert!(answer(&"x".repeat(limits::TEXT)).check().is_ok());
    assert!(answer(&"x".repeat(limits::TEXT + 1)).check().is_err());
}

#[test]
fn the_ops_are_written_as_the_harness_reads_them() {
    let mut ask = question("May I merge?");
    ask.issue = Some("agency#1".into());
    let call = RuntimeRequest::new(
        Id::parse("acme").unwrap(),
        Id::parse("app").unwrap(),
        RuntimeCall::Ask {
            from: "backend".into(),
            ask,
            write_id: None,
        },
    );
    assert_eq!(
        serde_json::to_value(&call).unwrap(),
        json!({
            "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "ask",
            "from": "backend", "kind": "question", "title": "May I merge?",
            "context": "Why it matters.\nTwo lines.", "options": [], "issue": "agency#1"
        })
    );
    let id = EnvelopeId::from_bytes([0xbb; 16]);
    let talk = RuntimeCall::TalkReply {
        in_reply_to: id,
        from: "backend".into(),
        text: "Yes.".into(),
        write_id: None,
    };
    assert_eq!(
        serde_json::to_value(&talk).unwrap(),
        json!({ "op": "talkReply", "inReplyTo": "b".repeat(32), "from": "backend", "text": "Yes." })
    );
    let held: TalkReplied = serde_json::from_value(json!({ "held": true })).unwrap();
    assert!(held.held);
    let plain: TalkReplied = serde_json::from_value(json!({})).unwrap();
    assert!(!plain.held);
}

#[test]
fn a_closing_note_has_lines_like_a_reply() {
    let closing = |note: Option<&str>| AgentClose {
        request: "r-1".into(),
        note: note.map(str::to_owned),
    };
    assert_eq!(closing(None).check(), Ok(()));
    assert_eq!(closing(Some("Merged.\n\tAs asked.")).check(), Ok(()));
    assert!(closing(Some("ring\u{7}")).check().is_err());
    assert!(closing(Some(&"x".repeat(limits::TEXT + 1)))
        .check()
        .is_err());
    let sent = serde_json::to_value(RuntimeCall::Close {
        request: "r-1".into(),
        from: "backend".into(),
        note: None,
        write_id: None,
    })
    .unwrap();
    assert_eq!(
        sent,
        json!({ "op": "close", "request": "r-1", "from": "backend" })
    );
}

#[test]
fn a_write_id_is_sent_beside_the_write_and_only_when_there_is_one() {
    use crate::runtime::{is_write_id, Describe, WRITE_ID_FEATURE};
    let id = "0123456789abcdef0123456789abcdef";
    assert!(is_write_id(id));
    for bad in [
        "",
        "short",
        &"a".repeat(65),
        "0123456789ABCDEF0123",
        "0123456789abcdef 0123",
        "0123456789abcdef_0123",
    ] {
        assert!(!is_write_id(bad), "{bad:?}");
    }
    assert!(is_write_id(&"a".repeat(16)) && is_write_id(&"a".repeat(64)));
    let sent = |call: RuntimeCall| serde_json::to_value(call.with_write_id(id.into())).unwrap();
    let reply = sent(RuntimeCall::Reply {
        request: "r-1".into(),
        from: "backend".into(),
        text: "Done.".into(),
        write_id: None,
    });
    assert_eq!(
        reply,
        json!({ "op": "reply", "request": "r-1", "from": "backend", "text": "Done.", "writeId": id })
    );
    let close = sent(RuntimeCall::Close {
        request: "r-1".into(),
        from: "backend".into(),
        note: Some("Merged.".into()),
        write_id: None,
    });
    assert_eq!(close["writeId"], id);
    let talk = sent(RuntimeCall::TalkReply {
        in_reply_to: EnvelopeId::from_bytes([0xbb; 16]),
        from: "backend".into(),
        text: "Yes.".into(),
        write_id: None,
    });
    assert_eq!(talk["writeId"], id);
    let ask = sent(RuntimeCall::Ask {
        from: "backend".into(),
        ask: question("May I merge?"),
        write_id: None,
    });
    assert_eq!(ask["writeId"], id);
    assert_eq!(
        serde_json::to_value(RuntimeCall::Describe.with_write_id(id.into())).unwrap(),
        json!({ "op": "describe" }),
        "no other call carries one"
    );
    let listed: Describe = serde_json::from_value(
        json!({ "runtimes": ["agency-runtime/1"], "ops": ["describe"], "label": "App", "features": [WRITE_ID_FEATURE, "later"] }),
    )
    .unwrap();
    assert!(listed.takes_write_id());
    let plain: Describe = serde_json::from_value(
        json!({ "runtimes": ["agency-runtime/1"], "ops": ["describe"], "label": "App" }),
    )
    .unwrap();
    assert!(!plain.takes_write_id() && plain.features.is_empty());
}

#[test]
fn a_node_write_id_is_32_lowercase_hex_of_its_bytes_and_debug_does_not_show_it() {
    use crate::runtime::{is_write_id, WriteId};
    let bytes = [
        0x00, 0x01, 0x0a, 0xff, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xa0, 0xb0,
        0xc0,
    ];
    let id = WriteId::from_bytes(bytes);
    assert_eq!(id.as_str(), "00010aff102030405060708090a0b0c0");
    assert!(is_write_id(id.as_str()));
    assert_eq!(WriteId::parse(id.as_str()), Some(id.clone()));
    assert_eq!(WriteId::parse("0123456789ABCDEF0123"), None);
    assert_eq!(format!("{id:?}"), "WriteId(..)");
}

#[test]
fn a_ticket_to_move_is_named_in_one_short_line() {
    let move_of = |ticket: &str| AgentMoveTicket {
        ticket: ticket.into(),
        status: crate::view::WorkStatus::Done,
    };
    assert_eq!(move_of("acme/app#12").check(), Ok(()));
    assert!(move_of(&"x".repeat(limits::NAME + 1)).check().is_err());
    assert!(move_of("acme/app#12\nacme/app#13").check().is_err());
}
