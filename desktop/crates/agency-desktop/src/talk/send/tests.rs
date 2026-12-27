//! The box where the person writes to an agent: what a press does, once and in order, and what is said of each way a
//! send can end. The key is a fake that signs for real and keeps what it was asked; the node is a fake that answers what
//! the test says and keeps what it was sent.
mod takeover_tests;

use super::lines::{custody_line, draft_line, failure_line};
use super::{ComposerView, Drafts, Parts, PostMessage, Sent, Sources, TalkReady, TalkSigning};
use crate::inbox::SignInGone;
use crate::pair::{AddThisApp, SigningLost};
use agency_proto::{
    Id, Kind, Message, PublicKey, Signed, conversation_answers::SignedMessageInput,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_client::{
    Error, NodeOrigin,
    signin::{KeptFor, TokenKey},
    talk::{Custody, MessageAnswer, MessageTaken, TalkWith},
};
use desktop_decide::{
    HeldKey, KeyBook, KeyScope, KeyStore, Outcome, Provider, ProviderFacts, ProviderKind, RawKey,
    SignRequest, StoreFailure, make_device_key,
};
use desktop_talk::{CustodyNote, DraftRefusal, Failure, Place, Sending, Unposted, Unsigned};
use desktop_words::{Words, integer};
use gpui::{AppContext, Entity, Focusable, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use p256::ecdsa::{Signature, SigningKey, signature::hazmat::PrehashSigner};
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

const START: i64 = 1_796_720_400_000;

thread_local! {
    static NOW: Cell<i64> = const { Cell::new(START) };
    static NEXT_ID: Cell<u8> = const { Cell::new(1) };
}

fn millis() -> i64 {
    NOW.with(Cell::get)
}

fn random() -> Option<[u8; 16]> {
    let byte = NEXT_ID.with(|next| next.replace(next.get().wrapping_add(1)));
    Some([byte; 16])
}

fn advance(seconds: i64) {
    NOW.with(|now| now.set(now.get() + seconds * 1000));
}

fn public_key() -> PublicKey {
    let key = SigningKey::from_slice(&[9; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap()
}

/// A key that signs for the tests, as a platform provider would; it keeps what it was asked.
pub(super) struct FakeKey {
    key: SigningKey,
    answer: Option<Outcome>,
    pub(super) asked: Vec<SignRequest>,
    /// Seconds the clock moves while the person is asked.
    takes: i64,
}

impl Provider for FakeKey {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        self.asked.push(request.clone());
        advance(self.takes);
        if let Some(outcome) = self.answer.clone() {
            return outcome;
        }
        let signature: Signature = self.key.sign_prehash(&request.digest).unwrap();
        Outcome::Signed(signature.normalize_s().to_bytes().to_vec())
    }
}

/// What the node was sent, and what it answers next (the last answer stays).
pub(super) struct FakeNode {
    pub(super) posted: Vec<Vec<u8>>,
    answers: Vec<Result<MessageAnswer, Error>>,
}

struct Rig<'a> {
    view: Entity<ComposerView>,
    visual: &'a mut VisualTestContext,
    key: Arc<Mutex<FakeKey>>,
    node: Arc<Mutex<FakeNode>>,
    taken: Arc<AtomicUsize>,
    gone: Arc<AtomicUsize>,
}

pub(super) const QUEUED: Result<MessageAnswer, Error> =
    Ok(MessageAnswer::Taken(MessageTaken::Queued));

fn place() -> Place {
    Place {
        org: "acme".into(),
        team: "app".into(),
        talk_with: TalkWith::new("lead").unwrap(),
    }
}

/// What a box is made of for a test: its parts, with the key that signs for real and the node that answers `answers`.
pub(super) fn parts(
    answers: Vec<Result<MessageAnswer, Error>>,
    can_sign: bool,
    custody: Option<CustodyNote>,
) -> (Parts, Arc<Mutex<FakeKey>>, Arc<Mutex<FakeNode>>) {
    NOW.with(|now| now.set(START));
    NEXT_ID.with(|next| next.set(1));
    let key = Arc::new(Mutex::new(FakeKey {
        key: SigningKey::from_slice(&[9; 32]).unwrap(),
        answer: None,
        asked: Vec::new(),
        takes: 0,
    }));
    let node = Arc::new(Mutex::new(FakeNode {
        posted: Vec::new(),
        answers,
    }));
    let provider: Arc<Mutex<dyn Provider + Send>> = key.clone();
    let signing = if can_sign {
        let public = public_key();
        let device = public.device_id();
        TalkSigning::Ready(Box::new(
            TalkReady::new(Id::parse("alice").unwrap(), device, public, provider).unwrap(),
        ))
    } else {
        TalkSigning::Unavailable
    };
    let reached = node.clone();
    let post: PostMessage = Arc::new(move |body: &[u8]| {
        let mut node = reached.lock().unwrap();
        node.posted.push(body.to_vec());
        match node.answers.len() {
            0 => Err(Error::Transport),
            1 => node.answers[0].clone(),
            _ => node.answers.remove(0),
        }
    });
    let parts = Parts {
        place: place(),
        label: "Lead".into(),
        signing,
        post,
        custody,
        sources: Sources { millis, random },
        drafts: Drafts::default(),
        speech: None,
    };
    (parts, key, node)
}

fn rig(
    cx: &mut TestAppContext,
    answers: Vec<Result<MessageAnswer, Error>>,
    can_sign: bool,
    custody: Option<CustodyNote>,
) -> Rig<'_> {
    cx.update(gpui_component::init);
    let (parts, key, node) = parts(answers, can_sign, custody);
    let (taken, gone) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (counted_taken, counted_gone) = (taken.clone(), gone.clone());
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let composer = cx.new(|cx| ComposerView::new(parts, Words::English, window, cx));
        cx.subscribe(&composer, move |_, _, _: &Sent, _| {
            counted_taken.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        cx.subscribe(&composer, move |_, _, _: &SignInGone, _| {
            counted_gone.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        view = Some(composer.clone());
        Root::new(composer, window, cx)
    });
    visual.run_until_parked();
    Rig {
        view: view.unwrap(),
        visual,
        key,
        node,
        taken,
        gone,
    }
}

impl Rig<'_> {
    fn is_drawn(&mut self, selector: &'static str) -> bool {
        self.visual.run_until_parked();
        self.visual.debug_bounds(selector).is_some()
    }

    fn write(&mut self, text: &str) {
        let text = text.to_owned();
        self.view.update_in(self.visual, |view, window, cx| {
            view.input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        });
        self.visual.run_until_parked();
    }

    fn field(&mut self) -> String {
        self.view.read_with(self.visual, |view, cx| {
            view.input.read(cx).value().to_string()
        })
    }

    fn click(&mut self, selector: &'static str) {
        self.visual.run_until_parked();
        let bounds = self.visual.debug_bounds(selector).expect(selector);
        self.visual
            .simulate_click(bounds.center(), Modifiers::default());
        self.visual.run_until_parked();
    }

    fn sending(&mut self) -> Sending {
        self.view
            .read_with(self.visual, |view, _| view.sending.clone())
    }

    fn asked(&self) -> usize {
        self.key.lock().unwrap().asked.len()
    }

    fn posted(&self) -> Vec<Vec<u8>> {
        self.node.lock().unwrap().posted.clone()
    }
}

pub(super) fn input_of(body: &[u8]) -> SignedMessageInput {
    serde_json::from_slice(body).unwrap()
}

#[gpui::test]
fn a_send_asks_the_key_once_posts_what_it_signed_and_empties_the_field_when_the_node_took_it(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.write("Where are we on the sign-in page?");
    box_.click("composer-send");
    assert_eq!(box_.asked(), 1);
    let posted = box_.posted();
    assert_eq!(posted.len(), 1);
    let message: Signed<Message> = input_of(&posted[0]).message;
    assert_eq!(message.body.text, "Where are we on the sign-in page?");
    assert_eq!(message.body.org, Id::parse("acme").unwrap());
    assert_eq!(message.body.team, Id::parse("app").unwrap());
    assert_eq!(message.body.to, "lead");
    assert_eq!(message.body.account, Id::parse("alice").unwrap());
    // What the key was asked to sign is the digest of this message's signed text, under the device's key.
    let request = box_.key.lock().unwrap().asked[0].clone();
    let text = Signed::<Message>::signing_text(Kind::Message, &message.body).unwrap();
    assert_eq!(request.digest.as_slice(), Sha256::digest(&text).as_slice());
    assert_eq!(request.key, public_key());
    assert!(!request.silent, "the person is asked for each signature");
    assert_eq!(box_.field(), "", "a message the node took leaves the field");
    assert_eq!(box_.taken.load(Ordering::SeqCst), 1);
    assert!(!box_.is_drawn("composer-failure"));
}

#[gpui::test]
fn a_busy_node_is_asked_again_with_the_very_bytes_and_the_key_is_not_asked_again(
    cx: &mut TestAppContext,
) {
    let busy = Ok(MessageAnswer::Busy {
        retry_after_seconds: Some(5),
    });
    let mut box_ = rig(cx, vec![busy, QUEUED], true, None);
    box_.write("hello");
    box_.click("composer-send");
    assert!(box_.is_drawn("composer-failure"));
    assert!(box_.is_drawn("composer-send-again"));
    assert!(box_.is_drawn("composer-write-again"));
    assert!(box_.sending().can_retry());
    assert_eq!(
        box_.field(),
        "hello",
        "the words stay until the node took them"
    );
    box_.click("composer-send-again");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_eq!(
        posted[0], posted[1],
        "the same bytes, whatever the clock says"
    );
    assert_eq!(box_.asked(), 1, "the key is asked once for a message");
    assert_eq!(box_.field(), "");
    assert_eq!(box_.taken.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn a_node_that_does_not_answer_is_asked_again_with_the_very_bytes_whatever_went_wrong(
    cx: &mut TestAppContext,
) {
    // A response too large, a transport that failed and a body that cannot be read are each "it may have kept it".
    let mut box_ = rig(
        cx,
        vec![
            Err(Error::ResponseTooLarge),
            Err(Error::Transport),
            Ok(MessageAnswer::NotAnswering),
            QUEUED,
        ],
        true,
        None,
    );
    box_.write("hello");
    box_.click("composer-send");
    for _ in 0..3 {
        assert!(box_.sending().can_retry());
        box_.click("composer-send-again");
    }
    let posted = box_.posted();
    assert_eq!(posted.len(), 4);
    assert!(posted.iter().all(|body| *body == posted[0]));
    assert_eq!(box_.asked(), 1);
    assert_eq!(box_.field(), "");
}

#[gpui::test]
fn a_message_the_node_refused_is_dead_and_the_words_come_back_for_a_new_message(
    cx: &mut TestAppContext,
) {
    let refused = Ok(MessageAnswer::Refused(Some(
        "the message expired, or its time is too far ahead".into(),
    )));
    let mut box_ = rig(cx, vec![refused, QUEUED], true, None);
    box_.write("hello");
    box_.click("composer-send");
    assert!(box_.is_drawn("composer-failure"));
    assert!(box_.is_drawn("composer-write-again"));
    assert!(!box_.sending().can_retry());
    assert_eq!(box_.field(), "hello");
    box_.click("composer-write-again");
    box_.click("composer-send");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_ne!(
        input_of(&posted[0]).message.body.id,
        input_of(&posted[1]).message.body.id,
        "a new message is a new id"
    );
    assert_eq!(box_.asked(), 2);
}

#[gpui::test]
fn a_signature_the_person_did_not_give_posts_nothing_and_keeps_the_words(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.key.lock().unwrap().answer = Some(Outcome::Cancelled);
    box_.write("hello");
    box_.click("composer-send");
    assert_eq!(box_.asked(), 1);
    assert!(box_.posted().is_empty());
    assert_eq!(box_.field(), "hello");
    assert!(box_.is_drawn("composer-failure"));
    assert!(box_.is_drawn("composer-write-again"));
    assert_eq!(box_.taken.load(Ordering::SeqCst), 0);
}

#[gpui::test]
fn a_signature_that_does_not_verify_is_no_message(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.key.lock().unwrap().answer = Some(Outcome::Signed(vec![1; 64]));
    box_.write("hello");
    box_.click("composer-send");
    assert!(
        box_.posted().is_empty(),
        "only a signature that verifies is posted"
    );
    assert!(box_.is_drawn("composer-failure"));
    assert_eq!(box_.field(), "hello");
}

#[gpui::test]
fn a_signature_that_comes_back_past_the_hour_posts_nothing_and_says_it_expired(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.key.lock().unwrap().takes = 3601;
    box_.write("hello");
    box_.click("composer-send");
    assert!(box_.posted().is_empty());
    assert_eq!(box_.field(), "hello");
    assert!(box_.is_drawn("composer-failure"));
    assert!(!box_.sending().can_retry());
}

#[gpui::test]
fn a_resend_past_the_hour_is_no_post_and_says_it_expired(cx: &mut TestAppContext) {
    let mut box_ = rig(
        cx,
        vec![Ok(MessageAnswer::NotAnswering), QUEUED],
        true,
        None,
    );
    box_.write("hello");
    box_.click("composer-send");
    advance(3601);
    box_.click("composer-send-again");
    assert_eq!(box_.posted().len(), 1, "no node takes it, so none is asked");
    assert!(!box_.sending().can_retry());
    assert_eq!(box_.field(), "hello");
}

#[gpui::test]
fn a_gone_sign_in_is_told_to_the_app_and_the_words_stay(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![Ok(MessageAnswer::SignInGone)], true, None);
    box_.write("hello");
    box_.click("composer-send");
    assert_eq!(box_.gone.load(Ordering::SeqCst), 1);
    assert_eq!(box_.field(), "hello");
}

#[gpui::test]
fn without_a_key_that_can_sign_there_is_no_send_and_the_box_says_why(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], false, None);
    box_.write("hello");
    assert!(box_.is_drawn("composer-no-key"));
    assert!(!box_.is_drawn("composer-send"));
    assert_eq!(box_.asked(), 0);
    assert!(box_.posted().is_empty());
}

#[gpui::test]
fn a_key_that_is_not_added_says_to_add_this_app_keeps_the_words_and_the_button_asks_for_the_page(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, vec![QUEUED], false, None);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    box_.view.update(box_.visual, |view, cx| {
        view.signing = TalkSigning::NotAdded;
        cx.notify();
    });
    let view = box_.view.clone();
    box_.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, _: &AddThisApp, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
    });
    box_.write("hello");
    assert!(box_.is_drawn("composer-not-added"));
    assert!(box_.is_drawn("composer-add"));
    assert!(!box_.is_drawn("composer-send"));
    assert_eq!(box_.field(), "hello", "what was written is kept");
    box_.click("composer-add");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(box_.asked(), 0, "nothing is signed");
    assert!(box_.posted().is_empty());
}

