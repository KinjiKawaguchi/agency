//! The talk reads: the agents the account may talk to and one conversation, as the node answers them
//! (`testdata/conversation-list.sample.json`, `conversation.client.sample.json`), and what the app does with an
//! answer that is odd, newer, or not for what it asked.
mod support;

use desktop_client::talk::{AgentState, Custody, Entry, LastKind, MessageState, TalkWith};
use desktop_client::{Error, ReadClient};
use serde_json::{Value, json};
use support::{
    ABOUT, CONVERSATION, CONVERSATION_LIST, CONVERSATION_PATH, CONVERSATION_STOPPED,
    FixtureTransport, changed,
};

fn lead() -> TalkWith {
    TalkWith::new("lead").unwrap()
}

fn listing(edit: impl FnOnce(&mut Value)) -> ReadClient<FixtureTransport> {
    FixtureTransport::new()
        .with("/api/conversations", 200, changed(CONVERSATION_LIST, edit))
        .client()
}

fn conversation_of(edit: impl FnOnce(&mut Value)) -> ReadClient<FixtureTransport> {
    FixtureTransport::new()
        .with(CONVERSATION_PATH, 200, changed(CONVERSATION, edit))
        .client()
}

fn read_conversation(
    client: &ReadClient<FixtureTransport>,
) -> desktop_client::Result<Option<desktop_client::talk::Conversation>> {
    client.conversation("acme", "app", &lead())
}

#[test]
fn the_list_is_read_as_the_node_gave_it() {
    let list = listing(|_| {}).conversations().unwrap().unwrap();
    let names: Vec<_> = list
        .agents
        .iter()
        .map(|agent| agent.talk_with.as_str())
        .collect();
    assert_eq!(names, ["lead", "swe-1", "designer"]);
    let lead = &list.agents[0];
    assert_eq!(lead.state, Some(AgentState::Working));
    assert_eq!(lead.takes_custody, [Custody::Hardware]);
    let last = lead.last.as_ref().unwrap();
    assert_eq!(last.kind, LastKind::Reply);
    assert_eq!(
        last.text.as_deref(),
        Some("Done: the fix is in the next build.")
    );
    assert!(list.agents[1].is_awaiting_reply);
    assert_eq!(
        list.agents[1].takes_custody,
        [Custody::Hardware, Custody::Browser]
    );
    let designer = &list.agents[2];
    assert!(
        designer.last.is_none() && designer.state.is_none() && designer.takes_custody.is_empty()
    );
    assert_eq!(list.unavailable.len(), 1);
    assert_eq!(
        (
            list.unavailable[0].org.as_str(),
            list.unavailable[0].team.as_str()
        ),
        ("acme", "ios")
    );
}

#[test]
fn a_count_the_node_did_not_give_is_no_count() {
    let unread = |value: Option<Value>| {
        listing(|list| {
            if let Some(value) = value {
                list["agents"][0]["unread"] = value;
            }
        })
        .conversations()
        .unwrap()
        .unwrap()
        .agents[0]
            .unread
    };
    assert_eq!(unread(Some(json!(3))), Some(3));
    assert_eq!(unread(Some(json!(0))), Some(0));
    for odd in [
        json!("3"),
        json!(-1),
        json!(1.5),
        json!(null),
        json!(4_294_967_296_u64),
    ] {
        assert_eq!(unread(Some(odd.clone())), None, "{odd}");
    }
    assert_eq!(unread(None), None);
}

#[test]
fn a_word_of_a_later_release_is_left_out_and_never_fails_the_list() {
    let list = listing(|list| {
        list["agents"][0]["state"] = json!("dancing");
        list["agents"][0]["last"] =
            json!({"at": "2026-11-29T12:01:30Z", "kind": "poem", "text": "La la"});
        list["agents"][0]["takesCustody"] = json!(["file", "quantum", "hardware", "file"]);
    })
    .conversations()
    .unwrap()
    .unwrap();
    let lead = &list.agents[0];
    assert_eq!(lead.state, None);
    let last = lead.last.as_ref().unwrap();
    assert_eq!((last.kind, last.text.as_deref()), (LastKind::Unknown, None));
    assert_eq!(lead.takes_custody, [Custody::Hardware, Custody::File]);
}

