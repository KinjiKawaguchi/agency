//! A decision whose call to the team's runtime got no answer: the runtime may have carried it out all the same. The node
//! looks for it in the team's view, hands it over again when it is not there, and never tells it as refused from then on.
mod common;

use agency_core::decisions::Accepted;
use agency_core::outbox::deliver_due;
use agency_core::ErrorKind;
use agency_proto::client::DecisionState;
use agency_proto::clock::Duration;
use agency_proto::{AccountKey, Device, DeviceOp, EnvelopeKind};
use common::harness_runtime::{
    device_change, here, kept_by, of_each_other_kind, phone_of_bob, signed, state_at,
    tried_for_minutes, words, Call, COME_AGAIN, NOT_KNOWN,
};
use common::{for_bob, joined_bob};
use serde_json::json;

#[tokio::test]
async fn a_reply_that_took_effect_is_found_right_after_the_call_without_an_answer() {
    let here = here(&[Call::Silent]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Duplicate));
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

/// The decision record has one line for it, with the time the request was raised, as for one that was answered at once.
#[tokio::test]
async fn a_reply_that_was_found_is_in_the_decision_record_once() {
    let here = here(&[Call::Silent]).await;
    let reply = here.reply();
    here.tried(&reply).await.unwrap();
    here.tried(&reply).await.unwrap();
    let dir = here.alice.data_dir().join("audit/acme/app");
    let lines: Vec<serde_json::Value> = std::fs::read_dir(dir)
        .unwrap()
        .flat_map(|file| {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            text.lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["id"], json!(reply.body.id));
}

/// The harness would write the same words again, since they are no longer the last ones.
#[tokio::test]
async fn words_stand_there_once_when_the_team_replied_before_the_next_try() {
    for restarts in [false, true] {
        let mut here = here(&[Call::Silent]).await;
        let reply = here.reply();
        here.looks_fail(true);
        assert_eq!(here.tried(&reply).await, COME_AGAIN);
        here.looks_fail(false);
        here.harness.agent_replies();
        if restarts {
            here.alice.restart().await;
        }
        assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
        assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
    }
}

#[tokio::test]
async fn a_reply_that_lands_late_is_found_before_the_next_try() {
    let here = here(&[Call::Late]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.harness.land();
    here.harness.agent_replies();
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

/// What a runtime without ids has to do: the very same answer again, with nothing after it, changes nothing.
#[tokio::test]
async fn a_reply_that_lands_between_the_look_and_the_next_call_stands_there_once() {
    let here = here(&[Call::Late, Call::LandsFirst]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (2, 1));
}

/// Words that say the same were there before this reply was made: they are not taken for it.
#[tokio::test]
async fn a_reply_that_never_arrived_is_handed_over_again() {
    for were_said_before in [false, true] {
        let here = here(&[Call::Late, Call::Down]).await;
        let reply = here.reply();
        if were_said_before {
            let by = Some(here.alice.node.account());
            here.harness
                .says("owner", by, &reply.body.payload, here.harness.now());
            here.harness.agent_replies();
        }
        assert_eq!(here.tried(&reply).await, COME_AGAIN);
        assert_eq!(here.tried(&reply).await, COME_AGAIN);
        assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
        let times = 1 + usize::from(were_said_before);
        assert_eq!((here.harness.calls(), here.harness.times()), (3, times));
    }
}

/// The words may stand there already, and the harness would write them again after the team's reply.
#[tokio::test]
async fn a_reply_is_not_handed_over_again_while_the_view_does_not_come() {
    let here = here(&[Call::Late]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.looks_fail(true);
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    assert_eq!(here.harness.calls(), 1);
    here.looks_fail(false);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!(here.harness.calls(), 2);
}

/// Its request is gone, so a later try is refused; whether the first call did that, nobody can know.
#[tokio::test]
async fn a_judgement_that_cleared_the_block_is_not_told_as_refused() {
    let here = here(&[Call::Silent]).await;
    let judgement = here.judgement();
    assert_eq!(here.tried(&judgement).await, COME_AGAIN);
    assert_eq!(here.tried(&judgement).await, NOT_KNOWN);
    assert_eq!(here.tried(&judgement).await, NOT_KNOWN);
    assert_eq!(here.harness.calls(), 1);
}

#[tokio::test]
async fn a_judgement_whose_block_still_waits_is_handed_over_again() {
    let here = here(&[Call::Late]).await;
    let judgement = here.judgement();
    assert_eq!(here.tried(&judgement).await, COME_AGAIN);
    assert_eq!(here.tried(&judgement).await, Ok(Accepted::Applied));
    assert_eq!(here.harness.calls(), 2);
}

#[tokio::test]
async fn a_refusal_after_a_call_without_an_answer_is_never_told_as_one() {
    for restarts in [false, true] {
        let mut here = here(&[Call::Late, Call::Down, Call::Refuses(400)]).await;
        let reply = here.reply();
        for _ in 0..2 {
            assert_eq!(here.tried(&reply).await, COME_AGAIN);
            if restarts {
                here.alice.restart().await;
            }
        }
        assert_eq!(here.tried(&reply).await, NOT_KNOWN);
        assert_eq!(here.tried(&reply).await, NOT_KNOWN);
        assert_eq!(here.harness.calls(), 3, "it is not handed over again");
    }
}

/// The runtime refuses a second call of what the first one did, and the view shows that it did.
#[tokio::test]
async fn a_refusal_of_what_took_effect_is_told_as_delivered() {
    let here = here(&[Call::Late, Call::LandsAndRefuses]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!(here.harness.times(), 1);
}

/// A runtime that said it cannot act did not act.
#[tokio::test]
async fn a_refusal_after_a_runtime_that_was_down_is_told_as_one() {
    let here = here(&[Call::Down, Call::Refuses(400)]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    let refused = Err((ErrorKind::BadRequest, None));
    assert_eq!(here.tried(&reply).await, refused);
}

#[tokio::test]
async fn a_reply_the_runtime_had_when_the_node_stopped_is_delivered() {
    let mut here = here(&[Call::Hangs]).await;
    let reply = here.reply();
    here.stopped(&reply).await;
    here.harness.agent_replies();
    here.looks_fail(true);
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.looks_fail(false);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

#[tokio::test]
async fn a_reply_that_is_not_there_after_a_stop_is_not_handed_over_again() {
    let mut here = here(&[Call::HangsIdle]).await;
    let reply = here.reply();
    here.stopped(&reply).await;
    for _ in 0..2 {
        assert_eq!(here.tried(&reply).await, NOT_KNOWN);
    }
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 0));
}

/// The first call lands during the second, in which the node stops: it is looked for since the first.
#[tokio::test]
async fn a_reply_of_an_earlier_call_is_found_after_a_stop_in_a_later_one() {
    let mut here = here(&[Call::Late, Call::LandsAndHangs]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.stopped(&reply).await;
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (2, 1));
}

/// The runtime does each of these once for its id, however often it is called.
#[tokio::test]
async fn a_ticket_and_a_task_s_change_are_handed_over_again_after_no_answer_and_after_a_stop() {
    for kind in 1..4 {
        let mut here = here(&[Call::Silent, Call::HangsIdle]).await;
        let signed = of_each_other_kind(&here).swap_remove(kind);
        assert_eq!(here.tried(&signed).await, COME_AGAIN);
        here.stopped(&signed).await;
        assert_eq!(here.tried(&signed).await, Ok(Accepted::Applied));
        assert_eq!(here.tried(&signed).await, Ok(Accepted::Duplicate));
        assert_eq!(here.harness.calls(), 3);
    }
}

/// The runtime is given no id with a priority: one handed over again after a stop would write over what somebody set on
/// the board since.
#[tokio::test]
async fn a_priority_is_handed_over_again_after_no_answer_and_not_after_a_stop() {
    let mut here = here(&[Call::Silent, Call::HangsIdle]).await;
    let signed = of_each_other_kind(&here).swap_remove(0);
    assert_eq!(here.tried(&signed).await, COME_AGAIN);
    here.stopped(&signed).await;
    for _ in 0..2 {
        assert_eq!(here.tried(&signed).await, NOT_KNOWN);
    }
    assert_eq!(here.harness.calls(), 2, "the runtime is not asked again");
}

#[tokio::test]
async fn no_other_decision_is_told_as_refused_after_a_call_without_an_answer() {
    for kind in 0..4 {
        let here = here(&[Call::Silent, Call::Refuses(400)]).await;
        let signed = of_each_other_kind(&here).swap_remove(kind);
        assert_eq!(here.tried(&signed).await, COME_AGAIN);
        assert_eq!(here.tried(&signed).await, NOT_KNOWN);
    }
}

#[tokio::test]
async fn the_person_on_another_node_is_told_what_was_found() {
    let here = here(&[Call::Late]).await;
    let bob = joined_bob(&here.alice).await;
    for_bob(&here.alice, &here.memory, "r-1");
    let key = phone_of_bob(&here.alice, &bob).await;
    agency_core::views::refresh(&bob.node).await.unwrap();
    let reply = signed(&bob, &key, EnvelopeKind::Answer, "r-1", words("Both"));
    kept_by(&bob, &reply).await;
    deliver_due(&bob.node).await.unwrap();
    assert!(!matches!(state_at(&bob), DecisionState::Refused { .. }));
    here.harness.land();
    here.harness.agent_replies();
    for node in [&here.alice, &bob] {
        node.clock.advance(Duration::minutes(2));
    }
    deliver_due(&bob.node).await.unwrap();
    assert!(bob.node.store().pending_parcels().unwrap().is_empty());
    let state = state_at(&bob);
    assert!(!matches!(state, DecisionState::Refused { .. }), "{state:?}");
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

#[tokio::test]
async fn the_person_on_this_node_is_told_that_it_is_not_known() {
    let here = here(&[Call::Silent]).await;
    kept_by(&here.alice, &here.judgement()).await;
    tried_for_minutes(&here.alice, &[&here.alice]).await;
    let state = state_at(&here.alice);
    let DecisionState::Refused { code, .. } = &state else {
        panic!("{state:?}");
    };
    assert_eq!(code.as_deref(), Some("envelopeCutShort"));
}

/// This node refuses the next try before it reads what became of the first: the device is no longer its person's.
#[tokio::test]
async fn a_try_that_is_refused_for_its_device_does_not_say_that_the_first_did_nothing() {
    let mut here = here(&[Call::Silent]).await;
    let phone = std::mem::replace(&mut here.key, AccountKey::generate());
    let (laptop, now) = (here.key.public(), here.harness.now());
    let device = Box::new(Device::new(
        laptop.device_id(),
        "Laptop".into(),
        laptop.clone(),
        now,
    ));
    device_change(&here, &phone, DeviceOp::Add { device }).await;
    kept_by(&here.alice, &of_each_other_kind(&here).swap_remove(0)).await;
    deliver_due(&here.alice.node).await.unwrap();
    assert_eq!(here.harness.calls(), 1);
    let device = laptop.device_id();
    device_change(&here, &phone, DeviceOp::Remove { device }).await;
    tried_for_minutes(&here.alice, &[&here.alice]).await;
    assert_eq!(here.harness.calls(), 1, "the runtime is not asked again");
    let state = state_at(&here.alice);
    let DecisionState::Refused { code, .. } = &state else {
        panic!("{state:?}");
    };
    assert_eq!(code.as_deref(), Some("envelopeCutShort"));
}
