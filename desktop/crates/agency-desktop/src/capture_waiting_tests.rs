use super::*;
use gpui::{TestAppContext, VisualTestContext};
use gpui_component::Root;

fn asked(list: &[&str]) -> Result<Option<Start>, &'static str> {
    let args: Vec<OsString> = list.iter().map(OsString::from).collect();
    start_of(&args)
}

#[test]
fn the_flag_names_how_many_orgs_are_waited_for() {
    let start = |orgs, words, is_dark| {
        Ok(Some(Start {
            orgs,
            words,
            is_dark,
        }))
    };
    assert_eq!(
        asked(&[FLAG, "one"]),
        start(Orgs::One, Words::English, None)
    );
    assert_eq!(
        asked(&[FLAG, "two", "--language", "ja", "--appearance", "dark"]),
        start(Orgs::Two, Words::Japanese, Some(true))
    );
    assert_eq!(
        asked(&[FLAG, "two-of-three"]),
        start(Orgs::TwoOfThree, Words::English, None)
    );
    for args in [
        &[FLAG][..],
        &[FLAG, "three"],
        &[FLAG, "one", "--language"],
        &[FLAG, "one", "--smoke"],
    ] {
        assert_eq!(asked(args), Err(USAGE), "{args:?}");
    }
    assert_eq!(asked(&[]), Ok(None));
    assert_eq!(asked(&["--smoke", FLAG]), Ok(None), "left to `Mode`");
}

#[gpui::test]
fn each_page_shows_the_code_and_names_the_orgs_it_waits_for(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    for (orgs, named) in [
        (Orgs::One, &["acme"][..]),
        (Orgs::Two, &["acme", "lab"]),
        (Orgs::TwoOfThree, &["acme", "lab"]),
    ] {
        let start = Start {
            orgs,
            words: Words::Japanese,
            is_dark: None,
        };
        let mut made = None;
        let window = cx.update(|cx| {
            cx.open_window(gpui::WindowOptions::default(), |window, cx| {
                let view = page(&start, window, cx).expect("a key is made");
                made = Some(view.clone());
                cx.new(|cx| Root::new(view, window, cx))
            })
            .unwrap()
        });
        cx.run_until_parked();
        let view = made.expect("the window made the page");
        let names: Vec<String> = named.iter().map(|org| (*org).to_owned()).collect();
        assert_eq!(
            cx.read(|cx| view.read(cx).state_line()),
            Words::Japanese.pairing_waiting_for(&names)
        );
        let mut visual = VisualTestContext::from_window(*window, cx);
        assert!(visual.debug_bounds("pair-code").is_some(), "{orgs:?}");
        assert_eq!(
            visual.debug_bounds("pair-approval").is_some(),
            orgs == Orgs::TwoOfThree,
            "{orgs:?}: how it is approved"
        );
    }
}
