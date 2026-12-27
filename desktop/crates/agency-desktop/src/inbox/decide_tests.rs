//! Where the open request is decided: the reason there is no box where no key can sign, a request that is only read,
//! and the box kept through a read.
use super::confirm::{Ready, Signing};
use super::element_ids::row_ending;
use super::item_tests::team;
use super::tests::{Answer, Harness, fixture, inbox, start};
use crate::pair::AddThisApp;
use agency_proto::{Envelope, Id, PublicKey, Signed};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_client::Error;
use desktop_decide::{Draft, Outcome, Provider, SendFailure, SignRequest, Signer, Stage};
use desktop_inbox::{Decisions, ItemKey};
use desktop_words::Words;
use gpui::{Focusable, TestAppContext};
use p256::ecdsa::signature::hazmat::PrehashSigner;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::json;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

/// The device of a key made for the tests, deciding for alice.
pub(super) fn signer() -> Signer {
    signer_of(9)
}

/// The device of the key made of `byte`, deciding for alice.
pub(super) fn signer_of(byte: u8) -> Signer {
    let key = SigningKey::from_slice(&[byte; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    let public =
        PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
    Signer {
        account: Id::parse("alice").unwrap(),
        device: public.device_id(),
        key: public,
    }
}

/// A decision with two options, whose explanation says `text`.
pub(super) fn decision(text: &str) -> Answer {
    decision_with_posts(text, 0)
}

/// The same, with `posts` posts under the box: enough of them make a long item, whose box can scroll out of view.
pub(super) fn decision_with_posts(text: &str, posts: usize) -> Answer {
    let mut body = fixture("team-snapshot-local.json");
    let request = &mut body["view"]["requests"][0];
    request["kind"] = json!("proposal");
    request["thread"] = json!(
        (0..posts)
            .map(|index| json!({"from": "backend", "text": format!("post {index}"), "at": "2026-01-02T00:00:00Z"}))
            .collect::<Vec<_>>()
    );
    request["options"] = json!([
        {"key": "a", "text": "Yes", "isRecommended": true, "detail": "Do it"},
        {"key": "b", "text": "No", "isRecommended": false},
    ]);
    request["explanation"] = json!({"parts": [{"type": "text", "title": "Plan", "text": text}]});
    Answer::RichTeam(body)
}

/// A key that signs for the tests, as a platform key provider would: it asks nothing of anyone, and it keeps what it
/// was asked, so that a test can say how often it was.
pub(super) struct FakeKey {
    key: SigningKey,
    /// What it answers next: its signature, or this.
    pub(super) answer: Option<Outcome>,
    pub(super) asked: usize,
}

impl Provider for FakeKey {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        self.asked += 1;
        if let Some(outcome) = self.answer.clone() {
            return outcome;
        }
        let signature: Signature = self.key.sign_prehash(&request.digest).unwrap();
        Outcome::Signed(signature.normalize_s().to_bytes().to_vec())
    }
}

/// What the node was sent, and how it answers next.
pub(super) struct FakeNode {
    pub(super) taken: Vec<Signed<Envelope>>,
    pub(super) answer: Result<(), SendFailure>,
}

/// The key and the node that a test's decisions go to.
pub(super) struct Rig {
    pub(super) key: Arc<Mutex<FakeKey>>,
    pub(super) node: Arc<Mutex<FakeNode>>,
}

/// The key made of `byte`, which signs for real: the one of `signer_of(byte)`.
pub(super) fn key_of(byte: u8) -> Arc<Mutex<FakeKey>> {
    Arc::new(Mutex::new(FakeKey {
        key: SigningKey::from_slice(&[byte; 32]).unwrap(),
        answer: None,
        asked: 0,
    }))
}

pub(super) fn can_sign(app: &mut Harness<'_>) -> Rig {
    let key = key_of(9);
    let node = Arc::new(Mutex::new(FakeNode {
        taken: Vec::new(),
        answer: Ok(()),
    }));
    let provider: Arc<Mutex<dyn Provider + Send>> = key.clone();
    let took = node.clone();
    let ready = Ready {
        signer: signer(),
        provider,
        deliver: Arc::new(move |document| {
            let mut node = took.lock().unwrap();
            node.taken.push(document.clone());
            node.answer
        }),
    };
    app.view.update(&mut *app.visual, |view, _| {
        view.signing = Signing::Ready(Box::new(ready));
    });
    Rig { key, node }
}

pub(super) fn press(app: &mut Harness<'_>, keys: &str) {
    app.visual.simulate_keystrokes(keys);
    app.visual.run_until_parked();
}

pub(super) fn stage(app: &mut Harness<'_>) -> Stage {
    let key = first_key(app);
    app.view.read_with(&*app.visual, |view, _| {
        view.decisions.get(&key).unwrap().stage().clone()
    })
}

pub(super) fn draft(app: &mut Harness<'_>) -> Draft {
    let key = first_key(app);
    app.view.read_with(&*app.visual, |view, _| {
        view.decisions.get(&key).unwrap().draft().clone()
    })
}

pub(super) fn focus_note(app: &mut Harness<'_>) {
    let view = app.view.clone();
    app.visual.update(|window, cx| {
        let handle = view.read(cx).note.read(cx).focus_handle(cx);
        window.focus(&handle);
    });
}

pub(super) fn open_first(app: &mut Harness<'_>) {
    app.visual.run_until_parked();
    let row = app
        .row_ids()
        .into_iter()
        .find(|row| row.ends_with(&row_ending("r-1")))
        .expect("a row for r-1");
    app.click(Box::leak(row.into_boxed_str()));
}

/// The boxes of an inbox whose one decision was posted and not answered, for the tests of the app around it.
pub(crate) fn kept_decisions(cx: &mut TestAppContext) -> Decisions {
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    open_first(&mut app);
    rig.node.lock().unwrap().answer = Err(SendFailure::Unreachable);
    press(&mut app, "1");
    press(&mut app, "ctrl-enter");
    app.click("confirm-send");
    app.visual.run_until_parked();
    app.view
        .read_with(&*app.visual, |view, _| view.unresolved())
}

pub(super) fn first_key(app: &mut Harness<'_>) -> ItemKey {
    app.view.read_with(&*app.visual, |view, _| {
        view.inbox.visible().unwrap()[0].key.clone()
    })
}

#[gpui::test]
fn with_no_key_that_can_sign_the_request_says_why_instead_of_showing_a_box(
    cx: &mut TestAppContext,
) {
    for words in [Words::English, Words::Japanese] {
        let mut app = start(cx, words, inbox(vec!["r-1"]));
        open_first(&mut app);
        assert!(app.shows("decide-unavailable"));
        assert!(
            app.shows("decide-box"),
            "what is to be decided is still read"
        );
        assert!(
            !app.shows("decide-primary"),
            "and no button that cannot work"
        );
    }
}

#[gpui::test]
fn a_key_that_is_not_added_says_to_add_this_app_and_the_button_asks_for_the_page(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1"]));
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    app.view.update(&mut *app.visual, |view, cx| {
        view.signing = Signing::NotAdded;
        cx.notify();
    });
    let view = app.view.clone();
    app.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, _: &AddThisApp, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
    });
    open_first(&mut app);
    assert!(app.shows("decide-not-added"));
    assert!(app.shows("decide-add"));
    assert!(!app.shows("decide-unavailable"), "a key exists");
    assert!(
        !app.shows("decide-primary"),
        "and no button that cannot work"
    );
    assert!(
        app.shows("decide-box"),
        "what is to be decided is still read"
    );
    app.click("decide-add");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(
        stage(&mut app),
        Stage::Reviewing { notice: None },
        "nothing was sent"
    );
}

