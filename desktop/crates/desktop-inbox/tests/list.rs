mod support;
use desktop_client::Error;
use desktop_inbox::{Failure, Filters, Inbox, List, Nothing, Summary};
use support::*;

struct Read {
    titles: Vec<String>,
    failure: Option<Failure>,
    rereading: bool,
    summary: Option<Summary>,
    nothing: Option<Nothing>,
}

fn read(inbox: &Inbox) -> Read {
    match inbox.list() {
        List::Read {
            rows,
            failure,
            rereading,
            summary,
            nothing,
        } => Read {
            titles: rows.iter().map(|row| row.title().to_owned()).collect(),
            failure,
            rereading,
            summary,
            nothing,
        },
        other => panic!("expected the rows of a complete read, got {other:?}"),
    }
}

fn failed(inbox: &Inbox, error: Error) -> Inbox {
    let (loading, refresh) = inbox.begin_refresh();
    loading.finish_refresh(&refresh, Err(error), root_title)
}

#[test]
fn a_first_read_shows_the_list_shape_and_no_numbers() {
    let inbox = Inbox::new(account());
    assert!(matches!(inbox.list(), List::Loading));
    let (loading, _) = inbox.begin_refresh();
    assert!(matches!(loading.list(), List::Loading));
}

#[test]
fn a_failed_first_read_is_unreadable_and_says_its_kind() {
    let inbox = Inbox::new(account());
    assert!(matches!(
        failed(&inbox, Error::Transport).list(),
        List::Unreadable(Failure::Unreachable)
    ));
    let again = failed(&failed(&inbox, Error::Transport), Error::NotAdmitted);
    assert!(matches!(again.list(), List::Unreadable(Failure::Refused)));
    let (loading, _) = again.begin_refresh();
    assert!(matches!(loading.list(), List::Loading));
}

#[test]
fn each_node_answer_is_told_as_one_kind() {
    for (error, kind) in [
        (Error::Transport, Failure::Unreachable),
        (Error::NotAdmitted, Failure::Refused),
        (Error::Rejected(400), Failure::Refused),
        (Error::Rejected(404), Failure::Refused),
        (Error::Rejected(499), Failure::Refused),
        (Error::Rejected(500), Failure::Other),
        (Error::Rejected(503), Failure::Other),
        (Error::Redirect, Failure::Other),
        (Error::InvalidResponse, Failure::Other),
        (Error::ResponseTooLarge, Failure::Other),
        (Error::InvalidPath, Failure::Other),
        (Error::InvalidAddress, Failure::Other),
        (Error::InvalidIdentity, Failure::Other),
        (Error::UpdateApp, Failure::UpdateApp),
        (Error::UpdateNode, Failure::UpdateNode),
    ] {
        assert_eq!(Failure::from(error), kind, "{error:?}");
    }
}

#[test]
fn a_failed_read_after_a_complete_one_keeps_its_rows_and_hides_its_numbers() {
    let inbox = loaded(vec![team("acme", "app", "Kept title", vec![])]);
    let after = read(&failed(&inbox, Error::Rejected(503)));
    assert_eq!(after.titles, ["Kept title"]);
    assert_eq!(after.failure, Some(Failure::Other));
    assert_eq!(after.summary, None);
    assert_eq!(after.nothing, None);
    assert!(!after.rereading);
    let empty = read(&failed(&loaded(vec![]), Error::Transport));
    assert!(empty.titles.is_empty());
    assert_eq!(empty.failure, Some(Failure::Unreachable));
    assert_eq!(empty.nothing, None, "a failure is not an empty inbox");
}

#[test]
fn a_read_under_way_keeps_the_rows_and_numbers_of_the_last_complete_one() {
    let inbox = loaded(vec![team("acme", "app", "Kept title", vec![])]);
    let (loading, _) = inbox.begin_refresh();
    let during = read(&loading);
    assert!(during.rereading);
    assert_eq!(during.titles, ["Kept title"]);
    assert_eq!(during.failure, None);
    assert_eq!(
        during.summary,
        Some(Summary {
            requests: 1,
            waiting: 1
        })
    );
    assert_eq!(during.nothing, None);
    let (empty, _) = loaded(vec![]).begin_refresh();
    assert_eq!(
        read(&empty).nothing,
        None,
        "a read under way is not an empty inbox"
    );
    assert!(!read(&inbox).rereading);
}

#[test]
fn only_a_complete_read_with_no_request_is_empty() {
    let empty = read(&loaded(vec![]));
    assert!(empty.titles.is_empty());
    assert_eq!(empty.nothing, Some(Nothing::Empty));
    assert_eq!(
        empty.summary,
        Some(Summary {
            requests: 0,
            waiting: 0
        })
    );
    let full = read(&loaded(vec![team("acme", "app", "One", vec![])]));
    assert_eq!(full.nothing, None);
    assert_eq!(
        full.summary,
        Some(Summary {
            requests: 1,
            waiting: 1
        })
    );
}

#[test]
fn conditions_that_hide_every_request_offer_to_remove_them() {
    let inbox = loaded(vec![team("acme", "app", "One", vec![])]);
    let hidden = read(&inbox.with_filters(Filters::default().with_query("nothing like it")));
    assert!(hidden.titles.is_empty());
    assert_eq!(hidden.nothing, Some(Nothing::NoMatch));
    assert_eq!(
        hidden.summary,
        Some(Summary {
            requests: 1,
            waiting: 1
        })
    );
    let narrowed_empty = loaded(vec![]).with_filters(Filters::default().with_query("x"));
    assert_eq!(read(&narrowed_empty).nothing, Some(Nothing::NoMatch));
}
