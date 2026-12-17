mod support;

use desktop_client::talk::{Conversation, MessageState, TalkWith};
use desktop_talk::{
    NewReply, Place, ReplyReadings, conversations_ended, conversations_to_read, reply_notice,
};
use desktop_words::Words;
use support::{agent, conversation, held, list, message, reply};

const AT: &str = "2026-12-07T09:00:00Z";

fn place(talk_with: &str) -> Place {
    Place {
        org: "acme".into(),
        team: "app".into(),
        talk_with: TalkWith::new(talk_with).unwrap(),
    }
}

fn with(talk_with: &str, label: &str, entries: Vec<desktop_client::talk::Entry>) -> Conversation {
    Conversation {
        talk_with: TalkWith::new(talk_with).unwrap(),
        label: label.into(),
        ..conversation(None, entries)
    }
}

fn new_reply(talk_with: &str, label: &str, id: &str) -> NewReply {
    NewReply {
        place: place(talk_with),
        label: label.into(),
        id: id.into(),
    }
}

#[test]
fn the_first_read_of_a_conversation_tells_nothing() {
    let first = with("lead", "Lead", vec![reply("r-1", AT, &[])]);
    let (_, fresh) = ReplyReadings::default().read(&first);
    assert_eq!(
        fresh,
        Vec::<NewReply>::new(),
        "a reply already there is not news"
    );
}

#[test]
fn a_reply_not_in_the_last_read_is_new_and_told_once() {
    let first = with(
        "lead",
        "Lead",
        vec![message("m-1", AT, MessageState::Delivered)],
    );
    let (readings, _) = ReplyReadings::default().read(&first);
    let second = with(
        "lead",
        "Lead",
        vec![
            message("m-1", AT, MessageState::Delivered),
            reply("r-1", AT, &["m-1"]),
            held("h-1", AT, &["m-1"]),
        ],
    );
    let (readings, fresh) = readings.read(&second);
    assert_eq!(
        fresh,
        vec![new_reply("lead", "Lead", "r-1")],
        "a held reply is not told"
    );
    let (_, again) = readings.read(&second);
    assert_eq!(
        again,
        Vec::<NewReply>::new(),
        "a reply read before is not new again"
    );
}

#[test]
fn each_conversation_is_told_against_its_own_read() {
    let (readings, _) = ReplyReadings::default().read(&with("lead", "Lead", vec![]));
    let (_, fresh) = readings.read(&with("bob", "Bob", vec![reply("r-1", AT, &[])]));
    assert_eq!(
        fresh,
        Vec::<NewReply>::new(),
        "the first read of another conversation is its own baseline"
    );
}

#[test]
fn the_conversations_read_are_those_awaiting_those_that_ended_and_the_one_on_screen() {
    let awaiting = |talk_with: &str, is_awaiting_reply| desktop_client::talk::Agent {
        is_awaiting_reply,
        ..agent("acme", "app", "App", talk_with, talk_with)
    };
    let before = list(vec![
        awaiting("lead", true),
        awaiting("bob", true),
        awaiting("carol", false),
    ]);
    let now = list(vec![
        awaiting("lead", true),
        awaiting("bob", false),
        awaiting("carol", false),
    ]);
    let ended = conversations_ended(Some(&before), &now);
    assert_eq!(ended, vec![place("bob")]);
    assert_eq!(
        conversations_ended(None, &now),
        Vec::<Place>::new(),
        "no list before, nothing ended"
    );
    assert_eq!(
        conversations_to_read(&now, Some(&place("lead")), &ended),
        vec![place("lead"), place("bob")],
        "each once"
    );
    assert_eq!(
        conversations_to_read(&now, Some(&place("carol")), &[]),
        vec![place("lead"), place("carol")]
    );
}

#[test]
fn one_agent_is_named_and_its_conversation_opened() {
    let replies = [
        new_reply("lead", "Lead", "r-1"),
        new_reply("lead", "Lead", "r-2"),
    ];
    let notice = reply_notice(&replies, None, true, Words::English).unwrap();
    assert_eq!(notice.title, "Agency");
    assert_eq!(
        notice.body, "AI agent “Lead” replied",
        "two replies of one agent are one agent"
    );
    assert_eq!(notice.opens, Some(place("lead")));
    let japanese = reply_notice(&replies, None, true, Words::Japanese).unwrap();
    assert_eq!(japanese.body, "エージェント「Lead」が返信しました");
}

#[test]
fn several_agents_are_counted_and_open_the_list() {
    let replies = [
        new_reply("lead", "Lead", "r-1"),
        new_reply("bob", "Bob", "r-2"),
    ];
    let notice = reply_notice(&replies, None, true, Words::English).unwrap();
    assert_eq!(notice.body, "2 AI agents replied");
    assert_eq!(notice.opens, None);
}

#[test]
fn a_reply_in_the_conversation_on_screen_is_not_told() {
    let replies = [new_reply("lead", "Lead", "r-1")];
    assert_eq!(
        reply_notice(&replies, Some(&place("lead")), true, Words::English),
        None
    );
    assert_eq!(reply_notice(&[], None, true, Words::English), None);
    let both = [
        new_reply("lead", "Lead", "r-1"),
        new_reply("bob", "Bob", "r-2"),
    ];
    let notice = reply_notice(&both, Some(&place("lead")), true, Words::English).unwrap();
    assert_eq!(
        notice.body, "AI agent “Bob” replied",
        "the other agent is told alone"
    );
    assert_eq!(notice.opens, Some(place("bob")));
}

#[test]
fn a_node_that_hides_titles_has_no_label_in_the_notice() {
    let replies = [new_reply("lead", "Lead", "r-1")];
    let notice = reply_notice(&replies, None, false, Words::English).unwrap();
    assert_eq!(notice.body, "An AI agent replied");
    assert_eq!(
        notice.opens,
        Some(place("lead")),
        "where it leads stays in the app"
    );
}