#[gpui::test]
fn a_request_that_is_only_read_has_no_place_to_decide(cx: &mut TestAppContext) {
    let answer = team(
        vec![],
        json!({"answerWith": {"kind": "message", "target": "x"}}),
    );
    let mut app = start(cx, Words::English, answer);
    open_first(&mut app);
    assert!(app.shows("inbox-item-title"));
    assert!(!app.shows("decide-unavailable"));
}

#[gpui::test]
fn opening_a_request_gives_it_a_box_that_a_read_keeps_with_what_was_written(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1"]));
    app.visual.run_until_parked();
    let key = first_key(&mut app);
    let has_box = |app: &mut Harness<'_>| {
        app.view
            .read_with(&*app.visual, |view, _| view.decisions.get(&key).is_some())
    };
    assert!(!has_box(&mut app), "nothing is opened yet");
    open_first(&mut app);
    assert!(has_box(&mut app));
    app.view.update(&mut *app.visual, |view, _| {
        view.decisions = view.decisions.step(&key, |deciding| {
            deciding.edit(Draft {
                choice: None,
                text: "kept".to_owned(),
            })
        });
    });
    app.reread();
    app.visual.run_until_parked();
    let (draft, stage) = app.view.read_with(&*app.visual, |view, _| {
        let deciding = view.decisions.get(&key).unwrap();
        (deciding.draft().clone(), deciding.stage().clone())
    });
    assert_eq!(draft.text, "kept");
    assert_eq!(stage, Stage::Reviewing { notice: None });
}

