//! The answers to one request reach the team in the order the node kept them: an answer waits while an earlier one is
//! still to be delivered, and only then.
use super::*;

fn texts_applied(memory: &Arc<Mutex<MemoryRuntimeState>>) -> Vec<String> {
    let state = memory.lock().unwrap();
    state
        .applied
        .iter()
        .map(|one| one.payload.text.clone())
        .collect()
}

#[tokio::test]
async fn a_retried_answer_and_a_later_one_go_in_the_order_they_were_kept() {
    let (alice, runtime, memory, key) = with_runtime().await;
    runtime
        .next
        .lock()
        .unwrap()
        .push_back(failure(503, "not now"));
    let first = answer_with_id(&alice, &key, 0x71, "r-1", "first");
    assert_eq!(send(&alice, &first).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 1, "the first waits for its next try");

    let second = answer_with_id(&alice, &key, 0x72, "r-1", "second");
    assert_eq!(send(&alice, &second).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(runtime.decides(), 1, "the second waits behind it");
    alice.clock.advance(Duration::seconds(10));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(texts_applied(&memory), ["first", "second"]);
}

#[tokio::test]
async fn two_answers_kept_in_one_second_go_in_the_order_they_were_kept() {
    let (alice, _, memory, key) = with_runtime().await;
    // The clock stands still, and the first has the greater id.
    let first = answer_with_id(&alice, &key, 0x82, "r-1", "first");
    let second = answer_with_id(&alice, &key, 0x81, "r-1", "second");
    assert_eq!(send(&alice, &first).await.0, 202);
    assert_eq!(send(&alice, &second).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(texts_applied(&memory), ["first", "second"]);
}

#[tokio::test]
async fn an_answer_refused_for_good_holds_back_none() {
    let (alice, runtime, memory, key) = with_runtime().await;
    runtime.next.lock().unwrap().push_back(failure(400, "no"));
    let first = answer_with_id(&alice, &key, 0x91, "r-1", "first");
    let second = answer_with_id(&alice, &key, 0x92, "r-1", "second");
    assert_eq!(send(&alice, &first).await.0, 202);
    assert_eq!(send(&alice, &second).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(texts_applied(&memory), ["second"]);
}

#[tokio::test]
async fn an_answer_to_another_request_is_not_held() {
    let (alice, runtime, memory, key) = with_runtime().await;
    let another = ("r-2".into(), "Another?".into());
    memory.lock().unwrap().requests.push(another);
    runtime
        .next
        .lock()
        .unwrap()
        .push_back(failure(503, "not now"));
    let first = answer_with_id(&alice, &key, 0xa1, "r-1", "first");
    assert_eq!(send(&alice, &first).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    let other = answer_with_id(&alice, &key, 0xa2, "r-2", "other");
    assert_eq!(send(&alice, &other).await.0, 202);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(texts_applied(&memory), ["other"]);
}
