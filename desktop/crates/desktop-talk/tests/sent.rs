//! A message the node took stays on the page until the conversation read holds its copy: which messages are still
//! waiting for theirs, in the order they were sent.
mod support;

use desktop_client::talk::MessageState;
use desktop_talk::{Draft, PostAnswer, Sending, SentMessage, SentMessages, Taken};
use proptest::prelude::*;
use support::{message, reply};

const AT: &str = "2026-12-08T09:00:00Z";

fn sent(id: &str) -> SentMessage {
    SentMessage {
        id: id.into(),
        at: AT.into(),
        text: format!("words of {id}"),
    }
}

fn ids(messages: &SentMessages) -> Vec<&str> {
    messages
        .as_slice()
        .iter()
        .map(|one| one.id.as_str())
        .collect()
}

#[test]
fn only_a_message_on_its_way_is_a_message_to_keep_and_it_carries_what_was_written() {
    let draft = Draft::check("Where are we on the sign-in page?").unwrap();
    let (asking, _) = Sending::new().begin(draft.clone(), "id-1".into(), AT.into());
    assert_eq!(asking.on_its_way(), None, "nothing is signed yet");
    let (posting, _) = asking.signed(b"signed".to_vec(), 5);
    assert_eq!(
        posting.on_its_way(),
        Some(SentMessage {
            id: "id-1".into(),
            at: AT.into(),
            text: "Where are we on the sign-in page?".into(),
        })
    );
    let failed = posting.posted(PostAnswer::Failed(desktop_talk::Unposted::Refused(None)));
    assert_eq!(failed.on_its_way(), None, "a refused message was not taken");
    let taken = posting.posted(PostAnswer::Taken(Taken::Queued));
    assert_eq!(taken.on_its_way(), None, "it is kept when the answer comes");
    assert_eq!(Sending::new().on_its_way(), None);
}

#[test]
fn a_message_is_awaited_until_the_entry_with_its_id_is_read_and_then_no_longer() {
    let kept = SentMessages::new().with(sent("m-1")).with(sent("m-2"));
    assert_eq!(ids(&kept), ["m-1", "m-2"]);
    assert!(!kept.is_empty());
    assert!(SentMessages::new().is_empty());
    let none = [reply("r-1", AT, &[])];
    assert_eq!(kept.awaiting(&none), kept);
    assert!(!kept.awaiting(&none).is_empty());
    let first = [message("m-1", AT, MessageState::Queued)];
    assert_eq!(ids(&kept.awaiting(&first)), ["m-2"]);
    let both = [
        message("m-2", AT, MessageState::Delivered),
        message("m-1", AT, MessageState::Queued),
    ];
    assert!(kept.awaiting(&both).is_empty());
}

#[test]
fn an_entry_of_another_kind_with_the_same_id_is_the_nodes_copy_too() {
    // The ids are made by the app and unique; any entry that carries one is what the node holds for it.
    let kept = SentMessages::new().with(sent("m-1"));
    assert!(kept.awaiting(&[reply("m-1", AT, &[])]).is_empty());
}

#[test]
fn a_message_is_kept_once() {
    let kept = SentMessages::new().with(sent("m-1"));
    assert_eq!(kept.with(sent("m-1")), kept);
}

proptest! {
    /// Whatever the node's entries hold, what is still awaited is exactly the messages whose ids no entry carries, in the
    /// order they were kept; nothing is awaited twice and nothing is added by a read.
    #[test]
    fn what_is_awaited_is_what_the_entries_do_not_hold_in_the_order_kept(
        kept in proptest::collection::vec(0..12u8, 0..10),
        held in proptest::collection::vec(0..12u8, 0..10),
    ) {
        let messages = kept
            .iter()
            .fold(SentMessages::new(), |all, id| all.with(sent(&format!("m-{id}"))));
        let entries: Vec<_> = held
            .iter()
            .map(|id| message(&format!("m-{id}"), AT, MessageState::Queued))
            .collect();
        let awaiting = messages.awaiting(&entries);
        let mut first_seen: Vec<u8> = Vec::new();
        for id in &kept {
            if !first_seen.contains(id) {
                first_seen.push(*id);
            }
        }
        let expected: Vec<String> = first_seen
            .iter()
            .filter(|id| !held.contains(id))
            .map(|id| format!("m-{id}"))
            .collect();
        prop_assert_eq!(ids(&awaiting), expected.iter().map(String::as_str).collect::<Vec<_>>());
        prop_assert_eq!(awaiting.awaiting(&entries), awaiting);
    }
}