#[gpui::test]
fn a_read_that_no_longer_lists_a_request_drops_its_box(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1"]));
    app.visual.run_until_parked();
    let key = first_key(&mut app);
    open_first(&mut app);
    app.answer(inbox(vec![]));
    app.reread();
    app.visual.run_until_parked();
    let has_box = app
        .view
        .read_with(&*app.visual, |view, _| view.decisions.get(&key).is_some());
    assert!(!has_box);
}

#[gpui::test]
fn the_options_are_drawn_and_a_click_or_a_number_key_picks_one(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    open_first(&mut app);
    assert!(app.shows("decide-option-1") && app.shows("decide-option-2"));
    assert!(!app.shows("decide-option-3"));
    app.click("decide-option-2");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("b"));
    press(&mut app, "1");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("a"));
    press(&mut app, "9");
    assert_eq!(
        draft(&mut app).choice.as_deref(),
        Some("a"),
        "there is no ninth option"
    );
}

#[gpui::test]
fn pressing_the_picked_option_again_lets_go_of_it_by_a_click_or_a_number_key(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    app.click("decide-option-2");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("b"));
    assert!(!app.shows("decide-need-option"));
    app.click("decide-option-2");
    assert_eq!(draft(&mut app).choice, None);
    assert!(app.shows("decide-need-option"));
    press(&mut app, "2");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("b"));
    press(&mut app, "2");
    assert_eq!(draft(&mut app).choice, None);
    app.click("decide-primary");
    assert!(
        matches!(stage(&mut app), Stage::Reviewing { .. }),
        "nothing is picked, so there is nothing to decide with"
    );
}

#[gpui::test]
fn pressing_another_option_moves_the_pick_and_letting_go_keeps_the_words(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    open_first(&mut app);
    focus_note(&mut app);
    app.visual.simulate_input("why");
    app.visual.run_until_parked();
    app.click("decide-option-1");
    app.click("decide-option-2");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("b"));
    app.click("decide-option-2");
    assert_eq!(
        draft(&mut app),
        Draft {
            choice: None,
            text: "why".into()
        }
    );
}

#[gpui::test]
fn a_number_typed_in_the_note_is_text_and_picks_nothing(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    open_first(&mut app);
    focus_note(&mut app);
    app.visual.simulate_input("2");
    app.visual.run_until_parked();
    assert_eq!(draft(&mut app).choice, None);
    assert_eq!(draft(&mut app).text, "2");
}

#[gpui::test]
fn the_words_written_are_the_draft_and_come_back_with_the_request(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    open_first(&mut app);
    focus_note(&mut app);
    app.visual.simulate_input("why");
    app.visual.run_until_parked();
    assert_eq!(draft(&mut app).text, "why");
    press(&mut app, "escape");
    app.view.update(&mut *app.visual, |view, cx| {
        view.inbox = view.inbox.with_filters(view.inbox.filters().clone());
        cx.notify();
    });
    let key = first_key(&mut app);
    app.view.update_in(&mut *app.visual, |view, window, cx| {
        view.open_item(&key, window, cx);
    });
    let shown = app.view.read_with(&*app.visual, |view, cx| {
        view.note.read(cx).value().to_string()
    });
    assert_eq!(shown, "why");
}

#[gpui::test]
fn where_a_key_can_sign_the_buttons_say_what_they_do_and_a_decision_needs_an_option(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    assert!(app.shows("decide-primary") && app.shows("decide-comment"));
    assert!(app.shows("decide-need-option"));
    assert!(!app.shows("decide-unavailable"));
    app.click("decide-option-1");
    assert!(!app.shows("decide-need-option"));
}

#[gpui::test]
fn the_primary_button_prepares_the_decision_only_when_it_can_be_pressed(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    app.click("decide-primary");
    assert!(
        matches!(stage(&mut app), Stage::Reviewing { .. }),
        "nothing is picked"
    );
    app.click("decide-option-1");
    app.click("decide-primary");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
}

#[gpui::test]
fn a_comment_sends_the_words_without_the_option(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    app.click("decide-option-1");
    focus_note(&mut app);
    app.visual.simulate_input("a thought");
    app.visual.run_until_parked();
    app.click("decide-comment");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
}

