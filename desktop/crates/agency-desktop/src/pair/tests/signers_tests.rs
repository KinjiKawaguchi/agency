//! What the app signs with once it is added: both boxes have one key and one client, a decision goes to the team it names
//! as the node takes it, and only a decision the node has reads as sent.
use super::super::signers::delivered;
use super::*;
use crate::inbox::confirm::Signing;
use agency_proto::{Envelope, Signed};
use desktop_client::{
    ClientIdentity, Error, ReadClient, ReadResponse, ReadRoute, ReadTransport, WriteResponse,
    WriteRoute, WriteTransport, decisions::DecisionAnswer,
};
use desktop_decide::SendFailure;
use desktop_pairing::HttpDeviceNode;
use serde_json::{Value, json};

fn decision() -> Signed<Envelope> {
    serde_json::from_value(json!({
        "body": {
            "id": "00000000000000000000000000000000", "kind": "answer", "org": "acme", "team": "app",
            "target": "r-1", "payload": { "text": "", "choice": "a" }, "account": "alice",
            "at": "2026-01-01T00:00:00Z"
        },
        "signer": "alice",
        "signature": "AA"
    }))
    .unwrap()
}

#[test]
fn both_boxes_sign_with_one_key_and_post_through_the_client_it_was_added_with() {
    let state = Arc::new(Mutex::new(NodeState::default()));
    let node = Node {
        state: state.clone(),
        scope: scope(),
        kept: kept_for("https://node.example", "alice"),
    };
    let signers = Box::new(backend_of(node)).into_signing().unwrap();
    let (Signing::Ready(decides), TalkSigning::Ready(talks)) =
        (signers.decisions, signers.messages)
    else {
        panic!("both boxes can sign");
    };
    let (signer, provider) = talks.parts();
    assert_eq!(decides.signer, signer);
    assert_eq!(decides.signer.key, public_key());
    assert!(
        Arc::ptr_eq(&decides.provider, &provider),
        "one key, asked by one box at a time"
    );
    assert_eq!((decides.deliver)(&decision()), Ok(()));
    assert_eq!(state.lock().unwrap().decided, vec!["r-1".to_owned()]);
}

type Posted = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// The transport of a sign-in, which keeps what is posted and takes it.
struct Taking {
    kept: TokenKey,
    posted: Posted,
}

impl KeptFor for Taking {
    fn kept_for(&self) -> &TokenKey {
        &self.kept
    }
}

impl ReadTransport for Taking {
    fn get(&self, _: &ReadRoute, _: &ClientIdentity) -> Result<ReadResponse, Error> {
        Err(Error::Transport)
    }
}

impl WriteTransport for Taking {
    fn post(
        &self,
        route: &WriteRoute,
        body: &[u8],
        _: &ClientIdentity,
    ) -> Result<WriteResponse, Error> {
        self.posted
            .lock()
            .unwrap()
            .push((route.path()?, body.to_vec()));
        Ok(WriteResponse {
            status: 202,
            body: br#"{"outcome":"queued"}"#.to_vec(),
            retry_after: None,
        })
    }
}

#[test]
fn a_decision_goes_to_the_team_it_names_as_the_envelope_that_was_signed() {
    let posted = Posted::default();
    let transport = Taking {
        kept: kept_for("https://node.example", "alice"),
        posted: posted.clone(),
    };
    let identity = ClientIdentity::current("0.1.0", None).unwrap();
    let node = HttpDeviceNode::new(ReadClient::new(transport, identity)).unwrap();
    let posts = node.into_posts();
    assert_eq!((posts.decisions)(&decision()), Ok(()));
    let _ = (posts.messages)(&the_lead())(b"{}");
    let posted = posted.lock().unwrap();
    assert_eq!(posted[0].0, "/api/orgs/acme/teams/app/envelopes");
    let body: Value = serde_json::from_slice(&posted[0].1).unwrap();
    assert_eq!(body, json!({ "envelope": decision() }));
    assert_eq!(posted[1].0, "/api/orgs/acme/teams/app/messages");
}

#[test]
fn only_a_decision_the_node_has_reads_as_sent() {
    for (answer, said) in [
        (Ok(DecisionAnswer::Taken), Ok(())),
        (Ok(DecisionAnswer::SignInGone), Err(SendFailure::SignInGone)),
        (
            Ok(DecisionAnswer::DeviceNotAccepted),
            Err(SendFailure::DeviceNotAccepted),
        ),
        (Ok(DecisionAnswer::Refused), Err(SendFailure::Refused)),
        (Ok(DecisionAnswer::Busy), Err(SendFailure::Other)),
        (
            Ok(DecisionAnswer::NotAnswering),
            Err(SendFailure::Unreachable),
        ),
        (Err(Error::InvalidPath), Err(SendFailure::Other)),
    ] {
        assert_eq!(delivered(answer), said, "{answer:?}");
    }
}
