//! The two device routes: the account's devices as the node lists them, and the answer to a request to add this device.
//! Only the keys and the request's key and id are read, so a field a newer node adds changes nothing, and each status
//! of a request has one meaning.
mod support;

use desktop_client::devices::{DeviceListing, ListedOrg, RequestAnswer, RequestKept};
use desktop_client::{Error, ReadRoute, WriteRoute};
use support::FixtureTransport;

const DEVICES: &str = "/api/devices";
const REQUESTS: &str = "/api/devices/requests";
const BODY: &[u8] = br#"{"label":"Work laptop","publicKey":"p256:AAAA","custody":"hardware"}"#;

fn listing(body: &str) -> desktop_client::Result<DeviceListing> {
    FixtureTransport::new()
        .with(DEVICES, 200, body)
        .client()
        .devices()
}

fn asked(status: u16, body: &str) -> desktop_client::Result<RequestAnswer> {
    FixtureTransport::new()
        .with(REQUESTS, status, body)
        .client()
        .post_device_request(BODY)
}

fn org(name: &str, keys: &[&str], labels: &[&str]) -> ListedOrg {
    ListedOrg {
        org: name.to_owned(),
        keys: keys.iter().map(|key| (*key).to_owned()).collect(),
        labels: labels.iter().map(|label| (*label).to_owned()).collect(),
    }
}

#[test]
fn the_routes_are_the_nodes() {
    assert_eq!(ReadRoute::Devices.path().unwrap(), DEVICES);
    assert_eq!(WriteRoute::DeviceRequest.path().unwrap(), REQUESTS);
}

#[test]
fn the_devices_are_read_by_org_as_the_keys_the_node_lists() {
    let body = r#"{"orgs":[
        {"org":"acme","devices":[{"id":"d-1","label":"Phone","publicKey":"p256:AAAA"},{"id":"d-2","label":"Mac","publicKey":"p256:BBBB"}]},
        {"org":"other","devices":[{"id":"d-3","label":"Desk","publicKey":"p256:CCCC"}]}
    ],"requests":[{"label":"Waiting","publicKey":"p256:DDDD"}]}"#;
    assert_eq!(
        listing(body),
        Ok(DeviceListing {
            orgs: vec![
                org("acme", &["p256:AAAA", "p256:BBBB"], &["Phone", "Mac"]),
                org("other", &["p256:CCCC"], &["Desk"])
            ],
            node_command: None,
            requests: Some(vec!["p256:DDDD".to_owned()]),
        }),
        "the requests that wait are not devices"
    );
}

/// A node that adds a field to a device is still a node that lists it, and a device that gives no key is one the app
/// cannot be.
#[test]
fn a_device_with_more_fields_is_read_and_one_with_no_key_is_left_out() {
    let body = r#"{"orgs":[{"org":"acme","extra":1,"devices":[
        {"publicKey":"p256:AAAA","custody":"hardware","new":{"a":[1]}},
        {"label":"No key"},
        {"publicKey":7}
    ]}]}"#;
    let read = listing(body);
    assert_eq!(
        read,
        Ok(DeviceListing {
            orgs: vec![org("acme", &["p256:AAAA"], &[])],
            node_command: None,
            requests: None,
        })
    );
}

/// The node's own sample, which tells the kind of client a device is (`clients`): the app reads the same devices with it
/// and without it.
#[test]
fn the_kinds_of_clients_a_node_tells_change_nothing_the_app_reads() {
    let sample = include_str!("../../../../testdata/client/device-list-p256.json");
    let mut without: serde_json::Value = serde_json::from_str(sample).unwrap();
    let told = without.as_object_mut().unwrap().remove("clients");
    assert!(told.is_some(), "the sample tells the kinds");
    let read = listing(sample).unwrap();
    assert!(read.orgs.iter().any(|org| !org.keys.is_empty()), "{read:?}");
    assert_eq!(Ok(read), listing(&without.to_string()));
}

