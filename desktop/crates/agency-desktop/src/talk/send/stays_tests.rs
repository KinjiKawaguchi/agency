//! A message that was written is on the screen from the press to the node's own copy: in the box while the key and the
//! node are asked, and in the conversation, said to be on its way, from the moment the node took it until the
//! conversation read holds the copy. The page and the box are the real ones; the key signs for real, and the node and
//! the reads are answered as each test says. A selector that was drawn once stays in the window's map of drawn bounds, so
//! what goes away is checked by the state it was drawn from, and what appears by the selector it first draws.
use super::ComposerView;
use super::tests::{FakeNode, QUEUED, input_of, parts};
use crate::talk::conversation::{ConversationRead, ConversationView};
use desktop_client::{
    Error,
    talk::{Conversation, Entry, MessageAnswer, MessageState, TalkWith},
};
use desktop_words::Words;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

type Answer = Result<Option<Conversation>, Error>;

const READ_AT: &str = "2026-12-07T09:00:00Z";
const WORDS: &str = "Where are we on the sign-in page?";

fn conversation(entries: Vec<Entry>) -> Conversation {
    Conversation {
        org: "acme".into(),
        team: "app".into(),
        team_label: "App".into(),
        talk_with: TalkWith::new("lead").unwrap(),
        label: "Lead".into(),
        state: None,
        read_at: Some(READ_AT.into()),
        is_awaiting_reply: false,
        has_stopped_asking: false,
        entries,
    }
}

/// The node's copy of the message `id`, as it reads it back.
fn copy_of(id: &str) -> Entry {
    Entry::Message {
        id: id.into(),
        at: READ_AT.into(),
        text: WORDS.into(),
        state: MessageState::Queued,
        reason: None,
    }
}

/// An earlier entry of the thread, which the message is written after.
fn reply_to_an_earlier_one() -> Entry {
    Entry::Reply {
        id: "r-1".into(),
        at: READ_AT.into(),
        text: "Working on it.".into(),
        in_reply_to: vec![],
        is_written_again: false,
    }
}

struct Stage<'a> {
    composer: Entity<ComposerView>,
    visual: &'a mut VisualTestContext,
    node: Arc<Mutex<FakeNode>>,
    /// What the node answers to the next read of the conversation.
    heard: Arc<Mutex<Answer>>,
}

/// A page over `first`, with the box under it, which signs; the node answers `answers` to the posts.
fn stage(
    cx: &mut TestAppContext,
    answers: Vec<Result<MessageAnswer, Error>>,
    first: Conversation,
) -> Stage<'_> {
    cx.update(gpui_component::init);
    let (parts, _, node) = parts(answers, true, None);
    let heard: Arc<Mutex<Answer>> = Arc::new(Mutex::new(Ok(Some(first))));
    let shared = heard.clone();
    let read: ConversationRead = Arc::new(move || shared.lock().unwrap().clone());
    let mut composer = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let box_ = cx.new(|cx| ComposerView::new(parts, Words::English, window, cx));
        let view = cx.new(|cx| {
            ConversationView::new("Lead".into(), read, Words::English, cx)
                .with_composer(box_.clone(), cx)
        });
        composer = Some(box_);
        Root::new(view, window, cx)
    });
    visual.run_until_parked();
    Stage {
        composer: composer.unwrap(),
        visual,
        node,
        heard,
    }
}

