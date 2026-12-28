//! The box once another key signs in it: what the key before was asked to sign is not posted, and a message it signed before goes
//! again only where the org still lists it.
use super::*;
use desktop_decide::{ListedOrg, Listing};

/// The key made of `byte`, which signs for real.
fn signing_with(byte: u8) -> TalkSigning {
    let key = SigningKey::from_slice(&[byte; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    let public =
        PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
    let provider = Arc::new(Mutex::new(FakeKey {
        key,
        answer: None,
        asked: Vec::new(),
        takes: 0,
    }));
    let alice = Id::parse("alice").unwrap();
    TalkSigning::Ready(Box::new(
        TalkReady::new(alice, public.device_id(), public, provider).unwrap(),
    ))
}

/// The node's list, where `org` alone has a device, the one of the first key.
fn listed_in(org: &str) -> Listing {
    Listing {
        orgs: vec![ListedOrg {
            org: Id::parse(org).unwrap(),
            keys: vec![public_key()],
            labels: Vec::new(),
        }],
        ..Listing::default()
    }
}

#[gpui::test]
fn a_signature_that_comes_after_another_key_took_over_is_not_posted(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.write("hello");
    box_.view.update_in(box_.visual, |view, window, cx| {
        view.press_send(window, cx);
        view.set_signing(view.signing.clone(), view.post.clone(), cx);
        assert!(view.sending.is_signing(), "the same key goes on");
        view.set_signing(signing_with(7), view.post.clone(), cx);
        assert!(!view.sending.is_signing());
    });
    box_.visual.run_until_parked();
    assert!(box_.posted().is_empty());
    assert!(box_.sending().failure().is_none());
    assert_eq!(box_.field(), "hello");
    box_.click("composer-send");
    assert_eq!(box_.posted().len(), 1);
    assert_eq!(box_.field(), "");
}

/// The press and the keys that send both leave the message where the org no longer lists the key that signed it.
#[gpui::test]
fn a_message_of_an_earlier_key_goes_again_only_to_an_org_that_lists_that_key(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, vec![Err(Error::Transport), QUEUED], true, None);
    box_.write("hello");
    box_.click("composer-send");
    assert!(box_.sending().can_retry(), "the node did not answer");
    box_.view.update(box_.visual, |view, cx| {
        view.set_signing(signing_with(7), view.post.clone(), cx);
    });
    for listing in [None, Some(listed_in("lab"))] {
        let is_listing_read = listing.is_some();
        if let Some(listing) = listing {
            box_.view.update(box_.visual, |view, cx| {
                view.resend_where_listed(&listing, cx);
            });
        }
        box_.view.update_in(box_.visual, |view, window, cx| {
            assert_eq!(view.is_ended(), is_listing_read);
            view.press_send_again(window, cx);
            view.on_send_key(window, cx);
        });
        box_.visual.run_until_parked();
        assert_eq!(box_.posted().len(), 1);
        assert!(box_.sending().can_retry(), "the message stays in the box");
        assert_eq!(box_.field(), "hello");
    }
    box_.view.update(box_.visual, |view, cx| {
        view.resend_where_listed(&listed_in("acme"), cx);
        view.set_signing(signing_with(8), view.post.clone(), cx);
    });
    box_.view.update_in(box_.visual, |view, window, cx| {
        view.press_send_again(window, cx);
    });
    box_.visual.run_until_parked();
    assert_eq!(
        box_.posted().len(),
        1,
        "the list was the one of the key before"
    );
    box_.view.update(box_.visual, |view, cx| {
        view.resend_where_listed(&listed_in("acme"), cx);
        assert!(!view.is_ended());
    });
    box_.click("composer-send-again");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_eq!(posted[0], posted[1]);
    assert_eq!(box_.asked(), 1);
}

/// The box of a message with no answer that the key of the app may not send again: the org lists it alone.
fn with_a_message_that_ended(cx: &mut TestAppContext) -> Rig<'_> {
    let mut box_ = rig(cx, vec![Err(Error::Transport), QUEUED], true, None);
    box_.write("hello");
    box_.click("composer-send");
    assert!(!box_.is_drawn("composer-ended"), "it can be sent again");
    box_.view.update(box_.visual, |view, cx| {
        view.set_signing(signing_with(7), view.post.clone(), cx);
        view.resend_where_listed(&listed_in("lab"), cx);
    });
    box_
}

#[gpui::test]
fn a_message_that_cannot_go_again_says_so_with_the_reason_behind_the_mark(cx: &mut TestAppContext) {
    let mut box_ = with_a_message_that_ended(cx);
    assert!(box_.is_drawn("composer-ended") && box_.is_drawn("composer-why"));
    assert!(box_.is_drawn("composer-write-again"));
    assert!(!box_.is_drawn("composer-ended-why"), "it is behind the ⓘ");
    box_.click("composer-why");
    assert!(box_.is_drawn("composer-ended-why"));
    box_.click("composer-why");
    assert!(!box_.view.read_with(box_.visual, |view, _| view.is_why_open));
    assert_eq!(box_.posted().len(), 1, "reading the reason sends nothing");
    assert!(box_.sending().can_retry());
}

#[gpui::test]
fn writing_a_message_that_ended_again_keeps_its_words_and_sends_nothing_by_itself(
    cx: &mut TestAppContext,
) {
    let mut box_ = with_a_message_that_ended(cx);
    box_.click("composer-why");
    box_.click("composer-write-again");
    assert_eq!(box_.field(), "hello");
    assert!(!box_.sending().can_retry());
    let (is_ended, is_why_open) = box_
        .view
        .read_with(box_.visual, |view, _| (view.is_ended(), view.is_why_open));
    assert!(!is_ended && !is_why_open);
    assert_eq!((box_.asked(), box_.posted().len()), (1, 1));
    box_.click("composer-send");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_ne!(
        input_of(&posted[0]).message.body.id,
        input_of(&posted[1]).message.body.id,
        "another message, which the person sent"
    );
}

/// An app that cannot sign says that, and not that the message ended: nothing says which key signs next.
#[gpui::test]
fn a_box_with_no_key_does_not_say_that_its_message_ended(cx: &mut TestAppContext) {
    let mut box_ = with_a_message_that_ended(cx);
    let is_ended = box_.view.update(box_.visual, |view, cx| {
        view.set_signing(TalkSigning::NotAdded, view.post.clone(), cx);
        view.resend_where_listed(&listed_in("lab"), cx);
        view.is_ended()
    });
    assert!(!is_ended);
    assert!(box_.is_drawn("composer-not-added"));
    assert!(box_.sending().can_retry());
}
