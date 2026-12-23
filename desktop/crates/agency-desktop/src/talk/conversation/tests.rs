use super::{Back, ConversationRead, ConversationView};
use crate::inbox::SignInGone;
use crate::talk::send::{ComposerView, Drafts, Parts, Sent, Sources, TalkSigning};
use desktop_client::{
    Error,
    talk::{AgentState, Conversation, Entry, MessageState, TalkWith},
};
use desktop_talk::Place;
use desktop_words::Words;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

type Answer = Result<Option<Conversation>, Error>;

const SENT: &str = "2026-12-07T09:00:00Z";

fn conversation(entries: Vec<Entry>) -> Conversation {
    Conversation {
        org: "acme".into(),
        team: "app".into(),
        team_label: "App".into(),
        talk_with: TalkWith::new("lead").unwrap(),
        label: "Lead".into(),
        state: None,
        read_at: Some(SENT.into()),
        is_awaiting_reply: false,
        has_stopped_asking: false,
        entries,
    }
}

fn message(id: &str, state: MessageState, reason: Option<&str>) -> Entry {
    Entry::Message {
        id: id.into(),
        at: SENT.into(),
        text: "Hello".into(),
        state,
        reason: reason.map(str::to_owned),
    }
}

fn reply(id: &str, is_written_again: bool) -> Entry {
    Entry::Reply {
        id: id.into(),
        at: SENT.into(),
        text: "Hi".into(),
        in_reply_to: vec![],
        is_written_again,
    }
}

fn many(count: usize) -> Vec<Entry> {
    (0..count)
        .map(|index| reply(&format!("r-{index}"), false))
        .collect()
}

struct Harness<'a> {
    view: Entity<ConversationView>,
    visual: &'a mut VisualTestContext,
    answer: Arc<Mutex<Answer>>,
    reads: Arc<AtomicUsize>,
    backs: Arc<AtomicUsize>,
    gone: Arc<AtomicUsize>,
}

impl Harness<'_> {
    fn is_drawn(&mut self, selector: &'static str) -> bool {
        self.visual.run_until_parked();
        self.visual.debug_bounds(selector).is_some()
    }

    fn click(&mut self, selector: &'static str) {
        self.visual.run_until_parked();
        let bounds = self.visual.debug_bounds(selector).expect(selector);
        self.visual
            .simulate_click(bounds.center(), Modifiers::default());
        self.visual.run_until_parked();
    }

    fn wait(&mut self, seconds: u64) {
        self.visual
            .executor()
            .advance_clock(Duration::from_secs(seconds));
        self.visual.run_until_parked();
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    fn is_all_shown(&mut self) -> bool {
        self.view
            .read_with(self.visual, |view, _| view.is_all_shown)
    }
}