#[test]
fn an_agent_that_could_not_be_opened_by_a_safe_route_is_left_out() {
    let list = listing(|list| {
        let agents = list["agents"].as_array_mut().unwrap();
        for (org, team, target) in [
            ("acme", "app", ".."),
            ("acme", "app", "a/b"),
            ("acme", "App", "lead"),
            ("..", "app", "lead"),
        ] {
            agents.push(json!({"org": org, "team": team, "teamLabel": "T", "talkWith": target, "label": "L", "isAwaitingReply": false}));
        }
    })
    .conversations()
    .unwrap()
    .unwrap();
    assert_eq!(list.agents.len(), 3);
}

#[test]
fn an_agent_that_is_not_an_answer_fails_the_list() {
    for edit in [
        |list: &mut Value| {
            list["agents"][0]
                .as_object_mut()
                .unwrap()
                .remove("isAwaitingReply")
                .map(drop)
                .unwrap()
        },
        |list: &mut Value| list["agents"][0]["label"] = json!(7),
        |list: &mut Value| list["agents"][0]["last"] = json!("last"),
        |list: &mut Value| list["unavailable"] = json!("none"),
    ] {
        assert_eq!(
            listing(edit).conversations().unwrap_err(),
            Error::InvalidResponse
        );
    }
}

#[test]
fn a_node_that_does_not_list_the_capability_has_no_talk_and_is_not_asked() {
    let without = changed(ABOUT, |about| {
        about["capabilities"] = json!(["richRequests"]);
    });
    let fixture = FixtureTransport::new().with("/api/about", 200, without);
    assert_eq!(fixture.client().conversations().unwrap(), None);
    assert_eq!(
        fixture
            .client()
            .conversation("acme", "app", &lead())
            .unwrap(),
        None
    );
    let asked: Vec<_> = fixture.calls().into_iter().map(|(path, _)| path).collect();
    assert_eq!(asked, ["/api/about", "/api/about"]);
    let no_discovery = FixtureTransport::new().with("/api/about", 404, "");
    assert_eq!(no_discovery.client().conversations().unwrap(), None);
}

#[test]
fn a_talk_read_waits_for_discovery_and_stops_where_an_update_is_needed() {
    let fixture = FixtureTransport::new().with(
        "/api/about",
        200,
        changed(ABOUT, |about| {
            about["contracts"]["clientApi"] = json!({"oldest": 99, "current": 99})
        }),
    );
    assert_eq!(
        fixture.client().conversations().unwrap_err(),
        Error::UpdateApp
    );
    assert_eq!(
        fixture
            .client()
            .conversation("acme", "app", &lead())
            .unwrap_err(),
        Error::UpdateApp
    );
    assert!(fixture.calls().iter().all(|(path, _)| path == "/api/about"));
    let ahead = FixtureTransport::new().with(
        "/api/about",
        200,
        changed(ABOUT, |about| {
            about["contracts"]["clientApi"] = json!({"oldest": 0, "current": 0})
        }),
    );
    assert_eq!(
        ahead.client().conversations().unwrap_err(),
        Error::UpdateNode
    );
}

#[test]
fn a_refusal_or_failure_of_the_node_is_told_as_such() {
    for (status, error) in [
        (401, Error::SignInNotTaken),
        (403, Error::NotAdmitted),
        (302, Error::Redirect),
        (500, Error::Rejected(500)),
        (404, Error::Rejected(404)),
    ] {
        let client = FixtureTransport::new()
            .with("/api/conversations", status, "{}")
            .with(CONVERSATION_PATH, status, "{}")
            .client();
        assert_eq!(client.conversations().unwrap_err(), error);
        assert_eq!(read_conversation(&client).unwrap_err(), error);
    }
    let garbled = FixtureTransport::new()
        .with("/api/conversations", 200, "[")
        .client();
    assert_eq!(garbled.conversations().unwrap_err(), Error::InvalidResponse);
}

