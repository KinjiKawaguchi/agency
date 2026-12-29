use super::*;
use gpui::{TestAppContext, VisualTestContext};

fn asked(list: &[&str]) -> std::result::Result<Option<Start>, &'static str> {
    let args: Vec<OsString> = list.iter().map(OsString::from).collect();
    start_of(&args)
}

#[test]
fn the_flag_names_a_view_and_whether_its_reason_is_open() {
    let start = |shown, is_why_open, words, is_dark| {
        Ok(Some(Start {
            shown,
            is_why_open,
            words,
            is_dark,
        }))
    };
    assert_eq!(
        asked(&[FLAG, "page", "closed"]),
        start(Shown::Page, false, Words::English, None)
    );
    let chosen = ["--language", "ja", "--appearance", "dark"];
    assert_eq!(
        asked(&[&[FLAG, "message", "open"][..], &chosen[..]].concat()),
        start(Shown::Message, true, Words::Japanese, Some(true))
    );
    assert_eq!(
        asked(&[FLAG, "decision", "open"]),
        start(Shown::Decision, true, Words::English, None)
    );
    for args in [
        &[FLAG][..],
        &[FLAG, "page"],
        &[FLAG, "inbox", "open"],
        &[FLAG, "page", "ajar"],
        &[FLAG, "page", "open", "--language"],
        &[FLAG, "page", "open", "--development-account", "alice"],
        &[FLAG, "page", "open", "--smoke"],
    ] {
        assert_eq!(asked(args), Err(USAGE), "{args:?}");
    }
    assert_eq!(asked(&[]), Ok(None));
    assert_eq!(asked(&["--smoke"]), Ok(None));
    assert_eq!(asked(&["--smoke", FLAG]), Ok(None), "left to `Mode`");
}

/// Which of `selectors` the window of a start draws, once nothing in it waits any more.
fn drawn<const N: usize>(
    cx: &mut TestAppContext,
    (shown, is_why_open): (Shown, bool),
    selectors: [&'static str; N],
) -> [bool; N] {
    let start = Start {
        shown,
        is_why_open,
        words: Words::Japanese,
        is_dark: None,
    };
    let window = cx.update(|cx| {
        cx.open_window(gpui::WindowOptions::default(), |window, cx| {
            let view = view_of(&start, window, cx).expect("a key is made");
            cx.new(|cx| Root::new(view, window, cx))
        })
        .unwrap()
    });
    for _ in 0..20 {
        cx.run_until_parked();
        cx.executor().advance_clock(LOOK_EVERY);
    }
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(*window, cx);
    selectors.map(|selector| visual.debug_bounds(selector).is_some())
}

#[gpui::test]
fn each_view_says_what_ended_and_offers_the_next_step(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::inbox::bind_keys(cx);
    });
    for (shown, selectors) in [
        (
            Shown::Page,
            ["pair-why", "pair-ask-again", "pair-ended-why"],
        ),
        (
            Shown::Message,
            [
                "composer-ended",
                "composer-write-again",
                "composer-ended-why",
            ],
        ),
        (
            Shown::Decision,
            ["decide-ended", "decide-anew", "decide-ended-why"],
        ),
    ] {
        for is_why_open in [false, true] {
            assert_eq!(
                drawn(cx, (shown, is_why_open), selectors),
                [true, true, is_why_open],
                "{shown:?}: the line, the next step, and the reason"
            );
        }
    }
}

/// The start asks no node and keeps nothing: its sources name neither what connects nor what writes or opens a kept key.
#[test]
fn the_start_names_no_connection_and_no_store() {
    let sources = [
        include_str!("capture_ended.rs"),
        include_str!("capture_waiting.rs"),
        include_str!("pair/capture.rs"),
        include_str!("talk/capture.rs"),
        include_str!("talk/send/capture.rs"),
        include_str!("inbox/capture.rs"),
    ];
    let names = [
        "DevelopmentTransport",
        "StoredTransport",
        "HttpDeviceNode",
        "CredentialStore",
        "TokenStore",
        "FileKeptStore",
        "FileKeyBook",
        "KeyStore",
        "CngStore",
        "BookStore",
        "reqwest",
        "TcpStream",
        "std::net",
        "std::fs",
        "development(",
    ];
    for source in sources {
        for name in names {
            assert!(!source.contains(name), "{name}");
        }
    }
}
