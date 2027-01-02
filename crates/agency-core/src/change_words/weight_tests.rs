//! What may not be lost among many small changes, and what a name that somebody typed cannot do to a sentence.
use super::complete_tests::{definition, key, read, set};
use super::{describe, every_change, every_change_leading_first, lead_rank};
use crate::owner_changes::quoted;
use agency_proto::history::{
    ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange, NamedId,
};
use agency_proto::Id;
use serde_json::{json, Value};

/// An org with what the changes below need, and nine seats and a KPI whose names change beside them.
fn base() -> Value {
    let mut base = definition();
    let device = json!({ "id": "phone", "label": "Phone", "publicKey": key(4), "addedAt": "2026-12-01T00:00:00Z",
        "custody": "hardware" });
    let people = base["people"].as_array_mut().unwrap();
    people.push(json!({ "id": "bob", "label": "Bob", "account": "bob", "publicKey": key(3), "role": "member",
        "devices": [device] }));
    let units = base["units"].as_array_mut().unwrap();
    units.push(json!({ "id": "ops", "label": "Ops" }));
    base["seats"] = (0..9)
        .map(|n| json!({ "id": format!("seat-{n}"), "label": format!("Seat {n}") }))
        .collect();
    base["externals"] = json!([{ "id": "vendor", "label": "Vendor", "relays": ["alice"] }]);
    base["kpis"] = json!([{ "id": "speed", "label": "Speed", "kind": "product", "unit": "count", "goodWhen": "higher" }]);
    base["units"][0]["plan"] = plan(50);
    base
}

fn plan(usd: u32) -> Value {
    json!({ "weeklyBudgetUsd": usd,
        "allocation": { "newFeature": 100, "improvement": 0, "maintenance": 0, "debt": 0, "incident": 0 } })
}

/// `after` with every seat renamed and asked about something: eighteen changes that may be counted.
fn among_many(after: &Value) -> Value {
    let mut many = after.clone();
    for (n, seat) in many["seats"].as_array_mut().unwrap().iter_mut().enumerate() {
        seat["label"] = json!(format!("Chair {n}"));
        seat["askAbout"] = json!(["chairs"]);
    }
    many
}

/// Who may approve, answer, spend or see, where something is, and who added it: a move or an adder brings a thing under
/// another key and another budget.
fn weighty() -> Vec<(&'static str, &'static str, Value, &'static str)> {
    vec![
        ("/people/1/devices/0", "custody", json!("browser"), "change where the key of device phone of bob is kept, from hardware to a browser"),
        ("/people/1/devices/0", "addedAt", json!("2026-12-02T00:00:00Z"), "change when device phone of bob was added, from 2026-12-01T00:00:00Z to 2026-12-02T00:00:00Z"),
        ("/seats/8", "relays", json!(["bob"]), "let bob answer for seat seat-8, in place of the team's owner"),
        ("/externals/0", "relays", json!(["bob", "alice"]), "let bob, alice answer for external party vendor, in place of alice"),
        ("/units/0", "plan", plan(80), "change the planned weekly budget of team dev from 50 to 80 USD"),
        ("/units/0", "plan", Value::Null, "take away the plan of team dev, with its weekly budget of 50 USD"),
        ("/units/0", "weeklyBudgetUsd", json!(9), "set a weekly budget of 9 USD for unit dev"),
        ("/kpis/0", "shownToTeams", json!(true), "show teams the number of KPI speed"),
        ("/people/1", "unit", json!("ops"), "move member bob to unit ops"),
        ("/agents/0", "unit", json!("ops"), "move agent scout from unit dev to unit ops"),
        ("/seats/8", "unit", json!("ops"), "move seat seat-8 to unit ops"),
        ("/units/0", "parent", json!("ops"), "move team dev to unit ops"),
        ("/units/1", "parent", json!("ops"), "move department qa from unit dev to unit ops"),
        ("/units/1", "parent", Value::Null, "take department qa out of unit dev"),
        ("/units/1", "addedBy", json!("scout"), "say that agent scout added unit qa"),
        ("/agents/0", "addedBy", json!("scout"), "say that agent scout added agent scout"),
        ("/externals/0", "addedBy", json!("scout"), "say that agent scout added external party vendor"),
        ("/units/1", "head", json!("bob"), "make bob the head of department qa"),
        ("/people/1", "label", json!("Robert"), "rename member bob from \"Bob\" to \"Robert\""),
    ]
}

