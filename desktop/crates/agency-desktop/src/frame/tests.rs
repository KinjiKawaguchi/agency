mod awaited_tests;
mod restarted_tests;
mod signing_tests;

use super::FrameView;
use crate::inbox::{InboxView, Read, SignInGone};
use crate::pair::{AddThisApp, Backend, NewBackend, PairView};
use crate::talk::{ConversationOpener, ConversationRead, TalkRead, TalkView, no_conversation};
use desktop_client::{
    Error,
    talk::{Agent, Conversation, ConversationList, Custody, TalkWith},
};
use desktop_inbox::AccountKey;
use desktop_pairing::Screen;
use desktop_talk::Page;
use desktop_words::{PairingSystem, Words};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use gpui_component::Root;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;

fn agent(unread: Option<u32>) -> Agent {
    Agent {
        org: "acme".into(),
        team: "app".into(),
        team_label: "App".into(),
        talk_with: TalkWith::new("lead").unwrap(),
        label: "Lead".into(),
        state: None,
        org_agent: None,
        last: None,
        is_awaiting_reply: false,
        unread,
        takes_custody: vec![Custody::Hardware],
    }
}

fn answer(unread: Vec<Option<u32>>) -> ConversationList {
    ConversationList {
        agents: unread.into_iter().map(agent).collect(),
        unavailable: vec![],
    }
}

/// A page backend that asks nothing and reads nothing: the frame only shows the page.
struct Still;

impl Backend for Still {
    fn ask(&mut self, screen: &Screen, _: &str) -> Screen {
        screen.clone()
    }

    fn read(&mut self, screen: &Screen) -> Screen {
        screen.clone()
    }

    fn into_signing(self: Box<Self>) -> Option<crate::pair::Signers> {
        None
    }

    fn replace_key(&mut self) -> bool {
        false
    }
}

struct Harness<'a> {
    inbox: Entity<InboxView>,
    talk: Entity<TalkView>,
    frame: Entity<FrameView>,
    visual: &'a mut VisualTestContext,
    reads: Arc<AtomicUsize>,
    /// How often the talk page said the sign-in is gone.
    gone: Arc<AtomicUsize>,
}

impl Harness<'_> {
    fn is_drawn(&mut self, selector: &'static str) -> bool {
        self.visual.run_until_parked();
        self.visual.debug_bounds(selector).is_some()
    }

    /// The page the frame shows now: a selector drawn once stays in the test's bounds, so what is drawn cannot say it.
    fn page(&mut self) -> Page {
        self.visual.run_until_parked();
        self.frame
            .read_with(self.visual, |frame, cx| frame.shown_page(cx))
    }

    fn wait(&mut self, seconds: u64) {
        self.visual
            .executor()
            .advance_clock(Duration::from_secs(seconds));
        self.visual.run_until_parked();
    }

    fn click(&mut self, selector: &'static str) {
        self.visual.run_until_parked();
        let bounds = self.visual.debug_bounds(selector).expect(selector);
        self.visual
            .simulate_click(bounds.center(), Modifiers::default());
        self.visual.run_until_parked();
    }
}

/// A frame whose talk read gives `result` each time; the inbox in it never reads.
fn open(
    cx: &mut TestAppContext,
    result: impl Fn() -> Result<Option<ConversationList>, Error> + Send + Sync + 'static,
) -> Harness<'_> {
    open_with(cx, result, no_conversation())
}

fn open_with(
    cx: &mut TestAppContext,
    result: impl Fn() -> Result<Option<ConversationList>, Error> + Send + Sync + 'static,
    opener: ConversationOpener,
) -> Harness<'_> {
    open_with_page(cx, result, opener, false)
}

/// The same, with the page where the app asks to be added when `has_page`.
fn open_with_page(
    cx: &mut TestAppContext,
    result: impl Fn() -> Result<Option<ConversationList>, Error> + Send + Sync + 'static,
    opener: ConversationOpener,
    has_page: bool,
) -> Harness<'_> {
    let new_backend =
        has_page.then(|| Box::new(|| Box::new(Still) as Box<dyn Backend>) as NewBackend);
    open_with_backend(cx, result, opener, new_backend)
}

