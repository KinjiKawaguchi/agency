use super::*;
use crate::keys::AccountKey;
use crate::org::{Department, OrgDefinition, Person, Root, TeamPlace};
use crate::seat::Seat;

/// A case: what it changes, and how.
type Case<'a> = (&'a str, &'a dyn Fn(&mut OrgDefinition));

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn person(name: &str, seed: u8, unit: Option<&str>) -> Person {
    let key = AccountKey::from_seed([seed; 32]).public();
    let mut person = Person::new(id(name), name, id(name), key);
    person.unit = unit.map(id);
    person
}

fn seat(name: &str, unit: Option<&str>) -> Seat {
    Seat::new(id(name), name).placed(unit.map(id), true)
}

/// acme in units: `product` (headed by alice) holds `dev` (headed by the agent dev-lead), which holds the team
/// `app` (headed by the agent app-lead), which holds the team `ios`; bob is in dev, carol in app, dave in ios.
fn acme() -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let mut org = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-28T00:00:00Z".into(),
    );
    org.shape = Some(UNIT_SHAPE);
    org.units = vec![
        OrgUnit::new(id("product"), "Product").with_head(Some(id("alice"))),
        OrgUnit::new(id("dev"), "Development")
            .with_parent(Some(id("product")))
            .with_head(Some(id("dev-lead"))),
        OrgUnit::new(id("app"), "App")
            .with_parent(Some(id("dev")))
            .with_head(Some(id("app-lead")))
            .with_team("https://one.example.com"),
        OrgUnit::new(id("ios"), "iOS")
            .with_parent(Some(id("app")))
            .with_team("https://two.example.com"),
    ];
    org.agents = vec![
        Agent::new(id("dev-lead"), "Development lead", Some(id("dev"))),
        Agent::new(id("app-lead"), "App lead", Some(id("app"))),
    ];
    org.with_people(vec![
        person("alice", 1, Some("product")),
        person("bob", 2, Some("dev")),
        person("carol", 3, Some("app")),
        person("dave", 4, Some("ios")),
    ])
}

fn refused(org: &OrgDefinition) -> String {
    org.validate_any_shape().unwrap_err()
}

#[test]
fn a_definition_with_departments_writes_none_of_the_new_fields() {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let org = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-28T00:00:00Z".into(),
    )
    .with_people(vec![person("alice", 1, None)])
    .with_departments(vec![Department {
        id: id("dev"),
        label: "Dev".into(),
        parent: None,
        head: None,
    }])
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "App",
        "https://one.example.com",
    )]);
    let text = serde_json::to_string(&org).unwrap();
    for field in [
        "\"shape\"",
        "\"units\"",
        "\"agents\"",
        "\"head\":\"",
        "\"unit\"",
        "\"kind\"",
    ] {
        assert!(!text.contains(field), "{field} in {text}");
    }
    assert_eq!(org.validate(), Ok(()));
}

#[test]
fn a_definition_in_units_round_trips_and_is_valid_in_its_shape() {
    let org = acme();
    let text = serde_json::to_string(&org).unwrap();
    assert!(text.contains("\"shape\":2"), "{text}");
    let again: OrgDefinition = serde_json::from_str(&text).unwrap();
    assert_eq!(again, org);
    assert_eq!(org.validate_any_shape(), Ok(()));
}

#[test]
fn a_definition_in_units_is_taken_by_this_release_and_named_by_its_capability() {
    assert_eq!(acme().validate(), Ok(()));
    let used = crate::about::Capability::used_by(&acme());
    assert!(
        used.contains(&crate::about::Capability::UnitShape),
        "{used:?}"
    );
    assert!(crate::about::Capability::ALL.contains(&crate::about::Capability::UnitShape));
}

#[test]
fn a_definition_with_no_shape_and_a_field_of_units_is_refused() {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let plain = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-28T00:00:00Z".into(),
    )
    .with_people(vec![person("alice", 1, None)]);
    assert_eq!(plain.validate(), Ok(()));
    let with = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut org = plain.clone();
        edit(&mut org);
        org.validate().unwrap_err()
    };
    let cases: [Case; 6] = [
        ("units", &|org| {
            org.units = vec![OrgUnit::new(id("dev"), "Dev")]
        }),
        ("agents", &|org| {
            org.agents = vec![Agent::new(id("a"), "A", None)]
        }),
        ("head", &|org| org.head = Some(id("alice"))),
        ("a person's unit", &|org| {
            org.people[0].unit = Some(id("dev"))
        }),
        ("a person's kind", &|org| {
            org.people[0].kind = Some(MemberKind::Node)
        }),
        ("a seat's unit", &|org| {
            org.seats = vec![seat("s", Some("dev"))]
        }),
    ];
    for (what, edit) in cases {
        assert!(with(edit).contains("no shape has a field"), "{what}");
    }
}