fn open(cx: &mut TestAppContext, first: Answer) -> Harness<'_> {
    cx.update(gpui_component::init);
    let answer = Arc::new(Mutex::new(first));
    let reads = Arc::new(AtomicUsize::new(0));
    let (shared, counted) = (answer.clone(), reads.clone());
    let read: ConversationRead = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        shared.lock().unwrap().clone()
    });
    let (backs, gone) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (counted_backs, counted_gone) = (backs.clone(), gone.clone());
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let page = cx.new(|cx| ConversationView::new("Lead".into(), read, Words::English, cx));
        cx.subscribe(&page, move |_, _, _: &Back, _| {
            counted_backs.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        cx.subscribe(&page, move |_, _, _: &SignInGone, _| {
            counted_gone.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        view = Some(page.clone());
        Root::new(page, window, cx)
    });
    visual.run_until_parked();
    Harness {
        view: view.unwrap(),
        visual,
        answer,
        reads,
        backs,
        gone,
    }
}

#[gpui::test]
fn what_was_read_is_drawn_entry_by_entry_with_where_each_message_stands(cx: &mut TestAppContext) {
    let mut page = open(
        cx,
        Ok(Some(conversation(vec![
            message("m-1", MessageState::Queued, None),
            message("m-2", MessageState::Unknown, None),
            reply("r-1", true),
            Entry::Held {
                id: "h-1".into(),
                at: SENT.into(),
                in_reply_to: vec!["m-1".into()],
            },
        ]))),
    );
    for selector in [
        "conversation-page",
        "conversation-back",
        "entry-0-text",
        "entry-0-status",
        "entry-1-status",
        "entry-2-text",
        "entry-2-again",
        "entry-3-held",
        "entry-0-time",
    ] {
        assert!(page.is_drawn(selector), "{selector}");
    }
    assert!(!page.is_drawn("entry-4"), "four entries are four entries");
    assert!(
        !page.is_drawn("entry-3-text"),
        "a held reply has no words of its own"
    );
    assert!(
        !page.is_drawn("entry-2-status"),
        "a reply has no state line"
    );
    assert!(!page.is_drawn("conversation-fold"));
    assert!(!page.is_drawn("conversation-empty"));
}

#[gpui::test]
fn a_message_that_did_not_arrive_says_so_and_a_delivered_one_says_nothing(cx: &mut TestAppContext) {
    let mut page = open(
        cx,
        Ok(Some(conversation(vec![
            message("m-1", MessageState::Delivered, None),
            message("m-2", MessageState::Expired, None),
            message(
                "m-3",
                MessageState::Refused,
                Some("this team takes no messages now"),
            ),
        ]))),
    );
    assert!(page.is_drawn("entry-1-refusal-Expired"));
    assert!(page.is_drawn("entry-2-refusal-TakesNone"));
    assert!(!page.is_drawn("entry-0-refusal-Node"));
    assert!(
        !page.is_drawn("entry-1-status"),
        "the refusal line is the line"
    );
}

#[gpui::test]
fn nothing_written_and_not_read_yet_are_two_things(cx: &mut TestAppContext) {
    let mut page = open(cx, Ok(Some(conversation(vec![]))));
    assert!(page.is_drawn("conversation-empty"));
    assert!(!page.is_drawn("conversation-reading"));
    let mut unread = conversation(vec![reply("r-1", false)]);
    unread.read_at = None;
    *page.answer.lock().unwrap() = Ok(Some(unread));
    page.wait(15);
    assert!(page.is_drawn("conversation-reading"));
}

#[gpui::test]
fn the_newest_eight_show_and_the_earlier_ones_come_when_asked(cx: &mut TestAppContext) {
    let mut page = open(cx, Ok(Some(conversation(many(9)))));
    assert!(page.is_drawn("conversation-fold"));
    assert!(page.is_drawn("entry-7"));
    assert!(
        !page.is_drawn("entry-8"),
        "eight of nine are drawn at first"
    );
    assert!(!page.is_all_shown());
    page.click("conversation-earlier");
    assert!(page.is_all_shown());
    assert!(page.is_drawn("entry-8"));
}

#[gpui::test]
fn the_way_to_the_first_entry_also_shows_them_all(cx: &mut TestAppContext) {
    let mut page = open(cx, Ok(Some(conversation(many(12)))));
    page.click("conversation-first");
    assert!(page.is_all_shown());
    assert!(page.is_drawn("entry-11"));
}

#[gpui::test]
fn an_away_agent_a_reply_awaited_and_a_failed_later_read_are_each_said(cx: &mut TestAppContext) {
    let mut away = conversation(vec![reply("r-1", false)]);
    away.state = Some(AgentState::Away);
    away.is_awaiting_reply = true;
    let mut page = open(cx, Ok(Some(away)));
    assert!(page.is_drawn("conversation-away"));
    assert!(page.is_drawn("conversation-waiting"));
    assert!(!page.is_drawn("conversation-stale"));
    *page.answer.lock().unwrap() = Err(Error::Transport);
    page.wait(3);
    assert!(
        page.is_drawn("conversation-stale"),
        "what was read stays, and says it is older"
    );
    assert!(page.is_drawn("entry-0-text"));
}

#[gpui::test]
fn a_later_read_that_works_takes_the_note_of_the_failed_one_away(cx: &mut TestAppContext) {
    let mut page = open(cx, Ok(Some(conversation(vec![reply("r-1", false)]))));
    *page.answer.lock().unwrap() = Err(Error::Transport);
    page.wait(15);
    assert!(page.is_drawn("conversation-stale"));
    assert!(
        page.view
            .read_with(page.visual, |view, _| view.failure.is_some())
    );
    *page.answer.lock().unwrap() = Ok(Some(conversation(vec![reply("r-1", false)])));
    page.wait(15);
    assert!(
        page.view
            .read_with(page.visual, |view, _| view.failure.is_none())
    );
}

#[gpui::test]
fn a_first_read_that_failed_says_so_and_can_be_read_again(cx: &mut TestAppContext) {
    let mut page = open(cx, Err(Error::Transport));
    assert!(page.is_drawn("conversation-failed"));
    assert!(!page.is_drawn("entry-0"));
    page.wait(14);
    assert_eq!(
        page.reads(),
        1,
        "a read that failed is not asked again before 15 s"
    );
    page.wait(1);
    assert_eq!(page.reads(), 2, "and is asked again after it");
    let before = page.reads();
    *page.answer.lock().unwrap() = Ok(Some(conversation(vec![reply("r-1", false)])));
    page.click("conversation-read-again");
    assert_eq!(page.reads(), before + 1);
    assert!(page.is_drawn("entry-0-text"));
}

#[gpui::test]
fn a_conversation_the_node_has_none_of_says_so(cx: &mut TestAppContext) {
    for answer in [Ok(None), Err(Error::Rejected(404))] {
        let mut page = open(cx, answer);
        assert!(page.is_drawn("conversation-missing"));
        assert!(!page.is_drawn("conversation-failed"));
    }
}

#[gpui::test]
fn the_conversation_is_read_again_as_soon_as_a_reply_is_awaited_or_less_often_when_quiet(
    cx: &mut TestAppContext,
) {
    let mut awaiting = conversation(vec![message("m-1", MessageState::Queued, None)]);
    awaiting.is_awaiting_reply = true;
    let mut page = open(cx, Ok(Some(awaiting)));
    assert_eq!(page.reads(), 1);
    page.wait(2);
    assert_eq!(page.reads(), 1, "not yet after 2 s");
    page.wait(1);
    assert_eq!(page.reads(), 2, "after 3 s");
    *page.answer.lock().unwrap() = Ok(Some(conversation(vec![reply("r-1", false)])));
    page.wait(3);
    assert_eq!(page.reads(), 3);
    page.wait(14);
    assert_eq!(page.reads(), 3, "quiet: not yet after 14 s");
    page.wait(1);
    assert_eq!(page.reads(), 4, "quiet: after 15 s");
}

#[gpui::test]
fn a_sign_in_that_is_gone_is_told_to_the_app_and_a_failure_of_any_other_kind_is_not(
    cx: &mut TestAppContext,
) {
    for (error, is_gone) in [
        (Error::Redirect, true),
        (Error::SignInNotTaken, true),
        (Error::WrongAccount, true),
        (Error::Transport, false),
        (Error::NotAdmitted, false),
        (Error::Rejected(500), false),
    ] {
        let page = open(cx, Err(error));
        assert_eq!(
            page.gone.load(Ordering::SeqCst),
            usize::from(is_gone),
            "{error:?}"
        );
    }
}

#[gpui::test]
fn going_back_says_so_once(cx: &mut TestAppContext) {
    let mut page = open(cx, Ok(Some(conversation(vec![]))));
    page.click("conversation-back");
    assert_eq!(page.backs.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn a_refusal_or_a_gone_sign_in_is_not_read_again_until_asked(cx: &mut TestAppContext) {
    for answer in [
        Err(Error::NotAdmitted),
        Err(Error::Rejected(400)),
        Err(Error::Rejected(410)),
        Err(Error::Rejected(429)),
        Err(Error::Rejected(499)),
        Err(Error::SignInNotTaken),
    ] {
        let mut page = open(cx, answer.clone());
        assert_eq!(page.reads(), 1);
        page.wait(120);
        assert_eq!(page.reads(), 1, "{answer:?}");
    }
}

#[gpui::test]
fn a_failure_that_may_pass_and_a_conversation_not_there_yet_are_read_again(
    cx: &mut TestAppContext,
) {
    for answer in [
        Err(Error::Transport),
        Err(Error::Rejected(500)),
        Err(Error::Rejected(500)),
        Err(Error::Rejected(503)),
        Err(Error::Rejected(399)),
        Err(Error::Rejected(404)),
        Ok(None),
    ] {
        let mut page = open(cx, answer.clone());
        page.wait(15);
        assert_eq!(page.reads(), 2, "{answer:?}");
    }
}

#[gpui::test]
fn a_failure_that_may_pass_is_read_again_and_a_good_answer_after_a_refusal_resumes_the_reads(
    cx: &mut TestAppContext,
) {
    let mut page = open(cx, Err(Error::NotAdmitted));
    page.wait(120);
    assert_eq!(page.reads(), 1);
    *page.answer.lock().unwrap() = Ok(Some(conversation(vec![reply("r-1", false)])));
    page.click("conversation-read-again");
    assert_eq!(page.reads(), 2);
    page.wait(15);
    assert_eq!(page.reads(), 3, "reading again once a read worked");
}

/// A refusal (403, the account is not the team's owner) ends the reads: no read follows it, even while the last read
/// awaited a reply, and the earlier conversation is not drawn under the refusal.
#[gpui::test]
fn a_refused_read_is_not_read_again_and_drops_what_was_read(cx: &mut TestAppContext) {
    let mut awaiting = conversation(vec![message("m-1", MessageState::Queued, None)]);
    awaiting.is_awaiting_reply = true;
    let mut page = open(cx, Ok(Some(awaiting)));
    *page.answer.lock().unwrap() = Err(Error::NotAdmitted);
    page.wait(3);
    assert_eq!(page.reads(), 2, "the refused read");
    page.wait(60);
    assert_eq!(page.reads(), 2, "no read after a refusal");
    assert!(
        !page.is_drawn("entry-0-text"),
        "the refused account's conversation stays on the page"
    );
}

#[gpui::test]
fn reads_stop_while_paused_and_go_on_when_resumed_unless_they_had_ended(cx: &mut TestAppContext) {
    let mut page = open(cx, Ok(Some(conversation(vec![reply("r-1", false)]))));
    page.view.update(page.visual, |view, _| view.pause());
    page.wait(120);
    assert_eq!(page.reads(), 1, "no read while paused");
    assert!(page.is_drawn("entry-0-text"), "what was read stays");
    page.view.update(page.visual, |view, cx| view.resume(cx));
    page.visual.run_until_parked();
    assert_eq!(page.reads(), 2, "read at once when resumed");
    *page.answer.lock().unwrap() = Err(Error::NotAdmitted);
    page.wait(15);
    page.view.update(page.visual, |view, cx| view.resume(cx));
    page.wait(120);
    assert_eq!(page.reads(), 3, "a refused conversation is not resumed");
}

/// A page with a box under its thread, which cannot sign (only what the box tells the page is tried).
fn open_with_box(cx: &mut TestAppContext, first: Answer) -> (Harness<'_>, Entity<ComposerView>) {
    cx.update(gpui_component::init);
    let answer = Arc::new(Mutex::new(first));
    let reads = Arc::new(AtomicUsize::new(0));
    let (shared, counted) = (answer.clone(), reads.clone());
    let read: ConversationRead = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        shared.lock().unwrap().clone()
    });
    let gone = Arc::new(AtomicUsize::new(0));
    let counted_gone = gone.clone();
    let (mut view, mut composer) = (None, None);
    let (_, visual) = cx.add_window_view(|window, cx| {
        let parts = Parts {
            place: Place {
                org: "acme".into(),
                team: "app".into(),
                talk_with: TalkWith::new("lead").unwrap(),
            },
            label: "Lead".into(),
            signing: TalkSigning::Unavailable,
            post: Arc::new(|_| Err(Error::Transport)),
            custody: None,
            sources: Sources::system(),
            drafts: Drafts::default(),
            speech: None,
        };
        let box_ = cx.new(|cx| ComposerView::new(parts, Words::English, window, cx));
        let page = cx.new(|cx| {
            ConversationView::new("Lead".into(), read, Words::English, cx)
                .with_composer(box_.clone(), cx)
        });
        cx.subscribe(&page, move |_, _, _: &SignInGone, _| {
            counted_gone.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        (view, composer) = (Some(page.clone()), Some(box_));
        Root::new(page, window, cx)
    });
    visual.run_until_parked();
    let harness = Harness {
        view: view.unwrap(),
        visual,
        answer,
        reads,
        backs: Arc::new(AtomicUsize::new(0)),
        gone,
    };
    (harness, composer.unwrap())
}

#[gpui::test]
fn the_box_is_under_a_conversation_that_was_read_and_a_message_it_sent_makes_a_read(
    cx: &mut TestAppContext,
) {
    let (mut page, composer) = open_with_box(cx, Ok(Some(conversation(many(1)))));
    assert!(page.is_drawn("composer"));
    let before = page.reads();
    composer.update(page.visual, |_, cx| cx.emit(Sent));
    page.visual.run_until_parked();
    assert_eq!(
        page.reads(),
        before + 1,
        "the conversation is read again at once"
    );
}

#[gpui::test]
fn a_sign_in_the_box_finds_gone_is_told_to_the_app(cx: &mut TestAppContext) {
    let (page, composer) = open_with_box(cx, Ok(Some(conversation(many(1)))));
    composer.update(page.visual, |_, cx| cx.emit(SignInGone));
    page.visual.run_until_parked();
    assert_eq!(page.gone.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn no_box_is_drawn_for_a_conversation_the_node_does_not_have(cx: &mut TestAppContext) {
    let (mut page, _) = open_with_box(cx, Ok(None));
    assert!(page.is_drawn("conversation-missing"));
    assert!(!page.is_drawn("composer"));
}
