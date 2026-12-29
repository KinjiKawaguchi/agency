//! What the boxes sign with, from the frame that has the page where the app asks to be added: "not added" until the node
//! lists the app's key, then that key in both boxes, a conversation opened before included, until either box finds that
//! the key signs nothing more: then the page again, with no restart.
use super::*;
use crate::inbox::confirm::{Ready, Signing};
use crate::pair::{Signers, SigningLost};
use crate::talk::{PostMessage, TalkReady, TalkSigning};
use agency_proto::{Id, PublicKey, conversation_answers::SignedMessageInput};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_client::talk::MessageAnswer;
use desktop_decide::{Listing, Outcome, Provider, SignRequest};
use desktop_pairing::Failure;
use p256::ecdsa::{Signature, SigningKey, signature::hazmat::PrehashSigner};
use std::sync::{Mutex, atomic::AtomicBool};

struct Key {
    key: SigningKey,
    counts: Counts,
}

impl Provider for Key {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        self.counts.asked.fetch_add(1, Ordering::SeqCst);
        if self.counts.is_key_gone.load(Ordering::SeqCst) {
            return Outcome::KeyInvalidated;
        }
        let signature: Signature = self.key.sign_prehash(&request.digest).unwrap();
        Outcome::Signed(signature.normalize_s().to_bytes().to_vec())
    }
}

/// How often a backend was made and the key was asked, the org of each message that was posted, and what has become of the
/// key.
#[derive(Clone, Default)]
struct Counts {
    made: Arc<AtomicUsize>,
    asked: Arc<AtomicUsize>,
    posted: Arc<Mutex<Vec<String>>>,
    /// The key store no longer gives the key.
    is_key_gone: Arc<AtomicBool>,
    /// The second org does not list the device.
    is_refused_in_second: Arc<AtomicBool>,
}

impl Counts {
    /// The orgs of the messages posted so far, in order.
    fn posted(&self) -> Vec<String> {
        self.posted.lock().unwrap().clone()
    }
}

/// The account's second org, whose agent is the second row of the talk page.
const SECOND: &str = "second";

fn agent_of_second() -> Agent {
    Agent {
        org: SECOND.into(),
        ..agent(None)
    }
}