/// The app stops signing for the org while the key is asked for a message there, or after one had no answer: nothing more is
/// posted, neither the message the key signs after all nor the same one again, and the words are sent once the app signs again.
#[gpui::test]
fn a_box_that_no_longer_signs_for_its_org_posts_nothing_that_was_signed(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![Err(Error::Transport), QUEUED], true, None);
    let (ready, post) = box_.view.read_with(box_.visual, |view, _| {
        (view.signing.clone(), view.post.clone())
    });
    box_.write("hello");
    box_.view.update_in(box_.visual, |view, window, cx| {
        view.press_send(window, cx);
        assert!(view.sending.is_signing());
        view.stop_asking();
        view.set_signing(TalkSigning::NotAdded, post.clone(), cx);
    });
    box_.visual.run_until_parked();
    assert!(box_.posted().is_empty());
    assert_eq!(box_.field(), "hello");
    let sign_again = |box_: &mut Rig<'_>| {
        box_.view.update(box_.visual, |view, cx| {
            view.set_signing(ready.clone(), post.clone(), cx);
        });
    };
    sign_again(&mut box_);
    box_.click("composer-send");
    assert_eq!(box_.posted().len(), 1);
    assert!(box_.sending().can_retry(), "the node did not answer");
    box_.view.update_in(box_.visual, |view, window, cx| {
        view.stop_asking();
        view.set_signing(TalkSigning::NotAdded, post.clone(), cx);
        view.press_send_again(window, cx);
    });
    box_.visual.run_until_parked();
    assert_eq!(box_.posted().len(), 1);
    assert!(box_.sending().can_retry(), "the signed message is kept");
    sign_again(&mut box_);
    box_.click("composer-send-again");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_eq!(posted[0], posted[1]);
    assert_eq!(box_.field(), "");
}

