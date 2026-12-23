//! What the node's decision log says of a request, and what the inbox then offers for it.
mod support;

use agency_proto::{EnvelopeId, Id, PublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_decide::{Confirmation, Draft, Outcome, SendKind, Signer, Stage};
use desktop_inbox::{Decisions, Detail, Failure, Inbox, ItemKey, List};
use p256::ecdsa::signature::hazmat::PrehashSigner;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::{Value, json};
use support::*;

fn queued() -> Value {
    json!({"kind": "queued", "attempts": 0, "nextAt": "2026-01-02T00:00:00Z"})
}

fn refused() -> Value {
    json!({"kind": "refused", "message": "no request waits"})
}

/// The inbox of one request, read with a log whose one entry for it is in `state`.
fn inbox_where(state: Option<Value>) -> Inbox {
    let entries: Vec<Value> = state
        .into_iter()
        .map(|state| {
            json!({
                "id": "d-1", "org": "acme", "team": "app", "kind": "answer", "target": "r-1",
                "text": "go", "decidedAt": "2026-01-02T00:00:00Z", "state": state,
            })
        })
        .collect();
    inbox_read(Ok(json!({ "entries": entries })))
}

fn inbox_read(log: desktop_client::Result<Value>) -> Inbox {
    let team = team("acme", "app", "Title", vec![]);
    let snapshot = read_with_log(me_for(std::slice::from_ref(&team)), vec![team], log).unwrap();
    complete(&Inbox::new(account()), snapshot)
}

fn key_of(inbox: &Inbox) -> ItemKey {
    inbox.visible().unwrap()[0].key.clone()
}

fn can_be_decided(inbox: &Inbox) -> bool {
    let Some(Detail::Request(detail)) = inbox.data().unwrap().detail(&key_of(inbox)) else {
        panic!("not a request");
    };
    detail.decidable().is_some()
}

fn opened(inbox: &Inbox) -> (Decisions, ItemKey) {
    let key = key_of(inbox);
    let Some(Detail::Request(detail)) = inbox.data().unwrap().detail(&key) else {
        panic!("not a request");
    };
    let decidable = detail.decidable().unwrap();
    (Decisions::default().opened(&key, decidable), key)
}

/// The box of `key` with a decision written, confirmed and signed.
fn signed(decisions: &Decisions, key: &ItemKey) -> Decisions {
    let signing_key = SigningKey::from_slice(&[7; 32]).unwrap();
    let point = signing_key.verifying_key().to_sec1_point(false);
    let public =
        PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
    let signer = Signer {
        account: Id::parse("alice").unwrap(),
        device: public.device_id(),
        key: public,
    };
    let written = Draft {
        text: "go".into(),
        ..Draft::default()
    };
    let mut request = None;
    let asked = decisions.step(key, |deciding| {
        let (deciding, asked) = deciding
            .edit(written)
            .send(
                SendKind::Decide,
                Confirmation::Skip,
                &signer,
                (
                    EnvelopeId::from_bytes([1; 16]),
                    "2026-11-24T12:00:00Z".to_owned(),
                ),
            )
            .ask_presence();
        request = asked;
        deciding
    });
    let signature: Signature = signing_key
        .sign_prehash(&request.expect("a prepared decision asks once").digest)
        .unwrap();
    asked.step(key, |deciding| {
        deciding.answered(Outcome::Signed(signature.to_bytes().to_vec()))
    })
}

fn sent(decisions: &Decisions, key: &ItemKey) -> Decisions {
    signed(decisions, key)
        .step(key, |deciding| deciding.sending().0)
        .step(key, |deciding| deciding.sent(Ok(())))
}

fn stage<'a>(decisions: &'a Decisions, key: &ItemKey) -> Option<&'a Stage> {
    decisions.get(key).map(|deciding| deciding.stage())
}

#[test]
fn a_request_with_a_decision_queued_at_the_node_is_not_decided_again() {
    assert!(!can_be_decided(&inbox_where(Some(queued()))));
    assert!(can_be_decided(&inbox_where(None)));
    assert!(can_be_decided(&inbox_where(Some(refused()))));
    assert!(can_be_decided(&inbox_where(Some(
        json!({"kind": "applied"})
    ))));
}

#[test]
fn a_read_that_finds_the_decision_queued_takes_the_box_away() {
    let (decisions, key) = opened(&inbox_where(None));
    let after = decisions.after_read(inbox_where(Some(queued())).data().unwrap());
    assert_eq!(stage(&after, &key), None);
    let after = sent(&decisions, &key).after_read(inbox_where(Some(queued())).data().unwrap());
    assert_eq!(stage(&after, &key), None);
}

#[test]
fn a_kept_decision_stays_while_the_node_holds_one_for_its_request() {
    let (decisions, key) = opened(&inbox_where(None));
    let kept = signed(&decisions, &key).unresolved();
    let after = kept.after_read(inbox_where(Some(queued())).data().unwrap());
    assert!(matches!(stage(&after, &key), Some(Stage::Kept(_))));
}

#[test]
fn a_sent_decision_the_team_refused_leaves_an_empty_box() {
    let (decisions, key) = opened(&inbox_where(None));
    let sent = sent(&decisions, &key);
    let after = sent.after_read(inbox_where(Some(refused())).data().unwrap());
    assert_eq!(
        stage(&after, &key),
        Some(&Stage::Reviewing { notice: None })
    );
    assert_eq!(after.get(&key).unwrap().draft(), &Draft::default());
    for state in [None, Some(json!({"kind": "delivered"}))] {
        let after = sent.after_read(inbox_where(state).data().unwrap());
        assert_eq!(stage(&after, &key), Some(&Stage::Sent));
    }
}

#[test]
fn what_is_written_stays_through_a_read_that_says_the_team_refused_an_earlier_one() {
    let (decisions, key) = opened(&inbox_where(Some(refused())));
    let written = Draft {
        text: "again".into(),
        ..Draft::default()
    };
    let decisions = decisions.step(&key, |deciding| deciding.edit(written.clone()));
    let after = decisions.after_read(inbox_where(Some(refused())).data().unwrap());
    assert_eq!(after.get(&key).unwrap().draft(), &written);
}

#[test]
fn a_log_that_cannot_be_read_is_told_above_the_requests_which_stay() {
    let inbox = inbox_read(Err(desktop_client::Error::Transport));
    assert!(can_be_decided(&inbox));
    let List::Read { failure, rows, .. } = inbox.list() else {
        panic!("the rows are there");
    };
    assert_eq!(
        failure,
        Some(Failure::from(desktop_client::Error::Transport))
    );
    assert_eq!(rows.len(), 1);
    let List::Read { failure, .. } = inbox_where(None).list() else {
        panic!("the rows are there");
    };
    assert_eq!(failure, None);
}

#[test]
fn a_judgement_queued_at_the_node_is_found_by_the_item_it_judges() {
    let inbox = |kind: &str| {
        let mut team = team("acme", "app", "Title", vec![]);
        team["view"]["requests"][0]["answerWith"] = json!({"kind": "judge", "target": "app#14"});
        let log = json!({"entries": [{
            "id": "d-1", "org": "acme", "team": "app", "kind": kind, "target": "app#14",
            "text": "go", "decidedAt": "2026-01-02T00:00:00Z", "state": queued(),
        }]});
        let snapshot =
            read_with_log(me_for(std::slice::from_ref(&team)), vec![team], Ok(log)).unwrap();
        complete(&Inbox::new(account()), snapshot)
    };
    assert!(!can_be_decided(&inbox("judge")));
    assert!(
        can_be_decided(&inbox("prioritize")),
        "a priority answers no request"
    );
}
