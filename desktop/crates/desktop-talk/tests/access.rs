mod support;

use desktop_client::{Error, talk::TalkWith};
use desktop_inbox::{Failure, ReadStatus};
use desktop_talk::{Access, Place, Talk};
use support::{account, agent, list};

/// What the account is shown, as a word a failed assertion can print.
fn shown(talk: &Talk) -> &'static str {
    match talk.access() {
        Access::Loading => "loading",
        Access::None => "none",
        Access::Unknown(_) => "unknown",
        Access::Available(_) => "available",
    }
}

fn offered(talk: &Talk, agents: Vec<desktop_client::talk::Agent>) -> Talk {
    let (talk, refresh) = talk.begin_refresh();
    talk.finish_refresh(&refresh, Ok(Some(list(agents))))
}

#[test]
fn nothing_is_known_until_the_node_has_answered() {
    let talk = Talk::new(account());
    assert!(matches!(talk.access(), Access::Loading));
    assert_eq!(talk.status(), ReadStatus::NotStarted);
    let (talk, _) = talk.begin_refresh();
    assert!(matches!(talk.access(), Access::Loading));
    assert_eq!(talk.status(), ReadStatus::Loading);
}

#[test]
fn a_node_without_talk_is_none_and_never_an_empty_list() {
    let (talk, refresh) = Talk::new(account()).begin_refresh();
    let talk = talk.finish_refresh(&refresh, Ok(None));
    assert!(matches!(talk.access(), Access::None));
    let empty = offered(&Talk::new(account()), vec![]);
    assert!(matches!(empty.access(), Access::Available(list) if list.agents.is_empty()));
}

#[test]
fn a_failed_first_read_is_unknown_told_by_its_kind_and_a_404_or_a_refusal_is_none() {
    for (error, failure) in [
        (Error::Transport, Failure::Unreachable),
        (Error::Rejected(409), Failure::Refused),
        (Error::SignInNotTaken, Failure::Other),
        (Error::InvalidResponse, Failure::Other),
    ] {
        let (talk, refresh) = Talk::new(account()).begin_refresh();
        let talk = talk.finish_refresh(&refresh, Err(error));
        assert!(
            matches!(talk.access(), Access::Unknown(got) if got == failure),
            "{error:?}"
        );
        assert_eq!(talk.status(), ReadStatus::Failed(error));
    }
    for error in [Error::Rejected(404), Error::NotAdmitted] {
        let (talk, refresh) = Talk::new(account()).begin_refresh();
        let talk = talk.finish_refresh(&refresh, Err(error));
        assert_eq!(shown(&talk), "none", "{error:?}");
    }
}

#[test]
fn a_later_failure_keeps_the_list_that_was_read_and_says_so_in_the_status() {
    let talk = offered(
        &Talk::new(account()),
        vec![agent("acme", "app", "App", "lead", "Lead")],
    );
    let (talk, refresh) = talk.begin_refresh();
    assert!(
        matches!(talk.access(), Access::Available(_)),
        "a refresh keeps the list"
    );
    let talk = talk.finish_refresh(&refresh, Err(Error::Transport));
    assert!(matches!(talk.access(), Access::Available(list) if list.agents.len() == 1));
    assert_eq!(talk.status(), ReadStatus::Failed(Error::Transport));
    // A sign-in the node did not take (401) is no refusal of the account: the list read before stays.
    let (talk, refresh) = talk.begin_refresh();
    let talk = talk.finish_refresh(&refresh, Err(Error::SignInNotTaken));
    assert!(matches!(talk.access(), Access::Available(list) if list.agents.len() == 1));
}

#[test]
fn a_node_that_stops_taking_the_account_takes_the_page_away() {
    let talk = offered(
        &Talk::new(account()),
        vec![agent("acme", "app", "App", "lead", "Lead")],
    );
    for error in [Error::Rejected(404), Error::NotAdmitted] {
        let (refreshing, refresh) = talk.begin_refresh();
        let refused = refreshing.finish_refresh(&refresh, Err(error));
        assert_eq!(shown(&refused), "none", "{error:?}");
    }
}

#[test]
fn only_the_current_attempt_completes_and_only_once() {
    let (first, old) = Talk::new(account()).begin_refresh();
    let (second, current) = first.begin_refresh();
    let ignored = second.finish_refresh(&old, Ok(Some(list(vec![]))));
    assert!(matches!(ignored.access(), Access::Loading));
    let done = second.finish_refresh(&current, Ok(Some(list(vec![]))));
    assert!(matches!(done.access(), Access::Available(_)));
    let again = done.finish_refresh(&current, Err(Error::Transport));
    assert_eq!(again.status(), ReadStatus::Ready);
    let (fresh, _) = done.begin_refresh();
    assert_eq!(
        fresh.finish_refresh(&current, Ok(None)).status(),
        ReadStatus::Loading
    );
}

#[test]
fn a_switch_of_account_drops_the_answer_and_a_late_completion_cannot_apply() {
    let (talk, refresh) = Talk::new(account()).begin_refresh();
    let switched = talk.switch_account(account());
    assert!(matches!(switched.access(), Access::Loading));
    let late = switched.finish_refresh(&refresh, Ok(Some(list(vec![]))));
    assert!(matches!(late.access(), Access::Loading));
    assert_eq!(late.status(), ReadStatus::NotStarted);
}