#[gpui::test]
fn words_that_cannot_be_sent_are_not_sent_and_say_what_is_wrong(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.write("   ");
    box_.click("composer-send");
    assert!(
        !box_.is_drawn("composer-problem"),
        "only an empty box: nothing to say"
    );
    box_.write(&"a".repeat(4001));
    box_.click("composer-send");
    assert!(box_.is_drawn("composer-problem"));
    assert!(box_.is_drawn("composer-count"));
    box_.write("hid\u{202e}den");
    box_.click("composer-send");
    assert!(box_.is_drawn("composer-problem"));
    assert_eq!(box_.asked(), 0);
    assert!(box_.posted().is_empty());
}

#[gpui::test]
fn the_count_comes_only_near_the_most(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.write(&"a".repeat(3599));
    assert!(!box_.is_drawn("composer-count"));
    box_.write(&"a".repeat(3600));
    assert!(box_.is_drawn("composer-count"));
}

#[gpui::test]
fn what_the_team_takes_is_said_above_the_field_and_a_team_that_takes_this_key_says_nothing(
    cx: &mut TestAppContext,
) {
    let mut quiet = rig(cx, vec![QUEUED], true, None);
    assert!(!quiet.is_drawn("composer-custody"));
}

#[gpui::test]
fn a_team_that_takes_no_message_is_told_above_the_field(cx: &mut TestAppContext) {
    let mut off = rig(cx, vec![QUEUED], true, Some(CustodyNote::Off));
    assert!(off.is_drawn("composer-custody"));
}