#[test]
fn a_definition_in_units_with_a_field_of_departments_and_teams_is_refused() {
    let cases: [Case; 4] = [
        ("a department", &|org| {
            org.departments = vec![Department {
                id: id("old"),
                label: "Old".into(),
                parent: None,
                head: None,
            }]
        }),
        ("a team", &|org| {
            org.teams = vec![TeamPlace::new(id("old"), "Old", "https://one.example.com")]
        }),
        ("a person's department", &|org| {
            org.people[1].department = Some(id("dev"))
        }),
        ("a seat's department", &|org| {
            let mut one = seat("s", None);
            one.department = Some(id("dev"));
            org.seats = vec![one];
        }),
    ];
    for (what, edit) in cases {
        let mut org = acme();
        edit(&mut org);
        assert!(
            refused(&org).contains("written in units has a department"),
            "{what}"
        );
    }
}

#[test]
fn the_shape_is_exactly_two_or_left_out() {
    for shape in [0, 1, 3, 255] {
        let mut org = acme();
        org.shape = Some(shape);
        assert_eq!(refused(&org), format!("unknown shape {shape}"));
    }
}

#[test]
fn units_exist_nest_without_a_cycle_and_not_too_deep() {
    let edited = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut org = acme();
        edit(&mut org);
        refused(&org)
    };
    assert!(edited(&|org| org.units.push(OrgUnit::new(id("dev"), "Again"))).contains("twice"));
    assert!(edited(&|org| org.units[0].parent = Some(id("nowhere"))).contains("does not have"));
    assert!(edited(&|org| org.units[0].parent = Some(id("ios"))).contains("under itself"));
    assert!(edited(&|org| org.units[1].plan =
        org.units[2].plan.clone().or(Some(crate::org::TeamPlan::new(
            crate::org::Allocation {
                new_feature: 100,
                improvement: 0,
                maintenance: 0,
                debt: 0,
                incident: 0,
            },
            1
        ))))
    .contains("plan and no team"));
    assert!(edited(&|org| org.units[2].team = Some(UnitTeam {
        node: "file:///etc".into(),
        talk: None,
        owner: None,
        participants: Default::default(),
        practices: None,
        working_settings: Default::default(),
    }))
    .contains("node URL"));
    let deep = |levels: usize| {
        let mut org = acme();
        org.units = (0..levels)
            .map(|n| {
                let parent = (n > 0).then(|| id(&format!("u{}", n - 1)));
                OrgUnit::new(id(&format!("u{n}")), "U").with_parent(parent)
            })
            .collect();
        org.agents.clear();
        org.people.iter_mut().for_each(|p| p.unit = None);
        org
    };
    assert_eq!(deep(MAX_UNIT_DEPTH).validate_any_shape(), Ok(()));
    assert!(refused(&deep(MAX_UNIT_DEPTH + 1)).contains("deep"));
}

#[test]
fn a_head_is_a_person_or_an_agent_and_never_a_seat_or_a_node_account() {
    let edited = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut org = acme();
        edit(&mut org);
        org.validate_any_shape()
    };
    assert_eq!(
        edited(&|org| org.head = Some(id("dev-lead"))),
        Ok(()),
        "an agent heads the org"
    );
    let seat_head = edited(&|org| {
        org.seats = vec![seat("designer", Some("app"))];
        org.units[0].head = Some(id("designer"));
    });
    assert!(seat_head
        .unwrap_err()
        .contains("is not a person or an agent"));
    let node_head = edited(&|org| {
        org.people[1].kind = Some(MemberKind::Node);
        org.people[1].unit = None;
        org.units[1].head = Some(id("bob"));
    });
    assert!(node_head
        .unwrap_err()
        .contains("is not a person or an agent"));
    let unknown = edited(&|org| org.head = Some(id("mallory")));
    assert!(unknown.unwrap_err().contains("is not a person or an agent"));
}