#[gpui::test]
fn ctrl_enter_sends_from_anywhere_in_the_open_request_when_the_primary_could_be_pressed(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    press(&mut app, "ctrl-enter");
    assert!(
        matches!(stage(&mut app), Stage::Reviewing { notice: None }),
        "nothing is picked, and the key says nothing about it"
    );
    app.click("decide-option-2");
    press(&mut app, "ctrl-enter");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
}

#[gpui::test]
fn ctrl_enter_sends_from_the_note_and_adds_no_line_to_it(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    focus_note(&mut app);
    app.visual.simulate_input("why");
    press(&mut app, "ctrl-enter");
    assert!(
        matches!(stage(&mut app), Stage::Reviewing { .. }),
        "nothing is picked"
    );
    assert_eq!(draft(&mut app).text, "why", "the key is no new line");
    app.click("decide-option-2");
    focus_note(&mut app);
    press(&mut app, "cmd-enter");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
    assert_eq!(draft(&mut app).text, "why");
}

#[gpui::test]
fn where_no_key_can_sign_ctrl_enter_sends_nothing(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    open_first(&mut app);
    app.click("decide-option-2");
    press(&mut app, "ctrl-enter");
    assert!(matches!(stage(&mut app), Stage::Reviewing { .. }));
}

#[gpui::test]
fn words_past_the_limit_are_told_and_cannot_be_sent(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    app.click("decide-option-1");
    assert!(!app.shows("decide-over"));
    let too_long = "a".repeat(4001);
    app.view.update_in(&mut *app.visual, |view, window, cx| {
        view.note
            .update(cx, |input, cx| input.set_value(too_long, window, cx));
    });
    app.visual.run_until_parked();
    assert!(app.shows("decide-over"));
    app.click("decide-primary");
    assert!(matches!(stage(&mut app), Stage::Reviewing { .. }));
}

#[gpui::test]
fn a_rewritten_explanation_holds_the_box_until_it_is_read(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    app.click("decide-option-1");
    assert!(!app.shows("decide-held"));
    app.answer(decision("two"));
    app.reread();
    app.visual.run_until_parked();
    assert!(app.shows("decide-held"));
    assert_eq!(stage(&mut app), Stage::Held);
    app.click("decide-primary");
    assert_eq!(
        stage(&mut app),
        Stage::Held,
        "nothing is sent while it is held"
    );
    assert_eq!(
        draft(&mut app).choice.as_deref(),
        Some("a"),
        "what was picked stays"
    );
    app.click("decide-held-read");
    assert!(!app.shows("decide-held"));
    assert!(matches!(stage(&mut app), Stage::Reviewing { .. }));
}

/// The fixture decision, read from a node whose log holds one entry for it in `state`.
fn logged(state: serde_json::Value) -> Answer {
    logged_for("d-1", state)
}

/// The same, with the entry being that of the envelope `id`.
pub(super) fn logged_for(id: &str, state: serde_json::Value) -> Answer {
    let entry = json!({
        "id": id, "org": "acme", "team": "app", "kind": "answer", "target": "r-1",
        "choice": "a", "text": "go", "decidedAt": "2026-01-02T00:00:00Z", "state": state,
    });
    Answer::Logged(Box::new(decision("one")), json!({ "entries": [entry] }))
}

fn queued() -> Answer {
    logged(json!({"kind": "queued", "attempts": 0, "nextAt": "2026-01-02T00:00:00Z"}))
}

fn refused() -> Answer {
    logged(json!({"kind": "refused", "message": "no request waits"}))
}

/// The first option chosen, confirmed, and the node's answer taken in.
fn decide_the_first(app: &mut Harness<'_>) {
    press(app, "1");
    press(app, "ctrl-enter");
    app.click("confirm-send");
    app.visual.run_until_parked();
}

#[gpui::test]
fn a_request_whose_decision_the_node_holds_says_it_is_on_its_way_and_takes_no_other(
    cx: &mut TestAppContext,
) {
    for words in [Words::English, Words::Japanese] {
        let mut app = start(cx, words, queued());
        let rig = can_sign(&mut app);
        open_first(&mut app);
        assert!(app.shows("decide-queued"));
        assert!(!app.shows("decide-box"));
        press(&mut app, "1");
        press(&mut app, "ctrl-enter");
        assert!(!app.shows("confirm-send"), "nothing to confirm");
        assert_eq!(rig.key.lock().unwrap().asked, 0);
        assert!(rig.node.lock().unwrap().taken.is_empty());
    }
}

