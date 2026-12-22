use super::{
    ConversationOpener, ConversationRead, Drafts, TalkRead, TalkView, Writes, no_conversation,
};
use crate::inbox::SignInGone;
use desktop_client::{
    Error,
    talk::{
        Agent, AgentState, ConversationList, Custody, LastEntry, LastKind, TalkWith, UnreadTeam,
    },
};
use desktop_inbox::AccountKey;
use desktop_inbox::Failure;
use desktop_words::Words;
use gpui::{AppContext, Entity, Focusable, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use std::sync::{Arc, Mutex};

pub(super) type Answer = Result<Option<ConversationList>, Error>;

pub(super) fn agent(
    team: &str,
    label: &str,
    unread: Option<u32>,
    is_awaiting_reply: bool,
) -> Agent {
    Agent {
        org: "acme".into(),
        team: team.into(),
        team_label: team.to_uppercase(),
        talk_with: TalkWith::new(&label.to_lowercase()).unwrap(),
        label: label.into(),
        state: None,
        org_agent: None,
        last: None,
        is_awaiting_reply,
        unread,
        takes_custody: vec![Custody::Hardware],
    }
}

pub(super) fn list(agents: Vec<Agent>, unavailable: &[(&str, &str)]) -> Answer {
    Ok(Some(ConversationList {
        agents,
        unavailable: unavailable
            .iter()
            .map(|(org, team)| UnreadTeam {
                org: (*org).into(),
                team: (*team).into(),
            })
            .collect(),
    }))
}

struct Harness<'a> {
    view: Entity<TalkView>,
    visual: &'a mut VisualTestContext,
    answer: Arc<Mutex<Answer>>,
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

    fn type_in_search(&mut self, text: &'static str) {
        let search = self
            .view
            .read_with(self.visual, |view, _| view.search.clone());
        self.visual.update(|window, cx| {
            search.update(cx, |input, cx| input.set_value(text, window, cx));
        });
        self.visual.run_until_parked();
    }

    fn is_choosing(&mut self) -> bool {
        self.view.read_with(self.visual, |view, _| view.is_choosing)
    }

    fn query(&mut self) -> String {
        self.view
            .read_with(self.visual, |view, _| view.filter.query.clone())
    }

    fn height_of(&mut self, selector: &'static str) -> f32 {
        self.visual.run_until_parked();
        self.visual
            .debug_bounds(selector)
            .expect(selector)
            .size
            .height
            .into()
    }
}

fn open(cx: &mut TestAppContext, first: Answer) -> Harness<'_> {
    open_with(cx, first, false)
}

/// `is_unanswered`: the read is cancelled, so that the page is seen as it is while the node has not answered.
fn open_with(cx: &mut TestAppContext, first: Answer, is_unanswered: bool) -> Harness<'_> {
    cx.update(gpui_component::init);
    let answer = Arc::new(Mutex::new(first));
    let shared = answer.clone();
    let read: TalkRead = Arc::new(move || shared.lock().unwrap().clone());
    let account = AccountKey::new("http://127.0.0.1:4711", "alice").unwrap();
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let talk = cx
            .new(|cx| TalkView::new(account, read, no_conversation(), Words::English, window, cx));
        if is_unanswered {
            // The read is dropped before it can answer: the page is seen as it is while the node has not.
            talk.update(cx, |talk, _| talk.task = None);
        }
        view = Some(talk.clone());
        Root::new(talk, window, cx)
    });
    let view = view.unwrap();
    visual.run_until_parked();
    Harness {
        view,
        visual,
        answer,
    }
}

fn three() -> Answer {
    list(
        vec![
            agent("app", "Lead", Some(2), true),
            agent("app", "Coder", Some(0), false),
            agent("web", "Writer", None, false),
        ],
        &[],
    )
}