#[test]
fn agents_and_people_are_in_units_the_org_has_and_ids_name_one_party() {
    let edited = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut org = acme();
        edit(&mut org);
        refused(&org)
    };
    assert!(edited(&|org| org.agents[0].unit = Some(id("nowhere"))).contains("agent dev-lead"));
    assert!(edited(&|org| org.people[1].unit = Some(id("nowhere"))).contains("bob"));
    assert!(
        edited(&|org| org.agents.push(Agent::new(id("bob"), "Bob too", None)))
            .contains("more than one member, seat, external party, or agent")
    );
}

#[test]
fn the_model_reads_a_definition_in_units() {
    let org = acme();
    let teams: Vec<(Id, Option<Id>)> = org.teams().map(|t| (t.id, t.department)).collect();
    assert_eq!(
        teams,
        [(id("app"), Some(id("dev"))), (id("ios"), Some(id("app")))]
    );
    let groups: Vec<Id> = org.groups().map(|g| g.id).collect();
    assert_eq!(groups, [id("product"), id("dev")]);
    assert_eq!(org.units().count(), 4);
    assert_eq!(
        org.head(),
        Some(&id("alice")),
        "no head named: the root's person"
    );
    let reports = |name: &str| org.reports_to(&id(name));
    assert_eq!(
        reports("dave"),
        Some(id("app-lead")),
        "ios has no head: app's, a team above it"
    );
    assert_eq!(reports("carol"), Some(id("app-lead")));
    assert_eq!(
        reports("app-lead"),
        Some(id("dev-lead")),
        "an agent reports up too"
    );
    assert_eq!(reports("dev-lead"), Some(id("alice")));
    assert_eq!(reports("bob"), Some(id("dev-lead")));
    assert_eq!(reports("alice"), None);
    let mut named = org.clone();
    named.head = Some(id("dev-lead"));
    assert_eq!(named.head(), Some(&id("dev-lead")));
    assert_eq!(
        named.reports_to(&id("alice")),
        Some(id("dev-lead")),
        "the root is no longer the head"
    );
}

#[test]
fn a_node_account_acts_for_no_one() {
    let as_node = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut org = acme();
        org.people[1].kind = Some(MemberKind::Node);
        org.people[1].unit = None;
        edit(&mut org);
        org.validate_any_shape()
    };
    assert_eq!(
        as_node(&|_| {}),
        Ok(()),
        "bob as a node account, in no unit"
    );
    let device = crate::org::Device::new(
        id("d-1"),
        "Laptop".into(),
        AccountKey::from_seed([9; 32]).public(),
        crate::Timestamp::parse("2026-11-28T00:00:00Z").unwrap(),
    );
    let cases: [Case; 5] = [
        ("a device", &|org| {
            org.people[1].devices = vec![device.clone()]
        }),
        ("a unit", &|org| org.people[1].unit = Some(id("dev"))),
        ("a seat it took", &|org| {
            org.people[1].formerly = vec![id("designer")]
        }),
        ("what to ask it", &|org| {
            org.people[1].ask_about = vec!["builds".into()]
        }),
        ("the root's account", &|org| org.root.account = id("bob")),
    ];
    for (what, edit) in cases {
        let error = as_node(edit).unwrap_err();
        assert!(error.contains("is a node account"), "{what}: {error}");
    }
    let relay = as_node(&|org| {
        let mut one = seat("designer", Some("app"));
        one.relays = vec![id("bob")];
        org.seats = vec![one];
    });
    assert!(relay.unwrap_err().contains("answers for a seat"));
    let external = as_node(&|org| {
        org.externals = vec![crate::seat::External {
            id: id("counsel"),
            label: "Counsel".into(),
            ask_about: vec![],
            relays: vec![id("bob")],
            added_by: None,
        }];
    });
    assert!(external
        .unwrap_err()
        .contains("answers for a seat or an external party"));
}

#[test]
fn a_shape_other_than_two_is_named_as_unknown_by_validate() {
    let mut org = acme();
    org.shape = Some(3);
    assert_eq!(org.validate(), Err("unknown shape 3".into()));
}

