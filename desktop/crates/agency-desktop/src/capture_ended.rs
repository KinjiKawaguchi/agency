//! The start of hosted captures that shows what ended and cannot go on: `--capture-ended page|message|decision closed|open`,
//! with the reason behind the ⓘ closed or open. The page that asks to be added, the chat and the inbox are the app's own
//! views, brought to where they say it by the steps a person's press takes.
//!
//! It is in the build of the `capture-fixtures` feature alone: to a build that ships, the flag is an unknown argument. The
//! keys are made at the start and are only in memory (`capture_fixtures::throwaway`). No node is asked: what the views read is
//! the repository's own samples, and a post gets no answer. Nothing is written.
use crate::capture_fixtures::throwaway;
use crate::inbox::{
    InboxView,
    confirm::{Ready, Signing},
};
use crate::launch::{Options, USAGE};
use crate::pair::{PairView, capture::NoNode};
use crate::talk::{
    ConversationRead, Drafts, PostMessage, TalkReady, TalkSigning, TalkView, Writes,
};
use agency_proto::{Envelope, PublicKey, Signed};
use desktop_client::{
    ClientIdentity, Error, ReadClient, ReadResponse, ReadRoute, ReadTransport, Result,
};
use desktop_decide::{KeyScope, ListedOrg, Listing, Pairing, SendFailure};
use desktop_inbox::AccountKey;
use desktop_pairing::Screen;
use desktop_talk::Place;
use desktop_words::{PairingSystem, Words};
use gpui::{AnyView, App, Application, AsyncWindowContext, WeakEntity, Window, prelude::*};
use gpui_component::{Root, Theme, ThemeMode};
use serde_json::{Value, json};
use std::{ffi::OsString, process::ExitCode, sync::Arc, time::Duration};

pub const FLAG: &str = "--capture-ended";

/// The home node and the account of the samples. No node has this address, and none is asked.
pub const NODE: &str = "https://home.example.com";
pub const ACCOUNT: &str = "alice";

/// How often a view is looked at for the step it is waited for.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// Which view is shown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shown {
    Page,
    Message,
    Decision,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Start {
    shown: Shown,
    is_why_open: bool,
    words: Words,
    is_dark: Option<bool>,
}

/// What `args` ask for when they begin with the flag, and nothing when they do not.
pub fn start_of(args: &[OsString]) -> std::result::Result<Option<Start>, &'static str> {
    let Some((_, rest)) = args.split_first().filter(|(flag, _)| *flag == FLAG) else {
        return Ok(None);
    };
    let [shown, reason, options @ ..] = rest else {
        return Err(USAGE);
    };
    let shown = match shown.to_str() {
        Some("page") => Shown::Page,
        Some("message") => Shown::Message,
        Some("decision") => Shown::Decision,
        _ => return Err(USAGE),
    };
    let is_why_open = match reason.to_str() {
        Some("closed") => false,
        Some("open") => true,
        _ => return Err(USAGE),
    };
    let chosen = Options::read(options, false)?;
    Ok(Some(Start {
        shown,
        is_why_open,
        words: chosen.words.unwrap_or(Words::English),
        is_dark: chosen.is_dark,
    }))
}

/// Opens the window with the view of `start`, or ends the process with status 1 when it cannot.
pub fn run(start: Start) -> ExitCode {
    open(start.is_dark, move |window, cx| view_of(&start, window, cx))
}