#[gpui::test]
fn a_decision_the_team_refused_is_told_with_its_reason_and_the_box_is_there(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, refused());
    can_sign(&mut app);
    open_first(&mut app);
    assert!(app.shows("decide-refused-by-team"));
    assert!(app.shows("decide-box"));
    assert!(!app.shows("decide-queued"));
}

#[gpui::test]
fn after_a_decision_is_sent_the_next_read_says_what_the_node_holds(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    open_first(&mut app);
    assert!(!app.shows("decide-queued"));
    assert!(!app.shows("decide-refused-by-team"));
    app.answer(queued());
    decide_the_first(&mut app);
    assert_eq!(rig.node.lock().unwrap().taken.len(), 1);
    assert!(app.shows("decide-queued"));
    open_first(&mut app);
    assert!(app.shows("decide-queued"), "a second look offers no box");
    assert!(!app.shows("decide-box"));
}

#[gpui::test]
fn a_decision_sent_and_then_refused_by_the_team_is_decided_again(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    open_first(&mut app);
    decide_the_first(&mut app);
    let sent = String::from(rig.node.lock().unwrap().taken[0].body.id.clone());
    assert!(!app.shows("decide-box"), "sent");
    app.answer(logged_for(
        &sent,
        json!({"kind": "refused", "message": "no request waits"}),
    ));
    app.reread();
    app.visual.run_until_parked();
    assert!(app.shows("decide-refused-by-team"));
    assert!(app.shows("decide-box"));
    decide_the_first(&mut app);
    assert_eq!(rig.node.lock().unwrap().taken.len(), 2);
}

/// The log still tells of an earlier refusal when the request is opened again, since no read succeeded after the send.
#[gpui::test]
fn a_request_opened_again_before_the_log_knows_the_decision_offers_no_second_one(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, refused());
    can_sign(&mut app);
    open_first(&mut app);
    app.answer(Answer::Fail(Error::Rejected(503)));
    decide_the_first(&mut app);
    open_first(&mut app);
    assert!(!app.shows("decide-box"));
    assert!(!app.shows("decide-refused-by-team"));
}

/// The team refused an earlier decision. The person decides again, the node takes it, and the read after it fails.
#[gpui::test]
fn a_read_that_fails_after_a_decision_was_taken_offers_no_second_one(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, refused());
    let rig = can_sign(&mut app);
    open_first(&mut app);
    assert!(app.shows("decide-box"));
    app.answer(Answer::Fail(Error::Rejected(503)));
    decide_the_first(&mut app);
    assert_eq!(rig.node.lock().unwrap().taken.len(), 1);
    assert!(!app.shows("decide-refused-by-team"), "the node took it");
    assert!(!app.shows("decide-box"), "and it is not asked for again");
}

/// Every team was read once. Now another device has decided, and one other team cannot be read.
#[gpui::test]
fn a_read_that_misses_a_team_still_takes_the_box_of_a_queued_decision(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    can_sign(&mut app);
    open_first(&mut app);
    assert!(app.shows("decide-box"));
    let Answer::Logged(_, log) = queued() else {
        unreachable!("queued() is a logged answer");
    };
    app.answer(Answer::Logged(
        Box::new(Answer::TeamFails(Error::Transport)),
        log,
    ));
    app.reread();
    app.visual.run_until_parked();
    assert!(
        !app.shows("decide-box"),
        "the log, as last read, says queued"
    );
}

/// No decision was refused before. The node takes the decision, the read after it fails, and the person opens the
/// request again.
#[gpui::test]
fn a_first_decision_taken_is_not_offered_again_before_the_log_knows_it(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    open_first(&mut app);
    app.answer(Answer::Fail(Error::Rejected(503)));
    decide_the_first(&mut app);
    assert_eq!(rig.node.lock().unwrap().taken.len(), 1);
    assert!(!app.shows("decide-box"), "sent");
    open_first(&mut app);
    assert!(
        !app.shows("decide-box"),
        "the node took it, and the log does not say it was refused"
    );
}

/// A comment decides nothing, so the request stays open: its box is there again even while no read succeeds.
#[gpui::test]
fn a_request_opened_again_after_a_comment_has_its_box_though_the_reads_fail(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    open_first(&mut app);
    app.answer(Answer::Fail(Error::Rejected(503)));
    focus_note(&mut app);
    app.visual.simulate_input("a thought");
    app.visual.run_until_parked();
    app.click("decide-comment");
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!(rig.node.lock().unwrap().taken.len(), 1);
    open_first(&mut app);
    assert!(app.shows("decide-box"));
}