impl Stage<'_> {
    fn is_drawn(&mut self, selector: &'static str) -> bool {
        self.visual.run_until_parked();
        self.visual.debug_bounds(selector).is_some()
    }

    fn write(&mut self, text: &str) {
        let text = text.to_owned();
        self.composer.update_in(self.visual, |view, window, cx| {
            view.input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        });
        self.visual.run_until_parked();
    }

    fn field(&mut self) -> String {
        self.composer.read_with(self.visual, |view, cx| {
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

    fn wait(&mut self, seconds: u64) {
        self.visual
            .executor()
            .advance_clock(Duration::from_secs(seconds));
        self.visual.run_until_parked();
    }

    /// The texts of the messages the box keeps on the page for the node's copy.
    fn kept(&mut self) -> Vec<String> {
        self.composer.read_with(self.visual, |view, _| {
            view.sent()
                .as_slice()
                .iter()
                .map(|message| message.text.clone())
                .collect()
        })
    }

    /// The id the one message that was posted was made with.
    fn posted_id(&self) -> String {
        let posted = self.node.lock().unwrap().posted.clone();
        input_of(&posted[0]).message.body.id.as_str().to_owned()
    }

    /// The words are on the screen: in the field, or in the thread as the entry at `index`.
    fn is_shown_at(&mut self, index: usize) -> bool {
        let in_thread = self.kept().iter().any(|text| text == WORDS)
            && self.is_drawn(["entry-0-text", "entry-1-text"][index]);
        self.field() == WORDS || in_thread
    }
}

#[gpui::test]
fn a_message_the_node_took_stays_in_the_conversation_until_its_copy_takes_its_place(
    cx: &mut TestAppContext,
) {
    let earlier = reply_to_an_earlier_one();
    let mut stage = stage(cx, vec![QUEUED], conversation(vec![earlier.clone()]));
    stage.write(WORDS);
    assert!(stage.is_shown_at(1), "in the box before the press");
    stage.click("composer-send");
    // The node took it, and the read that follows does not hold it yet: the words left the box for the conversation,
    // after the entry that was there, said to be on their way.
    assert_eq!(stage.field(), "");
    assert_eq!(stage.kept(), vec![WORDS.to_owned()]);
    assert!(stage.is_drawn("entry-0-text"));
    assert!(stage.is_drawn("entry-1-text"));
    assert!(stage.is_drawn("entry-1-sending"));
    assert!(!stage.is_drawn("entry-0-sending"));
    assert!(!stage.is_drawn("entry-1-status"));
    // A later read that still does not hold it changes nothing.
    stage.wait(15);
    assert!(stage.is_drawn("entry-1-sending"));
    assert_eq!(stage.kept(), vec![WORDS.to_owned()]);
    // The node's copy is read: it is in the same place, the mark is gone, and the page keeps nothing for it.
    let id = stage.posted_id();
    *stage.heard.lock().unwrap() = Ok(Some(conversation(vec![earlier, copy_of(&id)])));
    stage.wait(15);
    assert!(stage.is_drawn("entry-1-text"));
    assert!(
        stage.is_drawn("entry-1-status"),
        "it says where it stands, as the node does"
    );
    assert!(!stage.is_drawn("entry-2"), "one message, not two");
    assert!(stage.kept().is_empty(), "nothing is drawn from the box now");
}

#[gpui::test]
fn a_read_that_fails_leaves_the_message_where_it_is(cx: &mut TestAppContext) {
    let mut stage = stage(cx, vec![QUEUED], conversation(vec![]));
    stage.write(WORDS);
    stage.click("composer-send");
    // A conversation with a message in it is not one with nothing written: the message is drawn as the first entry.
    assert!(stage.is_drawn("entry-0-text"));
    assert!(stage.is_drawn("entry-0-sending"));
    *stage.heard.lock().unwrap() = Err(Error::Transport);
    stage.wait(15);
    assert!(stage.is_drawn("conversation-stale"), "the read failed");
    assert!(stage.is_drawn("entry-0-text"));
    assert!(stage.is_drawn("entry-0-sending"));
    let id = stage.posted_id();
    *stage.heard.lock().unwrap() = Ok(Some(conversation(vec![copy_of(&id)])));
    stage.wait(15);
    assert!(stage.is_drawn("entry-0-status"));
    assert!(stage.kept().is_empty());
}

#[gpui::test]
fn the_words_are_on_the_screen_at_every_step_of_a_send_that_fails_before_it_is_taken(
    cx: &mut TestAppContext,
) {
    let busy = Ok(MessageAnswer::Busy {
        retry_after_seconds: None,
    });
    let mut stage = stage(cx, vec![busy, QUEUED], conversation(vec![]));
    stage.write(WORDS);
    stage.click("composer-send");
    // The node did not take it: the words stay, with why and the way to send them again or to write again.
    assert!(stage.is_shown_at(0));
    assert_eq!(stage.field(), WORDS);
    assert!(stage.kept().is_empty());
    assert!(stage.is_drawn("composer-failure"));
    assert!(stage.is_drawn("composer-send-again"));
    assert!(stage.is_drawn("composer-write-again"));
    assert!(!stage.is_drawn("entry-0"), "nothing the node took yet");
    stage.click("composer-send-again");
    // Now the node took it: the words moved to the conversation, and are still there.
    assert!(stage.is_shown_at(0));
    assert_eq!(stage.field(), "");
    assert!(stage.is_drawn("entry-0-sending"));
    assert_eq!(stage.node.lock().unwrap().posted.len(), 2);
}

#[gpui::test]
fn a_message_the_node_refused_stays_in_the_box_with_why_and_is_never_kept_as_taken(
    cx: &mut TestAppContext,
) {
    let refused = Ok(MessageAnswer::Refused(Some(
        "the message expired, or its time is too far ahead".into(),
    )));
    let mut stage = stage(cx, vec![refused, QUEUED], conversation(vec![]));
    stage.write(WORDS);
    stage.click("composer-send");
    assert!(stage.is_shown_at(0));
    assert_eq!(stage.field(), WORDS);
    assert!(stage.is_drawn("composer-failure"));
    assert!(stage.is_drawn("composer-write-again"));
    assert!(stage.kept().is_empty());
    assert!(!stage.is_drawn("entry-0"));
    stage.click("composer-write-again");
    assert_eq!(stage.field(), WORDS, "the words are there to be sent anew");
    stage.click("composer-send");
    assert_eq!(stage.field(), "");
    assert_eq!(stage.kept(), vec![WORDS.to_owned()]);
}