/// Opens the window of a hosted capture with the view that `view_of` makes; `is_dark` overrides the system's appearance.
pub fn open(
    is_dark: Option<bool>,
    view_of: impl FnOnce(&mut Window, &mut App) -> Option<AnyView> + 'static,
) -> ExitCode {
    crate::standard_error::start();
    Application::new().run(move |cx| {
        gpui_component::init(cx);
        crate::inbox::bind_keys(cx);
        Theme::sync_system_appearance(None, cx);
        if let Some(is_dark) = is_dark {
            let theme = if is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            Theme::change(theme, None, cx);
        }
        let options = crate::window_options(cx);
        let opened = cx.open_window(options, |window, cx| {
            let Some(view) = view_of(window, cx) else {
                eprintln!("agency-desktop: no key could be made for the capture");
                std::process::exit(1);
            };
            cx.new(|cx| Root::new(view, window, cx))
        });
        let window = match opened {
            Ok(window) => window,
            Err(error) => {
                eprintln!("agency-desktop: the window could not open: {error:#}");
                std::process::exit(1);
            }
        };
        window
            .update(cx, |_, window, _| window.activate_window())
            .ok();
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
    ExitCode::SUCCESS
}

/// The view of `start`; none when the system gives no randomness for a key.
fn view_of(start: &Start, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    let account = AccountKey::new(NODE, ACCOUNT).ok()?;
    match start.shown {
        Shown::Page => page(start, &account, window, cx),
        Shown::Message => message(start, account, window, cx),
        Shown::Decision => decision(start, account, window, cx),
    }
}

/// The page that asks to be added, whose request the node let go.
fn page(start: &Start, account: &AccountKey, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    let (signer, _) = throwaway(account)?;
    let scope = KeyScope::of_sign_in(NODE, ACCOUNT).ok()?;
    let ended = Screen::Ended {
        pairing: Box::new(Pairing::ended_for_captures(scope, signer.key)),
    };
    let (words, is_why_open) = (start.words, start.is_why_open);
    let view = cx.new(|cx| {
        let new_backend = Box::new(|| Box::new(NoNode) as Box<dyn crate::pair::Backend>);
        PairView::new(new_backend, PairingSystem::Linux, words, window, cx)
    });
    view.update(cx, |view, cx| view.show_ended(ended, is_why_open, cx));
    Some(view.into())
}

/// A conversation whose last message has no answer, and whose key another one took the place of.
fn message(
    start: &Start,
    account: AccountKey,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let ready = || {
        let (signer, provider) = throwaway(&account)?;
        let key = signer.key.clone();
        let ready = TalkReady::new(signer.account, signer.device, signer.key, provider)?;
        Some((key, TalkSigning::Ready(Box::new(ready))))
    };
    let ((_, first), (next_key, next)) = (ready()?, ready()?);
    let post: PostMessage = Arc::new(|_: &[u8]| Err(Error::Transport));
    let writes = Writes {
        signing: first,
        ..Writes::unavailable(Arc::new(move |_: &Place| post.clone()), Drafts::default())
    };
    let (words, is_why_open) = (start.words, start.is_why_open);
    let text = match words {
        Words::English => "Please keep the old build until the review is done.",
        Words::Japanese => "レビューが終わるまで、前のビルドを残しておいてください。",
    };
    let view = cx.new(|cx| {
        TalkView::new(
            account.clone(),
            Arc::new(|| samples()?.conversations()),
            Arc::new(|place: Place| {
                let read: ConversationRead = Arc::new(move || {
                    samples()?.conversation(&place.org, &place.team, &place.talk_with)
                });
                read
            }),
            words,
            window,
            cx,
        )
        .with_writes(writes)
    });
    view.update(cx, |view, cx| {
        view.show_ended(text, (next, listing_of(next_key)), is_why_open, window, cx);
    });
    Some(view.into())
}

/// The inbox with a request open whose decision has no answer, and whose key another one took the place of.
fn decision(
    start: &Start,
    account: AccountKey,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let ready = || {
        let (signer, provider) = throwaway(&account)?;
        let key = signer.key.clone();
        let signing = Signing::Ready(Box::new(Ready {
            signer,
            provider,
            deliver: Arc::new(|_: &Signed<Envelope>| Err(SendFailure::Unreachable)),
        }));
        Some((key, signing))
    };
    let ((_, first), (next_key, next)) = (ready()?, ready()?);
    let (words, is_why_open) = (start.words, start.is_why_open);
    let note = match words {
        Words::English => "Keep the old key until then.",
        Words::Japanese => "それまで前の鍵を残してください。",
    };
    let view = cx.new(|cx| {
        InboxView::new(
            account.clone(),
            Arc::new(|| samples()?.inbox()),
            words,
            window,
            cx,
        )
    });
    view.update(cx, |view, cx| {
        view.set_signing(first, cx);
        view.show_ended(note, (next, listing_of(next_key)), is_why_open, window, cx);
    });
    Some(view.into())
}

/// The node's list once the first key is gone from the org: `key` alone.
fn listing_of(key: PublicKey) -> Listing {
    Listing {
        orgs: agency_proto::Id::parse("acme")
            .map(|org| ListedOrg {
                org,
                keys: vec![key],
                labels: vec!["Desk app".to_owned()],
            })
            .into_iter()
            .collect(),
        ..Listing::default()
    }
}

/// Waits until `view` is so; nothing once it is gone.
pub async fn until<V: 'static>(
    view: &WeakEntity<V>,
    cx: &mut AsyncWindowContext,
    is_so: impl Fn(&V) -> bool,
) -> Option<()> {
    loop {
        if view.update_in(cx, |view, _, _| is_so(view)).ok()? {
            return Some(());
        }
        cx.background_executor().timer(LOOK_EVERY).await;
    }
}

/// The app's own reader over the samples.
fn samples() -> Result<ReadClient<Samples>> {
    let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)?;
    Ok(ReadClient::new(Samples, identity))
}

/// Answers each read from the repository's samples, which are in the program.
struct Samples;

const ABOUT: &[u8] = include_bytes!("../../../../testdata/about.sample.json");
const ME: &[u8] = include_bytes!("../../../../testdata/client/me.json");
const TEAM: &[u8] = include_bytes!("../../../../testdata/client/team-snapshot-local.json");
const AGENTS: &[u8] = include_bytes!("../../../../testdata/conversation-list.sample.json");
const CONVERSATION: &[u8] = include_bytes!("../../../../testdata/conversation.client.sample.json");

impl ReadTransport for Samples {
    fn get(&self, route: &ReadRoute, _: &ClientIdentity) -> Result<ReadResponse> {
        let body = match route {
            ReadRoute::About => ABOUT.to_vec(),
            ReadRoute::Me => ME.to_vec(),
            ReadRoute::TeamView { .. } => team()?,
            ReadRoute::Conversations => AGENTS.to_vec(),
            ReadRoute::Conversation { .. } => CONVERSATION.to_vec(),
            ReadRoute::Decisions => br#"{"entries":[]}"#.to_vec(),
            ReadRoute::Devices => return Err(Error::Transport),
        };
        Ok(ReadResponse { status: 200, body })
    }
}

/// The sample team with one request, which has two ways to pick from.
fn team() -> Result<Vec<u8>> {
    let mut body: Value = serde_json::from_slice(TEAM).map_err(|_| Error::InvalidResponse)?;
    let mut request = body["view"]["requests"][0].clone();
    request["title"] = json!("When to make the release key");
    request["context"] = json!(
        "The signing key for the release is due. Make it now, or after the review of the build?"
    );
    request["options"] = json!([
        {"key": "make", "text": "Make it now", "isRecommended": true},
        {"key": "wait", "text": "After the review", "isRecommended": false},
    ]);
    body["mine"] = json!([request["id"]]);
    body["view"]["requests"] = json!([request]);
    serde_json::to_vec(&body).map_err(|_| Error::InvalidResponse)
}

#[cfg(test)]
#[path = "capture_ended_tests.rs"]
mod tests;