#[test]
fn a_place_is_shown_as_the_nearest_unit_at_or_above_it_that_is_not_a_team() {
    let org = acme();
    let above = |name: &str| org.group_at_or_above(&id(name)).map(|one| one.to_string());
    assert_eq!(
        above("product").as_deref(),
        Some("product"),
        "a unit that is not a team is itself"
    );
    assert_eq!(above("dev").as_deref(), Some("dev"));
    assert_eq!(
        above("app").as_deref(),
        Some("dev"),
        "a team is its unit above"
    );
    assert_eq!(
        above("ios").as_deref(),
        Some("dev"),
        "a team under a team: the unit above both"
    );
    assert_eq!(above("nowhere"), None, "no such unit");
    // A team at the top has none above it.
    let mut loose = acme();
    loose
        .units
        .push(OrgUnit::new(id("lab"), "Lab").with_team("https://three.example.com"));
    assert_eq!(loose.group_at_or_above(&id("lab")), None);
    // In a definition written with departments a department is itself and a team its department.
    let mut old = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), AccountKey::from_seed([1; 32]).public()),
        "2026-11-28T00:00:00Z".into(),
    )
    .with_departments(vec![Department {
        id: id("dev"),
        label: "Dev".into(),
        parent: None,
        head: None,
    }])
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "App",
        "https://one.example.com",
    )
    .with_department(Some(id("dev")))]);
    assert_eq!(old.group_at_or_above(&id("dev")), Some(id("dev")));
    assert_eq!(old.group_at_or_above(&id("app")), Some(id("dev")));
    old.shape = None;
    assert_eq!(
        old.to_departments_and_teams(),
        old,
        "a definition with departments is returned as it is"
    );
}

#[test]
fn an_org_in_units_is_shown_to_an_app_as_departments_and_teams_with_no_team_as_a_department() {
    let mut org = acme();
    org.seats = vec![seat("designer", Some("ios"))];
    org.people[0].kind = None;
    org.people[3].kind = Some(MemberKind::Node);
    org.head = Some(id("alice"));
    let shown = org.to_departments_and_teams();
    assert!(!shown.is_in_units(), "no shape");
    assert!(
        shown.head().is_some(),
        "the root's person is still the head, as for any org written with departments"
    );
    let departments: Vec<(String, Option<String>, Option<String>)> = shown
        .groups()
        .map(|one| {
            (
                one.id.to_string(),
                one.parent.map(|id| id.to_string()),
                one.head.map(|id| id.to_string()),
            )
        })
        .collect();
    assert_eq!(
        departments,
        [
            ("product".into(), None, Some("alice".into())),
            ("dev".into(), Some("product".into()), None),
        ],
        "an agent's headship is left out; a person's is kept"
    );
    let teams: Vec<(String, Option<String>)> = shown
        .teams()
        .map(|team| {
            (
                team.id.to_string(),
                team.department.map(|id| id.to_string()),
            )
        })
        .collect();
    assert_eq!(
        teams,
        [
            ("app".into(), Some("dev".into())),
            ("ios".into(), Some("dev".into()))
        ],
        "a team under a team is in the department above both"
    );
    let place = |name: &str| {
        shown
            .people
            .iter()
            .find(|person| person.id == id(name))
            .map(|person| (person.department.clone(), person.unit.clone(), person.kind))
            .unwrap()
    };
    assert_eq!(
        place("carol"),
        (Some(id("dev")), None, None),
        "in a team: the department it is in"
    );
    assert!(
        shown.people.iter().all(|person| person.id != id("dave")),
        "an account that only hosts teams is no person to show"
    );
    assert_eq!(place("alice"), (Some(id("product")), None, None));
    assert_eq!(
        shown.seats[0].department,
        Some(id("dev")),
        "a seat in a team too"
    );
    assert_eq!(shown.seats[0].unit, None);
    assert!(shown.agents().is_empty());
    // What an app decodes is a definition of the old shape: it serializes with none of the new fields.
    let json = serde_json::to_value(&shown).unwrap();
    for field in ["shape", "head", "units", "agents"] {
        assert!(json.get(field).is_none(), "{field} is left out");
    }
    assert!(json["people"][0].get("unit").is_none() && json["people"][3].get("kind").is_none());
    assert_eq!(
        shown.validate(),
        Ok(()),
        "it is a valid definition of the old shape"
    );
}