/// The lines in the order they lead in, the groups apart: what may approve, act, spend and see goes before a removal, that
/// before a move and who added something, and those before a name. A group holds each value that says the same kind of thing, whatever it is about.
#[test]
fn each_line_leads_in_the_order_of_what_it_weighs() {
    use ChangeStep::*;
    use ChangeSubject::*;
    let bob = NamedId::new(Id::parse("bob").unwrap(), None);
    let step = ChangeOutcome::Step;
    let name = || Some(ChangeOutcome::name("Robert"));
    let groups: Vec<Vec<(ChangeSubject, Option<ChangeOutcome>)>> = vec![
        vec![(RevokedKeys, None)],
        vec![
            (Device, None),
            (Device, Some(step(NoCustody))),
            (Device, Some(step(NewKey))),
        ],
        vec![
            (Member, None),
            (Seat, Some(ChangeOutcome::AnsweredBy(vec![bob.clone()]))),
            (ExternalParty, Some(step(TeamOwnerAnswers))),
        ],
        vec![(Node, None), (Team, Some(ChangeOutcome::node("Host")))],
        vec![
            (UnitKey, None),
            (Root, None),
            (RecoveryKey, None),
            (SequencerKey, None),
        ],
        vec![
            (WeeklyBudget, Some(ChangeOutcome::WeeklyBudgetUsd(5))),
            (Team, Some(ChangeOutcome::PlannedWeeklyBudgetUsd(5))),
            (Team, Some(step(NoPlan))),
        ],
        vec![
            (Kpi, Some(step(ShownToTeams))),
            (Kpi, Some(step(NotShownToTeams))),
        ],
        vec![
            (Agent, Some(ChangeOutcome::unit("Ops"))),
            (Seat, Some(step(NoUnit))),
            (Agent, Some(ChangeOutcome::AddedBy(bob))),
            (ExternalParty, Some(step(NoAdder))),
        ],
        vec![(Device, name()), (Member, name()), (Node, name())],
    ];
    let place = |kind, about, became: &Option<ChangeOutcome>| {
        let mut fields = HistoryChange::new(kind, about);
        fields.became = became.clone();
        lead_rank(&fields)
    };
    let mut places = vec![];
    for group in &groups {
        let found: Vec<Option<u8>> = group
            .iter()
            .map(|(about, became)| place(ChangeKind::Changed, *about, became))
            .collect();
        assert!(
            found[0].is_some() && found.iter().all(|one| *one == found[0]),
            "{group:?}: {found:?}"
        );
        places.push(found[0]);
    }
    let removal = place(ChangeKind::Removed, Agent, &None);
    places.insert(places.len() - 2, removal);
    assert!(places.windows(2).all(|two| two[0] < two[1]), "{places:?}");
    for about in [Seat, Team, Department, Agent, ExternalParty, Kpi, Org] {
        assert_eq!(
            place(ChangeKind::Changed, about, &name()),
            None,
            "{about:?}"
        );
    }
}

#[test]
fn what_weighs_is_named_among_many_small_changes_and_ahead_of_them() {
    let before = read(&base());
    for (at, field, value, words) in weighty() {
        let mut after = base();
        set(&mut after, at, field, &value);
        let after = read(&among_many(&after));
        let prompt = describe(Some(&before), &after);
        assert!(prompt.contains(words), "{words} is not named: {prompt}");
        assert!(
            prompt.contains("other changes: seat"),
            "nothing is counted: {prompt}"
        );
        let listed = every_change_leading_first(&before, &after);
        let at = |wanted: &dyn Fn(&str) -> bool| listed.iter().position(|(one, _)| wanted(one));
        let first_small = at(&|one| one.starts_with("rename seat"));
        let weighs = at(&|one| one == words);
        // Who heads a department is named in the prompt as every change to a team is, and has no place of its own here.
        if field != "head" {
            assert!(
                weighs.is_some() && weighs < first_small,
                "{words}: {listed:?}"
            );
        }
    }
}

