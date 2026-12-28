use super::{InboxView, Read, element_ids::row_id};
use desktop_client::{
    ClientIdentity, Error, ReadClient, ReadResponse, ReadRoute, ReadTransport, Result,
};
use desktop_inbox::{AccountKey, Group};
use desktop_words::Words;
use gpui::{
    AppContext, Bounds, Entity, Modifiers, TestAppContext, VisualTestContext, WindowBounds,
    WindowOptions,
};
use gpui_component::Root;
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

pub(super) fn fixture(name: &str) -> Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../testdata/client");
    serde_json::from_slice(&std::fs::read(root.join(name)).unwrap()).unwrap()
}

/// What the disposable node answers next.
#[derive(Clone)]
pub(super) enum Answer {
    Inbox {
        mine: Vec<&'static str>,
        roots: bool,
        reply: bool,
    },
    /// The fixture viewer, and this body as the one team's view.
    Team(Value),
    /// The same, from a node that lists `richRequests`, so that a request's explanation is kept.
    RichTeam(Value),
    Fail(Error),
    /// The fixture viewer in a second team, `web`, whose read fails with this error; `app` answers with its two
    /// requests the viewer's.
    TeamFails(Error),
    /// The first answer, from a node whose decision log says this.
    Logged(Box<Answer>, Value),
}

pub(super) fn inbox(mine: Vec<&'static str>) -> Answer {
    Answer::Inbox {
        mine,
        roots: false,
        reply: false,
    }
}

pub(super) struct Node(pub(super) Answer);

impl ReadTransport for Node {
    fn get(&self, route: &ReadRoute, _: &ClientIdentity) -> Result<ReadResponse> {
        let (first, log) = match &self.0 {
            Answer::Logged(answer, log) => (answer.as_ref(), log.clone()),
            answer => (answer, json!({"entries": []})),
        };
        if let Answer::Fail(error) = first {
            return Err(*error);
        }
        if matches!(route, ReadRoute::Decisions) {
            return Ok(ReadResponse {
                status: 200,
                body: serde_json::to_vec(&log).unwrap(),
            });
        }
        let (mine, roots, reply) = match first {
            Answer::Logged(..) | Answer::Fail(_) => unreachable!("answered above"),
            Answer::Inbox { mine, roots, reply } => (mine.clone(), *roots, *reply),
            Answer::Team(body) | Answer::RichTeam(body) => {
                let body = match route {
                    ReadRoute::About if matches!(first, Answer::RichTeam(_)) => {
                        json!({"capabilities": ["richRequests"]})
                    }
                    ReadRoute::About => {
                        return Ok(ReadResponse {
                            status: 404,
                            body: vec![],
                        });
                    }
                    ReadRoute::Me => fixture("me.json"),
                    ReadRoute::TeamView { .. } => body.clone(),
                    ReadRoute::Conversations
                    | ReadRoute::Conversation { .. }
                    | ReadRoute::Devices
                    | ReadRoute::Decisions => {
                        return Err(Error::Transport);
                    }
                };
                return Ok(ReadResponse {
                    status: 200,
                    body: serde_json::to_vec(&body).unwrap(),
                });
            }
            Answer::TeamFails(error) => match route {
                ReadRoute::TeamView { team, .. } if team == "web" => return Err(*error),
                _ => (vec!["r-1", "r-2"], false, false),
            },
        };
        let body = match route {
            ReadRoute::About => {
                return Ok(ReadResponse {
                    status: 404,
                    body: vec![],
                });
            }
            ReadRoute::Me => {
                let mut me = fixture("me.json");
                if matches!(first, Answer::TeamFails(_)) {
                    me["orgs"][0]["teams"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"id": "web", "label": "Web"}));
                }
                if roots {
                    me["rootChanges"] = fixture("me-root-changes.json")["rootChanges"].clone();
                }
                me
            }
            ReadRoute::TeamView { .. } => {
                let mut team = fixture("team-snapshot-local.json");
                team["mine"] = json!(mine);
                if reply {
                    team["view"]["requests"][0]["thread"] = json!([
                        {"from":"lead", "text":"A reply from the lead", "at":"2026-01-02T00:00:00Z"}
                    ]);
                }
                team
            }
            ReadRoute::Conversations
            | ReadRoute::Conversation { .. }
            | ReadRoute::Devices
            | ReadRoute::Decisions => {
                return Err(Error::Transport);
            }
        };
        Ok(ReadResponse {
            status: 200,
            body: serde_json::to_vec(&body).unwrap(),
        })
    }
}