#[test]
fn a_unit_with_no_plan_may_have_a_weekly_budget_and_one_with_a_plan_may_not() {
    use crate::org::{Allocation, TeamPlan};
    let mut org = acme();
    org.units[0].weekly_budget_usd = Some(500); // a department
    org.units[2].weekly_budget_usd = Some(300); // a team with no plan
    assert_eq!(org.validate(), Ok(()));
    assert_eq!(org.unit_budget(&id("product")), Some(500));
    assert_eq!(org.unit_budget(&id("app")), Some(300));
    assert_eq!(org.unit_budget(&id("dev")), None, "a unit with none");
    assert_eq!(org.unit_budget(&id("nowhere")), None);

    // A team with a plan has the plan's, and its own budget beside it is refused: one unit never has two.
    let plan = TeamPlan::new(
        Allocation {
            new_feature: 100,
            improvement: 0,
            maintenance: 0,
            debt: 0,
            incident: 0,
        },
        200,
    );
    org.units[3] = org.units[3].clone().with_plan(Some(plan));
    assert_eq!(org.unit_budget(&id("ios")), Some(200), "the plan's");
    assert_eq!(org.validate(), Ok(()));
    org.units[3].weekly_budget_usd = Some(100);
    let said = refused(&org);
    assert!(said.contains("ios") && said.contains("plan"), "{said}");
}

#[test]
fn the_budget_of_a_unit_is_left_out_of_the_canonical_json_when_there_is_none_and_written_when_there_is(
) {
    let mut org = acme();
    assert!(!crate::canonical::canonical_of(&org)
        .unwrap()
        .contains("weeklyBudgetUsd"));
    org.units[0].weekly_budget_usd = Some(500);
    assert!(crate::canonical::canonical_of(&org)
        .unwrap()
        .contains("\"weeklyBudgetUsd\":500"));
    let read: OrgDefinition =
        serde_json::from_str(&crate::canonical::canonical_of(&org).unwrap()).unwrap();
    assert_eq!(read.units[0].weekly_budget_usd, Some(500));
}

#[test]
fn a_node_needs_unit_budgets_only_for_a_definition_that_has_one() {
    use crate::about::Capability;
    let mut org = acme();
    assert!(!Capability::used_by(&org).contains(&Capability::UnitBudgets));
    org.units[0].weekly_budget_usd = Some(500);
    let used = Capability::used_by(&org);
    assert!(used.contains(&Capability::UnitBudgets) && used.contains(&Capability::UnitShape));
}

#[test]
fn a_unit_with_no_budget_serves_no_key_for_it_and_never_a_null() {
    let unit = OrgUnit::new(id("dev"), "Development");
    let none = serde_json::to_value(&unit).unwrap();
    assert!(none.get("weeklyBudgetUsd").is_none(), "{none}");
    let some = serde_json::to_value(unit.with_weekly_budget_usd(Some(500))).unwrap();
    assert_eq!(some["weeklyBudgetUsd"], 500);
}

/// acme with two KPIs, activation and revenue, and `app` aiming activation at 41.5 by the end of March.
fn with_targets() -> OrgDefinition {
    use crate::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
    use crate::target::{Target, TargetValue};
    let kpi = |raw: &str| Kpi {
        id: id(raw),
        label: raw.into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Percent,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    };
    let mut org = acme();
    org.kpis = vec![kpi("activation"), kpi("revenue")];
    let app = org
        .units
        .iter()
        .position(|unit| unit.id == id("app"))
        .unwrap();
    org.units[app].targets = vec![Target::new(
        id("activation"),
        TargetValue::parse("41.5").unwrap(),
        crate::timestamp::Date::parse("2027-03-31").unwrap(),
    )];
    org
}

fn target(kpi: &str, value: &str) -> crate::target::Target {
    crate::target::Target::new(
        id(kpi),
        crate::target::TargetValue::parse(value).unwrap(),
        crate::timestamp::Date::parse("2027-03-31").unwrap(),
    )
}

#[test]
fn a_unit_s_targets_name_a_kpi_of_the_org_once_and_any_unit_may_have_them() {
    let org = with_targets();
    assert_eq!(org.validate_any_shape(), Ok(()));
    let mut on_a_unit_with_no_team = with_targets();
    on_a_unit_with_no_team.units[0].targets = vec![target("revenue", "1000000")];
    assert_eq!(on_a_unit_with_no_team.validate_any_shape(), Ok(()));

    let mut unknown = with_targets();
    unknown.units[2].targets.push(target("churn", "3"));
    assert!(refused(&unknown).contains("which the org does not measure"));
    let mut twice = with_targets();
    twice.units[2].targets.push(target("activation", "50"));
    assert!(refused(&twice).contains("two targets for activation"));
    let mut kpi_removed = with_targets();
    kpi_removed.kpis.retain(|kpi| kpi.id != id("activation"));
    assert!(
        refused(&kpi_removed).contains("does not measure"),
        "a KPI a target names is not removed"
    );
}