#[test]
fn a_conversation_is_read_oldest_first_with_where_each_message_is() {
    let conversation = read_conversation(&conversation_of(|_| {}))
        .unwrap()
        .unwrap();
    assert_eq!(conversation.talk_with, lead());
    assert_eq!(conversation.state, Some(AgentState::Working));
    assert_eq!(
        conversation.read_at.as_deref(),
        Some("2026-11-29T12:01:32Z")
    );
    assert!(conversation.is_awaiting_reply);
    assert!(!conversation.has_stopped_asking);
    let ids: Vec<_> = conversation.entries.iter().map(Entry::id).collect();
    assert_eq!(
        ids[..4],
        [
            "00112233445566778899aabbccddeeff",
            "c-0009",
            "ffeeddccbbaa99887766554433221100",
            "a0b1c2d3e4f5061728394a5b6c7d8e9f"
        ]
    );
    let Entry::Message { state, reason, .. } = &conversation.entries[0] else {
        panic!("a message")
    };
    assert_eq!(
        (*state, reason.as_deref()),
        (
            MessageState::Refused,
            Some("this device cannot write to agents")
        )
    );
    assert!(matches!(conversation.entries[1], Entry::Held { .. }));
    let Entry::Message { state, reason, .. } = &conversation.entries[2] else {
        panic!("a message")
    };
    assert_eq!((*state, reason.as_deref()), (MessageState::Expired, None));
    let Entry::Message { state, .. } = &conversation.entries[3] else {
        panic!("a message")
    };
    assert_eq!(*state, MessageState::Delivered);
}

#[test]
fn a_reply_written_again_and_a_stopped_ask_are_what_the_node_said() {
    let stopped = FixtureTransport::new()
        .with(CONVERSATION_PATH, 200, CONVERSATION_STOPPED)
        .client();
    let conversation = read_conversation(&stopped).unwrap().unwrap();
    assert!(conversation.has_stopped_asking);
    assert!(!conversation.is_awaiting_reply);
    let again = |value: Value| {
        let client = conversation_of(|answer| {
            answer["entries"].as_array_mut().unwrap().push(json!({"kind": "reply", "id": "r-1", "at": "2026-11-29T13:00:00Z", "text": "Again.", "inReplyTo": ["a0b1c2d3e4f5061728394a5b6c7d8e9f"], "isWrittenAgain": value}));
        });
        let entries = read_conversation(&client).unwrap().unwrap().entries;
        match entries.last().unwrap().clone() {
            Entry::Reply {
                is_written_again, ..
            } => is_written_again,
            other => panic!("{other:?}"),
        }
    };
    assert!(again(json!(true)));
    for no_say in [json!(false), json!("true"), json!(1), json!(null)] {
        assert!(!again(no_say.clone()), "{no_say}");
    }
}

#[test]
fn a_flag_left_out_is_false_for_the_stopped_ask() {
    let client = conversation_of(|answer| {
        answer["hasStoppedAsking"] = json!("yes");
    });
    assert!(
        !read_conversation(&client)
            .unwrap()
            .unwrap()
            .has_stopped_asking
    );
}

