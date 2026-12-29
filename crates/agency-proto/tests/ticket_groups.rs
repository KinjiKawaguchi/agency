//! What a team's tickets are gathered under (`Tickets.milestones`, `iterations`, `tracker`; `Ticket.parent`,
//! `milestone`, `iteration`, `blocked`): what the wire holds for a board that has each and for one that has not, what a
//! node refuses, and the names it leaves out (`Tickets::settled`).
use agency_proto::ticket_groups::{Milestone, Tracker, MAX_GROUPS};
use agency_proto::tickets::{Ticket, Tickets};
use agency_proto::view::BlockedReason;
use agency_proto::{Date, Id};
use proptest::prelude::*;
use serde_json::{json, Value};
use std::collections::HashSet;

const SAMPLE: &str = include_str!("../../../testdata/tickets.sample.json");
const ON_A_TICKET: [&str; 4] = ["parent", "blocked", "milestone", "iteration"];
const ON_THE_ANSWER: [&str; 3] = ["milestones", "iterations", "tracker"];

fn sample() -> Tickets {
    serde_json::from_str(SAMPLE).unwrap()
}

fn read(edit: impl FnOnce(&mut Value)) -> Result<Tickets, serde_json::Error> {
    let mut value: Value = serde_json::from_str(SAMPLE).unwrap();
    edit(&mut value);
    serde_json::from_value(value)
}

fn check(edit: impl FnOnce(&mut Value)) -> Result<(), String> {
    let id = |raw| Id::parse(raw).unwrap();
    read(edit).unwrap().check(&id("acme"), &id("app"))
}

