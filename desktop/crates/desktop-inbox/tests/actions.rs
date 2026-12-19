mod support;

use desktop_decide::Draft;
use desktop_inbox::{Actions, Detail, Group, Inbox, Primary, characters_over};
use serde_json::{Value, json};
use support::*;

fn options() -> Value {
    json!([
        {"key": "a", "text": "Yes", "isRecommended": false},
        {"key": "b", "text": "No", "isRecommended": false},
    ])
}

fn inbox_of(kind: &str, options: Value) -> Inbox {
    let mut team = team("acme", "app", "Title", vec![]);
    let request = overlay(
        &team["view"]["requests"][0],
        json!({"kind": kind, "options": options}),
    );
    team["view"]["requests"] = json!([request]);
    loaded(vec![team])
}

fn actions(inbox: &Inbox, choice: Option<&str>, text: &str) -> Actions {
    let key = &inbox.visible().unwrap()[0].key;
    let Some(Detail::Request(detail)) = inbox.data().unwrap().detail(key) else {
        panic!("not a request");
    };
    detail.actions(&Draft {
        choice: choice.map(str::to_owned),
        text: text.to_owned(),
    })
}

#[test]
fn a_decision_with_options_needs_one_picked_and_offers_a_comment() {
    let inbox = inbox_of("proposal", options());
    let nothing = actions(&inbox, None, "");
    assert_eq!(nothing.primary, Primary::Decide);
    assert!(!nothing.is_primary_ready);
    assert!(nothing.has_comment);
    assert!(!nothing.is_comment_ready);
    let words_only = actions(&inbox, None, "why not");
    assert!(!words_only.is_primary_ready);
    // Words alone do not decide, but they can be sent as a comment.
    assert!(words_only.is_comment_ready);
    assert!(actions(&inbox, Some("a"), "").is_primary_ready);
}

#[test]
fn a_decision_without_options_is_answered_with_words() {
    let inbox = inbox_of("proposal", json!([]));
    assert!(!actions(&inbox, None, "").is_primary_ready);
    assert!(!actions(&inbox, None, "   \n").is_primary_ready);
    let words = actions(&inbox, None, "go");
    assert!(words.is_primary_ready);
    assert!(!words.has_comment);
    assert_eq!(words.primary, Primary::Decide);
}

#[test]
fn a_question_is_replied_to_with_a_pick_or_words_and_has_no_comment() {
    let inbox = inbox_of("question", options());
    let nothing = actions(&inbox, None, "");
    assert_eq!(nothing.primary, Primary::Reply);
    assert!(!nothing.is_primary_ready);
    assert!(actions(&inbox, Some("a"), "").is_primary_ready);
    assert!(actions(&inbox, None, "maybe").is_primary_ready);
    assert!(!nothing.has_comment);
    assert!(!actions(&inbox_of("question", json!([])), None, "x").has_comment);
}

#[test]
fn a_board_request_and_a_kind_this_client_does_not_know_are_decided_in_the_one_group() {
    for kind in ["pendingDecision", "futureKind"] {
        let inbox = inbox_of(kind, options());
        assert_eq!(inbox.visible().unwrap()[0].group, Group::Request, "{kind}");
        let nothing = actions(&inbox, None, "");
        assert_eq!(nothing.primary, Primary::Decide, "{kind}");
        assert!(nothing.has_comment, "{kind}");
        assert!(!actions(&inbox, None, "words").is_primary_ready, "{kind}");
        let plain = actions(&inbox_of(kind, json!([])), None, "go");
        assert_eq!(plain.primary, Primary::Decide, "{kind}");
        assert!(!plain.has_comment, "{kind}");
    }
}

#[test]
fn words_past_the_limit_send_nothing_and_the_limit_is_counted_as_the_node_counts() {
    let inbox = inbox_of("proposal", options());
    let most = "a".repeat(4000);
    assert_eq!(characters_over(&most), 0);
    assert_eq!(characters_over(&format!("{most}b")), 1);
    // The text is trimmed first.
    assert_eq!(characters_over(&format!("  {most}\n")), 0);
    // Each of these is one character for the node, though it is more bytes and more UTF-16 units.
    assert_eq!(characters_over(&"\u{1F600}".repeat(4000)), 0);
    let too_long = format!("{most}b");
    for (choice, text) in [(Some("a"), too_long.as_str()), (None, too_long.as_str())] {
        let over = actions(&inbox, choice, text);
        assert!(!over.is_primary_ready && !over.is_comment_ready);
    }
    assert!(actions(&inbox, Some("a"), &most).is_primary_ready);
    assert!(actions(&inbox, None, &most).is_comment_ready);
}