#[test]
fn a_count_the_node_gave_goes_in_one_row_and_no_other() {
    let mut lead = agent("acme", "app", "App", "lead", "Lead");
    lead.unread = Some(4);
    let mut other = agent("acme", "web", "Web", "lead", "Lead");
    other.unread = Some(1);
    let mut elsewhere = agent("beta", "app", "App", "lead", "Lead");
    elsewhere.unread = Some(2);
    let talk = offered(
        &Talk::new(account()),
        vec![
            lead.clone(),
            other.clone(),
            elsewhere,
            agent("acme", "app", "App", "swe-1", "SWE 1"),
        ],
    );
    let after = talk.with_unread(&Place::of(&lead), 7, talk.list_version());
    let Access::Available(list) = after.access() else {
        panic!("a list")
    };
    let unread: Vec<_> = list.agents.iter().map(|agent| agent.unread).collect();
    assert_eq!(unread, [Some(7), Some(1), Some(2), None]);
    let none = {
        let empty = Talk::new(account());
        empty.with_unread(&Place::of(&lead), 3, empty.list_version())
    };
    assert!(matches!(none.access(), Access::Loading));
    let named = Place {
        org: "acme".into(),
        team: "app".into(),
        talk_with: TalkWith::new("nobody").unwrap(),
    };
    let same = talk.with_unread(&named, 9, talk.list_version());
    let Access::Available(list) = same.access() else {
        panic!("a list")
    };
    assert_eq!(list.agents[0].unread, Some(4));
}

#[test]
fn a_count_that_a_mark_answered_does_not_go_over_a_list_read_after_the_mark_was_sent() {
    let mut lead = agent("acme", "app", "App", "lead", "Lead");
    lead.unread = Some(4);
    let talk = offered(&Talk::new(account()), vec![lead.clone()]);
    let sent_at = talk.list_version();
    let mut newer = lead.clone();
    newer.unread = Some(5);
    let (talk, refresh) = talk.begin_refresh();
    assert_eq!(
        talk.list_version(),
        sent_at,
        "a read under way has not changed the list"
    );
    let talk = talk.finish_refresh(&refresh, Ok(Some(list(vec![newer]))));
    assert_ne!(talk.list_version(), sent_at);
    let late = talk.with_unread(&Place::of(&lead), 3, sent_at);
    let Access::Available(list) = late.access() else {
        panic!("a list")
    };
    assert_eq!(
        list.agents[0].unread,
        Some(5),
        "the newer list's own count stays"
    );
    let now = talk.with_unread(&Place::of(&lead), 3, talk.list_version());
    let Access::Available(list) = now.access() else {
        panic!("a list")
    };
    assert_eq!(list.agents[0].unread, Some(3));
}

#[test]
fn a_count_sent_for_one_account_is_never_put_into_another_accounts_list() {
    let mut lead = agent("acme", "app", "App", "lead", "Lead");
    lead.unread = Some(4);
    let alice = offered(&Talk::new(account()), vec![lead.clone()]);
    let sent_by_alice = alice.list_version();
    let bob_key = desktop_inbox::AccountKey::new("https://node.example", "bob").unwrap();
    let bob = offered(&alice.switch_account(bob_key), vec![lead.clone()]);
    // The first list of each is its first read, and the versions must still differ.
    assert_ne!(bob.list_version(), sent_by_alice);
    let late = bob.with_unread(&Place::of(&lead), 42, sent_by_alice);
    let Access::Available(list) = late.access() else {
        panic!("a list")
    };
    assert_eq!(
        list.agents[0].unread,
        Some(4),
        "alice's late answer is not bob's count"
    );
    let alike = offered(&Talk::new(account()), vec![lead.clone()]);
    assert_ne!(
        alike.list_version(),
        sent_by_alice,
        "a Talk started again for the same account is another"
    );
}

#[test]
fn a_list_the_account_was_refused_is_gone_and_no_later_read_brings_it_back() {
    for error in [Error::NotAdmitted, Error::Rejected(404)] {
        let talk = offered(
            &Talk::new(account()),
            vec![agent("acme", "app", "App", "lead", "Lead")],
        );
        let (talk, refresh) = talk.begin_refresh();
        let talk = talk.finish_refresh(&refresh, Err(error));
        assert_eq!(shown(&talk), "none", "{error:?}");
        let (reading, refresh) = talk.begin_refresh();
        assert_eq!(
            shown(&reading),
            "none",
            "{error:?}: a read under way does not show the list again"
        );
        let failed = reading.finish_refresh(&refresh, Err(Error::Transport));
        assert_eq!(
            shown(&failed),
            "none",
            "{error:?}: a later failure of another kind does not either"
        );
        let (reading, refresh) = failed.begin_refresh();
        let back = reading.finish_refresh(&refresh, Ok(Some(list(vec![]))));
        assert!(
            matches!(back.access(), Access::Available(_)),
            "{error:?}: a list read again is shown"
        );
    }
}
