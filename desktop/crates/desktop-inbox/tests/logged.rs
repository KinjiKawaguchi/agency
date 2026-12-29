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

/// The id of the envelope `signed` makes, as the log writes it.
const SENT: &str = "01010101010101010101010101010101";

fn refused() -> Value {
    json!({"kind": "refused", "message": "no request waits"})
}

/// The log's entry for the request, of the envelope `id`.
fn entry(id: &str, choice: Option<&str>, state: Value) -> Value {
    let entry = json!({
        "id": id, "org": "acme", "team": "app", "kind": "answer", "target": "r-1",
        "text": "go", "decidedAt": "2026-01-02T00:00:00Z", "state": state,
    });
    match choice {
        Some(choice) => overlay(&entry, json!({ "choice": choice })),
        None => entry,
    }
}

/// The inbox of one request, read with a log whose one entry for it is in `state`: that of the envelope `signed` makes.
fn inbox_where(state: Option<Value>) -> Inbox {
    let entries: Vec<Value> = state
        .into_iter()
        .map(|state| entry(SENT, None, state))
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
    signed_as(decisions, key, SendKind::Decide)
}

/// The same, sent as `send` says.
fn signed_as(decisions: &Decisions, key: &ItemKey, send: SendKind) -> Decisions {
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
                send,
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
fn a_kept_decision_stays_while_the_node_holds_another_one_for_its_request() {
    let (decisions, key) = opened(&inbox_where(None));
    let kept = signed(&decisions, &key).unresolved();
    let other = "02020202020202020202020202020202";
    let held = inbox_read(Ok(json!({"entries": [entry(other, None, queued())]})));
    let after = kept.after_read(held.data().unwrap());
    assert!(matches!(stage(&after, &key), Some(Stage::Kept(_))));
    // The node holds this very envelope: it arrived, and there is nothing to send again.
    let after = kept.after_read(inbox_where(Some(queued())).data().unwrap());
    assert_eq!(stage(&after, &key), None);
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
        assert!(matches!(stage(&after, &key), Some(Stage::Sent { .. })));
    }
}

/// The same request with a rewritten explanation, and the log as `state` says.
fn inbox_rewritten(state: Value) -> Inbox {
    let mut team = team("acme", "app", "Title", vec![]);
    let request = overlay(
        &team["view"]["requests"][0],
        json!({"explanation": {"parts": [{"type": "source", "text": "Rewritten"}]}}),
    );
    team["view"]["requests"] = json!([request]);
    let log = Ok(json!({ "entries": [entry(SENT, None, state)] }));
    let snapshot = read_with_log(me_for(std::slice::from_ref(&team)), vec![team], log).unwrap();
    complete(&Inbox::new(account()), snapshot)
}

