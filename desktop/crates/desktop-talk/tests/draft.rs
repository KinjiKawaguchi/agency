//! The text of a message: what the protocol takes, and the words kept before one is sent.
use agency_proto::message::{MAX_TEXT, is_conversation_text};
use desktop_client::talk::TalkWith;
use desktop_talk::{Composer, Draft, DraftRefusal, MOST_CHARACTERS, Place};
use proptest::prelude::*;

const FIXTURE: &str = include_str!("../../../../testdata/conversation-text.json");

fn place(team: &str) -> Place {
    Place {
        org: "acme".into(),
        team: team.into(),
        talk_with: TalkWith::new("lead").unwrap(),
    }
}

#[test]
fn every_text_every_node_takes_is_a_draft_and_every_text_it_refuses_is_not() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    for text in fixture["taken"].as_array().unwrap() {
        let text = text.as_str().unwrap();
        assert_eq!(
            Draft::check(text).map(Draft::into_text),
            Ok(text.to_owned())
        );
    }
    for sample in fixture["refused"].as_array().unwrap() {
        let text = sample["text"].as_str().unwrap();
        assert_eq!(Draft::check(text).ok(), None, "{}", sample["why"]);
    }
}

#[test]
fn the_limit_is_the_protocols() {
    assert_eq!(MOST_CHARACTERS, MAX_TEXT);
    assert_eq!(MAX_TEXT, 4000);
    assert!(Draft::check(&"あ".repeat(4000)).is_ok());
    assert_eq!(Draft::check(&"あ".repeat(4001)), Err(DraftRefusal::TooLong));
}

#[test]
fn a_refused_text_is_told_by_what_is_wrong_with_it() {
    assert_eq!(Draft::check(""), Err(DraftRefusal::Empty));
    assert_eq!(Draft::check(" \n\t "), Err(DraftRefusal::Empty));
    assert_eq!(Draft::check("a\u{1b}[31mb"), Err(DraftRefusal::Hidden));
    assert_eq!(Draft::check("a\u{202e}b"), Err(DraftRefusal::Hidden));
    assert_eq!(Draft::check("a\rb"), Err(DraftRefusal::Hidden));
}

#[test]
fn the_words_are_kept_whole_with_their_lines_and_spaces() {
    let draft = Draft::check("  first\n\tsecond  ").unwrap();
    assert_eq!(draft.text(), "  first\n\tsecond  ");
}

proptest! {
    #[test]
    fn a_text_is_a_draft_exactly_when_the_protocol_takes_it(text in "\\PC{0,40}|[\\x00-\\x1f\\x7f-\\u{9f}\\u{200b}-\\u{202e} a-z\n\t]{0,40}") {
        prop_assert_eq!(Draft::check(&text).is_ok(), is_conversation_text(&text, MAX_TEXT));
    }

    #[test]
    fn a_text_is_never_changed_on_its_way_to_a_draft(text in "[a-z \n\t日本語]{1,40}") {
        if let Ok(draft) = Draft::check(&text) {
            prop_assert_eq!(draft.text(), text.as_str());
        }
    }
}

#[test]
fn what_is_written_is_kept_for_its_conversation_alone_and_an_emptied_field_keeps_nothing() {
    let composer = Composer::new().with_draft(&place("app"), "half a thought");
    assert_eq!(composer.draft(&place("app")), Some("half a thought"));
    assert_eq!(composer.draft(&place("web")), None);
    let emptied = composer.with_draft(&place("app"), "");
    assert_eq!(emptied.draft(&place("app")), None);
    assert_eq!(
        composer.draft(&place("app")),
        Some("half a thought"),
        "the earlier value is unchanged"
    );
    assert_eq!(composer.without(&place("app")).draft(&place("app")), None);
}