pub(super) struct Harness<'a> {
    pub(super) account: AccountKey,
    pub(super) view: Entity<InboxView>,
    pub(super) visual: &'a mut VisualTestContext,
    pub(super) answer: Arc<Mutex<Answer>>,
    pub(super) calls: Arc<AtomicUsize>,
}

impl Harness<'_> {
    pub(super) fn answer(&self, answer: Answer) {
        *self.answer.lock().unwrap() = answer;
    }
    pub(super) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
    /// Whether the view's state as it is now, drawn once in a window of its own, shows the selector. A window
    /// keeps every selector it has ever drawn in its frames' debug map, so only a new window can say one went
    /// away. Opening it draws it at the end of the update and runs no task, so a read under way stays under
    /// way. The copy has its own search input: an input notifies its state on every paint, so one drawn in two
    /// windows would have each redraw the other without end.
    pub(super) fn shows(&mut self, selector: &'static str) -> bool {
        self.bounds(selector).is_some()
    }

    /// Where the view's state as it is now, drawn once in a window of its own as `shows` draws it, puts the
    /// selector, or nothing when it is not drawn.
    pub(super) fn bounds(&mut self, selector: &'static str) -> Option<Bounds<gpui::Pixels>> {
        let account = self.account.clone();
        let (
            inbox,
            decisions,
            signing,
            signs_for,
            sheet,
            scroll,
            filters_open,
            opened,
            clock,
            read,
            words,
            setting,
        ) = self.view.read_with(&*self.visual, |view, _| {
            (
                view.inbox.clone(),
                view.decisions.clone(),
                view.signing.clone(),
                view.signs_for.clone(),
                view.sheet,
                view.item_scroll.clone(),
                view.filters_open,
                view.opened,
                view.clock,
                view.read.clone(),
                view.words,
                (
                    view.confirmation,
                    view.is_skip_next_checked,
                    view.listed.clone(),
                ),
            )
        });
        let size = self.visual.update(|window, _| window.viewport_size());
        let app = self.visual.cx.clone();
        let window = app
            .update(|cx| {
                let bounds = Bounds::new(gpui::point(gpui::px(0.), gpui::px(0.)), size);
                cx.open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |window, cx| {
                        let copy = cx.new(|cx| InboxView {
                            inbox,
                            decisions,
                            signing,
                            signs_for,
                            sheet,
                            item_scroll: scroll,
                            filters_open,
                            opened,
                            clock,
                            confirmation: setting.0,
                            is_skip_next_checked: setting.1,
                            listed: setting.2,
                            ..InboxView::new(account, read, words, window, cx)
                        });
                        cx.new(|cx| Root::new(copy, window, cx))
                    },
                )
            })
            .unwrap();
        let mut fresh = VisualTestContext::from_window(*window, &app);
        let bounds = fresh.debug_bounds(selector);
        fresh.update(|window, _| window.remove_window());
        bounds
    }
    pub(super) fn click(&mut self, selector: &'static str) {
        assert!(
            self.shows(selector),
            "{selector} is on screen to be clicked"
        );
        // Where it is drawn now: the window's own record keeps where a selector was drawn once.
        let bounds = self.bounds(selector).expect(selector);
        self.visual
            .simulate_click(bounds.center(), Modifiers::default());
        self.visual.run_until_parked();
    }
    pub(super) fn reread(&mut self) {
        self.view
            .update(&mut *self.visual, |view, cx| view.refresh(cx));
    }
    pub(super) fn row_ids(&mut self) -> Vec<String> {
        self.view.read_with(&*self.visual, |view, _| {
            view.inbox
                .visible()
                .unwrap_or_default()
                .iter()
                .map(|row| row_id(&row.key))
                .collect()
        })
    }
}

