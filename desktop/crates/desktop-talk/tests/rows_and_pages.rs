mod support;

use desktop_client::talk::AgentState;
use desktop_client::talk::{Custody, LastEntry, LastKind};
use desktop_inbox::{Failure, utc_millis};
use desktop_talk::{Access, Page, last_line, pages, state_words, summary, unread_badge};
use desktop_words::Words;
use support::{agent, list};

const NOW: &str = "2026-11-29T12:10:00Z";

fn with_last(kind: LastKind, at: &str, text: Option<&str>) -> desktop_client::talk::Agent {
    let mut one = agent("acme", "app", "App", "lead", "Lead");
    one.last = Some(LastEntry {
        at: at.into(),
        kind,
        text: text.map(str::to_owned),
    });
    one
}

fn now() -> i64 {
    utc_millis(NOW).unwrap()
}

#[test]
fn the_last_line_says_who_wrote_and_when() {
    let message = with_last(
        LastKind::Message,
        "2026-11-29T12:05:00Z",
        Some("Where are we?"),
    );
    let line = last_line(&message, Words::English, now()).unwrap();
    assert_eq!(
        (line.said.as_str(), line.text),
        ("You wrote 5 minutes ago", Some("Where are we?"))
    );
    let reply = with_last(LastKind::Reply, "2026-11-29T12:09:30Z", Some("Done."));
    assert_eq!(
        last_line(&reply, Words::English, now()).unwrap().said,
        "It replied just now"
    );
    let held = with_last(LastKind::Held, "2026-11-29T10:10:00Z", None);
    let line = last_line(&held, Words::English, now()).unwrap();
    assert_eq!(
        (line.said.as_str(), line.text),
        ("It replied 2 hours ago", None)
    );
    let unknown = with_last(LastKind::Unknown, "2026-11-29T12:05:00Z", None);
    assert_eq!(
        last_line(&unknown, Words::English, now()).unwrap().said,
        "5 minutes ago"
    );
    assert_eq!(
        last_line(&message, Words::Japanese, now()).unwrap().said,
        "5 分前に送信"
    );
}

#[test]
fn no_last_line_is_drawn_for_no_conversation_or_a_time_that_is_no_time() {
    let none = agent("acme", "app", "App", "lead", "Lead");
    assert_eq!(last_line(&none, Words::English, now()), None);
    for odd in [
        "",
        "yesterday",
        "2026-11-29 12:05:00",
        "2026-13-01T00:00:00Z",
    ] {
        let one = with_last(LastKind::Message, odd, Some("x"));
        assert_eq!(last_line(&one, Words::English, now()), None, "{odd:?}");
    }
}

#[test]
fn a_state_is_said_only_when_the_team_gave_one() {
    assert_eq!(
        state_words(Some(AgentState::Working), Words::English),
        Some("Working")
    );
    assert_eq!(
        state_words(Some(AgentState::Idle), Words::English),
        Some("Idle")
    );
    assert_eq!(
        state_words(Some(AgentState::Away), Words::English),
        Some("Not running")
    );
    assert_eq!(
        state_words(Some(AgentState::Away), Words::Japanese),
        Some("起動していません")
    );
    assert_eq!(state_words(Some(AgentState::Unknown), Words::English), None);
    assert_eq!(state_words(None, Words::English), None);
}

#[test]
fn the_badge_is_the_nodes_count_when_it_is_more_than_none() {
    let mut one = agent("acme", "app", "App", "lead", "Lead");
    assert_eq!(unread_badge(&one), None);
    one.unread = Some(0);
    assert_eq!(unread_badge(&one), None);
    one.unread = Some(1);
    assert_eq!(unread_badge(&one), Some(1));
    one.unread = Some(3);
    assert_eq!(unread_badge(&one), Some(3));
    one.takes_custody = vec![Custody::Hardware];
    assert_eq!(unread_badge(&one), Some(3));
}

#[test]
fn the_rail_has_talk_unless_the_node_has_said_it_has_none_or_has_not_answered() {
    let answer = list(vec![]);
    assert_eq!(
        pages(&Access::Available(&answer)),
        [Page::Inbox, Page::Talk]
    );
    assert_eq!(
        pages(&Access::Unknown(Failure::Unreachable)),
        [Page::Inbox, Page::Talk],
        "a node that is down does not take the page away"
    );
    for access in [Access::Loading, Access::None] {
        assert_eq!(pages(&access), [Page::Inbox]);
    }
}

#[test]
fn the_head_counts_what_the_filter_leaves_and_the_new_replies_of_the_whole_list() {
    let mut waiting = agent("acme", "app", "App", "lead", "Lead");
    waiting.is_awaiting_reply = true;
    waiting.unread = Some(2);
    let mut other = agent("acme", "app", "App", "coder", "Coder");
    other.unread = Some(1);
    let answer = list(vec![waiting.clone(), other.clone()]);
    let all = summary(Words::English, &answer, &[&waiting, &other]);
    assert_eq!(all.agents, "2 agents");
    assert_eq!(all.waiting, "1 conversation is waiting for a reply");
    assert_eq!(all.new_replies.as_deref(), Some("3 new replies"));
    let one = summary(Words::English, &answer, &[&other]);
    assert_eq!(
        (one.agents.as_str(), one.waiting.as_str()),
        ("1 agent", "0 conversations are waiting for a reply")
    );
    assert_eq!(
        one.new_replies.as_deref(),
        Some("3 new replies"),
        "the whole list, not what a search leaves"
    );
    other.unread = None;
    let partial = list(vec![waiting.clone(), other.clone()]);
    assert_eq!(
        summary(Words::English, &partial, &[&waiting]).new_replies,
        None
    );
    let none = list(vec![]);
    assert_eq!(summary(Words::English, &none, &[]).new_replies, None);
}