/// The same, with the page that asks with what `new_backend` makes, if there is one.
fn open_with_backend(
    cx: &mut TestAppContext,
    result: impl Fn() -> Result<Option<ConversationList>, Error> + Send + Sync + 'static,
    opener: ConversationOpener,
    new_backend: Option<NewBackend>,
) -> Harness<'_> {
    cx.update(gpui_component::init);
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = reads.clone();
    let read_talk: TalkRead = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        result()
    });
    let account = AccountKey::new("http://127.0.0.1:4711", "alice").unwrap();
    let gone = Arc::new(AtomicUsize::new(0));
    let mut shown = None;
    let mut talk_view = None;
    let mut inbox_view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let read: Read = Arc::new(|| Err(Error::Transport));
        let inbox = cx.new(|cx| InboxView::new(account.clone(), read, Words::English, window, cx));
        let talk =
            cx.new(|cx| TalkView::new(account, read_talk, opener, Words::English, window, cx));
        let counted = gone.clone();
        cx.subscribe(&talk, move |_, _, SignInGone, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
        let add = new_backend.map(|new_backend| {
            cx.new(|cx| {
                PairView::new(
                    new_backend,
                    PairingSystem::Windows,
                    Words::English,
                    window,
                    cx,
                )
            })
        });
        inbox_view = Some(inbox.clone());
        let frame = cx.new(|cx| FrameView::new(inbox, talk.clone(), add, Words::English, cx));
        shown = Some(frame.clone());
        talk_view = Some(talk);
        Root::new(frame, window, cx)
    });
    visual.run_until_parked();
    Harness {
        inbox: inbox_view.unwrap(),
        talk: talk_view.unwrap(),
        frame: shown.unwrap(),
        visual,
        reads,
        gone,
    }
}

#[gpui::test]
fn a_node_with_no_talk_shows_the_inbox_and_no_rail(cx: &mut TestAppContext) {
    let mut frame = open(cx, || Ok(None));
    assert!(frame.is_drawn("inbox-loading"));
    assert!(!frame.is_drawn("rail"));
    assert!(!frame.is_drawn("rail-talk"));
}

#[gpui::test]
fn a_node_that_does_not_answer_keeps_talk_in_the_rail_and_one_that_refuses_takes_it_out(
    cx: &mut TestAppContext,
) {
    for error in [Error::NotAdmitted, Error::Rejected(404)] {
        let mut frame = open(cx, move || Err(error));
        assert!(!frame.is_drawn("rail"), "{error:?}");
    }
    let mut frame = open(cx, || Err(Error::Transport));
    assert!(frame.is_drawn("rail-talk"));
    frame.click("rail-talk");
    assert_eq!(frame.page(), Page::Talk);
}

#[gpui::test]
fn a_sign_in_the_node_does_not_take_is_the_sign_ins_to_mend_and_a_refusal_is_the_accounts(
    cx: &mut TestAppContext,
) {
    // 401: the sign-in ended or is not known to the node. The app is told to start the sign-in again, and talk stays
    // in the rail (nothing says the account has none); the next sign-in builds the frame again and asks again.
    for error in [Error::SignInNotTaken, Error::Redirect, Error::WrongAccount] {
        let mut frame = open(cx, move || Err(error));
        assert!(frame.is_drawn("rail-talk"), "{error:?}");
        assert_eq!(frame.gone.load(Ordering::SeqCst), 1, "{error:?}");
    }
    // 403 and 404: talk is not the account's. It leaves the rail, and no sign-in mends that.
    for error in [Error::NotAdmitted, Error::Rejected(404), Error::Transport] {
        let frame = open(cx, move || Err(error));
        assert_eq!(frame.gone.load(Ordering::SeqCst), 0, "{error:?}");
    }
}

#[gpui::test]
fn after_a_good_sign_in_talk_is_in_the_rail_again(cx: &mut TestAppContext) {
    let is_signed_in = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let checked = is_signed_in.clone();
    let mut frame = open(cx, move || {
        if checked.load(Ordering::SeqCst) {
            Ok(Some(answer(vec![None])))
        } else {
            Err(Error::SignInNotTaken)
        }
    });
    assert!(frame.is_drawn("rail-talk"));
    assert_eq!(frame.gone.load(Ordering::SeqCst), 1);
    // The sign-in is made again: the app builds a frame whose first read the node now answers.
    is_signed_in.store(true, Ordering::SeqCst);
    let mut again = open(cx, move || Ok(Some(answer(vec![None]))));
    assert!(again.is_drawn("rail-talk"));
    assert_eq!(again.gone.load(Ordering::SeqCst), 0);
}