#[test]
fn a_refusal_from_the_log_does_not_read_a_rewritten_explanation_for_the_person() {
    let (decisions, key) = opened(&inbox_where(None));
    let sent = sent(&decisions, &key);
    let after = sent.after_read(inbox_rewritten(refused()).data().unwrap());
    assert_eq!(stage(&after, &key), Some(&Stage::Held));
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

#[test]
fn a_refusal_of_another_decision_leaves_a_sent_box_sent() {
    let (decisions, key) = opened(&inbox_where(None));
    let sent = sent(&decisions, &key);
    let other = inbox_read(Ok(json!({ "entries": [entry("d-9", None, refused())] })));
    let after = sent.after_read(other.data().unwrap());
    assert!(matches!(stage(&after, &key), Some(Stage::Sent { .. })));
    assert!(after.is_ahead_of_log(&key, other.data().unwrap()));
    // A log that holds the sent envelope is not behind the send; one that does not is, whether it tells of a refusal or
    // of nothing, and so is no log at all.
    let knows = inbox_read(Ok(json!({ "entries": [
        entry("d-9", None, refused()),
        entry(SENT, None, json!({"kind": "applied"})),
    ]})));
    assert!(!after.is_ahead_of_log(&key, knows.data().unwrap()));
    assert!(after.is_ahead_of_log(&key, inbox_where(None).data().unwrap()));
    let unread = inbox_read(Err(desktop_client::Error::Transport));
    assert!(after.is_ahead_of_log(&key, unread.data().unwrap()));
    assert!(!decisions.is_ahead_of_log(&key, other.data().unwrap()));
}

/// One request that lists an option, read with a log of these entries.
fn inbox_with_an_option(entries: Vec<Value>) -> Inbox {
    let mut team = team("acme", "app", "Title", vec![]);
    team["view"]["requests"][0]["options"] =
        json!([{"key": "a", "text": "Yes", "isRecommended": true}]);
    let snapshot = read_with_log(
        me_for(std::slice::from_ref(&team)),
        vec![team],
        Ok(json!({ "entries": entries })),
    )
    .unwrap();
    complete(&Inbox::new(account()), snapshot)
}

#[test]
fn a_comment_on_its_way_leaves_the_request_to_be_decided() {
    assert!(can_be_decided(&inbox_with_an_option(vec![entry(
        "d-1",
        None,
        queued()
    )])));
    assert!(!can_be_decided(&inbox_with_an_option(vec![entry(
        "d-1",
        Some("a"),
        queued()
    )])));
    // A comment sent after a decision hides neither.
    assert!(!can_be_decided(&inbox_with_an_option(vec![
        entry("d-2", None, queued()),
        entry("d-1", Some("a"), queued()),
    ])));
}

#[test]
fn a_log_that_fails_leaves_the_one_read_before_it() {
    let before = inbox_where(Some(queued()));
    let team = team("acme", "app", "Title", vec![]);
    let snapshot = read_with_log(
        me_for(std::slice::from_ref(&team)),
        vec![team],
        Err(desktop_client::Error::Transport),
    )
    .unwrap();
    let after = complete(&before, snapshot);
    assert!(!can_be_decided(&after));
    let List::Read { failure, .. } = after.list() else {
        panic!("the rows are there");
    };
    assert_eq!(
        failure,
        Some(Failure::from(desktop_client::Error::Transport))
    );
}

/// Two teams were read, then `web` cannot be, while the log says `state` of the request of `app`.
fn missed_a_team(before: Option<Value>, state: Value) -> Inbox {
    let app = team("acme", "app", "Title", vec![]);
    let web = team("acme", "web", "Other", vec![]);
    let me = me_for(&[app.clone(), web.clone()]);
    let log = |state: Value| Ok(json!({ "entries": [entry("d-1", None, state)] }));
    let both = read_with_log(
        me.clone(),
        vec![app.clone(), web],
        before.map_or(Ok(json!({"entries": []})), log),
    )
    .unwrap();
    let held = complete(&Inbox::new(account()), both);
    let missed = read_with_log(me, vec![app], log(state)).unwrap();
    complete(&held, missed)
}

fn app_can_be_decided(inbox: &Inbox) -> bool {
    let data = inbox.data().unwrap();
    let row = data
        .rows()
        .iter()
        .find(|row| matches!(&row.key, ItemKey::Request { team, .. } if team.team == "app"))
        .expect("the row of app stays");
    let Some(Detail::Request(detail)) = data.detail(&row.key) else {
        panic!("not a request");
    };
    detail.decidable().is_some()
}

#[test]
fn rows_kept_through_a_read_that_missed_a_team_are_told_of_its_log() {
    let applied = || json!({"kind": "applied"});
    assert!(!app_can_be_decided(&missed_a_team(None, queued())));
    assert!(app_can_be_decided(&missed_a_team(
        Some(queued()),
        refused()
    )));
    // Taken since the rows were read: they still list a request the team has its answer to.
    assert!(!app_can_be_decided(&missed_a_team(None, applied())));
    assert!(!app_can_be_decided(&missed_a_team(
        Some(queued()),
        applied()
    )));
    // Taken before they were read: the request waits again.
    assert!(app_can_be_decided(&missed_a_team(
        Some(applied()),
        applied()
    )));
}

#[test]
fn a_box_that_sent_a_comment_is_offered_again_whatever_the_log_holds() {
    let (decisions, key) = opened(&inbox_with_an_option(vec![]));
    let commented = signed_as(&decisions, &key, SendKind::Comment)
        .step(&key, |deciding| deciding.sending().0)
        .step(&key, |deciding| deciding.sent(Ok(())));
    assert!(matches!(
        stage(&commented, &key),
        Some(Stage::Sent {
            is_comment: true,
            ..
        })
    ));
    let unread = inbox_read(Err(desktop_client::Error::Transport));
    assert!(!commented.is_ahead_of_log(&key, unread.data().unwrap()));
    assert!(!commented.is_ahead_of_log(&key, inbox_where(None).data().unwrap()));
}
