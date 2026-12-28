//! The envelopes kept from before a restart: which still wait, and which request's box each comes back to.
mod support;

use agency_proto::{Envelope, EnvelopeId, Signed};
use desktop_client::decision_log::DecisionLog;
use desktop_decide::{Draft, KeptStore, NotWritten, SendFailure, Stage};
use desktop_inbox::{Decisions, Inbox, ItemKey, unsettled};
use serde_json::{Value, json};
use std::sync::Mutex;
use support::*;

/// 2026-01-09T00:00:00Z.
const NOW_MILLIS: i64 = 1_767_916_800_000;
const ID: &str = "01010101010101010101010101010101";

fn document(at: &str, target: &str) -> Signed<Envelope> {
    serde_json::from_value(json!({
        "body": {
            "id": ID, "kind": "answer", "org": "acme", "team": "app", "target": target,
            "payload": {"text": "go"}, "account": "alice", "at": at,
        },
        "signer": "d-0000000000000000",
        "signature": "AAAA",
    }))
    .unwrap()
}

#[derive(Default)]
struct Store(Mutex<Vec<Signed<Envelope>>>);

impl KeptStore for Store {
    fn load(&self) -> Vec<Signed<Envelope>> {
        self.0.lock().unwrap().clone()
    }

    fn keep(&self, document: &Signed<Envelope>) -> Result<(), NotWritten> {
        self.0.lock().unwrap().push(document.clone());
        Ok(())
    }

    fn forget(&self, id: &EnvelopeId) -> Result<(), NotWritten> {
        self.0.lock().unwrap().retain(|kept| kept.body.id != *id);
        Ok(())
    }
}

fn log(entries: Vec<Value>) -> DecisionLog {
    serde_json::from_value(json!({ "entries": entries })).unwrap()
}

fn entry(state: Value) -> Value {
    json!({
        "id": ID, "org": "acme", "team": "app", "kind": "answer", "target": "r-1",
        "text": "go", "decidedAt": "2026-01-02T00:00:00Z", "state": state,
    })
}

fn queued() -> Value {
    json!({"kind": "queued", "attempts": 0, "nextAt": "2026-01-02T00:00:00Z"})
}

fn refused() -> Value {
    json!({"kind": "refused", "message": "no request waits"})
}

fn inbox_read(log: desktop_client::Result<Value>) -> Inbox {
    let team = team("acme", "app", "Title", vec![]);
    let snapshot = read_with_log(me_for(std::slice::from_ref(&team)), vec![team], log).unwrap();
    complete(&Inbox::new(account()), snapshot)
}

fn key_of(inbox: &Inbox) -> ItemKey {
    inbox.visible().unwrap()[0].key.clone()
}

fn stage<'a>(decisions: &'a Decisions, key: &ItemKey) -> Option<&'a Stage> {
    decisions.get(key).map(|deciding| deciding.stage())
}

#[test]
fn an_envelope_waits_until_the_log_knows_it_or_no_node_would_take_it() {
    let empty = log(vec![]);
    let cases = [
        (document("2026-01-09T00:00:00Z", "r-1"), Some(&empty), true),
        (document("2026-01-09T00:00:00Z", "r-1"), None, true),
        (document("2026-01-02T00:00:00Z", "r-1"), None, true),
        (document("2026-01-01T23:00:00Z", "r-1"), None, false),
        (document("2026-01-09T01:00:00Z", "r-1"), None, true),
    ];
    for (document, log, is_waiting) in cases {
        let store = Store::default();
        store.keep(&document).unwrap();
        let at = document.body.at.clone();
        let waiting = unsettled(&store, log, NOW_MILLIS);
        assert_eq!(!waiting.is_empty(), is_waiting, "{at}");
        assert_eq!(!store.load().is_empty(), is_waiting, "{at}");
    }
    for state in [queued(), refused(), json!({"kind": "applied"})] {
        let store = Store::default();
        store
            .keep(&document("2026-01-09T00:00:00Z", "r-1"))
            .unwrap();
        let known = log(vec![entry(state)]);
        assert!(unsettled(&store, Some(&known), NOW_MILLIS).is_empty());
        assert!(store.load().is_empty());
    }
}

#[test]
fn a_listed_request_gets_its_kept_decision_back_in_its_box() {
    let inbox = inbox_read(Ok(json!({"entries": []})));
    let data = inbox.data().unwrap();
    let key = key_of(&inbox);
    let kept = document("2026-01-09T00:00:00Z", "r-1");
    let restored = Decisions::default().restored(std::slice::from_ref(&kept), data);
    assert_eq!(stage(&restored, &key), Some(&Stage::Kept(kept.clone())));
    // A box that is there is left as it is.
    let opened = restored.restored(&[document("2026-01-08T00:00:00Z", "r-1")], data);
    assert_eq!(stage(&opened, &key), Some(&Stage::Kept(kept)));
    // Another target answers no request listed.
    let none = Decisions::default().restored(&[document("2026-01-09T00:00:00Z", "r-9")], data);
    assert!(none.is_empty());
}

