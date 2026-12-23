//! What the boxes sign with, from the frame that has the page where the app asks to be added: "not added" until the node
//! lists the app's key, then that key in both boxes, a conversation opened before included.
use super::*;
use crate::inbox::confirm::{Ready, Signing};
use crate::pair::Signers;
use crate::talk::{PostMessage, TalkReady, TalkSigning};
use agency_proto::{Id, PublicKey};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_client::talk::MessageAnswer;
use desktop_decide::{Outcome, Provider, SignRequest};
use desktop_pairing::Failure;
use p256::ecdsa::{Signature, SigningKey, signature::hazmat::PrehashSigner};
use std::sync::Mutex;

struct Key {
    key: SigningKey,
    asked: Arc<AtomicUsize>,
}

impl Provider for Key {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let signature: Signature = self.key.sign_prehash(&request.digest).unwrap();
        Outcome::Signed(signature.normalize_s().to_bytes().to_vec())
    }
}

/// How often the key was asked and a message was posted.
#[derive(Clone, Default)]
struct Counts {
    asked: Arc<AtomicUsize>,
    posted: Arc<AtomicUsize>,
}

/// A page backend whose press ends on `screen`, and which gives a key up when `gives_key`.
struct Answers {
    screen: Screen,
    gives_key: bool,
    counts: Counts,
}

impl Backend for Answers {
    fn ask(&mut self, _: &Screen, _: &str) -> Screen {
        self.screen.clone()
    }

    fn read(&mut self, screen: &Screen) -> Screen {
        screen.clone()
    }

    fn into_signing(self: Box<Self>) -> Option<Signers> {
        if !self.gives_key {
            return None;
        }
        let key = SigningKey::from_slice(&[9; 32]).unwrap();
        let point = key.verifying_key().to_sec1_point(false);
        let public =
            PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
        let Counts { asked, posted } = self.counts;
        let provider: Arc<Mutex<dyn Provider + Send>> = Arc::new(Mutex::new(Key { key, asked }));
        let account = Id::parse("alice").unwrap();
        let ready = TalkReady::new(account, public.device_id(), public, provider).unwrap();
        let (signer, provider) = ready.parts();
        Some(Signers {
            decisions: Signing::Ready(Box::new(Ready {
                signer,
                provider,
                deliver: Arc::new(|_| Ok(())),
            })),
            messages: TalkSigning::Ready(Box::new(ready)),
            post: Arc::new(move |_| {
                let posted = posted.clone();
                let post: PostMessage = Arc::new(move |_| {
                    posted.fetch_add(1, Ordering::SeqCst);
                    Ok(MessageAnswer::NotAnswering)
                });
                post
            }),
        })
    }

    fn replace_key(&mut self) -> bool {
        false
    }
}

fn open_answering(
    cx: &mut TestAppContext,
    screen: Screen,
    gives_key: bool,
) -> (Harness<'_>, Counts) {
    let counts = Counts::default();
    let backend = Answers {
        screen,
        gives_key,
        counts: counts.clone(),
    };
    let opener: ConversationOpener =
        Arc::new(|_| Arc::new(|| Ok(Some(quiet_conversation()))) as ConversationRead);
    let frame = open_with_backend(
        cx,
        || Ok(Some(answer(vec![None]))),
        opener,
        Some(Box::new(backend)),
    );
    (frame, counts)
}

fn added() -> Screen {
    Screen::Added {
        device_id: "d-1".to_owned(),
    }
}

impl Harness<'_> {
    fn inbox_signing(&mut self) -> Signing {
        self.visual.run_until_parked();
        self.inbox
            .read_with(self.visual, |inbox, _| inbox.signing().clone())
    }

    fn talk_signing(&mut self) -> TalkSigning {
        self.visual.run_until_parked();
        self.talk
            .read_with(self.visual, |talk, _| talk.signing().clone())
    }
}

#[gpui::test]
fn the_boxes_say_not_added_only_where_there_is_a_page_that_adds_the_app(cx: &mut TestAppContext) {
    for has_page in [true, false] {
        let mut frame = open_with_page(cx, || Ok(None), no_conversation(), has_page);
        let (inbox, talk) = (frame.inbox_signing(), frame.talk_signing());
        assert_eq!(matches!(inbox, Signing::NotAdded), has_page);
        assert_eq!(matches!(inbox, Signing::Unavailable), !has_page);
        assert_eq!(matches!(talk, TalkSigning::NotAdded), has_page);
        assert_eq!(matches!(talk, TalkSigning::Unavailable), !has_page);
    }
}

#[gpui::test]
fn an_app_that_is_added_signs_in_both_boxes_and_in_a_conversation_opened_before(
    cx: &mut TestAppContext,
) {
    let (mut frame, counts) = open_answering(cx, added(), true);
    let place = desktop_talk::Place::of(&agent(None));
    frame
        .talk
        .read_with(frame.visual, |talk, _| talk.drafts().keep(&place, "Hello"));
    frame.click("rail-talk");
    frame.click("talk-row-0");
    assert!(frame.is_drawn("composer-not-added"));
    assert!(!frame.is_drawn("composer-send"));
    frame.click("composer-add");
    assert!(frame.is_adding());
    frame.click("pair-ask");
    assert!(!frame.is_adding(), "the person is back where they were");
    assert!(matches!(frame.inbox_signing(), Signing::Ready(_)));
    assert!(matches!(frame.talk_signing(), TalkSigning::Ready(_)));
    assert_eq!(
        counts.asked.load(Ordering::SeqCst),
        0,
        "being added signs nothing"
    );
    // The box that was open before signs what was written in it, once, and posts it through the key's own client.
    frame.click("composer-send");
    assert_eq!(counts.asked.load(Ordering::SeqCst), 1);
    assert_eq!(counts.posted.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn a_page_that_gives_no_key_leaves_the_boxes_not_added(cx: &mut TestAppContext) {
    let (mut frame, _) = open_answering(cx, added(), false);
    frame.ask_for_the_page_from_the_inbox();
    frame.click("pair-ask");
    assert!(matches!(frame.inbox_signing(), Signing::NotAdded));
    assert!(matches!(frame.talk_signing(), TalkSigning::NotAdded));
}

#[gpui::test]
fn a_sign_in_gone_on_the_page_is_told_to_the_app_when_the_person_asks_to_sign_in_again(
    cx: &mut TestAppContext,
) {
    let signed_out = Screen::not_asked("Desk", Failure::SignedOut);
    let (mut frame, _) = open_answering(cx, signed_out, true);
    let gone = Arc::new(AtomicUsize::new(0));
    let counted = gone.clone();
    let view = frame.frame.clone();
    frame.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, _: &SignInGone, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
    });
    frame.ask_for_the_page_from_the_inbox();
    frame.click("pair-ask");
    assert_eq!(gone.load(Ordering::SeqCst), 0, "not before the person asks");
    frame.click("pair-sign-in");
    assert_eq!(gone.load(Ordering::SeqCst), 1);
    assert!(matches!(frame.inbox_signing(), Signing::NotAdded));
}
