//! The Client API's answers for conversations with agents, as the clients read them: the shared samples parse into the
//! types and write back the same JSON, and a value the node does not know is left out, never written as a stand-in.
use agency_proto::conversation_answers::{
    Conversation, ConversationItem, ConversationList, LastEntry, LastEntryKind, MessageState,
    ReadThrough, SearchHit, SearchQuery,
};
use serde_json::Value;

fn read(name: &str) -> Value {
    let path = format!("{}/../../testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_list_sample_is_read_and_written_back_as_it_is() {
    let sample = read("conversation-list.sample.json");
    let list: ConversationList = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(serde_json::to_value(&list).unwrap(), sample);
    assert_eq!(list.agents.len(), 3);
    assert_eq!(
        list.unavailable.len(),
        1,
        "a team not read is said, not left out"
    );
}

#[test]
fn an_agent_whose_state_or_last_entry_is_not_known_has_none() {
    let list: ConversationList =
        serde_json::from_value(read("conversation-list.sample.json")).unwrap();
    let designer = &list.agents[2];
    assert!(designer.state.is_none() && designer.last.is_none() && designer.org_agent.is_none());
    let written = serde_json::to_value(designer).unwrap();
    for field in ["state", "last", "orgAgent"] {
        assert!(
            written.get(field).is_none(),
            "{field} is left out, never null"
        );
    }
}

#[test]
fn the_last_line_is_in_the_sample_and_is_left_out_never_null_when_the_node_gives_none() {
    let list: ConversationList =
        serde_json::from_value(read("conversation-list.sample.json")).unwrap();
    let lead = list.agents[0].last.as_ref().unwrap();
    assert_eq!(
        lead.text.as_deref(),
        Some("Done: the fix is in the next build.")
    );
    let held = LastEntry {
        kind: LastEntryKind::Held,
        text: None,
        ..lead.clone()
    };
    let written = serde_json::to_value(&held).unwrap();
    assert!(written.get("text").is_none(), "{written}");
    assert_eq!(written["kind"], "held", "{written}");
    let older: LastEntry = serde_json::from_value(
        serde_json::json!({ "at": "2026-11-29T12:01:30Z", "kind": "reply" }),
    )
    .unwrap();
    assert!(older.text.is_none(), "a node from before this gives none");
}

#[test]
fn the_state_of_the_last_message_is_written_only_when_there_is_one() {
    let last = serde_json::json!({ "at": "2026-11-29T12:01:30Z", "kind": "message", "text": "Hi", "state": "refused" });
    let read: LastEntry = serde_json::from_value(last.clone()).unwrap();
    assert_eq!(read.state, Some(MessageState::Refused));
    assert_eq!(serde_json::to_value(&read).unwrap(), last);
    let older = LastEntry {
        state: None,
        ..read
    };
    let written = serde_json::to_value(&older).unwrap();
    assert!(written.get("state").is_none(), "{written}");
}

#[test]
fn a_conversation_with_new_replies_and_an_agent_that_left_is_read_and_written_back_as_it_is() {
    let sample = read("conversation.unread.sample.json");
    let conversation: Conversation = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(serde_json::to_value(&conversation).unwrap(), sample);
    assert_eq!(conversation.unread, Some(2));
    let first = conversation.first_unread.as_deref().unwrap();
    let is_there = conversation.entries.iter().any(|entry| {
        matches!(entry, ConversationItem::Reply { id, .. } | ConversationItem::Held { id, .. } if id == first)
    });
    assert!(is_there, "{first} is one of the entries");
    let codes: Vec<Option<&str>> = conversation
        .entries
        .iter()
        .filter_map(|entry| match entry {
            ConversationItem::Message { code, .. } => Some(code.as_deref()),
            _ => None,
        })
        .collect();
    assert_eq!(codes, [None, Some("agentGone")]);
}

#[test]
fn an_answer_of_a_node_from_before_the_new_replies_has_none_and_never_a_zero() {
    let sample = read("conversation.client.sample.json");
    let conversation: Conversation = serde_json::from_value(sample).unwrap();
    assert_eq!(
        (conversation.unread, &conversation.first_unread),
        (None, &None)
    );
    let written = serde_json::to_value(&conversation).unwrap();
    assert!(written.get("unread").is_none() && written.get("firstUnread").is_none());
}

#[test]
fn the_conversation_sample_is_read_and_written_back_as_it_is() {
    let sample = read("conversation.client.sample.json");
    let conversation: Conversation = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(serde_json::to_value(&conversation).unwrap(), sample);
    let states: Vec<MessageState> = conversation
        .entries
        .iter()
        .filter_map(|entry| match entry {
            ConversationItem::Message { state, .. } => Some(*state),
            _ => None,
        })
        .collect();
    assert_eq!(
        states,
        [
            MessageState::Refused,
            MessageState::Expired,
            MessageState::Delivered,
            MessageState::Queued
        ]
    );
}

#[test]
fn a_conversation_the_node_stopped_asking_in_is_read_and_written_back_as_it_is() {
    let sample = read("conversation.stopped.sample.json");
    let conversation: Conversation = serde_json::from_value(sample.clone()).unwrap();
    assert!(conversation.has_stopped_asking && !conversation.is_awaiting_reply);
    assert_eq!(serde_json::to_value(&conversation).unwrap(), sample);
}

#[test]
fn the_field_is_left_out_when_false_and_read_as_false_when_left_out() {
    let sample = read("conversation.client.sample.json");
    assert!(sample.get("hasStoppedAsking").is_none());
    let conversation: Conversation = serde_json::from_value(sample).unwrap();
    assert!(!conversation.has_stopped_asking);
    assert!(serde_json::to_value(&conversation)
        .unwrap()
        .get("hasStoppedAsking")
        .is_none());
}

#[test]
fn a_conversations_entries_are_oldest_first() {
    let conversation: Conversation =
        serde_json::from_value(read("conversation.client.sample.json")).unwrap();
    let times: Vec<&str> = conversation
        .entries
        .iter()
        .map(|entry| match entry {
            ConversationItem::Message { at, .. }
            | ConversationItem::Reply { at, .. }
            | ConversationItem::Held { at, .. } => at.as_str(),
        })
        .collect();
    let mut sorted = times.clone();
    sorted.sort();
    assert_eq!(
        times, sorted,
        "the sample is in the order a client draws it"
    );
}

#[test]
fn a_held_reply_has_no_text_and_one_not_read_yet_has_no_time() {
    let conversation: Conversation =
        serde_json::from_value(read("conversation.client.sample.json")).unwrap();
    let held = serde_json::to_value(&conversation.entries[1]).unwrap();
    assert_eq!(held["kind"], "held");
    assert!(
        held.get("text").is_none(),
        "a held reply's text was never kept: {held}"
    );

    let mut not_read = read("conversation.client.sample.json");
    not_read.as_object_mut().unwrap().remove("readAt");
    let conversation: Conversation = serde_json::from_value(not_read).unwrap();
    assert!(conversation.read_at.is_none());
    assert!(serde_json::to_value(&conversation)
        .unwrap()
        .get("readAt")
        .is_none());
}

#[test]
fn a_list_with_every_team_read_says_so_with_an_empty_unavailable() {
    let list = ConversationList {
        agents: vec![],
        unavailable: vec![],
    };
    let written = serde_json::to_value(&list).unwrap();
    assert_eq!(
        written,
        serde_json::json!({ "agents": [], "unavailable": [] }),
        "an empty list is said, never left out"
    );
}

#[test]
fn a_view_answer_keeps_the_custodies_it_knows_and_says_them_only_with_may_message() {
    use agency_proto::view::FederatedView;
    use agency_proto::Custody;
    let text = include_str!("../../../testdata/teamview.sample.json");
    let mut answer =
        serde_json::json!({ "view": serde_json::from_str::<serde_json::Value>(text).unwrap() });
    answer["mayMessage"] = true.into();
    answer["takesCustody"] = serde_json::json!(["hardware", "quantum", "browser"]);
    let read: FederatedView = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(
        read.takes_custody,
        [Custody::Hardware, Custody::Browser],
        "a custody of a newer release is left out"
    );
    read.check_talk().unwrap();
    answer["mayMessage"] = false.into();
    let read: FederatedView = serde_json::from_value(answer.clone()).unwrap();
    assert!(
        read.check_talk().is_err(),
        "takesCustody without mayMessage"
    );
    answer["mayMessage"] = true.into();
    answer["takesCustody"] = serde_json::json!(["hardware", "hardware"]);
    let read: FederatedView = serde_json::from_value(answer).unwrap();
    assert!(read.check_talk().is_err(), "a custody twice");
}

#[test]
fn a_view_answer_names_at_most_two_hundred_agent_parties_with_names_within_the_limits() {
    use agency_proto::view::{AgentParty, FederatedView};
    let text = include_str!("../../../testdata/teamview.sample.json");
    let answer =
        serde_json::json!({ "view": serde_json::from_str::<serde_json::Value>(text).unwrap() });
    let mut read: FederatedView = serde_json::from_value(answer).unwrap();
    let party = |name: String| AgentParty {
        name,
        id: agency_proto::Id::parse("lead").unwrap(),
    };
    read.agent_parties = (0..200).map(|n| party(format!("a{n}"))).collect();
    read.check_agent_parties().unwrap();
    read.agent_parties.push(party("one-more".into()));
    assert!(read.check_agent_parties().is_err(), "201 entries");
    read.agent_parties = vec![party("x".repeat(201))];
    assert!(
        read.check_agent_parties().is_err(),
        "a name beyond the limit"
    );
}

#[test]
fn a_view_answer_names_at_most_two_hundred_person_parties_with_names_within_the_limits() {
    use agency_proto::view::{FederatedView, PersonParty};
    let text = include_str!("../../../testdata/teamview.sample.json");
    let answer =
        serde_json::json!({ "view": serde_json::from_str::<serde_json::Value>(text).unwrap() });
    let mut read: FederatedView = serde_json::from_value(answer).unwrap();
    let party = |name: String| PersonParty {
        name,
        id: agency_proto::Id::parse("bob").unwrap(),
    };
    read.person_parties = (0..200).map(|n| party(format!("p{n}"))).collect();
    read.check_person_parties().unwrap();
    read.person_parties.push(party("one-more".into()));
    assert!(read.check_person_parties().is_err(), "201 entries");
    read.person_parties = vec![party("x".repeat(201))];
    assert!(
        read.check_person_parties().is_err(),
        "a name beyond the limit"
    );
}

#[test]
fn a_read_mark_body_is_one_entry_id_and_nothing_else() {
    let one: ReadThrough = serde_json::from_value(serde_json::json!({ "through": "r-1" })).unwrap();
    assert_eq!(one.problem(), None);
    for body in [
        serde_json::json!({}),
        serde_json::json!({ "through": "r-1", "device": "phone" }),
        serde_json::json!({ "through": 5 }),
    ] {
        assert!(
            serde_json::from_value::<ReadThrough>(body.clone()).is_err(),
            "{body}"
        );
    }
    for through in [
        "".to_owned(),
        "a".repeat(ReadThrough::MOST_ID_CHARACTERS + 1),
        "r\n1".to_owned(),
    ] {
        assert!(ReadThrough { through }.problem().is_some());
    }
    let longest = ReadThrough {
        through: "a".repeat(ReadThrough::MOST_ID_CHARACTERS),
    };
    assert_eq!(longest.problem(), None);
    for (length, refused) in [(200, false), (201, true)] {
        let through = "a".repeat(length);
        assert_eq!(
            ReadThrough { through }.problem().is_some(),
            refused,
            "{length}"
        );
    }
}

#[test]
fn a_search_body_is_one_query_of_one_to_a_hundred_characters_with_something_in_it() {
    let query = |q: &str| SearchQuery { q: q.to_owned() };
    assert_eq!(query("deploy").problem(), None);
    assert_eq!(
        query(" a ").problem(),
        None,
        "spaces around words are the person's"
    );
    assert_eq!(
        query(&"あ".repeat(SearchQuery::MOST_CHARACTERS)).problem(),
        None
    );
    for refused in ["", " ", "\t\n \u{3000}"] {
        assert!(query(refused).problem().is_some(), "{refused:?}");
    }
    let too_long = "a".repeat(SearchQuery::MOST_CHARACTERS + 1);
    assert!(query(&too_long).problem().is_some());
    for body in [
        serde_json::json!({}),
        serde_json::json!({ "q": "x", "limit": 5 }),
        serde_json::json!({ "q": 1 }),
    ] {
        assert!(
            serde_json::from_value::<SearchQuery>(body.clone()).is_err(),
            "{body}"
        );
    }
    assert_eq!(SearchQuery::MOST_CHARACTERS, 100);
}

#[test]
fn a_hit_is_written_with_its_entry_and_left_out_of_an_agent_that_has_none() {
    let hit: SearchHit = serde_json::from_value(serde_json::json!({
        "id": "r-1", "at": "2026-11-24T12:00:10Z", "kind": "reply", "text": "The deploy is done."
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&hit).unwrap(),
        serde_json::json!({
            "id": "r-1", "at": "2026-11-24T12:00:10Z", "kind": "reply", "text": "The deploy is done."
        })
    );
    let list: ConversationList = serde_json::from_str(include_str!(
        "../../../testdata/conversation-list.sample.json"
    ))
    .unwrap();
    let written = serde_json::to_value(&list).unwrap();
    assert!(written["agents"]
        .as_array()
        .unwrap()
        .iter()
        .all(|agent| agent.get("hit").is_none()));
}
