use super::*;
use agency_proto::view::{RequestOption, RequestTurn, ThreadMessage};
use proptest::prelude::{prop_assert_eq, proptest};

fn at(minute: u8) -> Timestamp {
    Timestamp::parse(&format!("2026-11-24T12:{minute:02}:00Z")).unwrap()
}

fn alice() -> Id {
    Id::parse("alice").unwrap()
}

fn said(by: Option<&str>, choice: Option<&str>, minute: u8) -> ThreadMessage {
    ThreadMessage {
        from: by.unwrap_or("backend").into(),
        text: "Why?".into(),
        choice: choice.map(Into::into),
        by: by.map(|by| Id::parse(by).unwrap()),
        at: at(minute),
    }
}

fn comment(minute: u8) -> ThreadMessage {
    said(Some("alice"), None, minute)
}

fn reply(minute: u8) -> ThreadMessage {
    said(None, None, minute)
}

fn request(thread: Vec<ThreadMessage>) -> Request {
    let mut request: Request = serde_json::from_value(serde_json::json!({
        "id": "r-1",
        "kind": "proposal",
        "title": "Another key?",
        "context": "",
        "from": "backend",
        "createdAt": "2026-11-24T12:00:00Z",
        "blocks": [],
        "options": [],
        "answerWith": { "kind": "answer", "target": "r-1" },
    }))
    .unwrap();
    request.options = vec![RequestOption {
        key: "a".into(),
        text: "Make it".into(),
        is_recommended: true,
        detail: None,
    }];
    request.thread = Some(thread);
    request
}

fn talk(thread: Vec<ThreadMessage>, seen: Option<u8>) -> Option<(Option<Timestamp>, bool)> {
    let seen = seen.map(at);
    let talk = talk_of(&request(thread), &alice(), seen.as_ref());
    talk.map(|talk| (talk.replied_at, talk.is_unread))
}

#[test]
fn a_comment_puts_the_request_in_talk_before_and_after_the_reply() {
    assert_eq!(talk(vec![comment(1)], None), Some((None, false)));
    assert_eq!(
        talk(vec![comment(1), reply(2)], None),
        Some((Some(at(2)), true))
    );
}

#[test]
fn a_reply_is_unread_until_the_person_has_seen_up_to_it() {
    let thread = || vec![comment(1), reply(2), reply(5)];
    assert_eq!(talk(thread(), Some(2)), Some((Some(at(5)), true)));
    assert_eq!(talk(thread(), Some(5)), Some((Some(at(5)), false)));
    assert_eq!(talk(thread(), Some(9)), Some((Some(at(5)), false)));
}

#[test]
fn only_a_reply_after_the_persons_newest_comment_counts() {
    let thread = vec![comment(1), reply(2), comment(3)];
    assert_eq!(talk(thread, None), Some((None, false)));
}

#[test]
fn a_message_of_another_member_is_not_a_reply_of_the_team() {
    let thread = vec![comment(1), said(Some("bob"), None, 2)];
    assert_eq!(talk(thread, None), Some((None, false)));
}

#[test]
fn a_request_the_person_has_not_commented_on_is_not_in_talk() {
    assert_eq!(talk(vec![reply(1)], None), None);
    assert_eq!(talk(vec![said(Some("bob"), None, 1), reply(2)], None), None);
    assert_eq!(talk(vec![], None), None);
    let mut silent = request(vec![]);
    silent.thread = None;
    assert_eq!(talk_of(&silent, &alice(), None), None);
}

#[test]
fn an_option_picked_at_or_after_the_persons_newest_message_ends_the_talk() {
    let own_pick = vec![comment(1), reply(2), said(Some("alice"), Some("a"), 3)];
    assert_eq!(talk(own_pick, None), None);
    let other_pick = vec![comment(1), said(Some("bob"), Some("a"), 2), reply(3)];
    assert_eq!(talk(other_pick, None), None);
    // A comment after a pick opens the talk again.
    let again = vec![said(Some("alice"), Some("a"), 1), comment(2)];
    assert_eq!(talk(again, None), Some((None, false)));
}

#[test]
fn an_answer_to_a_question_without_options_is_not_a_comment() {
    let mut question = request(vec![comment(1), reply(2)]);
    question.options = vec![];
    assert_eq!(talk_of(&question, &alice(), None), None);
}

proptest! {
    /// Whatever is marked and in whatever order, the record is the latest of the marks, each taken no later than the
    /// newest message it was made on: it never goes back and never passes a message that was there.
    #[test]
    fn a_record_is_the_latest_mark_cut_to_the_newest_message(
        marks in proptest::collection::vec((0u8..60, 0u8..60), 0..20),
    ) {
        let mut kept: Option<Timestamp> = None;
        let mut latest: Option<u8> = None;
        for (up_to, newest) in marks {
            if let Some(next) = advanced(kept.as_ref(), at(up_to), &at(newest)) {
                kept = Some(next);
            }
            latest = latest.max(Some(up_to.min(newest)));
            prop_assert_eq!(kept.clone(), latest.map(at));
        }
    }
}

#[test]
fn a_time_is_after_another_only_when_it_is_later() {
    assert!(is_after(&at(2), &at(1)));
    assert!(!is_after(&at(1), &at(1)));
    assert!(!is_after(&at(1), &at(2)));
    let with_fraction = Timestamp::parse("2026-11-24T12:00:00.000Z").unwrap();
    assert!(!is_after(&at(0), &with_fraction), "the same moment");
}

#[test]
fn a_team_keeps_the_records_with_the_newest_marks_only() {
    let marked = |minute: usize| {
        let at = format!("2026-11-24T{:02}:{:02}:00Z", minute / 60, minute % 60);
        (format!("a-{minute}"), Timestamp::parse(&at).unwrap())
    };
    let mut of_team: BTreeMap<String, Timestamp> = (0..MAX_SEEN + 2).map(marked).collect();

    within_bound(&mut of_team);

    assert_eq!(of_team.len(), MAX_SEEN);
    assert!(!of_team.contains_key("a-0") && !of_team.contains_key("a-1"));
    assert!(of_team.contains_key("a-2"));
}

#[test]
fn of_another_nodes_answer_only_the_requests_on_the_teams_turn_are_taken() {
    let view: TeamView = serde_json::from_value(serde_json::json!({
        "org": "acme",
        "team": "app",
        "label": "App",
        "generatedAt": "2026-11-24T12:00:00Z",
        "people": [],
        "requests": [],
        "work": [],
        "epics": [],
    }))
    .unwrap();
    let mut on_team = request(vec![comment(1)]);
    on_team.waiting = Some(RequestTurn::Team);
    let mut on_owner = on_team.clone();
    on_owner.id = "r-2".into();
    on_owner.answer_with.target = "r-2".into();
    on_owner.waiting = Some(RequestTurn::Owner);

    let answer = vec![on_team.clone(), on_owner];
    let taken = elsewhere::taken(&view, answer, &view.org, &view.team).unwrap();

    assert_eq!(taken, [on_team]);
}