#[test]
fn an_org_holds_at_most_a_thousand_targets() {
    use crate::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
    let mut org = acme();
    org.kpis = (0..100)
        .map(|n| Kpi {
            id: id(&format!("k{n}")),
            label: format!("k{n}"),
            kind: KpiKind::Business,
            unit: KpiUnit::Count,
            good_when: GoodWhen::Higher,
            shown_to_teams: false,
        })
        .collect();
    let all: Vec<_> = (0..100).map(|n| target(&format!("k{n}"), "1")).collect();
    for n in 0..10 {
        org.units
            .push(OrgUnit::new(id(&format!("u{n}")), "Unit").with_targets(all.clone()));
    }
    assert_eq!(org.validate_any_shape(), Ok(()), "100 in each of 10 units");
    org.units
        .push(OrgUnit::new(id("u10"), "Unit").with_targets(vec![target("k0", "1")]));
    assert!(refused(&org).contains("at most 1000 targets"));
}

#[test]
fn a_target_is_left_out_of_the_canonical_json_when_a_unit_has_none() {
    let plain = crate::canonical::canonical_of(&acme()).unwrap();
    assert!(!plain.contains("targets"), "{plain}");
    let with = crate::canonical::canonical_of(&with_targets()).unwrap();
    assert!(
        with.contains(r#""targets":[{"by":"2027-03-31","kpi":"activation","value":"41.5"}]"#),
        "{with}"
    );
}

/// acme in units, its team `app` letting browsers write to its agents.
fn with_talk(custody: Vec<crate::org::Custody>) -> OrgDefinition {
    let mut org = acme();
    org.units[2] = org.units[2].clone().with_talk_custody(Some(custody));
    org
}

#[test]
fn a_definition_in_units_says_the_talk_of_its_teams_and_nothing_for_the_others() {
    use crate::org::Custody;
    let org = with_talk(vec![Custody::Hardware, Custody::Browser]);
    assert!(
        org.validate_any_shape().is_ok(),
        "{:?}",
        org.validate_any_shape()
    );
    assert_eq!(
        org.talk_custody(&id("app")),
        Some(vec![Custody::Hardware, Custody::Browser])
    );
    assert_eq!(
        org.talk_custody(&id("ios")),
        None,
        "a team that says nothing"
    );
    assert_eq!(org.talk_custody(&id("dev")), None, "a unit that is no team");
    assert_eq!(org.talk_custody(&id("nobody")), None);
    let unit = OrgUnit::new(id("ops"), "Ops").with_talk_custody(Some(vec![Custody::Hardware]));
    assert_eq!(unit.team, None, "a unit that is no team takes no talk");
}

#[test]
fn a_definition_with_a_talk_the_rule_refuses_is_refused() {
    use crate::org::Custody;
    for custody in [
        vec![],
        vec![Custody::Browser],
        vec![Custody::Hardware, Custody::File],
        vec![Custody::Browser, Custody::Hardware],
    ] {
        let error = refused(&with_talk(custody.clone()));
        assert!(
            error.contains("unit app's team: talk custody"),
            "{custody:?}: {error}"
        );
    }
}

/// A definition written with departments and teams has no place for a team's talk (its `teams[]` take no `talk`), so
/// it says nothing for any team, and its readers take their own default.
#[test]
fn a_definition_with_departments_says_no_talk_and_takes_none() {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let org = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-28T00:00:00Z".into(),
    )
    .with_people(vec![person("alice", 1, None)])
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "App",
        "https://one.example.com",
    )]);
    assert!(
        org.validate_any_shape().is_ok(),
        "{:?}",
        org.validate_any_shape()
    );
    assert_eq!(org.talk_custody(&id("app")), None);
    let mut written = serde_json::to_value(&org).unwrap();
    written["teams"][0]["talk"] = serde_json::json!({ "custody": ["hardware", "browser"] });
    assert!(serde_json::from_value::<OrgDefinition>(written).is_err());
}
