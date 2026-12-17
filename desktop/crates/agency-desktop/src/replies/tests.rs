use super::{HidesTitles, ReplyWatch, Sources};
use crate::talk::{ConversationOpener, ConversationRead, TalkRead};
use desktop_client::{
    Error,
    talk::{Agent, Conversation, ConversationList, Custody, Entry, TalkWith},
};
use desktop_notify::{Notifier, Unshown};
use desktop_talk::Place;
use desktop_words::Words;
use gpui::{AppContext, Entity, TestAppContext};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

const ROUND: Duration = Duration::from_secs(3);

fn agent(talk_with: &str, label: &str, is_awaiting_reply: bool) -> Agent {
    Agent {
        org: "acme".into(),
        team: "app".into(),
        team_label: "App".into(),
        talk_with: TalkWith::new(talk_with).unwrap(),
        label: label.into(),
        state: None,
        org_agent: None,
        last: None,
        is_awaiting_reply,
        unread: None,
        takes_custody: vec![Custody::Hardware],
    }
}

fn place(talk_with: &str) -> Place {
    Place::of(&agent(talk_with, "", false))
}

fn conversation(talk_with: &str, label: &str, replies: &[&str]) -> Conversation {
    Conversation {
        org: "acme".into(),
        team: "app".into(),
        team_label: "App".into(),
        talk_with: TalkWith::new(talk_with).unwrap(),
        label: label.into(),
        state: None,
        read_at: None,
        is_awaiting_reply: true,
        has_stopped_asking: false,
        entries: replies
            .iter()
            .map(|id| Entry::Reply {
                id: (*id).into(),
                at: "2026-12-07T09:00:00Z".into(),
                text: "The words of the reply".into(),
                in_reply_to: vec![],
                is_written_again: false,
            })
            .collect(),
    }
}

#[derive(Default)]
struct Shown(Mutex<Vec<(String, String)>>);

impl Notifier for Shown {
    fn show(&self, title: &str, body: &str) -> Result<(), Unshown> {
        self.0.lock().unwrap().push((title.into(), body.into()));
        Ok(())
    }
}

/// What the stand-in node answers, changed by the test between rounds.
struct Node {
    list: Arc<Mutex<ConversationList>>,
    conversations: Arc<Mutex<HashMap<String, Conversation>>>,
    hides_titles: Arc<Mutex<Option<bool>>>,
    shown: Arc<Shown>,
    on_screen: Rc<RefCell<Option<Place>>>,
    _watch: Entity<ReplyWatch>,
}

impl Node {
    fn start(
        agents: Vec<Agent>,
        conversations: Vec<Conversation>,
        cx: &mut TestAppContext,
    ) -> Self {
        let list = Arc::new(Mutex::new(ConversationList {
            agents,
            unavailable: vec![],
        }));
        let conversations = Arc::new(Mutex::new(
            conversations
                .into_iter()
                .map(|one| (one.talk_with.as_str().to_owned(), one))
                .collect::<HashMap<_, _>>(),
        ));
        let hides_titles = Arc::new(Mutex::new(Some(false)));
        let shown = Arc::new(Shown::default());
        let on_screen = Rc::new(RefCell::new(None));
        let talk: TalkRead = {
            let list = list.clone();
            Arc::new(move || Ok(Some(list.lock().unwrap().clone())))
        };
        let opener: ConversationOpener = {
            let conversations = conversations.clone();
            Arc::new(move |place: Place| {
                let conversations = conversations.clone();
                let read: ConversationRead = Arc::new(move || {
                    conversations
                        .lock()
                        .unwrap()
                        .get(place.talk_with.as_str())
                        .cloned()
                        .map(Some)
                        .ok_or(Error::Rejected(404))
                });
                read
            })
        };
        let hides: HidesTitles = {
            let hides_titles = hides_titles.clone();
            // A node that cannot say is the same as one that hides them.
            Arc::new(move || match *hides_titles.lock().unwrap() {
                Some(hides) => Ok(hides),
                None => Err(Error::Transport),
            })
        };
        let sources = Sources {
            talk,
            opener,
            hides_titles: hides,
            notifier: shown.clone(),
        };
        let screen = on_screen.clone();
        let watch = cx.new(|cx| {
            ReplyWatch::new(
                sources,
                Box::new(move |_| screen.borrow().clone()),
                Words::English,
                cx,
            )
        });
        cx.run_until_parked();
        Self {
            list,
            conversations,
            hides_titles,
            shown,
            on_screen,
            _watch: watch,
        }
    }