pub(super) fn start(cx: &mut TestAppContext, words: Words, first: Answer) -> Harness<'_> {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::bind_keys(cx);
    });
    let answer = Arc::new(Mutex::new(first));
    let calls = Arc::new(AtomicUsize::new(0));
    let read: Read = {
        let answer = answer.clone();
        let calls = calls.clone();
        Arc::new(move || {
            calls.fetch_add(1, Ordering::SeqCst);
            let node = Node(answer.lock().unwrap().clone());
            ReadClient::new(node, ClientIdentity::current("0.1.0", None)?).inbox()
        })
    };
    let account = AccountKey::new("http://127.0.0.1:4711", "alice").unwrap();
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let inbox = cx.new(|cx| InboxView::new(account.clone(), read, words, window, cx));
        view = Some(inbox.clone());
        Root::new(inbox, window, cx)
    });
    // The window is opened and parked first, so that the first frame of the read is seen before it ends.
    let view = view.unwrap();
    view.update(visual, |view, cx| view.refresh(cx));
    Harness {
        account,
        view,
        visual,
        answer,
        calls,
    }
}

#[gpui::test]
fn a_first_read_shows_the_list_shape_and_then_the_rows(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1", "r-2"]));
    assert!(app.shows("inbox-loading"));
    app.visual.run_until_parked();
    assert!(!app.shows("inbox-loading"));
    assert!(app.shows("group-Request-expanded-2"));
    let rows = app.row_ids();
    assert_eq!(rows.len(), 2);
    for row in rows {
        let selector: &'static str = Box::leak(row.into_boxed_str());
        assert!(app.shows(selector));
    }
    assert!(!app.shows("inbox-empty"));
    assert_eq!(app.calls(), 1);
    app.click("inbox-reread");
    assert_eq!(app.calls(), 2, "a complete list is read again when asked");
}

#[gpui::test]
fn a_failed_first_read_says_why_and_reads_again_only_when_asked(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::Japanese, Answer::Fail(Error::Transport));
    app.visual.run_until_parked();
    assert!(app.shows("inbox-unreadable"));
    assert!(app.shows("inbox-reason-Unreachable"));
    assert!(!app.shows("inbox-empty"), "a failure is not an empty inbox");
    app.visual.run_until_parked();
    assert_eq!(app.calls(), 1, "no read is repeated by itself");
    app.answer(inbox(vec!["r-1"]));
    app.click("inbox-retry");
    assert_eq!(app.calls(), 2);
    assert!(!app.shows("inbox-unreadable"));
    assert!(app.shows("group-Request-expanded-1"));
}

#[gpui::test]
fn each_kind_of_failed_answer_has_its_own_reason(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::Japanese, Answer::Fail(Error::NotAdmitted));
    app.visual.run_until_parked();
    assert!(app.shows("inbox-reason-Refused"));
    for (error, selector) in [
        (Error::Rejected(503), "inbox-reason-Other"),
        (Error::InvalidResponse, "inbox-reason-Other"),
        (Error::Rejected(404), "inbox-reason-Refused"),
        (Error::Transport, "inbox-reason-Unreachable"),
    ] {
        app.answer(Answer::Fail(error));
        app.click("inbox-retry");
        assert!(app.shows(selector), "{error:?}");
    }
    app.answer(Answer::Fail(Error::UpdateApp));
    app.click("inbox-retry");
    assert!(app.shows("inbox-unreadable"));
    for reason in [
        "inbox-reason-Unreachable",
        "inbox-reason-Refused",
        "inbox-reason-Other",
    ] {
        assert!(
            !app.shows(reason),
            "an update is told with the startup notice's words"
        );
    }
}

#[gpui::test]
fn a_later_read_keeps_the_rows_and_hides_numbers_once_it_fails(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1", "r-2"]));
    app.visual.run_until_parked();
    assert!(app.shows("inbox-reread"));
    app.answer(Answer::Fail(Error::Rejected(503)));
    app.reread();
    assert!(
        !app.shows("inbox-reread"),
        "nothing to offer while a read is under way"
    );
    assert!(app.shows("inbox-rereading"));
    assert!(app.shows("group-Request-expanded-2"));
    app.visual.run_until_parked();
    assert!(!app.shows("inbox-rereading"));
    assert!(app.shows("inbox-kept-failed"));
    assert!(app.shows("inbox-reason-Other"));
    assert!(
        !app.shows("inbox-reread"),
        "the failure offers its own way to read again"
    );
    assert_eq!(app.row_ids().len(), 2);
    assert!(app.shows("group-Request-expanded-2"));
    app.answer(inbox(vec!["r-1"]));
    app.click("inbox-retry-kept");
    assert!(!app.shows("inbox-kept-failed"));
    assert!(app.shows("group-Request-expanded-1"));
}