#[gpui::test]
fn a_row_is_drawn_for_each_agent_and_a_badge_only_for_a_count_above_none(cx: &mut TestAppContext) {
    let mut talk = open(cx, three());
    assert!(
        talk.is_drawn("talk-row-0") && talk.is_drawn("talk-row-1") && talk.is_drawn("talk-row-2")
    );
    assert!(!talk.is_drawn("talk-row-3"));
    assert!(talk.is_drawn("talk-row-0-unread"));
    assert!(!talk.is_drawn("talk-row-1-unread"), "0 is no badge");
    assert!(!talk.is_drawn("talk-row-2-unread"), "no count is no badge");
    assert!(talk.is_drawn("talk-counts"));
    assert!(
        !talk.is_drawn("talk-unread-total"),
        "a count the node did not give for every agent"
    );
}

#[gpui::test]
fn the_total_of_new_replies_is_said_when_every_agent_gave_a_count(cx: &mut TestAppContext) {
    let mut talk = open(
        cx,
        list(
            vec![
                agent("app", "Lead", Some(2), false),
                agent("app", "Coder", Some(0), false),
            ],
            &[],
        ),
    );
    assert!(talk.is_drawn("talk-unread-total"));
}

#[gpui::test]
fn a_node_that_has_no_agent_says_so_only_when_every_team_was_read(cx: &mut TestAppContext) {
    let mut talk = open(cx, list(vec![], &[]));
    assert!(talk.is_drawn("talk-empty"));
    assert!(
        !talk.is_drawn("talk-counts") && !talk.is_drawn("talk-search"),
        "no head for no agent"
    );
    assert!(!talk.is_drawn("talk-missing"));
    let mut talk = open(cx, list(vec![], &[("acme", "app")]));
    assert!(talk.is_drawn("talk-missing"));
    assert!(
        !talk.is_drawn("talk-empty"),
        "a team that could not be read is not one with no agent"
    );
}

#[gpui::test]
fn a_failed_read_is_a_failure_with_reading_again_and_no_agent(cx: &mut TestAppContext) {
    let mut talk = open(cx, Err(Error::Transport));
    assert!(talk.is_drawn("talk-failed") && talk.is_drawn("talk-read-again"));
    assert!(!talk.is_drawn("talk-rows"));
    *talk.answer.lock().unwrap() = three();
    talk.click("talk-read-again");
    assert!(talk.is_drawn("talk-rows"));
}

#[gpui::test]
fn the_words_typed_narrow_the_rows_and_a_match_of_none_says_so(cx: &mut TestAppContext) {
    let mut talk = open(cx, three());
    let all = talk.height_of("talk-rows");
    talk.type_in_search("lead");
    assert!(talk.height_of("talk-rows") < all, "one row of three");
    assert!(talk.is_drawn("talk-remove-query"));
    talk.click("talk-remove-query");
    assert_eq!(talk.query(), "", "the chip takes the words off");
    assert_eq!(talk.height_of("talk-rows"), all);
    talk.type_in_search("lead");
    assert!(!talk.is_drawn("talk-no-match"));
    talk.type_in_search("nobody");
    assert!(talk.is_drawn("talk-no-match"));
}

#[gpui::test]
fn a_chosen_team_narrows_the_rows_and_comes_off_by_its_chip(cx: &mut TestAppContext) {
    let mut talk = open(cx, three());
    let all = talk.height_of("talk-rows");
    assert!(!talk.is_drawn("talk-choices"), "closed until asked for");
    talk.click("talk-teams-trigger");
    assert!(talk.is_drawn("talk-choices"));
    assert!(talk.is_choosing());
    talk.click("talk-teams-trigger");
    assert!(!talk.is_choosing(), "the same button closes it");
    talk.click("talk-teams-trigger");
    talk.click("talk-team-1");
    assert!(
        talk.height_of("talk-rows") < all,
        "the web team has one agent"
    );
    assert!(talk.is_drawn("talk-remove-team-0"));
    talk.click("talk-remove-team-0");
    assert_eq!(talk.height_of("talk-rows"), all);
}