#[gpui::test]
fn a_team_that_takes_other_keys_is_told_above_the_field(cx: &mut TestAppContext) {
    let note = CustodyNote::Takes {
        takes: vec![Custody::Browser],
        own: Custody::Hardware,
    };
    let mut takes = rig(cx, vec![QUEUED], true, Some(note));
    assert!(takes.is_drawn("composer-custody"));
}

#[gpui::test]
fn ctrl_and_enter_send_and_a_plain_enter_does_not(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.write("hello");
    box_.view.update_in(box_.visual, |view, window, cx| {
        let focus = view.input.read(cx).focus_handle(cx);
        window.focus(&focus);
    });
    box_.visual.simulate_keystrokes("enter");
    box_.visual.run_until_parked();
    assert_eq!(box_.asked(), 0, "a plain Enter is a line break");
    assert_eq!(box_.field(), "\nhello");
    box_.write("hello");
    box_.visual.simulate_keystrokes("ctrl-enter");
    box_.visual.run_until_parked();
    assert_eq!(box_.asked(), 1);
    assert_eq!(box_.posted().len(), 1);
    let text = input_of(&box_.posted()[0]).message.body.text;
    assert_eq!(text, "hello", "the send key adds no line to the words");
}

#[test]
fn a_signer_is_the_device_its_key_names_and_no_other() {
    let public = public_key();
    let provider: Arc<Mutex<dyn Provider + Send>> = Arc::new(Mutex::new(FakeKey {
        key: SigningKey::from_slice(&[9; 32]).unwrap(),
        answer: None,
        asked: Vec::new(),
        takes: 0,
    }));
    let account = Id::parse("alice").unwrap();
    assert!(
        TalkReady::new(
            account.clone(),
            public.device_id(),
            public.clone(),
            provider.clone()
        )
        .is_some()
    );
    let other = Id::parse("another-device").unwrap();
    assert!(TalkReady::new(account, other, public, provider).is_none());
}