#[gpui::test]
fn a_node_with_talk_has_a_rail_that_leads_to_talk_and_back(cx: &mut TestAppContext) {
    let mut frame = open(cx, || Ok(Some(answer(vec![None]))));
    assert!(frame.is_drawn("rail-inbox") && frame.is_drawn("rail-talk"));
    assert!(!frame.is_drawn("talk-page"));
    assert_eq!(frame.page(), Page::Inbox);
    frame.click("rail-talk");
    assert_eq!(frame.page(), Page::Talk);
    assert!(frame.is_drawn("talk-page"));
    frame.click("rail-inbox");
    assert_eq!(frame.page(), Page::Inbox);
}

#[gpui::test]
fn a_node_that_stops_offering_talk_takes_the_person_back_to_the_inbox(cx: &mut TestAppContext) {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut frame = open(cx, move || match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Ok(Some(answer(vec![None]))),
        _ => Ok(None),
    });
    frame.click("rail-talk");
    assert_eq!(frame.page(), Page::Inbox, "the second read says no talk");
    assert!(!frame.is_drawn("rail-talk-unread"));
}

#[gpui::test]
fn talk_is_read_again_each_time_it_is_opened_and_not_for_the_inbox(cx: &mut TestAppContext) {
    let mut frame = open(cx, || Ok(Some(answer(vec![None]))));
    assert_eq!(frame.reads.load(Ordering::SeqCst), 1);
    frame.click("rail-talk");
    assert_eq!(frame.reads.load(Ordering::SeqCst), 2);
    frame.click("rail-talk");
    assert_eq!(frame.reads.load(Ordering::SeqCst), 2, "already there");
    frame.click("rail-inbox");
    assert_eq!(frame.reads.load(Ordering::SeqCst), 2);
}

#[gpui::test]
fn the_rail_says_the_nodes_count_only_when_it_is_whole_and_more_than_none(cx: &mut TestAppContext) {
    for (unread, drawn) in [
        (vec![Some(2), Some(1)], true),
        (vec![Some(0)], false),
        (vec![Some(2), None], false),
        (vec![None], false),
    ] {
        let mut frame = open(cx, move || Ok(Some(answer(unread.clone()))));
        assert_eq!(frame.is_drawn("rail-talk-unread"), drawn);
        assert!(
            !frame.is_drawn("rail-inbox-unread"),
            "the count belongs to talk"
        );
    }
}

#[gpui::test]
fn a_narrow_window_has_the_rail_below_the_page(cx: &mut TestAppContext) {
    let frame = open(cx, || Ok(Some(answer(vec![None]))));
    frame.visual.simulate_resize(size(px(480.), px(800.)));
    frame.visual.run_until_parked();
    let rail = frame.visual.debug_bounds("rail").unwrap();
    assert!(
        rail.top() > px(400.),
        "below the page, in a window 800 high"
    );
    assert!(rail.size.width > rail.size.height, "a bar, not a column");
    frame.visual.simulate_resize(size(px(1000.), px(800.)));
    frame.visual.run_until_parked();
    let rail = frame.visual.debug_bounds("rail").unwrap();
    assert!(rail.size.height > rail.size.width, "a column, not a bar");
}

#[gpui::test]
fn talk_has_no_count_where_the_node_has_no_talk_or_was_not_read(cx: &mut TestAppContext) {
    for result in [Ok(None), Err(Error::Transport)] {
        let frame = open(cx, move || result.clone());
        let unread = frame.talk.read_with(frame.visual, |talk, _| talk.unread());
        assert_eq!(unread, None);
    }
    let frame = open(cx, || Ok(Some(answer(vec![Some(1), Some(1_234)]))));
    let unread = frame.talk.read_with(frame.visual, |talk, _| talk.unread());
    assert_eq!(unread.as_deref(), Some("1,235"));
}

fn quiet_conversation() -> Conversation {
    Conversation {
        org: "acme".into(),
        team: "app".into(),
        team_label: "App".into(),
        talk_with: TalkWith::new("lead").unwrap(),
        label: "Lead".into(),
        state: None,
        read_at: Some("2026-12-07T09:00:00Z".into()),
        is_awaiting_reply: true,
        has_stopped_asking: false,
        entries: vec![],
    }
}

