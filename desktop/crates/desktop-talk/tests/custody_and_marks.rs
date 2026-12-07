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
    assert!(
        marks.start(&lead(), Some("c-1"), false, true).is_none(),
        "not on the screen"
    );
    assert!(
        marks.start(&lead(), Some("c-1"), true, false).is_none(),
        "the node keeps no marks"
    );
    assert!(marks.start(&lead(), None, true, true).is_none(), "no entry");
    let (marks, through) = marks.start(&lead(), Some("c-1"), true, true).unwrap();
    assert_eq!(through, "c-1");
    assert!(
        marks.start(&lead(), Some("c-1"), true, true).is_none(),
        "once for each entry"
    );
    let (marks, through) = marks.start(&lead(), Some("c-2"), true, true).unwrap();
    assert_eq!(through, "c-2");
    assert!(
        marks.start(&other(), Some("c-2"), true, true).is_some(),
        "another conversation is its own"
    );
}

#[test]
fn a_failure_is_tried_again_and_a_marked_or_let_go_entry_is_not() {
    let (marks, _) = ReadMarks::new()
        .start(&lead(), Some("c-1"), true, true)
        .unwrap();
    let failed = marks.settled(&lead(), "c-1", Outcome::Failed);
    assert!(failed.start(&lead(), Some("c-1"), true, true).is_some());
    for outcome in [Outcome::Marked, Outcome::NotHeld] {
        assert!(
            marks
                .settled(&lead(), "c-1", outcome)
                .start(&lead(), Some("c-1"), true, true)
                .is_none(),
            "{outcome:?}"
        );
    }
    let (newer, _) = marks.start(&lead(), Some("c-2"), true, true).unwrap();
    let late = newer.settled(&lead(), "c-1", Outcome::Failed);
    assert!(
        late.start(&lead(), Some("c-2"), true, true).is_none(),
        "an old entry's failure does not unsend the newer one"
    );
}

#[test]
fn a_refusal_stops_every_conversation_for_good() {
    let (marks, _) = ReadMarks::new()
        .start(&lead(), Some("c-1"), true, true)
        .unwrap();
    let refused = marks.settled(&lead(), "c-1", Outcome::Refused);
    assert!(refused.start(&lead(), Some("c-9"), true, true).is_none());
    assert!(refused.start(&other(), Some("c-1"), true, true).is_none());
    let still = refused.settled(&other(), "c-1", Outcome::Failed);
    assert!(still.start(&other(), Some("c-1"), true, true).is_none());
}