#[gpui::test]
fn the_filter_is_kept_while_the_list_is_read_again(cx: &mut TestAppContext) {
    let mut talk = open(cx, three());
    let all = talk.height_of("talk-rows");
    talk.type_in_search("lead");
    talk.view.update(talk.visual, |view, cx| view.refresh(cx));
    talk.visual.run_until_parked();
    assert!(talk.height_of("talk-rows") < all);
}

#[gpui::test]
fn nothing_is_drawn_of_the_agents_before_the_node_has_answered(cx: &mut TestAppContext) {
    let mut talk = open_with(cx, three(), true);
    assert!(talk.visual.debug_bounds("talk-loading").is_some());
    assert!(talk.visual.debug_bounds("talk-rows").is_none());
    assert!(talk.visual.debug_bounds("talk-counts").is_none());
    talk.view.update(talk.visual, |view, cx| view.refresh(cx));
    assert!(
        talk.is_drawn("talk-rows"),
        "and the agents come with the answer"
    );
}

fn detailed() -> Answer {
    let mut lead = agent("app", "Lead", None, true);
    lead.state = Some(AgentState::Working);
    lead.last = Some(LastEntry {
        at: "2026-11-29T12:05:00Z".into(),
        kind: LastKind::Reply,
        text: Some("Done.".into()),
    });
    let mut held = agent("app", "Coder", None, false);
    held.state = Some(AgentState::Unknown);
    held.last = Some(LastEntry {
        at: "2026-11-29T12:05:00Z".into(),
        kind: LastKind::Held,
        text: None,
    });
    list(vec![lead, held, agent("web", "Writer", None, false)], &[])
}

#[gpui::test]
fn a_row_says_what_the_agent_does_and_what_was_last_said_and_nothing_it_was_not_told(
    cx: &mut TestAppContext,
) {
    let mut talk = open(cx, detailed());
    assert!(talk.is_drawn("talk-row-0-state") && talk.is_drawn("talk-row-0-awaiting"));
    assert!(talk.is_drawn("talk-row-0-last") && talk.is_drawn("talk-row-0-last-text"));
    assert!(!talk.is_drawn("talk-row-0-nothing"));
    assert!(
        talk.is_drawn("talk-row-1-last"),
        "a held reply has its time"
    );
    assert!(
        !talk.is_drawn("talk-row-1-last-text"),
        "and none of its words"
    );
    assert!(
        !talk.is_drawn("talk-row-1-state"),
        "a state the team did not give is not idle"
    );
    assert!(!talk.is_drawn("talk-row-1-awaiting"));
    assert!(talk.is_drawn("talk-row-2-nothing"));
    assert!(!talk.is_drawn("talk-row-2-last"));
}

#[test]
fn each_failure_has_its_own_words_in_each_language() {
    use super::status::failure_line;
    for words in [Words::English, Words::Japanese] {
        let lines: Vec<_> = [
            Failure::Unreachable,
            Failure::Refused,
            Failure::Other,
            Failure::UpdateApp,
            Failure::UpdateNode,
        ]
        .map(|failure| failure_line(words, failure))
        .to_vec();
        for (index, line) in lines.iter().enumerate() {
            assert!(!line.is_empty());
            assert!(!lines[..index].contains(line), "{line}");
        }
    }
    assert_eq!(
        failure_line(Words::English, Failure::Unreachable),
        "The node cannot be reached. Try again in a moment."
    );
    assert_eq!(
        failure_line(Words::English, Failure::Refused),
        "The node did not give the answer."
    );
}

