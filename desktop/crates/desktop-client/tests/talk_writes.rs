//! The two writes of talk: what each answer of the node means to the app, which answers are told apart by a read,
//! and that what is posted is what was given, byte for byte.
mod support;

use desktop_client::Error;
use desktop_client::talk::{MessageAnswer, MessageTaken, ReadMarkAnswer, TalkWith};
use proptest::prelude::*;
use support::{FixtureTransport, ME};

const MESSAGES: &str = "/api/orgs/acme/teams/app/messages";
const MARK: &str = "/api/orgs/acme/teams/app/conversations/lead/read";
const BODY: &[u8] = br#"{"message":{"body":{}}}"#;

fn lead() -> TalkWith {
    TalkWith::new("lead").unwrap()
}

fn sent(node: &FixtureTransport) -> desktop_client::Result<MessageAnswer> {
    node.client().post_message("acme", "app", BODY)
}

fn marked(node: &FixtureTransport) -> desktop_client::Result<ReadMarkAnswer> {
    node.client().mark_read("acme", "app", &lead(), "m-7")
}

fn answering(status: u16, body: &str) -> FixtureTransport {
    FixtureTransport::new().with(MESSAGES, status, body)
}

#[test]
fn a_message_the_node_took_is_queued_or_delivered_as_the_status_and_the_outcome_say_together() {
    let queued = answering(202, r#"{"outcome":"queued"}"#);
    assert_eq!(
        sent(&queued),
        Ok(MessageAnswer::Taken(MessageTaken::Queued))
    );
    let delivered = answering(200, r#"{"outcome":"delivered"}"#);
    assert_eq!(
        sent(&delivered),
        Ok(MessageAnswer::Taken(MessageTaken::Delivered))
    );
}

/// A node that adds a field to a success is still a node that took the message: reading it as "no answer" would send
/// the same message again for an hour. What the status and the outcome say together still decides.
#[test]
fn a_success_with_more_fields_than_the_app_reads_is_still_what_it_says() {
    let queued = answering(202, r#"{"outcome":"queued","more":1,"nested":{"a":[1]}}"#);
    assert_eq!(
        sent(&queued),
        Ok(MessageAnswer::Taken(MessageTaken::Queued))
    );
    let disagreeing = answering(202, r#"{"outcome":"delivered","more":1}"#);
    assert_eq!(sent(&disagreeing), Ok(MessageAnswer::NotAnswering));
    let node = FixtureTransport::new().with(MARK, 200, r#"{"unread":2,"x":1}"#);
    assert_eq!(marked(&node), Ok(ReadMarkAnswer::Marked { unread: 2 }));
    let wrong = FixtureTransport::new().with(MARK, 200, r#"{"unread":"2","x":1}"#);
    assert_eq!(marked(&wrong), Ok(ReadMarkAnswer::Failed));
}

#[test]
fn a_success_that_does_not_say_what_became_of_the_message_leaves_it_unsaid() {
    for (status, body) in [
        (202, r#"{"outcome":"delivered"}"#),
        (200, r#"{"outcome":"queued"}"#),
        (200, r#"{"outcome":"taken"}"#),
        (202, "{}"),
        (200, ""),
        (202, "queued"),
        (204, ""),
    ] {
        assert_eq!(
            sent(&answering(status, body)),
            Ok(MessageAnswer::NotAnswering),
            "{status} {body}"
        );
    }
}

#[test]
fn a_refusal_of_the_account_is_not_a_refusal_of_the_message() {
    assert_eq!(sent(&answering(403, "{}")), Ok(MessageAnswer::NotAccount));
}

#[test]
fn a_4xx_the_node_gave_with_its_reason_is_the_end_of_that_message() {
    for status in [400, 404, 409, 410, 413, 422] {
        let node = answering(status, r#"{"error":"this message is over an hour old"}"#);
        assert_eq!(
            sent(&node),
            Ok(MessageAnswer::Refused(Some(
                "this message is over an hour old".into()
            ))),
            "{status}"
        );
    }
    for body in ["", "{}", r#"{"error":7}"#, r#"{"error":"  "}"#, "not json"] {
        assert_eq!(
            sent(&answering(409, body)),
            Ok(MessageAnswer::Refused(None)),
            "{body}"
        );
    }
}

#[test]
fn a_reason_is_printable_and_cut() {
    let node = answering(409, "{\"error\":\"a\\u001b[31mred\\u202eb\"}");
    assert_eq!(
        sent(&node),
        Ok(MessageAnswer::Refused(Some("a?[31mred?b".into())))
    );
    let long = format!(r#"{{"error":"{}"}}"#, "あ".repeat(500));
    let Ok(MessageAnswer::Refused(Some(reason))) = sent(&answering(409, &long)) else {
        panic!("a refusal with a reason");
    };
    assert_eq!(reason.chars().count(), 300);
}

#[test]
fn a_busy_node_is_try_later_with_the_wait_it_gave_in_seconds_and_at_most_an_hour() {
    for (given, wait) in [
        (Some("5"), Some(5)),
        (Some("0"), Some(0)),
        (Some("3600"), Some(3600)),
        (Some("99999"), Some(3600)),
        (Some("1000000"), None),
        (Some("Wed, 21 Oct 2026 07:28:00 GMT"), None),
        (Some("-5"), None),
        (Some("+5"), None),
        (Some("5 "), None),
        (Some(""), None),
        (None, None),
    ] {
        for status in [503, 429] {
            let mut node = answering(status, r#"{"error":"later"}"#);
            if let Some(given) = given {
                node = node.waiting(MESSAGES, given);
            }
            assert_eq!(
                sent(&node),
                Ok(MessageAnswer::Busy {
                    retry_after_seconds: wait
                }),
                "{status} {given:?}"
            );
        }
    }
}

#[test]
fn a_server_error_or_no_answer_is_no_answer_and_the_message_may_have_been_kept() {
    for status in [500, 502, 504, 507] {
        assert_eq!(
            sent(&answering(status, "{}")),
            Ok(MessageAnswer::NotAnswering),
            "{status}"
        );
    }
    let node = FixtureTransport::new().failing(MESSAGES, Error::Transport);
    assert_eq!(sent(&node), Ok(MessageAnswer::NotAnswering));
}

#[test]
fn a_401_is_the_sign_in_or_the_device_as_the_code_the_node_gave_it_says_and_costs_no_read() {
    for (body, answer) in [
        (
            r#"{"error":"sign in again","code":"signInAgain"}"#,
            MessageAnswer::SignInGone,
        ),
        (
            r#"{"error":"not signed by a device","code":"deviceNotListed"}"#,
            MessageAnswer::DeviceNotAccepted,
        ),
        (
            r#"{"error":"does not match","code":"signatureDoesNotMatch"}"#,
            MessageAnswer::DeviceNotAccepted,
        ),
    ] {
        // A read of the same sign-in would say the opposite: the code is what counts.
        let opposite = if answer == MessageAnswer::SignInGone {
            FixtureTransport::new().with("/api/me", 200, ME)
        } else {
            FixtureTransport::new().with("/api/me", 401, "{}")
        };
        let node = opposite.with(MESSAGES, 401, body);
        assert_eq!(sent(&node), Ok(answer), "{body}");
        let paths: Vec<_> = node.calls().into_iter().map(|(path, _)| path).collect();
        assert_eq!(paths, [MESSAGES], "{body}");
    }
}

#[test]
fn a_401_with_no_code_is_the_device_when_the_same_sign_in_still_reads_and_the_sign_in_when_it_does_not()
 {
    for body in [
        r#"{"error":"not signed by one of the account's devices"}"#,
        r#"{"error":"x","code":"somethingNew"}"#,
        r#"{"error":"x","code":7}"#,
        "",
        "not json",
    ] {
        let device = answering(401, body).with("/api/me", 200, ME);
        assert_eq!(
            sent(&device),
            Ok(MessageAnswer::DeviceNotAccepted),
            "{body}"
        );
        let signed_out = answering(401, body).with("/api/me", 401, "{}");
        assert_eq!(sent(&signed_out), Ok(MessageAnswer::SignInGone), "{body}");
    }
    let redirected = answering(401, "{}").failing("/api/me", Error::Redirect);
    assert_eq!(sent(&redirected), Ok(MessageAnswer::SignInGone));
    let unsaid = answering(401, "{}").failing("/api/me", Error::Transport);
    assert_eq!(sent(&unsaid), Ok(MessageAnswer::NotAnswering));
    let refused = answering(401, "{}").with("/api/me", 403, "{}");
    assert_eq!(sent(&refused), Ok(MessageAnswer::NotAnswering));
}

#[test]
fn only_a_401_with_no_code_costs_a_read_and_the_read_carries_the_same_identity() {
    for status in [202, 403, 409, 503, 500] {
        let node = answering(status, "{}");
        let _ = sent(&node);
        let paths: Vec<_> = node.calls().into_iter().map(|(path, _)| path).collect();
        assert_eq!(paths, [MESSAGES], "{status}");
    }
    let node = answering(401, "{}").with("/api/me", 200, ME);
    let _ = sent(&node);
    let calls = node.calls();
    let paths: Vec<_> = calls.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, [MESSAGES, "/api/me"]);
    assert_eq!(calls[0].1, calls[1].1);
}

#[test]
fn a_redirect_to_a_post_is_the_sign_in_gone() {
    let node = FixtureTransport::new().failing(MESSAGES, Error::Redirect);
    assert_eq!(sent(&node), Ok(MessageAnswer::SignInGone));
    assert_eq!(node.calls().len(), 1, "no read to tell it apart");
}

proptest! {
    #[test]
    fn the_bytes_posted_are_the_bytes_given_each_time(body in prop::collection::vec(any::<u8>(), 0..400)) {
        let node = answering(503, "{}");
        let client = node.client();
        for _ in 0..2 {
            client.post_message("acme", "app", &body).unwrap();
        }
        prop_assert_eq!(
            node.posts(),
            vec![(MESSAGES.to_owned(), body.clone()), (MESSAGES.to_owned(), body)]
        );
    }
}

#[test]
fn a_route_that_is_not_one_is_refused_before_anything_is_posted() {
    let node = answering(202, r#"{"outcome":"queued"}"#);
    for bad in ["", "..", "a/b", "A", "-acme"] {
        assert_eq!(
            node.client().post_message(bad, "app", BODY),
            Err(Error::InvalidPath)
        );
        assert_eq!(
            node.client().post_message("acme", bad, BODY),
            Err(Error::InvalidPath)
        );
        assert_eq!(
            node.client().mark_read(bad, "app", &lead(), "m-7"),
            Err(Error::InvalidPath)
        );
    }
    assert!(node.posts().is_empty());
}

#[test]
fn a_read_mark_is_what_the_node_moved_it_to() {
    let node = FixtureTransport::new().with(MARK, 200, r#"{"unread":2}"#);
    assert_eq!(marked(&node), Ok(ReadMarkAnswer::Marked { unread: 2 }));
    let zero = FixtureTransport::new().with(MARK, 200, r#"{"unread":0}"#);
    assert_eq!(marked(&zero), Ok(ReadMarkAnswer::Marked { unread: 0 }));
    for body in ["{}", r#"{"unread":-1}"#, r#"{"unread":"2"}"#, ""] {
        let node = FixtureTransport::new().with(MARK, 200, body);
        assert_eq!(marked(&node), Ok(ReadMarkAnswer::Failed), "{body}");
    }
}

#[test]
fn only_a_403_ends_the_marks_of_the_account_and_a_401_is_the_sign_in_and_nothing_more() {
    for (status, answer) in [
        (403, ReadMarkAnswer::Refused),
        (404, ReadMarkAnswer::NotHeld),
        (401, ReadMarkAnswer::SignInGone),
        (400, ReadMarkAnswer::Failed),
        (409, ReadMarkAnswer::Failed),
        (429, ReadMarkAnswer::Failed),
        (500, ReadMarkAnswer::Failed),
        (503, ReadMarkAnswer::Failed),
    ] {
        let node = FixtureTransport::new().with(MARK, status, "{}");
        assert_eq!(marked(&node), Ok(answer), "{status}");
        assert_eq!(node.calls().len(), 1, "{status}: no read follows a mark");
    }
    let redirected = FixtureTransport::new().failing(MARK, Error::Redirect);
    assert_eq!(marked(&redirected), Ok(ReadMarkAnswer::SignInGone));
    let silent = FixtureTransport::new().failing(MARK, Error::Transport);
    assert_eq!(marked(&silent), Ok(ReadMarkAnswer::Failed));
}

#[test]
fn a_read_mark_posts_the_entry_as_json_and_only_an_entry_the_node_would_take() {
    let node = FixtureTransport::new().with(MARK, 200, r#"{"unread":0}"#);
    node.client()
        .mark_read("acme", "app", &lead(), "m-7\"x")
        .unwrap();
    assert_eq!(
        node.posts(),
        [(MARK.to_owned(), br#"{"through":"m-7\"x"}"#.to_vec())]
    );
    let long = "あ".repeat(200);
    node.client()
        .mark_read("acme", "app", &lead(), &long)
        .unwrap();
    for bad in ["", "a\nb", "a\u{7f}b", &"a".repeat(201), &"あ".repeat(201)] {
        assert_eq!(
            node.client().mark_read("acme", "app", &lead(), bad),
            Err(Error::InvalidRequest),
            "{bad:?}"
        );
    }
    assert_eq!(node.posts().len(), 2, "a bad entry is never posted");
}

#[test]
fn an_answer_to_a_post_over_the_limit_is_refused_by_the_client() {
    let node = answering(202, &" ".repeat(desktop_client::MAX_RESPONSE_BYTES + 1));
    assert_eq!(sent(&node), Err(Error::ResponseTooLarge));
}