/// A key store of one key (the test key 9), as the platform's would hold it.
struct OneKeyStore;

struct RawFake(SigningKey);

impl RawKey for RawFake {
    fn sign_raw(&mut self, request: &SignRequest) -> Outcome {
        let signature: Signature = self.0.sign_prehash(&request.digest).unwrap();
        Outcome::Signed(signature.normalize_s().to_bytes().to_vec())
    }
}

impl KeyStore for OneKeyStore {
    type Key = RawFake;

    fn open(&mut self, _: &str) -> Result<HeldKey<RawFake>, StoreFailure> {
        Err(StoreFailure::Missing)
    }

    fn create(&mut self, _: &str) -> Result<HeldKey<RawFake>, StoreFailure> {
        Ok(HeldKey {
            key: RawFake(SigningKey::from_slice(&[9; 32]).unwrap()),
            public: public_key(),
            facts: ProviderFacts {
                provider: ProviderKind::Hardware,
                is_exportable: false,
                is_archivable: false,
                asks_presence_each_use: true,
            },
        })
    }

    fn delete(&mut self, _: &str) {}
}

/// A client that says which home node and account its token was kept for, as a signed-in client does.
struct SendingFor(TokenKey);

impl KeptFor for SendingFor {
    fn kept_for(&self) -> &TokenKey {
        &self.0
    }
}

fn sending_for(origin: &str, account: &str) -> SendingFor {
    let origin = NodeOrigin::new(origin).expect("an origin");
    SendingFor(TokenKey::new(&origin, account).expect("an account"))
}

/// The signer of the app's own key is the key's account, device and public key, for the sign-in it was made for and no
/// other, and the provider that signs is that key: nothing of the signer is given beside the key.
#[test]
fn the_app_s_device_key_signs_for_its_own_sign_in_as_the_device_it_names() {
    let scope = KeyScope::new("https://node.example", Id::parse("alice").unwrap());
    let key = |_: ()| {
        make_device_key(&mut OneKeyStore, &KeyBook::default(), &scope)
            .map(|(_, key)| key)
            .unwrap_or_else(|refused| panic!("a key is made: {refused:?}"))
    };
    let ready = TalkReady::of(key(()), &sending_for("https://node.example", "alice")).unwrap();
    assert_eq!(ready.signer.account, Id::parse("alice").unwrap());
    assert_eq!(ready.signer.device, public_key().device_id());
    assert_eq!(ready.signer.key, public_key());
    let request = desktop_decide::SignRequest {
        key: public_key(),
        digest: [4; 32],
        silent: false,
    };
    assert!(matches!(
        ready.provider.lock().unwrap().sign(&request),
        Outcome::Signed(_)
    ));
    for (origin, account) in [
        ("https://other.example", "alice"),
        ("https://node.example", "bob"),
        ("https://node.example", "Alice"),
    ] {
        assert!(
            TalkReady::of(key(()), &sending_for(origin, account)).is_err(),
            "{origin} {account}"
        );
    }
}

