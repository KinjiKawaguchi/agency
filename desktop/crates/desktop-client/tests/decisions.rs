//! The post of a signed decision: where it goes, that it goes byte for byte, and what each answer of the node means.
mod support;

use desktop_client::decisions::DecisionAnswer;
use desktop_client::{Error, WriteRoute};
use support::{FixtureTransport, ME};

const ENVELOPES: &str = "/api/orgs/acme/teams/app/envelopes";
const BODY: &[u8] = br#"{"envelope":{"body":{}}}"#;

fn answer_to(status: u16, body: &str) -> desktop_client::Result<DecisionAnswer> {
    FixtureTransport::new()
        .with(ENVELOPES, status, body)
        .client()
        .post_decision("acme", "app", BODY)
}

#[test]
fn a_decision_goes_to_the_teams_envelopes_and_to_no_other_path() {
    let route = |org: &str| WriteRoute::Decision {
        org: org.into(),
        team: "app".into(),
    };
    assert_eq!(route("acme").path().as_deref(), Ok(ENVELOPES));
    for bad in ["", "..", "a/b", "A"] {
        assert_eq!(route(bad).path(), Err(Error::InvalidPath), "{bad}");
    }
}

#[test]
fn any_success_is_a_decision_the_node_has_whatever_its_body_says() {
    for (status, body) in [
        (202, r#"{"outcome":"queued"}"#),
        (200, r#"{"outcome":"applied"}"#),
        (200, r#"{"outcome":"delivered"}"#),
        (204, ""),
    ] {
        assert_eq!(
            answer_to(status, body),
            Ok(DecisionAnswer::Taken),
            "{status}"
        );
    }
}

#[test]
fn each_refusal_and_each_failure_is_told_apart_and_none_is_a_success() {
    for (status, answer) in [
        (400, DecisionAnswer::Refused),
        (403, DecisionAnswer::Refused),
        (404, DecisionAnswer::Refused),
        (409, DecisionAnswer::Refused),
        (408, DecisionAnswer::Busy),
        (429, DecisionAnswer::Busy),
        (503, DecisionAnswer::Busy),
        (500, DecisionAnswer::NotAnswering),
        (502, DecisionAnswer::NotAnswering),
    ] {
        assert_eq!(answer_to(status, "{}"), Ok(answer), "{status}");
    }
}

#[test]
fn a_401_is_the_sign_in_or_the_device_as_its_code_or_a_read_says() {
    for (code, answer) in [
        ("signInAgain", DecisionAnswer::SignInGone),
        ("deviceNotListed", DecisionAnswer::DeviceNotAccepted),
        ("signatureDoesNotMatch", DecisionAnswer::DeviceNotAccepted),
    ] {
        assert_eq!(
            answer_to(401, &format!(r#"{{"code":"{code}"}}"#)),
            Ok(answer),
            "{code}"
        );
    }
    for (me, answer) in [
        (200, DecisionAnswer::DeviceNotAccepted),
        (401, DecisionAnswer::SignInGone),
        (500, DecisionAnswer::NotAnswering),
    ] {
        let node = FixtureTransport::new()
            .with(ENVELOPES, 401, "{}")
            .with("/api/me", me, ME);
        assert_eq!(
            node.client().post_decision("acme", "app", BODY),
            Ok(answer),
            "{me}"
        );
    }
}

#[test]
fn what_was_signed_is_posted_once_byte_for_byte_and_no_answer_is_no_success() {
    let node = FixtureTransport::new().with(ENVELOPES, 202, "{}");
    let taken = node.client().post_decision("acme", "app", BODY);
    assert_eq!(taken, Ok(DecisionAnswer::Taken));
    assert_eq!(node.posts(), vec![(ENVELOPES.to_owned(), BODY.to_vec())]);
    for (error, answer) in [
        (Error::Transport, Ok(DecisionAnswer::NotAnswering)),
        (Error::Redirect, Ok(DecisionAnswer::SignInGone)),
        (Error::ResponseTooLarge, Err(Error::ResponseTooLarge)),
    ] {
        let node = FixtureTransport::new().failing(ENVELOPES, error);
        assert_eq!(
            node.client().post_decision("acme", "app", BODY),
            answer,
            "{error:?}"
        );
    }
}