#[gpui::test]
fn a_conversation_is_not_read_while_the_person_is_on_another_page_and_is_when_back(
    cx: &mut TestAppContext,
) {
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = reads.clone();
    let opener: ConversationOpener = Arc::new(move |_| {
        let counted = counted.clone();
        let read: ConversationRead = Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(Some(quiet_conversation()))
        });
        read
    });
    let mut frame = open_with(cx, || Ok(Some(answer(vec![None]))), opener);
    frame.click("rail-talk");
    frame.click("talk-row-0");
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    frame.wait(3);
    assert_eq!(reads.load(Ordering::SeqCst), 2, "read while it is the page");
    frame.click("rail-inbox");
    frame.wait(60);
    assert_eq!(reads.load(Ordering::SeqCst), 2, "not read from the inbox");
    assert!(
        frame
            .talk
            .read_with(frame.visual, |talk, _| talk.is_conversation_open())
    );
    frame.click("rail-talk");
    assert_eq!(
        reads.load(Ordering::SeqCst),
        3,
        "read at once on coming back"
    );
    assert!(
        frame.is_drawn("conversation-page"),
        "the same conversation is there"
    );
    frame.wait(3);
    assert_eq!(reads.load(Ordering::SeqCst), 4);
}

impl Harness<'_> {
    fn is_adding(&mut self) -> bool {
        self.visual.run_until_parked();
        self.frame
            .read_with(self.visual, |frame, _| frame.is_adding())
    }

    fn ask_for_the_page_from_the_inbox(&mut self) {
        self.inbox.update(self.visual, |_, cx| {
            cx.emit(AddThisApp { refused_by: None })
        });
        self.visual.run_until_parked();
    }

    fn ask_for_the_page_from_talk(&mut self) {
        self.talk.update(self.visual, |_, cx| {
            cx.emit(AddThisApp { refused_by: None })
        });
        self.visual.run_until_parked();
    }
}

#[gpui::test]
fn a_notice_in_the_inbox_opens_the_page_that_adds_the_app_and_going_back_closes_it(
    cx: &mut TestAppContext,
) {
    let mut frame = open_with_page(cx, || Ok(None), no_conversation(), true);
    assert!(!frame.is_adding());
    frame.ask_for_the_page_from_the_inbox();
    assert!(frame.is_adding());
    assert!(frame.is_drawn("pair"));
    frame.click("pair-back");
    assert!(!frame.is_adding());
    assert_eq!(frame.page(), Page::Inbox);
}

#[gpui::test]
fn a_notice_in_talk_opens_it_too_and_a_page_of_the_rail_leaves_it(cx: &mut TestAppContext) {
    let mut frame = open_with_page(cx, || Ok(Some(answer(vec![None]))), no_conversation(), true);
    assert!(frame.is_drawn("rail-talk"));
    frame.ask_for_the_page_from_talk();
    assert!(frame.is_adding());
    assert!(frame.is_drawn("pair"));
    frame.click("rail-talk");
    assert!(!frame.is_adding());
    assert_eq!(frame.page(), Page::Talk);
}

#[gpui::test]
fn a_frame_without_the_page_ignores_the_ask_and_keeps_the_page_the_person_was_on(
    cx: &mut TestAppContext,
) {
    let mut frame = open_with_page(cx, || Ok(None), no_conversation(), false);
    frame.ask_for_the_page_from_the_inbox();
    frame.ask_for_the_page_from_talk();
    assert!(!frame.is_adding());
    assert!(!frame.is_drawn("pair"));
    assert!(frame.is_drawn("inbox-loading"));
}

impl Harness<'_> {
    fn on_screen(&mut self) -> Option<String> {
        self.visual.run_until_parked();
        self.frame.read_with(self.visual, |frame, cx| {
            frame
                .conversation_on_screen(cx)
                .map(|place| format!("{}/{}/{}", place.org, place.team, place.talk_with.as_str()))
        })
    }
}

#[gpui::test]
fn the_conversation_on_the_screen_is_the_one_open_on_talk_while_talk_is_shown(
    cx: &mut TestAppContext,
) {
    let opener: ConversationOpener =
        Arc::new(|_| Arc::new(|| Ok(Some(quiet_conversation()))) as ConversationRead);
    let mut frame = open_with_page(cx, || Ok(Some(answer(vec![None]))), opener, true);
    frame.click("rail-talk");
    assert_eq!(frame.on_screen(), None, "the list is no conversation");
    frame.click("talk-row-0");
    assert_eq!(frame.on_screen().as_deref(), Some("acme/app/lead"));
    frame.ask_for_the_page_from_talk();
    assert_eq!(
        frame.on_screen(),
        None,
        "the page that adds the app covers it"
    );
    frame.click("rail-talk");
    assert_eq!(frame.on_screen().as_deref(), Some("acme/app/lead"));
    frame.click("rail-inbox");
    assert_eq!(
        frame.on_screen(),
        None,
        "open on talk, but talk is not shown"
    );
}