/// The person gave the kept decision up, and its file is still there: neither this inbox nor the next one of the account takes it back.
#[test]
fn a_decision_given_up_takes_no_box_again() {
    let inbox = inbox_read(Ok(json!({"entries": []})));
    let data = inbox.data().unwrap();
    let key = key_of(&inbox);
    let kept = document("2026-01-09T00:00:00Z", "r-1");
    let restored = Decisions::default().restored(std::slice::from_ref(&kept), data);
    let (open, given_up) = restored.giving_up(&key);
    assert_eq!(given_up.as_ref(), Some(&kept.body.id));
    assert_eq!(open.given_up(), std::slice::from_ref(&kept.body.id));
    assert!(matches!(stage(&open, &key), Some(Stage::Reviewing { .. })));
    let (same, none) = open.giving_up(&key);
    assert_eq!(none, None, "nothing is kept any more");
    assert_eq!(same.given_up().len(), 1);
    for decisions in [open.after_read(data), open.unresolved()] {
        let read = decisions.restored(std::slice::from_ref(&kept), data);
        assert!(!matches!(stage(&read, &key), Some(Stage::Kept(_))));
    }
    // Another envelope for the same request is not the one given up.
    let mut body = serde_json::to_value(&kept).unwrap();
    body["body"]["id"] = "f".repeat(32).into();
    let another: Signed<Envelope> = serde_json::from_value(body).unwrap();
    let read = open.restored(std::slice::from_ref(&another), data);
    assert_eq!(stage(&read, &key), Some(&Stage::Kept(another)));
}

/// Another process of the app, or a read that could not open the folder at first: the box was opened before the
/// envelope on disk was seen.
#[test]
fn an_open_box_with_nothing_signed_gives_way_to_the_kept_decision() {
    let inbox = inbox_read(Ok(json!({"entries": []})));
    let data = inbox.data().unwrap();
    let key = key_of(&inbox);
    let Some(desktop_inbox::Detail::Request(detail)) = data.detail(&key) else {
        panic!("not a request");
    };
    let opened = Decisions::default().opened(&key, detail.decidable().unwrap());
    let kept = document("2026-01-09T00:00:00Z", "r-1");
    let restored = opened.restored(std::slice::from_ref(&kept), data);
    assert_eq!(stage(&restored, &key), Some(&Stage::Kept(kept)));
}

#[test]
fn a_box_whose_decision_was_sent_is_left_as_it_is() {
    let inbox = inbox_read(Ok(json!({"entries": []})));
    let key = key_of(&inbox);
    let mut body = serde_json::to_value(document("2026-01-09T00:00:00Z", "r-1")).unwrap();
    body["body"]["payload"]["choice"] = "ship".into();
    let decision: Signed<Envelope> = serde_json::from_value(body).unwrap();
    let kept =
        Decisions::default().restored(std::slice::from_ref(&decision), inbox.data().unwrap());
    let sent = kept.step(&key, |deciding| deciding.sending().0.sent(Ok(())));
    let before = stage(&sent, &key).cloned();
    assert!(matches!(
        before,
        Some(Stage::Sent {
            is_comment: false,
            ..
        })
    ));
    let after = sent.restored(&[decision], inbox.data().unwrap());
    assert_eq!(stage(&after, &key), before.as_ref());
}

/// What was typed in the box before the kept decision took it is not lost.
#[test]
fn what_was_written_in_an_open_box_comes_back_when_the_kept_decision_is_answered() {
    let inbox = inbox_read(Ok(json!({"entries": []})));
    let data = inbox.data().unwrap();
    let key = key_of(&inbox);
    let Some(desktop_inbox::Detail::Request(detail)) = data.detail(&key) else {
        panic!("not a request");
    };
    let more = Draft {
        choice: None,
        text: "More.".to_owned(),
    };
    let written = Decisions::default()
        .opened(&key, detail.decidable().unwrap())
        .step(&key, |deciding| deciding.edit(more));
    let restored = written.restored(&[document("2026-01-09T00:00:00Z", "r-1")], data);
    let words = |decisions: &Decisions| decisions.get(&key).unwrap().draft().text.clone();
    assert_eq!(words(&restored), "go");
    let answered = |result| restored.step(&key, |deciding| deciding.sending().0.sent(result));
    assert_eq!(words(&answered(Err(SendFailure::Refused))), "go\n\nMore.");
    let sent = answered(Ok(()));
    assert_eq!(words(&sent), "More.");
    // Refused later, as the log says: the box is open again and keeps them.
    let refusal = inbox_read(Ok(json!({"entries": [entry(refused())]})));
    let after = sent.after_read(refusal.data().unwrap());
    assert!(matches!(stage(&after, &key), Some(Stage::Reviewing { .. })));
    assert_eq!(words(&after), "More.");
}

#[test]
fn an_envelope_of_another_kind_or_team_answers_no_request() {
    let inbox = inbox_read(Ok(json!({"entries": []})));
    for (field, value) in [("kind", "judge"), ("org", "other"), ("team", "web")] {
        let mut body = serde_json::to_value(document("2026-01-09T00:00:00Z", "r-1")).unwrap();
        body["body"][field] = value.into();
        let other = serde_json::from_value(body).unwrap();
        let restored = Decisions::default().restored(&[other], inbox.data().unwrap());
        assert_eq!(stage(&restored, &key_of(&inbox)), None, "{field}");
    }
}

#[test]
fn a_kept_box_takes_the_answer_the_log_has_for_its_envelope() {
    let before = inbox_read(Ok(json!({"entries": []})));
    let key = key_of(&before);
    let kept = Decisions::default().restored(
        &[document("2026-01-09T00:00:00Z", "r-1")],
        before.data().unwrap(),
    );
    assert!(matches!(
        stage(&kept.after_read(before.data().unwrap()), &key),
        Some(Stage::Kept(_))
    ));
    let taken = inbox_read(Ok(json!({"entries": [entry(queued())]})));
    let after = kept.after_read(taken.data().unwrap());
    // The node has it: nothing to send again.
    assert!(!matches!(stage(&after, &key), Some(Stage::Kept(_))));
    let refusal = inbox_read(Ok(json!({"entries": [entry(refused())]})));
    let after = kept.after_read(refusal.data().unwrap());
    assert!(matches!(stage(&after, &key), Some(Stage::Reviewing { .. })));
    assert_eq!(after.get(&key).unwrap().draft().text, "go");
}
