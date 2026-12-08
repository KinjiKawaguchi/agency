mod support;

use desktop_client::talk::{Custody, TalkWith};
use desktop_talk::{CustodyNote, Outcome, Place, ReadMarks, custody_note};
use support::agent;

#[test]
fn the_note_says_whether_the_teams_node_takes_a_key_kept_here() {
    let mut team = agent("acme", "app", "App", "lead", "Lead");
    assert_eq!(custody_note(Some(&team), Custody::Hardware), None);
    team.takes_custody = vec![Custody::Browser, Custody::File];
    assert_eq!(
        custody_note(Some(&team), Custody::Hardware),
        Some(CustodyNote::Takes {
            takes: vec![Custody::Browser, Custody::File],
            own: Custody::Hardware
        })
    );
    assert_eq!(custody_note(Some(&team), Custody::File), None);
    team.takes_custody = vec![];
    assert_eq!(
        custody_note(Some(&team), Custody::Hardware),
        Some(CustodyNote::Off)
    );
    assert_eq!(custody_note(None, Custody::Hardware), None);
}

/// The entry a mark would move through now, if one would move.
fn sent(
    marks: &ReadMarks,
    place: &Place,
    newest: Option<&str>,
    is_on_screen: bool,
    is_offered: bool,
) -> Option<String> {
    marks
        .start(place, newest, is_on_screen, is_offered)
        .map(|(_, through)| through)
}

fn lead() -> Place {
    Place {
        org: "acme".into(),
        team: "app".into(),
        talk_with: TalkWith::new("lead").unwrap(),
    }
}

fn other() -> Place {
    Place {
        org: "acme".into(),
        team: "web".into(),
        talk_with: TalkWith::new("lead").unwrap(),
    }
}

#[test]
fn the_mark_moves_once_for_each_newest_entry_once_it_has_been_on_the_screen() {
    let marks = ReadMarks::new();
    assert_eq!(
        sent(&marks, &lead(), Some("c-1"), false, true),
        None,
        "not on the screen"
    );
    assert_eq!(
        sent(&marks, &lead(), Some("c-1"), true, false),
        None,
        "the node keeps no marks"
    );
    assert_eq!(sent(&marks, &lead(), None, true, true), None, "no entry");
    let (marks, through) = marks.start(&lead(), Some("c-1"), true, true).unwrap();
    assert_eq!(through, "c-1");
    assert_eq!(
        sent(&marks, &lead(), Some("c-1"), true, true),
        None,
        "once for each entry"
    );
    let (marks, through) = marks.start(&lead(), Some("c-2"), true, true).unwrap();
    assert_eq!(through, "c-2");
    assert_ne!(
        sent(&marks, &other(), Some("c-2"), true, true),
        None,
        "another conversation is its own"
    );
}

#[test]
fn a_failure_keeps_its_entry_as_sent_and_it_is_tried_again_only_for_a_newer_entry_or_a_reopening() {
    let (marks, _) = ReadMarks::new()
        .start(&lead(), Some("c-1"), true, true)
        .unwrap();
    let failed = marks.settled(Outcome::Failed);
    for start in 0..1_000 {
        assert_eq!(
            sent(&failed, &lead(), Some("c-1"), true, true),
            None,
            "start {start}: a mark that always fails is not sent at every start"
        );
    }
    assert_eq!(
        sent(&failed, &lead(), Some("c-2"), true, true).as_deref(),
        Some("c-2"),
        "a newer entry"
    );
    assert_eq!(
        sent(&failed.reopened(&lead()), &lead(), Some("c-1"), true, true).as_deref(),
        Some("c-1"),
        "the conversation opened again"
    );
    assert_eq!(
        sent(&failed.reopened(&other()), &lead(), Some("c-1"), true, true),
        None,
        "another conversation's opening is its own"
    );
}

#[test]
fn a_marked_or_let_go_entry_is_not_sent_again_and_a_late_failure_does_not_unsend_the_newer_one() {
    let (marks, _) = ReadMarks::new()
        .start(&lead(), Some("c-1"), true, true)
        .unwrap();
    for outcome in [Outcome::Marked, Outcome::NotHeld] {
        let settled = marks.settled(outcome);
        assert_eq!(
            sent(&settled, &lead(), Some("c-1"), true, true),
            None,
            "{outcome:?}"
        );
    }
    let (newer, _) = marks.start(&lead(), Some("c-2"), true, true).unwrap();
    let late = newer.settled(Outcome::Failed);
    assert_eq!(
        sent(&late, &lead(), Some("c-2"), true, true),
        None,
        "an old entry's failure does not unsend the newer one"
    );
}

#[test]
fn a_refusal_stops_every_conversation_for_good() {
    let (marks, _) = ReadMarks::new()
        .start(&lead(), Some("c-1"), true, true)
        .unwrap();
    let refused = marks.settled(Outcome::Refused);
    assert_eq!(sent(&refused, &lead(), Some("c-9"), true, true), None);
    assert_eq!(sent(&refused, &other(), Some("c-1"), true, true), None);
    let still = refused.settled(Outcome::Failed);
    assert_eq!(sent(&still, &other(), Some("c-1"), true, true), None);
    assert_eq!(
        sent(&refused.reopened(&lead()), &lead(), Some("c-1"), true, true),
        None,
        "a reopening does not lift a refusal"
    );
}

#[test]
fn only_a_refusal_of_the_account_ends_the_marks_and_a_gone_sign_in_is_a_failure_to_mend_elsewhere()
{
    use desktop_client::Error;
    use desktop_talk::{Outcome, mark_outcome};
    assert_eq!(mark_outcome(&Ok(())), Outcome::Marked);
    assert_eq!(mark_outcome(&Err(Error::NotAdmitted)), Outcome::Refused);
    assert_eq!(mark_outcome(&Err(Error::Rejected(404))), Outcome::NotHeld);
    assert_eq!(mark_outcome(&Err(Error::SignInNotTaken)), Outcome::Failed);
    for error in [
        Error::Redirect,
        Error::Transport,
        Error::Rejected(500),
        Error::Rejected(429),
        Error::WrongAccount,
    ] {
        assert_eq!(mark_outcome(&Err(error)), Outcome::Failed, "{error:?}");
    }
}