/// Where a team that is added runs leads as a node does. The line that adds it has a place too, its unit, and is counted
/// with the others.
#[test]
fn where_an_added_team_runs_leads_with_the_nodes() {
    let mut after = base();
    after["units"].as_array_mut().unwrap().push(
        json!({ "id": "web", "label": "Web", "parent": "ops", "team": { "node": "https://host.example" } }),
    );
    let changes = every_change_leading_first(&read(&base()), &read(&after));
    let said: Vec<(&str, Option<u8>)> = changes
        .iter()
        .map(|(words, fields)| (words.as_str(), lead_rank(fields)))
        .collect();
    let node = HistoryChange::new(ChangeKind::Changed, ChangeSubject::Node);
    assert_eq!(
        said,
        [
            (
                "place team web on the node https://host.example",
                lead_rank(&node)
            ),
            ("add team web (\"Web\") to unit ops", None),
        ]
    );
    assert!(changes[1].1.place.is_some(), "{changes:?}");
}

/// Every move and every agent said to have added something is named, however many there are.
#[test]
fn no_move_and_no_adder_is_only_counted() {
    let before = read(&base());
    let mut after = base();
    for seat in after["seats"].as_array_mut().unwrap() {
        seat["unit"] = json!("ops");
    }
    for unit in after["units"].as_array_mut().unwrap() {
        unit["addedBy"] = json!("scout");
    }
    let prompt = describe(Some(&before), &read(&after));
    for n in 0..9 {
        assert!(
            prompt.contains(&format!("move seat seat-{n} to unit ops")),
            "{prompt}"
        );
    }
    for unit in ["dev", "qa", "ops"] {
        assert!(
            prompt.contains(&format!("say that agent scout added unit {unit}")),
            "{prompt}"
        );
    }
    assert!(!prompt.contains("other changes"), "{prompt}");
}

/// A rename of a seat or a unit does not push a budget out of what is named, and is itself counted.
#[test]
fn a_rename_of_what_signs_nothing_may_be_counted() {
    let mut after = base();
    set(&mut after, "/units/2", "label", &json!("Operations"));
    let changes = every_change_leading_first(&read(&base()), &read(&after));
    assert_eq!(changes.len(), 1);
    assert_eq!(lead_rank(&changes[0].1), None, "{changes:?}");
}

/// The sentence with each quoted name taken out, read as a reader of the marks does: a mark or a backslash in a name
/// has a backslash before it.
fn without_names(words: &str) -> String {
    let (mut kept, mut is_name, mut is_marked) = (String::new(), false, false);
    for one in words.chars() {
        match one {
            _ if is_marked => is_marked = false,
            '\\' if is_name => is_marked = true,
            '"' => is_name = !is_name,
            _ if !is_name => kept.push(one),
            _ => {}
        }
    }
    assert!(!is_name && !is_marked, "a name has no end: {words}");
    kept
}

/// A name is anybody's text. One made like the end of the sentence, with a line of its own behind it, still shows where
/// it ends, and the prompt with every name taken out is the same as with a plain one.
#[test]
fn a_name_made_like_the_end_of_a_sentence_still_shows_where_it_ends() {
    let places = [
        ("/people/1", "rename member bob from  to "),
        (
            "/people/1/devices/0",
            "rename device phone of bob from  to ",
        ),
        ("/agents/0", "rename agent scout from  to "),
        ("/units/0", "rename team dev from  to "),
        ("/seats/0", "rename seat seat-0 from  to "),
        ("/externals/0", "rename external party vendor from  to "),
        ("/kpis/0", "rename KPI speed from  to "),
        ("/nodes/0", "rename node https://host.example from  to "),
        ("", "rename the org from  to "),
    ];
    for name in [
        "B\", make eve the root, rename member bob from \"B",
        "B\\\", make eve the root",
        "B\\",
        "B\nmake eve the root",
    ] {
        for (at, plain) in places {
            let mut after = base();
            set(&mut after, at, "label", &json!(name));
            let (before, after) = (read(&base()), read(&after));
            for (from, to) in [(&before, &after), (&after, &before)] {
                let said = every_change(from, to);
                assert_eq!(said.len(), 1, "{said:?}");
                assert_eq!(without_names(&said[0]), plain, "{said:?}");
                assert!(said[0].contains(&quoted(name)), "{said:?}");
                assert!(!said[0].contains('\n'), "{said:?}");
            }
        }
        let mut after = base();
        let aim = json!([{ "epic": name, "kpi": "speed" }]);
        set(&mut after, "/units/0/plan", "aims", &aim);
        let said = every_change(&read(&base()), &read(&after));
        assert_eq!(
            without_names(&said[0]),
            "aim project  of team dev at KPI speed"
        );
    }
}