#[test]
fn an_entry_of_a_kind_this_app_does_not_know_is_left_out_and_a_known_one_that_is_not_whole_fails() {
    let client = conversation_of(|answer| {
        answer["entries"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind": "reaction", "id": "x", "at": "t"}));
        answer["entries"][3]["state"] = json!("lost-at-sea");
    });
    let conversation = read_conversation(&client).unwrap().unwrap();
    let sample = read_conversation(&conversation_of(|_| {}))
        .unwrap()
        .unwrap();
    assert_eq!(conversation.entries.len(), sample.entries.len());
    let Entry::Message { state, .. } = &conversation.entries[3] else {
        panic!("a message")
    };
    assert_eq!(*state, MessageState::Unknown);
    for edit in [
        |answer: &mut Value| answer["entries"][0]["text"] = json!(""),
        |answer: &mut Value| answer["entries"][0]["id"] = json!(""),
        |answer: &mut Value| answer["entries"][0]["reason"] = json!(""),
        |answer: &mut Value| answer["entries"][1]["inReplyTo"] = json!([""]),
        |answer: &mut Value| {
            answer["entries"].as_array_mut().unwrap().push(json!({"kind": "reply", "id": "r-1", "at": "2026-11-29T13:00:00Z", "text": "Hi.", "inReplyTo": [""]}));
        },
        |answer: &mut Value| {
            answer["entries"].as_array_mut().unwrap().push(
                json!({"kind": "held", "id": "", "at": "2026-11-29T13:00:00Z", "inReplyTo": []}),
            );
        },
        |answer: &mut Value| {
            answer["entries"][0]
                .as_object_mut()
                .unwrap()
                .remove("at")
                .map(drop)
                .unwrap()
        },
        |answer: &mut Value| answer["entries"] = json!("none"),
        |answer: &mut Value| answer["label"] = json!(""),
        |answer: &mut Value| answer["readAt"] = json!(""),
    ] {
        assert_eq!(
            read_conversation(&conversation_of(edit)).unwrap_err(),
            Error::InvalidResponse
        );
    }
}

#[test]
fn an_answer_for_another_conversation_is_not_the_answer() {
    for (key, other) in [("org", "other"), ("team", "web"), ("talkWith", "swe-1")] {
        let client = conversation_of(|answer| answer[key] = json!(other));
        assert_eq!(
            read_conversation(&client).unwrap_err(),
            Error::InvalidResponse,
            "{key}"
        );
    }
    let unsafe_target = conversation_of(|answer| answer["talkWith"] = json!(".."));
    assert_eq!(
        read_conversation(&unsafe_target).unwrap_err(),
        Error::InvalidResponse
    );
}

#[test]
fn what_the_node_wrote_is_made_printable_and_a_reply_keeps_its_lines() {
    let client = conversation_of(|answer| {
        answer["label"] = json!("Le\u{202e}ad");
        answer["entries"][2]["text"] = json!("Stop\u{202e} it\nnow");
        answer["entries"][0]["reason"] = json!("no\u{200b}pe");
    });
    let conversation = read_conversation(&client).unwrap().unwrap();
    assert_eq!(conversation.label, "Le?ad");
    let Entry::Message { text, .. } = &conversation.entries[2] else {
        panic!("a message")
    };
    assert_eq!(text, "Stop? it\nnow");
    let Entry::Message { reason, .. } = &conversation.entries[0] else {
        panic!("a message")
    };
    assert_eq!(reason.as_deref(), Some("no?pe"));
    let list = listing(|list| list["agents"][0]["label"] = json!("Le\u{202e}ad"))
        .conversations()
        .unwrap()
        .unwrap();
    assert_eq!(list.agents[0].label, "Le?ad");
}

#[test]
fn the_conversation_is_asked_for_by_its_own_route() {
    let fixture = FixtureTransport::new().with(CONVERSATION_PATH, 200, CONVERSATION);
    read_conversation(&fixture.client()).unwrap();
    let paths: Vec<_> = fixture.calls().into_iter().map(|(path, _)| path).collect();
    assert_eq!(paths, ["/api/about", CONVERSATION_PATH]);
    assert_eq!(
        fixture
            .client()
            .conversation("..", "app", &lead())
            .unwrap_err(),
        Error::InvalidPath
    );
    assert_eq!(
        fixture
            .client()
            .conversation("acme", "App", &lead())
            .unwrap_err(),
        Error::InvalidPath
    );
}