#[gpui::test]
fn the_search_takes_no_more_than_160_characters(cx: &mut TestAppContext) {
    let mut talk = open(cx, three());
    let search = talk
        .view
        .read_with(talk.visual, |view, _| view.search.clone());
    talk.visual
        .update(|window, cx| window.focus(&search.read(cx).focus_handle(cx)));
    talk.visual.simulate_input(&"a".repeat(159));
    assert_eq!(talk.query().chars().count(), 159);
    talk.visual.simulate_input("a");
    assert_eq!(talk.query().chars().count(), 160, "the last one it takes");
    talk.visual.simulate_input("a");
    assert_eq!(talk.query().chars().count(), 160, "one more is not taken");
}

/// A talk page whose list is `list` and whose conversations are the one `conversation` gives.
fn open_opening(
    cx: &mut TestAppContext,
    list: Answer,
    counts: (
        Arc<std::sync::atomic::AtomicUsize>,
        Arc<std::sync::atomic::AtomicUsize>,
    ),
    conversation: Result<Option<desktop_client::talk::Conversation>, Error>,
) -> (Entity<TalkView>, &mut VisualTestContext) {
    open_keeping(cx, list, counts, conversation, Drafts::default())
}

/// The same page, whose boxes keep their words in `drafts`, as the app's do across a sign-in.
fn open_keeping(
    cx: &mut TestAppContext,
    list: Answer,
    counts: (
        Arc<std::sync::atomic::AtomicUsize>,
        Arc<std::sync::atomic::AtomicUsize>,
    ),
    conversation: Result<Option<desktop_client::talk::Conversation>, Error>,
    drafts: Drafts,
) -> (Entity<TalkView>, &mut VisualTestContext) {
    open_speaking(cx, list, counts, conversation, drafts, None)
}

/// The same page, whose boxes have voice input with `speech`.
pub(super) fn open_speaking(
    cx: &mut TestAppContext,
    list: Answer,
    (opened, list_reads): (
        Arc<std::sync::atomic::AtomicUsize>,
        Arc<std::sync::atomic::AtomicUsize>,
    ),
    conversation: Result<Option<desktop_client::talk::Conversation>, Error>,
    drafts: Drafts,
    speech: Option<super::Speech>,
) -> (Entity<TalkView>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let read: TalkRead = Arc::new(move || {
        list_reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        list.clone()
    });
    let opener: ConversationOpener = Arc::new(move |place| {
        assert_eq!((place.org.as_str(), place.team.as_str()), ("acme", "app"));
        opened.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let answer = conversation.clone();
        let read: ConversationRead = Arc::new(move || answer.clone());
        read
    });
    let account = AccountKey::new("http://127.0.0.1:4711", "alice").unwrap();
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let talk = cx.new(|cx| {
            TalkView::new(account, read, opener, Words::English, window, cx).with_writes(
                Writes::unavailable(Arc::new(|_| Arc::new(|_| Err(Error::Transport))), drafts)
                    .with_speech(speech),
            )
        });
        view = Some(talk.clone());
        Root::new(talk, window, cx)
    });
    visual.run_until_parked();
    (view.unwrap(), visual)
}