/// The answer as a runtime gives it that knows none of the fields.
fn earlier() -> Value {
    let mut value: Value = serde_json::from_str(SAMPLE).unwrap();
    let answer = value.as_object_mut().unwrap();
    for field in ON_THE_ANSWER {
        answer.remove(field).unwrap();
    }
    let epic = &mut value["epics"][0];
    let strip = |ticket: &mut Value| {
        let ticket = ticket.as_object_mut().unwrap();
        for field in ON_A_TICKET {
            ticket.remove(field);
        }
    };
    strip(epic);
    epic["children"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .for_each(strip);
    value["withoutEpic"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .for_each(strip);
    value
}

fn parents(tickets: &Tickets) -> Vec<Option<&str>> {
    let children = &tickets.epics[0].children;
    children.iter().map(|one| one.parent.as_deref()).collect()
}

/// The sample with its three children (`app#12`, `app#13`, `site#7`) under these parents, as a node keeps it.
fn kept_under(named: [Option<&str>; 3]) -> Tickets {
    let mut tickets = sample();
    for (child, parent) in tickets.epics[0].children.iter_mut().zip(named) {
        child.parent = parent.map(str::to_owned);
    }
    tickets.settled()
}

#[test]
fn a_board_that_has_them_says_the_parent_the_blocked_mark_the_milestone_and_the_iteration() {
    let tickets = sample().settled();
    let [stored, asked, explained] = &tickets.epics[0].children[..] else {
        panic!("the sample has three children");
    };
    assert_eq!(stored.parent.as_deref(), Some("app#10"), "its epic");
    assert_eq!(explained.parent.as_deref(), Some("app#13"), "another child");
    let blocked = explained.blocked.as_ref().unwrap();
    assert_eq!(blocked.reason, BlockedReason::WaitingOnPrevious);
    assert_eq!(blocked.since, Date::parse("2026-11-20").unwrap());
    assert_eq!(asked.milestone.as_deref(), Some("acme/app/1"));
    assert_eq!(asked.iteration.as_deref(), Some("acme/3/it-12"));
    assert_eq!(tickets.tracker, Some(Tracker::Github));
    assert_eq!(tickets, sample(), "nothing of the sample is left out");
}

#[test]
fn a_board_that_has_none_of_them_says_nothing_and_a_node_adds_nothing() {
    let given = earlier();
    let tickets: Tickets = serde_json::from_value(given.clone()).unwrap();
    assert_eq!(tickets.milestones, None, "not said, which is not none");
    assert_eq!(
        serde_json::to_value(tickets.settled().printable()).unwrap(),
        given
    );
}

#[test]
fn an_empty_list_says_that_the_board_has_none_and_stays() {
    let tickets = read(|value| {
        value["milestones"] = json!([]);
        value["iterations"] = json!([]);
    })
    .unwrap()
    .settled();
    let wire = serde_json::to_value(&tickets).unwrap();
    assert_eq!(wire["milestones"], json!([]));
    assert_eq!(wire["iterations"], json!([]));
    assert!(tickets
        .all()
        .iter()
        .all(|ticket| ticket.milestone.is_none() && ticket.iteration.is_none()));
}

#[test]
fn a_ticket_names_only_a_milestone_and_an_iteration_that_the_answer_lists() {
    let tickets = read(|value| {
        value["milestones"].as_array_mut().unwrap().remove(0);
        value["iterations"].as_array_mut().unwrap().remove(0);
        // The one list never answers for the other.
        value["withoutEpic"][1]["milestone"] = json!("acme/3/it-13");
        value["withoutEpic"][1]["iteration"] = json!("acme/app/2");
        value["withoutEpic"][0]["milestone"] = json!("acme/app/2");
    })
    .unwrap()
    .settled();
    let named: Vec<_> = tickets
        .all()
        .into_iter()
        .filter(|one| one.milestone.is_some() || one.iteration.is_some())
        .map(|one| {
            (
                one.reference.as_str(),
                one.milestone.as_deref(),
                one.iteration.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        named,
        [
            ("site#7", None, Some("acme/3/it-13")),
            ("app#20", Some("acme/app/2"), None),
        ]
    );
}

#[test]
fn a_milestone_and_an_iteration_that_no_ticket_of_the_answer_names_are_left_out() {
    let titles = |value: &Value, list: &str| -> Vec<String> {
        let all = value[list].as_array().unwrap();
        all.iter()
            .map(|one| one["title"].as_str().unwrap().to_owned())
            .collect()
    };
    let tickets = read(|value| {
        value["milestones"][1]["id"] = json!("acme/secret/1");
        value["milestones"][1]["title"] = json!("Another team's plan");
        value["epics"][0]["children"][2]["iteration"] = Value::Null;
    })
    .unwrap()
    .settled();
    let wire = serde_json::to_value(&tickets).unwrap();
    assert_eq!(titles(&wire, "milestones"), ["Version 1.0"]);
    assert_eq!(titles(&wire, "iterations"), ["Iteration 12"]);
    assert!(!wire.to_string().contains("Another team"), "{wire}");
}

#[test]
fn a_parent_is_the_epic_or_another_child_of_it_and_only_the_link_that_leads_elsewhere_is_left_out()
{
    let kept = kept_under([Some("app#99"), Some("app#12"), Some("app#20")]);
    assert_eq!(
        parents(&kept),
        [None, Some("app#12"), None],
        "a ticket the answer does not list, a child, and a ticket in no epic"
    );
}

#[test]
fn a_loop_of_parents_is_left_out_and_what_hangs_on_it_stays() {
    let two = kept_under([Some("app#13"), Some("app#12"), Some("app#13")]);
    assert_eq!(parents(&two), [None, None, Some("app#13")]);
    let itself = kept_under([Some("app#12"), Some("app#10"), Some("app#12")]);
    assert_eq!(
        parents(&itself),
        [None, Some("app#10"), Some("app#12")],
        "one that names itself"
    );
    let three = kept_under([Some("app#13"), Some("site#7"), Some("app#12")]);
    assert_eq!(parents(&three), [None, None, None]);
}

#[test]
fn an_epic_and_a_ticket_in_no_epic_have_no_parent() {
    let tickets = read(|value| {
        value["epics"][0]["parent"] = json!("app#12");
        value["withoutEpic"][0]["parent"] = json!("app#21");
    })
    .unwrap()
    .settled();
    assert_eq!(tickets.epics[0].ticket.parent, None);
    assert_eq!(tickets.without_epic[0].parent, None);
    assert_eq!(
        tickets.epics[0].ticket.milestone.as_deref(),
        Some("acme/app/1"),
        "the rest of the epic stays"
    );
    assert_eq!(
        tickets.without_epic[0].iteration.as_deref(),
        Some("acme/3/it-12"),
        "the rest of the ticket stays"
    );
}

#[test]
fn a_service_this_release_does_not_know_is_no_service_and_the_tickets_are_read() {
    for unknown in [json!("trello"), json!("GitHub"), json!(3), Value::Null] {
        let tickets = read(|value| value["tracker"] = unknown.clone()).unwrap();
        assert_eq!(tickets.tracker, None, "{unknown}");
        assert_eq!(tickets.all().len(), 6);
    }
    let words = [
        (Tracker::Github, "github"),
        (Tracker::Gitlab, "gitlab"),
        (Tracker::Linear, "linear"),
        (Tracker::Jira, "jira"),
    ];
    for (tracker, word) in words {
        let tickets = read(|value| value["tracker"] = json!(word)).unwrap();
        assert_eq!(tickets.tracker, Some(tracker));
        assert_eq!(serde_json::to_value(&tickets).unwrap()["tracker"], word);
    }
}

#[test]
fn a_list_beyond_the_limits_or_with_an_unusable_entry_is_refused() {
    let long = "x".repeat(201);
    for list in ["milestones", "iterations"] {
        let refused =
            |edit: &dyn Fn(&mut Value)| check(|value| edit(&mut value[list])).unwrap_err();
        let what = list.trim_end_matches('s');
        for bad in ["", &long, "a\u{202E}b", "a\u{200B}"] {
            assert_eq!(
                refused(&|all| all[0]["id"] = json!(bad)),
                format!("reported a {what} without a usable id"),
                "{bad:?}"
            );
        }
        assert!(refused(&|all| all[1]["id"] = all[0]["id"].clone()).ends_with("twice"));
        assert!(refused(&|all| all[1]["title"] = json!(long)).ends_with("is too long"));
        let more_done = json!({ "total": 3, "done": 4 });
        assert!(refused(&|all| all[1]["tasks"] = more_done.clone()).ends_with("than it has"));
        let many = |count: usize| {
            move |value: &mut Value| {
                let one = value[list][1].clone();
                value[list] = (0..count)
                    .map(|n| {
                        let mut entry = one.clone();
                        entry["id"] = json!(format!("n{n}"));
                        entry
                    })
                    .collect();
            }
        };
        assert_eq!(check(many(MAX_GROUPS)), Ok(()), "{list} at the limit");
        assert_eq!(
            check(many(MAX_GROUPS + 1)),
            Err(format!("reported more than {MAX_GROUPS} {list}"))
        );
        let at_the_limits = check(|value| {
            value[list][1]["id"] = json!("x".repeat(200));
            value[list][1]["title"] = json!("x".repeat(200));
            value[list][1]["tasks"] = json!({ "total": 3, "done": 3 });
        });
        assert_eq!(at_the_limits, Ok(()), "{list}");
    }
}

#[test]
fn an_iteration_does_not_end_before_it_starts_and_may_be_one_day() {
    let ending = |day: &str| {
        check(|value| {
            value["iterations"][1]["start"] = json!("2026-12-31");
            value["iterations"][1]["end"] = json!(day);
        })
    };
    assert!(ending("2026-12-30")
        .unwrap_err()
        .ends_with("before it starts"));
    assert_eq!(ending("2026-12-31"), Ok(()));
    assert_eq!(ending("2027-01-01"), Ok(()), "across the year");
}

#[test]
fn the_titles_of_milestones_and_iterations_are_served_printable() {
    let tickets = read(|value| {
        value["milestones"][0]["title"] = json!("Pay\u{202E}later");
        value["iterations"][0]["title"] = json!("Twelve\nnow");
    })
    .unwrap();
    let served = tickets.clone().printable();
    let milestones = served.milestones.unwrap();
    assert_eq!(milestones[0].title, "Pay?later");
    assert_eq!(served.iterations.unwrap()[0].title, "Twelve?now");
    let given: Vec<Milestone> = tickets.milestones.unwrap();
    assert_eq!(milestones[0].due, given[0].due);
    assert_eq!(milestones[1], given[1], "plain text stays as it is");
}

/// An epic of `named.len()` children, each under the ticket its number names: 0 is the epic, the next ones are the
/// children, and what lies beyond them is a ticket that the answer does not list.
fn epic_under(named: &[Option<usize>]) -> Tickets {
    let mut tickets = sample();
    let one: Ticket = tickets.epics[0].children[0].clone();
    let name = |number: usize| match number {
        0 => "app#10".to_owned(),
        _ => format!("app#c{number}"),
    };
    tickets.epics[0].children = named
        .iter()
        .enumerate()
        .map(|(at, parent)| Ticket {
            reference: name(at + 1),
            parent: parent.map(name),
            ..one.clone()
        })
        .collect();
    tickets
}

/// Where following the parents from `from` ends, or `None` when it comes back to a ticket it has passed.
fn top_from<'a>(tickets: &'a Tickets, from: &'a str) -> Option<&'a str> {
    let children = &tickets.epics[0].children;
    let mut passed = HashSet::from([from]);
    let mut at = from;
    while let Some(parent) = children
        .iter()
        .find(|child| child.reference == at)
        .and_then(|child| child.parent.as_deref())
    {
        if !passed.insert(parent) {
            return None;
        }
        at = parent;
    }
    Some(at)
}

proptest! {
    #[test]
    fn following_the_parents_always_ends_and_every_link_that_can_stay_does(
        named in prop::collection::vec(prop::option::of(0usize..12), 1..10)
    ) {
        let given = epic_under(&named);
        let kept = given.clone().settled();
        let count = named.len();
        for (before, after) in given.epics[0].children.iter().zip(&kept.epics[0].children) {
            let from = after.reference.as_str();
            let end = top_from(&kept, from);
            prop_assert!(end.is_some(), "{from} is on a loop");
            prop_assert!(end.unwrap() == "app#10" || kept.all().iter().any(|one| one.reference == end.unwrap()));
            // Left out only where it names a ticket that is not there, or is on a loop.
            let listed = before.parent.as_ref().is_some_and(|parent| given.all().iter().any(|one| &one.reference == parent));
            let mut on_a_loop = false;
            let mut at = before.parent.as_deref();
            for _ in 0..=count {
                on_a_loop |= at == Some(from);
                at = given.epics[0].children.iter().find(|one| Some(one.reference.as_str()) == at).and_then(|one| one.parent.as_deref());
            }
            prop_assert_eq!(after.parent.is_some(), listed && !on_a_loop);
            if after.parent.is_some() {
                prop_assert_eq!(&after.parent, &before.parent);
            }
        }
    }
}