#[test]
fn an_answer_that_is_not_a_device_list_is_not_read() {
    for body in [
        "[]",
        "{}",
        r#"{"orgs":"acme"}"#,
        r#"{"orgs":[{"devices":[]}]}"#,
        r#"{"orgs":[{"org":"acme"}]}"#,
        "not json",
        "",
    ] {
        assert_eq!(listing(body), Err(Error::InvalidResponse), "{body}");
    }
    assert_eq!(
        listing(r#"{"orgs":[]}"#),
        Ok(DeviceListing {
            orgs: vec![],
            node_command: None,
            requests: None
        })
    );
}

#[test]
fn a_sign_in_the_node_does_not_take_or_an_account_it_refuses_is_no_list() {
    for (status, error) in [
        (401, Error::SignInNotTaken),
        (403, Error::NotAdmitted),
        (404, Error::Rejected(404)),
        (500, Error::Rejected(500)),
    ] {
        let node = FixtureTransport::new().with(DEVICES, status, "{}");
        assert_eq!(node.client().devices(), Err(error), "{status}");
    }
}

#[test]
fn a_request_the_node_kept_gives_the_key_and_the_id_it_would_give_the_device() {
    let body = r#"{"label":"Work laptop","publicKey":"p256:AAAA","deviceId":"d-1234","pairingCode":"1111-2222-3333","requestedAt":"2026-12-10T00:00:00Z","via":{"kind":"x"}}"#;
    assert_eq!(
        asked(200, body),
        Ok(RequestAnswer::Kept(RequestKept {
            public_key: "p256:AAAA".into(),
            device_id: "d-1234".into()
        }))
    );
}

#[test]
fn a_success_that_does_not_say_what_it_kept_leaves_it_unsaid() {
    for body in [
        r#"{"publicKey":"p256:AAAA"}"#,
        r#"{"deviceId":"d-1"}"#,
        r#"{"publicKey":1,"deviceId":"d-1"}"#,
        "{}",
        "",
        "kept",
    ] {
        assert_eq!(asked(200, body), Ok(RequestAnswer::NotAnswering), "{body}");
    }
    assert_eq!(asked(204, ""), Ok(RequestAnswer::NotAnswering));
    // The node answers a kept request with 200; another success is not what it said.
    let kept = r#"{"publicKey":"p256:AAAA","deviceId":"d-1"}"#;
    for status in [201, 202, 204] {
        assert_eq!(
            asked(status, kept),
            Ok(RequestAnswer::NotAnswering),
            "{status}"
        );
    }
}

#[test]
fn each_status_of_a_request_has_one_meaning() {
    assert_eq!(asked(401, ""), Ok(RequestAnswer::SignInGone));
    assert_eq!(
        asked(409, r#"{"code":"deviceKeyRevoked","error":"removed"}"#),
        Ok(RequestAnswer::KeyRevoked)
    );
    assert_eq!(
        asked(409, r#"{"code":"other","error":"ten requests wait"}"#),
        Ok(RequestAnswer::Refused(Some("ten requests wait".into())))
    );
    assert_eq!(
        asked(400, r#"{"error":"label is empty"}"#),
        Ok(RequestAnswer::Refused(Some("label is empty".into())))
    );
    assert_eq!(asked(403, ""), Ok(RequestAnswer::Refused(None)));
    for status in [500, 502, 503] {
        assert_eq!(asked(status, "{}"), Ok(RequestAnswer::NotAnswering));
    }
}

#[test]
fn a_transport_that_fails_is_an_answer_that_did_not_come_and_a_redirect_the_sign_in_gone() {
    let failing = |error| {
        FixtureTransport::new()
            .failing(REQUESTS, error)
            .client()
            .post_device_request(BODY)
    };
    assert_eq!(failing(Error::Transport), Ok(RequestAnswer::NotAnswering));
    assert_eq!(failing(Error::Redirect), Ok(RequestAnswer::SignInGone));
    assert_eq!(failing(Error::InvalidAddress), Err(Error::InvalidAddress));
}

#[test]
fn the_request_is_posted_as_it_was_given_byte_for_byte() {
    let node = FixtureTransport::new().with(REQUESTS, 200, "{}");
    node.client().post_device_request(BODY).unwrap();
    assert_eq!(node.posts(), vec![(REQUESTS.to_owned(), BODY.to_vec())]);
}

#[test]
fn a_label_is_read_as_a_person_may_read_it_and_only_for_a_device_with_a_key() {
    let body = format!(
        r#"{{"orgs":[{{"org":"acme","devices":[
            {{"label":"  Phone  ","publicKey":"p256:AAAA"}},
            {{"label":"a{}b","publicKey":"p256:BBBB"}},
            {{"label":"","publicKey":"p256:CCCC"}},
            {{"label":7,"publicKey":"p256:DDDD"}},
            {{"publicKey":"p256:EEEE"}},
            {{"label":"No key"}}
        ]}}]}}"#,
        '\u{202e}'
    );
    let read = listing(&body).unwrap();
    assert_eq!(read.orgs.len(), 1);
    assert_eq!(read.orgs[0].keys.len(), 5);
    assert_eq!(read.orgs[0].labels, vec!["Phone", "a?b"]);
}

#[test]
fn the_nodes_command_is_read_only_when_it_gives_one_and_as_a_person_may_read_it() {
    for (node, expected) in [
        (
            r#""node":{"url":"https://n.example","dataDir":"/d","command":"agency device-add"}"#,
            Some("agency device-add"),
        ),
        (
            r#""node":{"command":"  /opt/agency --dir /d device-add  "}"#,
            Some("/opt/agency --dir /d device-add"),
        ),
        (r#""node":{"command":""}"#, None),
        (r#""node":{"command":7}"#, None),
        (r#""node":{}"#, None),
        (r#""node":null"#, None),
    ] {
        let body = format!(r#"{{"orgs":[],"requests":[],{node}}}"#);
        assert_eq!(
            listing(&body).unwrap().node_command.as_deref(),
            expected,
            "{node}"
        );
    }
    assert_eq!(listing(r#"{"orgs":[]}"#).unwrap().node_command, None);
}

#[test]
fn the_open_requests_are_read_as_keys_and_an_answer_that_does_not_say_is_not_none_open() {
    let said = listing(
        r#"{"orgs":[],"requests":[{"publicKey":"p256:AAAA"},{"label":"No key"},{"publicKey":7},{"publicKey":"p256:BBBB","extra":1}]}"#,
    )
    .unwrap();
    assert_eq!(
        said.requests,
        Some(vec!["p256:AAAA".to_owned(), "p256:BBBB".to_owned()])
    );
    assert_eq!(
        listing(r#"{"orgs":[],"requests":[]}"#).unwrap().requests,
        Some(vec![])
    );
    assert_eq!(
        listing(r#"{"orgs":[]}"#).unwrap().requests,
        None,
        "unsaid is not empty"
    );
    assert_eq!(
        listing(r#"{"orgs":[],"requests":null}"#).unwrap().requests,
        None
    );
}