pub(super) fn click(visual: &mut VisualTestContext, selector: &'static str) {
    visual.run_until_parked();
    let bounds = visual.debug_bounds(selector).expect(selector);
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui::test]
fn a_row_opens_its_conversation_in_place_of_the_list_and_back_returns_to_a_list_read_again(
    cx: &mut TestAppContext,
) {
    let opened = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let list_reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (reads, listed) = (opened.clone(), list_reads.clone());
    let (talk, visual) = open_opening(
        cx,
        list(
            vec![
                agent("app", "Lead", Some(2), false),
                agent("web", "Designer", None, false),
            ],
            &[],
        ),
        (opened, list_reads),
        Ok(Some(conversation_of("Lead"))),
    );
    assert_eq!(listed.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(visual.debug_bounds("conversation-page").is_none());
    click(visual, "talk-row-0");
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(talk.read_with(visual, |talk, _| talk.open.is_some()));
    assert!(visual.debug_bounds("conversation-page").is_some());
    click(visual, "conversation-back");
    assert!(talk.read_with(visual, |talk, _| talk.open.is_none()));
    assert_eq!(
        listed.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "the list is read again"
    );
}

#[gpui::test]
fn a_conversation_that_finds_the_sign_in_gone_tells_the_app_through_the_talk_page(
    cx: &mut TestAppContext,
) {
    let opened = (
        Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    );
    let gone = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = gone.clone();
    let (talk, visual) = open_opening(
        cx,
        list(vec![agent("app", "Lead", None, false)], &[]),
        opened,
        Err(Error::Redirect),
    );
    visual.update(|_, cx| {
        cx.subscribe(&talk, move |_, _: &SignInGone, _| {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        })
        .detach();
    });
    click(visual, "talk-row-0");
    assert_eq!(gone.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[gpui::test]
fn a_conversation_is_closed_when_the_node_stops_having_talk_for_the_account(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_component::init);
    let answer = Arc::new(Mutex::new(list(
        vec![agent("app", "Lead", None, false)],
        &[],
    )));
    let shared = answer.clone();
    let read: TalkRead = Arc::new(move || shared.lock().unwrap().clone());
    let opener: ConversationOpener = Arc::new(|_| Arc::new(|| Ok(Some(conversation_of("Lead")))));
    let account = AccountKey::new("http://127.0.0.1:4711", "alice").unwrap();
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let talk = cx.new(|cx| TalkView::new(account, read, opener, Words::English, window, cx));
        view = Some(talk.clone());
        Root::new(talk, window, cx)
    });
    let talk = view.unwrap();
    visual.run_until_parked();
    click(visual, "talk-row-0");
    assert!(talk.read_with(visual, |talk, _| talk.open.is_some()));
    *answer.lock().unwrap() = Err(Error::NotAdmitted);
    talk.update(visual, |talk, cx| talk.refresh(cx));
    visual.run_until_parked();
    assert!(talk.read_with(visual, |talk, _| talk.open.is_none()));
}

/// Leaving the conversation ends its reads: back, or another page of the rail.
#[gpui::test]
fn a_conversation_left_is_not_read_again(cx: &mut TestAppContext) {
    let opened = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let list_reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let reads = opened.clone();
    let (_talk, visual) = open_opening(
        cx,
        list(vec![agent("app", "Lead", Some(2), false)], &[]),
        (opened, list_reads),
        Ok(Some(conversation_of("Lead"))),
    );
    click(visual, "talk-row-0");
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 1);
    click(visual, "conversation-back");
    visual
        .executor()
        .advance_clock(std::time::Duration::from_secs(60));
    visual.run_until_parked();
    assert_eq!(
        reads.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "no read after back"
    );
}

pub(super) fn conversation_of(label: &str) -> desktop_client::talk::Conversation {
    desktop_client::talk::Conversation {
        org: "acme".into(),
        team: "app".into(),
        team_label: "APP".into(),
        talk_with: TalkWith::new(&label.to_lowercase()).unwrap(),
        label: label.into(),
        state: None,
        read_at: Some("2026-12-07T09:00:00Z".into()),
        is_awaiting_reply: false,
        has_stopped_asking: false,
        entries: vec![],
    }
}

#[gpui::test]
fn what_was_written_in_a_conversation_is_there_when_it_is_opened_again_and_no_second_box_is_made(
    cx: &mut TestAppContext,
) {
    let opened = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let list_reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (talk, visual) = open_opening(
        cx,
        list(vec![agent("app", "Lead", Some(2), false)], &[]),
        (opened, list_reads),
        Ok(Some(conversation_of("Lead"))),
    );
    click(visual, "talk-row-0");
    assert!(visual.debug_bounds("composer").is_some());
    let composer = talk.read_with(visual, |talk, _| {
        talk.composers.values().next().unwrap().clone()
    });
    composer.update_in(visual, |composer, window, cx| {
        composer.write("half a thought", window, cx);
    });
    click(visual, "conversation-back");
    click(visual, "talk-row-0");
    assert_eq!(talk.read_with(visual, |talk, _| talk.composers.len()), 1);
    let again = talk.read_with(visual, |talk, _| {
        talk.composers.values().next().unwrap().clone()
    });
    assert_eq!(
        again, composer,
        "the box of the conversation is the one opened before"
    );
    assert_eq!(
        again.read_with(visual, |composer, cx| composer.text(cx)),
        "half a thought"
    );
}

