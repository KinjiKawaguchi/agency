//! The `createTicket` envelope: what makes its payload well formed, that a view never offers it as the answer to a
//! request, and the runtime call that carries it.
use agency_proto::create_ticket::{NewTicket, TicketCreated};
use agency_proto::envelope::EnvelopeKind;
use agency_proto::runtime::Describe;
use agency_proto::tickets::Priority;
use agency_proto::{EnvelopeId, Id, RuntimeCall, RuntimeRequest};
use serde_json::json;
mod common;
use common::*;

fn with_payload(text: &str, choice: Option<&str>) -> Result<(), String> {
    let mut body = create_ticket_envelope();
    body.payload.text = text.into();
    body.payload.choice = choice.map(str::to_owned);
    body.validate()
}

#[test]
fn a_new_ticket_has_a_title_and_one_of_five_priorities_or_none() {
    assert_eq!(create_ticket_envelope().validate(), Ok(()));
    for choice in [
        None,
        Some(""),
        Some("highest"),
        Some("high"),
        Some("medium"),
        Some("low"),
        Some("deferred"),
    ] {
        assert_eq!(with_payload("A title", choice), Ok(()), "{choice:?}");
    }
    for choice in ["none", "urgent", "High", "a"] {
        assert_eq!(
            with_payload("A title", Some(choice)),
            Err("malformed priority".to_owned()),
            "{choice}"
        );
    }
}

#[test]
fn a_title_is_one_to_two_hundred_characters_once_trimmed_with_no_line_break_or_hidden_character() {
    let longest = "あ".repeat(200);
    assert_eq!(with_payload(&longest, None), Ok(()), "200 characters");
    assert_eq!(with_payload("  padded  ", None), Ok(()));
    let padded_longest = format!("  {longest}  ");
    assert_eq!(
        with_payload(&padded_longest, None),
        Ok(()),
        "the limit counts the trimmed title"
    );
    let too_long = "あ".repeat(201);
    for text in [
        "",
        " ",
        "\t\n",
        too_long.as_str(),
        "two\nlines",
        "one\rtwo",
        "bidi\u{202e}text",
        "zero\u{200b}width",
        "tab\tinside",
    ] {
        assert_eq!(
            with_payload(text, Some("high")),
            Err("malformed title".to_owned()),
            "{text:?}"
        );
    }
}

#[test]
fn a_new_ticket_names_its_place_by_the_target_rule() {
    for target in ["app#10", "app", "ENG-123", &"a".repeat(120)] {
        let mut body = create_ticket_envelope();
        body.target = target.into();
        assert_eq!(body.validate(), Ok(()), "{target}");
    }
    for target in ["", "owner/repo#10", &"a".repeat(121)] {
        let mut body = create_ticket_envelope();
        body.target = target.into();
        assert_eq!(
            body.validate(),
            Err("malformed target".to_owned()),
            "{target}"
        );
    }
}

#[test]
fn the_priority_a_new_ticket_gets_is_none_for_no_choice() {
    let mut body = create_ticket_envelope();
    assert_eq!(body.ticket_priority(), Some(Priority::High));
    body.payload.choice = None;
    assert_eq!(body.ticket_priority(), None);
    body.payload.choice = Some(String::new());
    assert_eq!(body.ticket_priority(), None);
}

#[test]
fn the_kind_is_written_createticket_and_is_part_of_the_signed_body() {
    let body = create_ticket_envelope();
    let canonical = agency_proto::canonical::canonical_of(&body).unwrap();
    assert!(
        canonical.contains(r#""kind":"createTicket""#),
        "{canonical}"
    );
    let mut as_priority = body.clone();
    as_priority.kind = EnvelopeKind::Prioritize;
    assert_ne!(
        canonical,
        agency_proto::canonical::canonical_of(&as_priority).unwrap()
    );
    let read: agency_proto::Envelope = serde_json::from_str(&canonical).unwrap();
    assert_eq!(read, body);
}

#[test]
fn a_view_never_offers_a_request_that_is_answered_with_a_new_ticket() {
    let mut view: agency_proto::TeamView =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    assert_eq!(view.check_limits(), Ok(()));
    view.requests[0].answer_with.kind = EnvelopeKind::CreateTicket;
    assert!(view.check_limits().unwrap_err().contains("answered with"));
}

#[test]
fn the_runtime_op_carries_the_id_the_place_the_title_the_priority_and_who_decided() {
    let call = RuntimeCall::CreateTicket(NewTicket {
        id: EnvelopeId::try_from("1a2b3c4d5e6f708192a3b4c5d6e7f801".to_owned()).unwrap(),
        target: "app#10".into(),
        title: "Fix the sign-in link".into(),
        priority: Some(Priority::Deferred),
        by: Id::parse("alice").unwrap(),
        by_participant: Some("owner".into()),
    });
    let request = RuntimeRequest::new(Id::parse("acme").unwrap(), Id::parse("app").unwrap(), call);
    let written = json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "createTicket",
        "id": "1a2b3c4d5e6f708192a3b4c5d6e7f801", "target": "app#10", "title": "Fix the sign-in link",
        "priority": "deferred", "by": "alice", "byParticipant": "owner" });
    assert_eq!(serde_json::to_value(&request).unwrap(), written);
    let read: RuntimeRequest = serde_json::from_value(written).unwrap();
    assert_eq!(read, request);
}

#[test]
fn the_result_is_the_ref_of_the_ticket_and_the_op_is_named_in_describe() {
    let created: TicketCreated = serde_json::from_value(json!({ "ref": "app#31" })).unwrap();
    assert_eq!(created.reference, "app#31");
    let describe: Describe = serde_json::from_value(json!({
        "runtimes": ["agency-runtime/1"], "ops": ["describe", "view", "decide", "createTicket"], "label": "App"
    }))
    .unwrap();
    assert!(describe.supports(agency_proto::create_ticket::CREATE_TICKET_OP));
    assert!(!describe.supports("prioritize"));
}