#[gpui::test]
fn a_sign_in_the_node_says_to_do_again_is_told_once_and_nothing_goes_on_by_itself(
    cx: &mut TestAppContext,
) {
    let again = Ok(MessageAnswer::SignInGone);
    let mut box_ = rig(cx, vec![again.clone(), again, QUEUED], true, None);
    box_.write("hello");
    box_.click("composer-send");
    assert_eq!(box_.gone.load(Ordering::SeqCst), 1, "one sign-in asked for");
    assert!(
        !box_.sending().can_retry(),
        "the message is not posted again over the same sign-in"
    );
    advance(600);
    box_.visual.run_until_parked();
    assert_eq!(box_.posted().len(), 1, "no post follows by itself");
    assert_eq!(
        box_.gone.load(Ordering::SeqCst),
        1,
        "and no second request for a sign-in"
    );
    // The person signs in and sends again; the node still says to sign in again: that is one more sign-in asked for,
    // by the person's press, and the message is still not posted over it.
    box_.click("composer-write-again");
    box_.click("composer-send");
    assert_eq!(box_.posted().len(), 2);
    assert_eq!(box_.gone.load(Ordering::SeqCst), 2);
    assert!(!box_.sending().can_retry());
    assert_eq!(box_.field(), "hello");
}

const W: Words = Words::English;

fn said(failure: Failure) -> String {
    failure_line(W, &failure, "acme")
}

#[test]
fn each_way_a_send_ends_is_said_in_its_own_words() {
    assert_eq!(
        said(Failure::Unsigned(Unsigned::NoQualifiedKey)),
        W.composer_no_key()
    );
    assert_eq!(
        said(Failure::Unsigned(Unsigned::Declined)),
        W.composer_not_signed()
    );
    assert_eq!(
        said(Failure::Unsigned(Unsigned::ProviderFailed)),
        W.composer_not_signed()
    );
    let unposted = |why| said(Failure::Unposted(why));
    assert_eq!(
        unposted(Unposted::DeviceNotAccepted),
        W.composer_cannot_add_in("acme")
    );
    assert_eq!(unposted(Unposted::NotAnswering), W.composer_not_answering());
    assert_eq!(unposted(Unposted::Expired), W.composer_expired());
    assert_eq!(unposted(Unposted::SignInGone), W.composer_not_sent());
    assert_eq!(
        unposted(Unposted::NotAccount),
        W.write_failure(W.composer_not_sent(), W.refusal_owner_only())
    );
}

#[test]
fn a_busy_node_says_how_long_it_asked_to_wait_only_when_it_did() {
    let busy = |seconds| {
        Failure::Unposted(Unposted::Busy {
            retry_after_seconds: seconds,
        })
    };
    assert_eq!(said(busy(None)), W.composer_busy());
    assert_eq!(
        said(busy(Some(7))),
        W.write_failure(W.composer_busy(), &W.composer_busy_wait(7))
    );
}

#[test]
fn a_refusal_is_told_in_the_apps_words_and_never_the_nodes() {
    let refused = |reason: Option<&str>| {
        said(Failure::Unposted(Unposted::Refused(
            reason.map(str::to_owned),
        )))
    };
    let expired = refused(Some("the message expired, or its time is too far ahead"));
    assert!(expired.contains(W.refusal_expired()));
    assert!(expired.starts_with(W.composer_not_sent()));
    let secret = refused(Some("a reason with details of the node"));
    assert!(!secret.contains("details of the node"));
    assert!(secret.contains(W.refusal_node()));
    assert!(refused(None).contains(W.refusal_node()));
}

#[test]
fn what_is_wrong_with_the_words_is_said_and_an_empty_field_says_nothing() {
    assert_eq!(draft_line(W, DraftRefusal::Empty), None);
    assert_eq!(
        draft_line(W, DraftRefusal::Hidden),
        Some(W.composer_hidden().to_owned())
    );
    assert_eq!(
        draft_line(W, DraftRefusal::TooLong),
        Some(W.composer_too_long(&integer(desktop_talk::MOST_CHARACTERS)))
    );
}