#[gpui::test]
fn a_team_that_could_not_be_read_leaves_the_teams_read_with_no_count(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, Answer::TeamFails(Error::Rejected(503)));
    app.visual.run_until_parked();
    assert_eq!(app.row_ids().len(), 2, "the team read is shown");
    assert!(app.shows("inbox-kept-failed"));
    assert!(app.shows("inbox-reason-Other"));
    assert!(
        app.shows("group-Request-expanded-uncounted"),
        "no count while a team failed"
    );
    assert!(!app.shows("group-Request-expanded-2"));
    assert!(
        !app.shows("inbox-reread"),
        "the failure offers its own way to read again"
    );
    app.answer(inbox(vec!["r-1", "r-2"]));
    app.click("inbox-retry-kept");
    assert!(!app.shows("inbox-kept-failed"));
    assert!(app.shows("group-Request-expanded-2"));
}

#[gpui::test]
fn an_empty_inbox_and_conditions_that_hide_every_row_are_told_apart(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec![]));
    app.visual.run_until_parked();
    assert!(app.shows("inbox-empty"));
    assert!(!app.shows("inbox-no-match"));
    app.answer(inbox(vec!["r-1"]));
    app.reread();
    assert!(
        !app.shows("inbox-empty"),
        "a read under way is not an empty inbox"
    );
    app.visual.run_until_parked();
    app.view.update(&mut *app.visual, |view, cx| {
        view.inbox = view
            .inbox
            .with_filters(view.inbox.filters().with_query("nothing like it"));
        cx.notify();
    });
    app.visual.run_until_parked();
    assert!(app.shows("inbox-no-match"));
    assert!(app.shows("inbox-result-count"));
    assert!(!app.shows("inbox-empty"));
    app.click("inbox-clear-conditions");
    assert!(!app.shows("inbox-no-match"));
    assert!(!app.shows("inbox-result-count"));
    assert_eq!(app.row_ids().len(), 1);
}

#[gpui::test]
fn opening_a_row_acknowledges_only_its_new_reply(cx: &mut TestAppContext) {
    let mut app = start(
        cx,
        Words::English,
        Answer::Inbox {
            mine: vec!["r-1", "r-2"],
            roots: false,
            reply: true,
        },
    );
    app.visual.run_until_parked();
    let rows = app.row_ids();
    let first: &'static str = Box::leak(rows[0].clone().into_boxed_str());
    let marked: &'static str = Box::leak(format!("new-replies-1-{}", rows[0]).into_boxed_str());
    assert!(app.shows(marked));
    let other = rows[1].clone();
    assert!(!app.shows(Box::leak(format!("new-replies-1-{other}").into_boxed_str())));
    app.click(first);
    assert!(!app.shows(marked), "the opened revision is acknowledged");
    app.reread();
    app.visual.run_until_parked();
    assert!(
        !app.shows(marked),
        "the same revision stays acknowledged after a read"
    );
}

#[gpui::test]
fn held_changes_are_titled_in_the_apps_words(cx: &mut TestAppContext) {
    let words = Words::Japanese;
    let mut app = start(
        cx,
        words,
        Answer::Inbox {
            mine: vec![],
            roots: true,
            reply: false,
        },
    );
    app.visual.run_until_parked();
    assert!(app.shows("group-Signature-expanded-3"));
    let titles = app.view.read_with(&*app.visual, |view, _| {
        view.inbox
            .visible()
            .unwrap()
            .iter()
            .filter(|row| row.group == Group::Signature)
            .map(|row| row.title().to_owned())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        titles,
        [
            words.root_add_member("Carol", "carol"),
            words.root_add_device("iPhone", "bob"),
            words.root_remove_device("d-dbc298251c51", "bob"),
        ]
    );
}