/// What each box of the page holds, by conversation.
fn boxes_of(talk: &Entity<TalkView>, visual: &mut VisualTestContext) -> Vec<(String, String)> {
    let boxes = talk.read_with(visual, |talk, _| {
        talk.composers
            .iter()
            .map(|(place, composer)| (place.talk_with.as_str().to_owned(), composer.clone()))
            .collect::<Vec<_>>()
    });
    let mut held: Vec<_> = boxes
        .into_iter()
        .map(|(who, composer)| {
            (
                who,
                composer.read_with(visual, |composer, cx| composer.text(cx)),
            )
        })
        .collect();
    held.sort();
    held
}

fn fresh_counts() -> (
    Arc<std::sync::atomic::AtomicUsize>,
    Arc<std::sync::atomic::AtomicUsize>,
) {
    (
        Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    )
}

#[gpui::test]
fn words_written_before_a_sign_in_ended_are_in_the_box_of_that_conversation_after_signing_in_and_no_other(
    cx: &mut TestAppContext,
) {
    let agents = || {
        list(
            vec![
                agent("app", "Lead", Some(2), false),
                agent("app", "Designer", None, false),
            ],
            &[],
        )
    };
    let drafts = Drafts::default();
    let (before, visual) = open_keeping(
        cx,
        agents(),
        fresh_counts(),
        Ok(Some(conversation_of("Lead"))),
        drafts.clone(),
    );
    click(visual, "talk-row-0");
    let composer = before.read_with(visual, |talk, _| {
        talk.composers.values().next().unwrap().clone()
    });
    composer.update_in(visual, |composer, window, cx| {
        composer.write("the words before the sign-in ended", window, cx)
    });
    drop((before, composer));
    // The sign-in ended and came back: the page is built again, over the same drafts.
    let (after, visual) = open_keeping(
        cx,
        agents(),
        fresh_counts(),
        Ok(Some(conversation_of("Lead"))),
        drafts,
    );
    click(visual, "talk-row-0");
    let opened = boxes_of(&after, visual);
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].1, "the words before the sign-in ended");
    click(visual, "conversation-back");
    click(visual, "talk-row-1");
    let both = boxes_of(&after, visual);
    assert_eq!(both.len(), 2);
    let others: Vec<_> = both.iter().filter(|(who, _)| *who != opened[0].0).collect();
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].1, "", "another conversation's box is not filled");
}

#[gpui::test]
fn a_box_that_was_emptied_keeps_nothing_for_the_next_page(cx: &mut TestAppContext) {
    let drafts = Drafts::default();
    let (talk, visual) = open_keeping(
        cx,
        list(vec![agent("app", "Lead", Some(2), false)], &[]),
        fresh_counts(),
        Ok(Some(conversation_of("Lead"))),
        drafts.clone(),
    );
    click(visual, "talk-row-0");
    let composer = talk.read_with(visual, |talk, _| {
        talk.composers.values().next().unwrap().clone()
    });
    let place = talk.read_with(visual, |talk, _| {
        talk.composers.keys().next().unwrap().clone()
    });
    composer.update_in(visual, |composer, window, cx| {
        composer.write("words", window, cx)
    });
    assert_eq!(drafts.of(&place), "words");
    composer.update_in(visual, |composer, window, cx| {
        composer.write("", window, cx)
    });
    assert_eq!(drafts.of(&place), "");
}
