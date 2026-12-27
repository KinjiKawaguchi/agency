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
        if let Some(listing) = listing {
            box_.view.update(box_.visual, |view, _| {
                view.resend_where_listed(&listing);
            });
        }
        box_.click("composer-send-again");
        box_.view.update_in(box_.visual, |view, window, cx| {
            view.on_send_key(window, cx);
        });
        box_.visual.run_until_parked();
        assert_eq!(box_.posted().len(), 1);
        assert!(box_.sending().can_retry(), "the message stays in the box");
        assert_eq!(box_.field(), "hello");
    }
    box_.view.update(box_.visual, |view, cx| {
        view.resend_where_listed(&listed_in("acme"));
        view.set_signing(signing_with(8), view.post.clone(), cx);
    });
    box_.click("composer-send-again");
    assert_eq!(
        box_.posted().len(),
        1,
        "the list was the one of the key before"
    );
    box_.view.update(box_.visual, |view, _| {
        view.resend_where_listed(&listed_in("acme"));
    });
    box_.click("composer-send-again");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_eq!(posted[0], posted[1]);
    assert_eq!(box_.asked(), 1);
}