#[test]
fn the_teams_setting_is_said_with_the_custodies_it_takes() {
    assert_eq!(custody_line(W, &CustodyNote::Off), W.composer_custody_off());
    let takes = CustodyNote::Takes {
        takes: vec![Custody::Browser, Custody::File],
        own: Custody::Hardware,
    };
    assert_eq!(
        custody_line(W, &takes),
        W.composer_custody_takes(&[W.custody_browser(), W.custody_file()])
    );
    let hardware = CustodyNote::Takes {
        takes: vec![Custody::Hardware],
        own: Custody::File,
    };
    assert_eq!(
        custody_line(W, &hardware),
        W.composer_custody_takes(&[W.custody_hardware()])
    );
}

#[gpui::test]
fn a_second_message_goes_after_the_first_was_taken_with_a_new_id_and_a_new_ask(
    cx: &mut TestAppContext,
) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.write("first");
    box_.click("composer-send");
    box_.write("second");
    box_.click("composer-send");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_eq!(input_of(&posted[1]).message.body.text, "second");
    assert_ne!(
        input_of(&posted[0]).message.body.id,
        input_of(&posted[1]).message.body.id
    );
    assert_eq!(box_.asked(), 2);
    assert_eq!(box_.taken.load(Ordering::SeqCst), 2);
}

#[gpui::test]
fn a_resend_within_the_hour_is_posted_whatever_time_has_gone(cx: &mut TestAppContext) {
    let mut box_ = rig(
        cx,
        vec![Ok(MessageAnswer::NotAnswering), QUEUED],
        true,
        None,
    );
    box_.write("hello");
    box_.click("composer-send");
    advance(3599);
    box_.click("composer-send-again");
    assert_eq!(box_.posted().len(), 2);
    assert_eq!(box_.field(), "");
}
/// What is posted is what the box showed when the person pressed, and words that were not sent never leave the box: the
/// person edits after a busy node, and presses send (again) with the new words in the field.
#[gpui::test]
fn words_edited_after_a_failure_are_neither_replaced_by_the_old_message_nor_lost(
    cx: &mut TestAppContext,
) {
    let busy = Ok(MessageAnswer::Busy {
        retry_after_seconds: None,
    });
    let mut box_ = rig(cx, vec![busy, QUEUED, QUEUED], true, None);
    box_.write("ship it");
    box_.click("composer-send");
    assert!(box_.sending().can_retry());
    box_.write("do not ship it");
    if box_.is_drawn("composer-send-again") {
        box_.click("composer-send-again");
    } else {
        box_.click("composer-send");
    }
    let posted = box_.posted();
    let last = input_of(posted.last().unwrap()).message.body.text;
    // Sending again is the message as it was signed; the words written since were not sent, so they stay.
    assert_eq!(last, "ship it");
    assert_eq!(box_.field(), "do not ship it");
}

impl Rig<'_> {
    /// The person types `typed` into the field, which they have clicked into.
    fn type_in_field(&mut self, typed: &str) {
        self.view.update_in(self.visual, |view, window, cx| {
            let focus = view.input.read(cx).focus_handle(cx);
            window.focus(&focus);
        });
        self.visual.simulate_input(typed);
        self.visual.run_until_parked();
    }
}

#[gpui::test]
fn the_field_takes_no_typing_while_a_signed_message_is_held_and_takes_it_again_after_write_again(
    cx: &mut TestAppContext,
) {
    let busy = Ok(MessageAnswer::Busy {
        retry_after_seconds: None,
    });
    let mut box_ = rig(cx, vec![busy], true, None);
    box_.write("hello");
    box_.type_in_field("!");
    assert_eq!(box_.field(), "!hello", "an idle field takes typing");
    box_.click("composer-send");
    assert!(box_.sending().can_retry());
    box_.type_in_field("?");
    assert_eq!(
        box_.field(),
        "!hello",
        "a field that holds the signed message is not changed by typing"
    );
    box_.click("composer-write-again");
    box_.type_in_field("?");
    assert_eq!(box_.field(), "!?hello");
}

#[gpui::test]
fn a_press_while_a_send_is_under_way_moves_neither_its_time_nor_its_words(cx: &mut TestAppContext) {
    let mut box_ = rig(cx, vec![QUEUED], true, None);
    box_.write("first words");
    box_.view.update_in(box_.visual, |view, window, cx| {
        view.press_send(window, cx);
        advance(3000);
        view.input
            .update(cx, |input, cx| input.set_value("other words", window, cx));
        view.press_send(window, cx);
    });
    let (started, sent) = box_.view.read_with(box_.visual, |view, _| {
        (view.started, view.sent_words.clone())
    });
    assert_eq!(
        started, START,
        "the hour is counted from the send that began"
    );
    assert_eq!(sent, "first words");
}

