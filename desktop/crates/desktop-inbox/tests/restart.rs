//! The envelopes kept from before a restart: which still wait, and which request's box each comes back to.
mod support;

use agency_proto::{Envelope, EnvelopeId, Signed};
use desktop_client::decision_log::DecisionLog;
use desktop_decide::{KeptStore, NotWritten, Stage};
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

#[test]
fn an_envelope_of_another_kind_or_team_answers_no_request() {
    let inbox = inbox_read(Ok(json!({"entries": []})));
    for (field, value) in [("kind", "judge"), ("org", "other"), ("team", "web")] {
        let mut body = serde_json::to_value(document("2026-01-09T00:00:00Z", "r-1")).unwrap();
        body["body"][field] = value.into();
        let other = serde_json::from_value(body).unwrap();
        let restored = Decisions::default().restored(&[other], inbox.data().unwrap());
        assert!(restored.is_empty(), "{field}");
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
    assert!(
        !matches!(stage(&after, &key), Some(Stage::Kept(_))),
        "the node has it: nothing to send again"
    );
    let refusal = inbox_read(Ok(json!({"entries": [entry(refused())]})));
    let after = kept.after_read(refusal.data().unwrap());
    assert!(matches!(stage(&after, &key), Some(Stage::Reviewing { .. })));
    assert_eq!(after.get(&key).unwrap().draft().text, "go");
}