/// The key that the page gives up the `turn`th time it is asked for one: each time another.
pub(super) fn key_of(turn: usize) -> (SigningKey, PublicKey) {
    let key = SigningKey::from_slice(&[u8::try_from(turn).unwrap(); 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    let public =
        PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
    (key, public)
}

/// A page backend whose press ends on `screen`, and which gives a key up when `gives_key`.
struct Answers {
    turn: usize,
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
        let (key, public) = key_of(self.turn);
        let counts = self.counts;
        let provider: Arc<Mutex<dyn Provider + Send>> = Arc::new(Mutex::new(Key {
            key,
            counts: counts.clone(),
        }));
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
                let counts = counts.clone();
                let post: PostMessage = Arc::new(move |body| {
                    let input: SignedMessageInput = serde_json::from_slice(body).unwrap();
                    let org = input.message.body.org.to_string();
                    let is_refused =
                        org == SECOND && counts.is_refused_in_second.load(Ordering::SeqCst);
                    counts.posted.lock().unwrap().push(org);
                    Ok(if is_refused {
                        MessageAnswer::DeviceNotAccepted
                    } else {
                        MessageAnswer::NotAnswering
                    })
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
    let given = counts.clone();
    let new_backend: NewBackend = Box::new(move || {
        let turn = given.made.fetch_add(1, Ordering::SeqCst) + 1;
        Box::new(Answers {
            turn,
            screen: screen.clone(),
            gives_key,
            counts: given.clone(),
        })
    });
    let opener: ConversationOpener = Arc::new(|place| {
        Arc::new(move || {
            Ok(Some(Conversation {
                org: place.org.clone(),
                ..quiet_conversation()
            }))
        }) as ConversationRead
    });
    let frame = open_with_backend(
        cx,
        || {
            Ok(Some(ConversationList {
                agents: vec![agent(None), agent_of_second()],
                unavailable: vec![],
            }))
        },
        opener,
        Some(new_backend),
    );
    (frame, counts)
}

fn added() -> Screen {
    Screen::Added {
        device_id: "d-1".to_owned(),
        listing: Listing::default(),
    }
}

impl Harness<'_> {
    fn inbox_signing(&mut self) -> Signing {
        self.visual.run_until_parked();
        self.inbox
            .read_with(self.visual, |inbox, _| inbox.signing().clone())
    }

    /// Whether both boxes offer the page that adds the app.
    fn offers_the_page(&mut self) -> bool {
        matches!(self.inbox_signing(), Signing::NotAdded)
            && matches!(self.talk_signing(), TalkSigning::NotAdded)
    }

    /// The device whose key the decide box signs with.
    pub(super) fn device(&mut self) -> Option<Id> {
        match self.inbox_signing() {
            Signing::Ready(ready) => Some(ready.signer.device),
            _ => None,
        }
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
    assert_eq!(counts.posted(), ["acme"]);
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

/// The app is added from the conversation of `row`, and words are written to the agents of both orgs.
fn open_added<'a>(cx: &'a mut TestAppContext, row: &'static str) -> (Harness<'a>, Counts) {
    let (mut frame, counts) = open_answering(cx, added(), true);
    for agent in [agent(None), agent_of_second()] {
        let place = desktop_talk::Place::of(&agent);
        frame
            .talk
            .read_with(frame.visual, |talk, _| talk.drafts().keep(&place, "Hello"));
    }
    frame.click("rail-talk");
    frame.click(row);
    frame.click("composer-add");
    frame.click("pair-ask");
    assert_eq!(frame.device(), Some(key_of(1).1.device_id()));
    (frame, counts)
}

/// The box that found the key gone shows the button that adds the app; the page starts again behind it, and the app signs
/// with its new key what was written before: nothing is restarted.
#[gpui::test]
fn a_key_that_is_lost_while_the_app_runs_leads_to_the_page_that_adds_it_again(
    cx: &mut TestAppContext,
) {
    let (mut frame, counts) = open_added(cx, "talk-row-0");
    counts.is_key_gone.store(true, Ordering::SeqCst);
    frame.click("composer-send");
    assert!(counts.posted().is_empty());
    assert!(frame.offers_the_page(), "both boxes, whichever found it");
    counts.is_key_gone.store(false, Ordering::SeqCst);
    assert_eq!(counts.made.load(Ordering::SeqCst), 1);
    frame.click("composer-add");
    assert!(frame.is_adding());
    assert_eq!(
        counts.made.load(Ordering::SeqCst),
        2,
        "the page starts again"
    );
    frame.click("pair-ask");
    assert!(!frame.is_adding());
    assert_eq!(frame.device(), Some(key_of(2).1.device_id()));
    assert!(matches!(frame.talk_signing(), TalkSigning::Ready(_)));
    // What was written is still there, and one press sends it: the failed send is over.
    frame.click("composer-send");
    assert_eq!(counts.asked.load(Ordering::SeqCst), 2);
    assert_eq!(counts.posted(), ["acme"]);
}

/// An account in two orgs, whose second one does not list the device: the box that was refused offers the page, and the
/// app signs on for the first org, before the page is opened and while it is open. Added again, it sends what was refused.
#[gpui::test]
fn a_device_that_one_org_refuses_signs_on_for_the_other_and_the_refused_box_offers_the_page(
    cx: &mut TestAppContext,
) {
    let (mut frame, counts) = open_added(cx, "talk-row-1");
    let first_key = Some(key_of(1).1.device_id());
    counts.is_refused_in_second.store(true, Ordering::SeqCst);
    frame.click("composer-send");
    assert_eq!(counts.posted(), [SECOND]);
    assert_eq!(frame.device(), first_key, "the decide box signs on");
    assert!(matches!(frame.talk_signing(), TalkSigning::Ready(_)));
    frame.click("conversation-back");
    frame.click("talk-row-0");
    frame.click("composer-send");
    assert_eq!(counts.posted(), [SECOND, "acme"]);
    frame.click("conversation-back");
    frame.click("talk-row-1");
    frame.click("composer-add");
    assert!(frame.is_adding());
    assert_eq!(
        counts.made.load(Ordering::SeqCst),
        2,
        "the page starts again"
    );
    assert_eq!(frame.device(), first_key, "also while the page is open");
    counts.is_refused_in_second.store(false, Ordering::SeqCst);
    frame.click("pair-ask");
    assert!(!frame.is_adding());
    assert_eq!(frame.device(), Some(key_of(2).1.device_id()));
    frame.click("composer-send");
    assert_eq!(counts.posted(), [SECOND, "acme", SECOND]);
}

/// The decide box tells the loss of the key it signs with; one told of a key the app no longer signs with (its answer came
/// after the app was added again) takes nothing away.
#[gpui::test]
fn a_loss_the_decide_box_tells_counts_for_the_key_in_use_and_for_no_other(cx: &mut TestAppContext) {
    let (mut frame, _) = open_answering(cx, added(), true);
    frame.ask_for_the_page_from_the_inbox();
    frame.click("pair-ask");
    for (turn, is_lost) in [(2, false), (1, true)] {
        let device = key_of(turn).1.device_id();
        frame
            .inbox
            .update(frame.visual, |_, cx| cx.emit(SigningLost { device }));
        assert_eq!(frame.offers_the_page(), is_lost, "{turn}");
    }
}

/// A send that ends after the person left its conversation still tells the loss.
#[gpui::test]
fn a_loss_is_heard_from_a_box_whose_conversation_was_left(cx: &mut TestAppContext) {
    let (mut frame, _) = open_answering(cx, added(), true);
    frame.click("rail-talk");
    frame.click("talk-row-0");
    frame.click("composer-add");
    frame.click("pair-ask");
    let place = desktop_talk::Place::of(&agent(None));
    let composer = frame
        .talk
        .read_with(frame.visual, |talk, _| talk.composer_at(&place).unwrap());
    frame.click("conversation-back");
    let device = key_of(1).1.device_id();
    composer.update(frame.visual, |_, cx| cx.emit(SigningLost { device }));
    assert!(frame.offers_the_page());
}
