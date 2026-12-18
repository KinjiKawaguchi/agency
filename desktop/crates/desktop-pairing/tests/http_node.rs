//! The home node as pairing sees it, over the Client API: what is posted, and each answer as the failure or the keys
//! pairing acts on. Only keys and one device id are read, and a value that cannot be read is a failure.
use agency_proto::client::DeviceRequestInput;
use agency_proto::{Custody, Id, PublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_client::signin::{KeptFor, TokenKey};
use desktop_client::{
    ClientIdentity, Error, NodeOrigin, ReadClient, ReadResponse, ReadRoute, ReadTransport,
    WriteResponse, WriteRoute, WriteTransport,
};
use desktop_decide::{
    AccountOrgs, AskedFor, DeviceNode, KeyScope, ListedOrg, Listing, NodeFailure,
};
use desktop_pairing::HttpDeviceNode;
use p256::ecdsa::SigningKey;
use std::sync::{Arc, Mutex};

/// What `/api/me` answers for the account: two orgs, none of them the listing's business.
const ME: &str = r#"{"account":{"fingerprint":"f","id":"alice","label":"ALICE"},"orgs":[{"id":"acme","label":"Acme","teams":[]},{"id":"lab","label":"Lab","teams":[]}]}"#;

/// The status and body a node answers with, or the error its transport fails with.
type Answer = Result<(u16, String), Error>;

/// What was posted: the path and the bytes.
type Posted = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// A node that answers each route as it was set to, and keeps what was posted.
#[derive(Clone)]
struct Node {
    posted: Posted,
    post_answer: Answer,
    list_answer: Answer,
    me_answer: Answer,
    kept: TokenKey,
}

impl Node {
    fn new() -> Self {
        Self {
            posted: Arc::new(Mutex::new(Vec::new())),
            post_answer: Ok((200, String::new())),
            list_answer: Ok((200, r#"{"orgs":[]}"#.to_owned())),
            me_answer: Ok((200, ME.to_owned())),
            kept: kept_for("https://node.example", "alice"),
        }
    }

    fn posting(self, status: u16, body: &str) -> Self {
        Self {
            post_answer: Ok((status, body.to_owned())),
            ..self
        }
    }

    fn listing(self, status: u16, body: &str) -> Self {
        Self {
            list_answer: Ok((status, body.to_owned())),
            ..self
        }
    }

    fn me(self, status: u16, body: &str) -> Self {
        Self {
            me_answer: Ok((status, body.to_owned())),
            ..self
        }
    }

    fn node(&self) -> HttpDeviceNode<Node> {
        self.try_node().expect("an account that is an identifier")
    }

    fn try_node(&self) -> Result<HttpDeviceNode<Node>, NodeFailure> {
        HttpDeviceNode::new(ReadClient::new(
            self.clone(),
            ClientIdentity::current("0.1.0", Some(7)).unwrap(),
        ))
    }
}

/// The token of `account` at `origin`, as the secret store keeps it.
fn kept_for(origin: &str, account: &str) -> TokenKey {
    TokenKey::new(&NodeOrigin::new(origin).unwrap(), account).unwrap()
}

impl KeptFor for Node {
    fn kept_for(&self) -> &TokenKey {
        &self.kept
    }
}

impl ReadTransport for Node {
    fn get(&self, route: &ReadRoute, _: &ClientIdentity) -> desktop_client::Result<ReadResponse> {
        let path = route.path().unwrap();
        let answer = match path.as_str() {
            "/api/me" => &self.me_answer,
            other => {
                assert_eq!(other, "/api/devices");
                &self.list_answer
            }
        };
        answer.clone().map(|(status, body)| ReadResponse {
            status,
            body: body.into_bytes(),
        })
    }
}

impl WriteTransport for Node {
    fn post(
        &self,
        route: &WriteRoute,
        body: &[u8],
        _: &ClientIdentity,
    ) -> desktop_client::Result<WriteResponse> {
        self.posted
            .lock()
            .unwrap()
            .push((route.path().unwrap(), body.to_vec()));
        self.post_answer
            .clone()
            .map(|(status, body)| WriteResponse {
                status,
                body: body.into_bytes(),
                retry_after: None,
            })
    }
}

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", Id::parse("alice").unwrap())
}

fn key_text(byte: u8) -> String {
    let key = SigningKey::from_bytes(&[byte; 32].into()).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    format!("p256:{}", STANDARD.encode(point.as_bytes()))
}

fn key(byte: u8) -> PublicKey {
    PublicKey::try_from(key_text(byte)).unwrap()
}

fn request(byte: u8) -> DeviceRequestInput {
    DeviceRequestInput {
        label: "Work laptop".into(),
        public_key: key(byte),
        custody: Some(Custody::Hardware),
    }
}

fn kept(byte: u8, device_id: &str) -> String {
    format!(
        r#"{{"label":"Work laptop","publicKey":"{}","deviceId":"{device_id}","pairingCode":"1111-2222-3333","more":{{"a":1}}}}"#,
        key_text(byte)
    )
}

/// The pair of a node is the one the client's token was kept for: no caller gives it, so a request cannot go out under a
/// pair the token is not for.
#[test]
fn the_node_is_the_pair_the_token_was_kept_for() {
    assert_eq!(Node::new().node().scope(), &scope());
    let other = Node {
        kept: kept_for("https://other.example:8443", "bob-2"),
        ..Node::new()
    };
    assert_eq!(
        other.node().scope(),
        &KeyScope::new("https://other.example:8443", Id::parse("bob-2").unwrap())
    );
}

#[test]
fn an_account_that_is_no_identifier_of_the_protocol_gives_no_node() {
    for account in ["Alice", "a/b", "-a", "a_b"] {
        let node = Node {
            kept: kept_for("https://node.example", account),
            ..Node::new()
        };
        assert!(
            matches!(node.try_node(), Err(NodeFailure::Other)),
            "{account}"
        );
    }
}

#[test]
fn the_request_is_posted_to_the_device_requests_as_the_request_serializes() {
    let node = Node::new().posting(200, &kept(7, "d-1"));
    node.node().ask(&request(7)).unwrap();
    let body = serde_json::to_vec(&request(7)).unwrap();
    assert_eq!(
        node.posted.lock().unwrap().clone(),
        vec![("/api/devices/requests".to_owned(), body)]
    );
}

#[test]
fn a_request_the_node_kept_gives_its_key_and_device_id_and_nothing_else() {
    let node = Node::new().posting(200, &kept(7, "d-1"));
    assert_eq!(
        node.node().ask(&request(7)),
        Ok(AskedFor {
            public_key: key(7),
            device_id: Id::parse("d-1").unwrap()
        })
    );
}

#[test]
fn a_kept_answer_that_is_no_key_or_no_identifier_is_a_failure_and_not_a_stand_in() {
    for body in [
        kept(7, "not an identifier"),
        r#"{"publicKey":"not-a-key","deviceId":"d-1"}"#.to_owned(),
        r#"{"publicKey":"p256:AAAA","deviceId":"d-1"}"#.to_owned(),
    ] {
        let node = Node::new().posting(200, &body);
        assert_eq!(
            node.node().ask(&request(7)),
            Err(NodeFailure::Other),
            "{body}"
        );
    }
}

#[test]
fn each_answer_to_a_request_is_the_failure_pairing_tells() {
    let asked = |status, body: &str| Node::new().posting(status, body).node().ask(&request(7));
    assert_eq!(asked(401, ""), Err(NodeFailure::SignInGone));
    assert_eq!(
        asked(409, r#"{"code":"deviceKeyRevoked"}"#),
        Err(NodeFailure::KeyRevoked)
    );
    assert_eq!(asked(409, r#"{"code":"other"}"#), Err(NodeFailure::Refused));
    assert_eq!(asked(400, r#"{"error":"no"}"#), Err(NodeFailure::Refused));
    assert_eq!(asked(403, ""), Err(NodeFailure::Refused));
    assert_eq!(asked(503, ""), Err(NodeFailure::Unreachable));
    assert_eq!(asked(200, "{}"), Err(NodeFailure::Unreachable));
}

#[test]
fn a_transport_that_fails_is_unreachable_and_a_redirect_the_sign_in_gone() {
    let failing = |error| Node {
        post_answer: Err(error),
        ..Node::new()
    };
    assert_eq!(
        failing(Error::Transport).node().ask(&request(7)),
        Err(NodeFailure::Unreachable)
    );
    assert_eq!(
        failing(Error::Redirect).node().ask(&request(7)),
        Err(NodeFailure::SignInGone)
    );
    assert_eq!(
        failing(Error::InvalidAddress).node().ask(&request(7)),
        Err(NodeFailure::Other)
    );
}

#[test]
fn the_devices_are_the_keys_each_org_lists_and_a_key_of_a_kind_the_app_cannot_read_is_left_out() {
    let body = format!(
        r#"{{"orgs":[
            {{"org":"acme","devices":[{{"publicKey":"{}"}},{{"publicKey":"{}"}},{{"publicKey":"a-kind-from-a-newer-node"}}]}},
            {{"org":"other","devices":[]}}
        ]}}"#,
        key_text(7),
        key_text(8)
    );
    let listed = Node::new().listing(200, &body).node().devices();
    assert_eq!(
        listed,
        Ok(Listing {
            orgs: vec![
                ListedOrg {
                    org: Id::parse("acme").unwrap(),
                    keys: vec![key(7), key(8)],
                    labels: vec![]
                },
                ListedOrg {
                    org: Id::parse("other").unwrap(),
                    keys: vec![],
                    labels: vec![]
                },
            ],
            node_command: None,
            requests: None
        })
    );
}

#[test]
fn an_org_that_is_no_identifier_makes_the_list_unreadable() {
    let body = r#"{"orgs":[{"org":"not an id","devices":[]}]}"#;
    assert_eq!(
        Node::new().listing(200, body).node().devices(),
        Err(NodeFailure::Other)
    );
}

#[test]
fn a_list_that_cannot_be_read_is_the_failure_pairing_tells() {
    let read = |status, body: &str| Node::new().listing(status, body).node().devices();
    assert_eq!(read(401, ""), Err(NodeFailure::SignInGone));
    assert_eq!(read(403, ""), Err(NodeFailure::Refused));
    assert_eq!(read(302, ""), Err(NodeFailure::SignInGone));
    assert_eq!(read(500, ""), Err(NodeFailure::Refused));
    assert_eq!(read(200, "[]"), Err(NodeFailure::Other));
    let failing = Node {
        list_answer: Err(Error::Transport),
        ..Node::new()
    };
    assert_eq!(failing.node().devices(), Err(NodeFailure::Unreachable));
}

#[test]
fn the_orgs_are_the_ones_the_node_names_for_the_account_and_not_the_ones_it_lists_devices_for() {
    // The listing names one org and /api/me two: the orgs of the account are /api/me's.
    let listing = r#"{"orgs":[{"org":"acme","devices":[]}]}"#;
    let mut node = Node::new().listing(200, listing).node();
    assert_eq!(
        node.orgs(),
        Ok(vec![Id::parse("acme").unwrap(), Id::parse("lab").unwrap()])
    );
    assert_eq!(node.devices().unwrap().orgs.len(), 1);
}

#[test]
fn an_answer_for_the_account_that_cannot_be_read_is_the_failure_pairing_tells_and_no_org() {
    let read = |status, body: &str| Node::new().me(status, body).node().orgs();
    assert_eq!(read(401, ""), Err(NodeFailure::SignInGone));
    assert_eq!(read(403, ""), Err(NodeFailure::Refused));
    assert_eq!(read(200, "[]"), Err(NodeFailure::Other));
    let failing = Node {
        me_answer: Err(Error::Transport),
        ..Node::new()
    };
    assert_eq!(failing.node().orgs(), Err(NodeFailure::Unreachable));
}