    fn answer(&self, conversation: Conversation) {
        self.conversations
            .lock()
            .unwrap()
            .insert(conversation.talk_with.as_str().to_owned(), conversation);
    }

    fn rounds(&self, count: u32, cx: &mut TestAppContext) {
        for _ in 0..count {
            cx.executor().advance_clock(ROUND);
            cx.run_until_parked();
        }
    }

    fn shown(&self) -> Vec<(String, String)> {
        self.shown.0.lock().unwrap().clone()
    }
}

#[gpui::test]
fn a_reply_that_comes_while_the_app_runs_is_told_once(cx: &mut TestAppContext) {
    let node = Node::start(
        vec![agent("lead", "Lead", true)],
        vec![conversation("lead", "Lead", &["r-1"])],
        cx,
    );
    assert_eq!(
        node.shown(),
        vec![],
        "what was there at the start is not news"
    );
    node.answer(conversation("lead", "Lead", &["r-1", "r-2"]));
    node.rounds(1, cx);
    assert_eq!(
        node.shown(),
        vec![("Agency".to_owned(), "AI agent “Lead” replied".to_owned())],
        "never the words of the reply"
    );
    node.rounds(3, cx);
    assert_eq!(node.shown().len(), 1, "a reply is told once");
}

#[gpui::test]
fn a_reply_in_the_conversation_on_the_screen_is_not_told(cx: &mut TestAppContext) {
    let node = Node::start(
        vec![agent("lead", "Lead", true)],
        vec![conversation("lead", "Lead", &[])],
        cx,
    );
    *node.on_screen.borrow_mut() = Some(place("lead"));
    node.answer(conversation("lead", "Lead", &["r-1"]));
    node.rounds(2, cx);
    assert_eq!(node.shown(), vec![]);
    *node.on_screen.borrow_mut() = None;
    node.rounds(2, cx);
    assert_eq!(
        node.shown(),
        vec![],
        "a reply read on the screen is not told after"
    );
}

#[gpui::test]
fn a_node_that_hides_titles_or_cannot_say_has_no_label_told(cx: &mut TestAppContext) {
    let node = Node::start(
        vec![agent("lead", "Lead", true)],
        vec![conversation("lead", "Lead", &[])],
        cx,
    );
    *node.hides_titles.lock().unwrap() = Some(true);
    node.answer(conversation("lead", "Lead", &["r-1"]));
    node.rounds(1, cx);
    *node.hides_titles.lock().unwrap() = None;
    node.answer(conversation("lead", "Lead", &["r-1", "r-2"]));
    node.rounds(1, cx);
    let hidden = ("Agency".to_owned(), "An AI agent replied".to_owned());
    assert_eq!(node.shown(), vec![hidden.clone(), hidden]);
}

#[gpui::test]
fn a_conversation_that_stopped_awaiting_is_read_once_more(cx: &mut TestAppContext) {
    let node = Node::start(
        vec![agent("lead", "Lead", true)],
        vec![conversation("lead", "Lead", &[])],
        cx,
    );
    node.rounds(4, cx);
    assert_eq!(node.shown(), vec![]);
    // The reply is kept and the list stops saying the conversation awaits, both before the round that reads the list.
    node.answer(conversation("lead", "Lead", &["r-1"]));
    *node.list.lock().unwrap() = ConversationList {
        agents: vec![agent("lead", "Lead", false)],
        unavailable: vec![],
    };
    node.rounds(1, cx);
    assert_eq!(
        node.shown(),
        vec![("Agency".to_owned(), "AI agent “Lead” replied".to_owned())]
    );
}

#[gpui::test]
fn the_list_is_read_again_for_a_conversation_that_starts_awaiting(cx: &mut TestAppContext) {
    let node = Node::start(
        vec![agent("lead", "Lead", false)],
        vec![conversation("lead", "Lead", &[])],
        cx,
    );
    // The person writes from another device: the list says the conversation awaits a reply from its next read on.
    *node.list.lock().unwrap() = ConversationList {
        agents: vec![agent("lead", "Lead", true)],
        unavailable: vec![],
    };
    node.rounds(5, cx);
    node.answer(conversation("lead", "Lead", &["r-1"]));
    node.rounds(1, cx);
    assert_eq!(
        node.shown(),
        vec![("Agency".to_owned(), "AI agent “Lead” replied".to_owned())]
    );
}
