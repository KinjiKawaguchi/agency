mod support;
use desktop_client::Error;
use desktop_inbox::{Failure, Filters, Inbox, List, Nothing, Summary};
use support::*;

struct Read {
    titles: Vec<String>,
    failure: Option<Failure>,
    rereading: bool,
    summary: Option<Summary>,
    counted: bool,
    nothing: Option<Nothing>,
}

fn read(inbox: &Inbox) -> Read {
    match inbox.list() {
        List::Read {
            rows,
            failure,
            rereading,
            summary,
            counted,
            nothing,
        } => Read {
            titles: rows.iter().map(|row| row.title().to_owned()).collect(),
            failure,
            rereading,
            summary,
            counted,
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
        (Error::SignInNotTaken, Failure::Other),
        (Error::Rejected(400), Failure::Refused),
        (Error::Rejected(404), Failure::Refused),
        (Error::Rejected(499), Failure::Refused),
        (Error::Rejected(500), Failure::Other),
        (Error::Rejected(503), Failure::Other),
        (Error::Redirect, Failure::Other),
        (Error::InvalidResponse, Failure::Other),
        (Error::ResponseTooLarge, Failure::Other),
        (Error::InvalidPath, Failure::Other),
        (Error::InvalidRequest, Failure::Other),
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

/// Teams `app` and `web` of org `acme`, with `web`'s read failing as the node cannot be reached.
fn web_unread(app_title: &str) -> desktop_client::Result<desktop_client::inbox::InboxSnapshot> {
    let teams = [
        team("acme", "app", app_title, vec![]),
        team("acme", "web", "Web title", vec![]),
    ];
    support::read(me_for(&teams), vec![teams[0].clone()])
}

#[test]
fn a_first_read_that_missed_a_team_shows_the_teams_read_with_the_failure_and_no_count() {
    let partial = complete(&Inbox::new(account()), web_unread("App title").unwrap());
    let shown = read(&partial);
    assert_eq!(shown.titles, ["App title"], "the team read is shown");
    assert_eq!(shown.failure, Some(Failure::Unreachable));
    assert_eq!(shown.summary, None);
    assert_eq!(
        shown.counted.then_some("counted"),
        None,
        "no group counts while a team failed"
    );
    assert_eq!(shown.nothing, None);
    let teams = vec![
        team("acme", "app", "App title", vec![]),
        team("acme", "web", "Web title", vec![]),
    ];
    let whole = read(&complete(
        &partial,
        support::read(me_for(&teams), teams).unwrap(),
    ));
    assert_eq!(whole.titles.len(), 2);
    assert_eq!(whole.failure, None);
    assert!(whole.counted);
    assert_eq!(whole.summary.map(|summary| summary.requests), Some(2));
}

#[test]
fn a_read_that_missed_a_team_and_shows_no_row_is_not_empty() {
    let teams = [
        team("acme", "app", "App", vec![]),
        team("acme", "web", "Web", vec![]),
    ];
    let none_mine = overlay(
        &teams[0],
        serde_json::json!({"mine": [], "waitingOnViewer": []}),
    );
    let partial = complete(
        &Inbox::new(account()),
        support::read(me_for(&teams), vec![none_mine]).unwrap(),
    );
    let shown = read(&partial);
    assert!(shown.titles.is_empty());
    assert_eq!(shown.failure, Some(Failure::Unreachable));
    assert_eq!(
        shown.nothing, None,
        "a team that failed is never a team with nothing"
    );
}

#[test]
fn reading_again_after_a_read_that_missed_a_team_shows_no_count() {
    let partial = complete(&Inbox::new(account()), web_unread("App title").unwrap());
    let (loading, refresh) = partial.begin_refresh();
    let during = read(&loading);
    assert!(during.rereading);
    assert_eq!(during.titles, ["App title"]);
    assert_eq!(during.summary, None);
    assert_eq!(
        during.counted.then_some("counted"),
        None,
        "no group counts while a team failed"
    );
    let again = read(&loading.finish_refresh(&refresh, web_unread("New app title"), root_title));
    assert_eq!(
        again.titles,
        ["New app title"],
        "a read that missed a team replaces one that did too"
    );
    assert_eq!(again.failure, Some(Failure::Unreachable));
}