/// What a box tells of its key when its one send ends as `answer` and `outcome` say, and the box after it.
fn told_of_the_key(
    cx: &mut TestAppContext,
    outcome: Option<Outcome>,
    answer: Result<MessageAnswer, Error>,
) -> (Rig<'_>, Vec<SigningLost>) {
    let mut box_ = rig(cx, vec![answer], true, None);
    box_.key.lock().unwrap().answer = outcome;
    let told = Arc::new(Mutex::new(Vec::new()));
    let (kept, view) = (told.clone(), box_.view.clone());
    box_.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, lost: &SigningLost, _| {
            kept.lock().unwrap().push(lost.clone());
        })
        .detach();
    });
    box_.write("hello");
    box_.click("composer-send");
    let told = told.lock().unwrap().clone();
    (box_, told)
}

/// The box signs with a key again, the post as it was.
fn mend(box_: &mut Rig<'_>) {
    box_.view.update(box_.visual, |view, cx| {
        let (signing, post) = (view.signing.clone(), view.post.clone());
        view.set_signing(signing, post, cx);
    });
}

#[gpui::test]
fn a_key_that_signs_nothing_more_is_told_with_its_device_and_the_words_stay(
    cx: &mut TestAppContext,
) {
    let (mut box_, told) = told_of_the_key(cx, Some(Outcome::KeyInvalidated), QUEUED);
    let device = public_key().device_id();
    assert_eq!(told, [SigningLost { device }]);
    assert!(box_.sending().failure().is_some());
    mend(&mut box_);
    assert_eq!(box_.sending().failure(), None, "what stopped it is mended");
    assert_eq!(box_.field(), "hello");
}

/// The conversation's org does not list this app, and another org of the account may: the box offers the page beside "write
/// again", and the app is told of no loss.
#[gpui::test]
fn a_message_refused_for_the_app_offers_the_page_in_its_box_and_tells_no_loss(
    cx: &mut TestAppContext,
) {
    let (mut box_, told) = told_of_the_key(cx, None, Ok(MessageAnswer::DeviceNotAccepted));
    assert!(told.is_empty());
    let pages = Arc::new(Mutex::new(Vec::new()));
    let (kept, view) = (pages.clone(), box_.view.clone());
    box_.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, add: &AddThisApp, _| {
            kept.lock().unwrap().push(add.refused_by.clone());
        })
        .detach();
    });
    assert!(box_.is_drawn("composer-failure") && box_.is_drawn("composer-write-again"));
    box_.click("composer-add");
    let refused_by = Some(Id::parse("acme").unwrap());
    assert_eq!(
        *pages.lock().unwrap(),
        [refused_by],
        "the page is wanted for that org"
    );
    assert_eq!(box_.field(), "hello");
    mend(&mut box_);
    assert_eq!(box_.sending().failure(), None, "what stopped it is mended");
}

#[gpui::test]
fn any_other_failure_of_a_message_offers_no_page(cx: &mut TestAppContext) {
    for answer in [
        Ok(MessageAnswer::Refused(None)),
        Ok(MessageAnswer::SignInGone),
        Err(Error::Transport),
    ] {
        let (mut box_, _) = told_of_the_key(cx, None, answer);
        assert!(box_.is_drawn("composer-write-again"));
        assert!(!box_.is_drawn("composer-add"));
    }
}

#[gpui::test]
fn any_other_end_of_a_send_says_nothing_of_the_key(cx: &mut TestAppContext) {
    for (outcome, answer) in [
        (Some(Outcome::Cancelled), QUEUED),
        (Some(Outcome::Failed), QUEUED),
        (None, QUEUED),
        (None, Ok(MessageAnswer::SignInGone)),
        (None, Err(Error::Transport)),
    ] {
        assert!(told_of_the_key(cx, outcome, answer).1.is_empty());
    }
}

/// A message the node may have is sent again as it was signed, also after the app was added again.
#[gpui::test]
fn a_message_the_node_may_have_is_still_the_same_one_after_the_key_is_mended(
    cx: &mut TestAppContext,
) {
    let (mut box_, _) = told_of_the_key(cx, None, Err(Error::Transport));
    mend(&mut box_);
    assert!(box_.sending().can_retry());
    box_.click("composer-send-again");
    let posted = box_.posted();
    assert_eq!(posted.len(), 2);
    assert_eq!(posted[0], posted[1]);
    assert_eq!(box_.asked(), 1);
}
