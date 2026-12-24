use super::*;

const SAMPLE: &str = include_str!("../../../../testdata/orgchart.sample.json");

fn sample() -> OrgChart {
    serde_json::from_str(SAMPLE).unwrap()
}

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// The sample with the KPI `activation`, and a target for it on the unit `app`.
fn with_a_target() -> OrgChart {
    let mut chart = sample();
    chart.kpis = vec![serde_json::from_value(serde_json::json!(
        { "id": "activation", "label": "Activation", "kind": "product", "unit": "percent", "goodWhen": "higher" }
    ))
    .unwrap()];
    let app = chart
        .units
        .iter()
        .position(|one| one.id == id("app"))
        .unwrap();
    chart.units[app].targets = vec![serde_json::from_value(serde_json::json!(
        { "kpi": "activation", "value": "41.5", "by": "2027-03-31" }
    ))
    .unwrap()];
    chart
}

#[test]
fn a_chart_lists_the_kpis_its_targets_name_and_no_other() {
    assert_eq!(with_a_target().check(), Ok(()));
    let broke = |edit: &dyn Fn(&mut OrgChart)| {
        let mut chart = with_a_target();
        edit(&mut chart);
        chart.check().unwrap_err()
    };
    assert!(broke(&|c| c.kpis.clear()).contains("which the chart does not list"));
    assert!(
        broke(&|c| {
            let app = c.units.iter().position(|one| one.id == id("app")).unwrap();
            c.units[app].targets.clear()
        })
        .contains("names no unit's target"),
        "a KPI listed that no target names"
    );
    assert!(broke(&|c| {
        let twice = c.kpis[0].clone();
        c.kpis.push(twice)
    })
    .contains("listed twice"));
    assert!(broke(&|c| {
        let app = c.units.iter().position(|one| one.id == id("app")).unwrap();
        let again = c.units[app].targets[0].clone();
        c.units[app].targets.push(again)
    })
    .contains("two targets for activation"));
    let served = serde_json::to_value(sample()).unwrap();
    assert!(
        served.get("kpis").is_none(),
        "left out when no unit has a target"
    );
}

#[test]
fn the_sample_says_both_roles_and_an_agent_has_none() {
    let chart = sample();
    let role = |name: &str| {
        chart
            .members
            .iter()
            .find(|one| one.id == id(name))
            .unwrap()
            .role
    };
    assert_eq!(role("alice"), Some(crate::org::Role::Member));
    assert_eq!(role("erin"), Some(crate::org::Role::Answerer));
    assert_eq!(role("dev-lead"), None, "an agent has no role");
    let wire = serde_json::to_value(&chart).unwrap();
    let said = |name: &str| {
        wire["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["id"] == name)
            .unwrap()
            .get("role")
            .cloned()
    };
    assert_eq!(said("erin"), Some(serde_json::json!("answerer")));
    assert_eq!(said("dev-lead"), None, "left out, never a default");
}

#[test]
fn a_chart_that_gives_an_agent_a_role_is_not_one_a_screen_can_draw() {
    let mut chart = sample();
    let agent = chart
        .members
        .iter()
        .position(|one| one.kind == ChartMemberKind::Agent)
        .unwrap();
    chart.members[agent].role = Some(crate::org::Role::Member);
    assert!(chart.check().unwrap_err().contains("has a role"));
}

#[test]
fn the_sample_round_trips_and_is_a_chart_a_screen_can_draw() {
    let again = serde_json::to_value(sample()).unwrap();
    assert_eq!(
        again,
        serde_json::from_str::<serde_json::Value>(SAMPLE).unwrap()
    );
    assert_eq!(sample().check(), Ok(()));
}

#[test]
fn the_sample_shows_each_part_a_screen_draws() {
    let chart = sample();
    let unit = |name: &str| chart.units.iter().find(|one| one.id == id(name)).unwrap();
    let member = |name: &str| chart.members.iter().find(|one| one.id == id(name)).unwrap();
    assert_eq!(
        chart.shape,
        Some(2),
        "the shape the definition is written in"
    );
    assert!(unit("product").parent.is_none(), "a unit at the top");
    assert!(unit("studio").head.is_none(), "a unit that names no head");
    assert_eq!(
        unit("dev").waiting,
        Some(7),
        "a unit adds up the teams in it"
    );
    assert_eq!(
        unit("app").waiting,
        Some(5),
        "a team counts the teams under it too"
    );
    assert_eq!(unit("app-ios").waiting, Some(2), "a team under a team");
    assert_eq!(
        unit("product").waiting,
        None,
        "and has none while a team in it is not read"
    );
    assert_eq!(
        unit("labs").waiting,
        None,
        "a team whose view is not read yet"
    );
    assert_eq!(unit("studio").waiting, None, "no team in it");
    assert_eq!(
        unit("dev").holds,
        ChartHolds {
            people: 1,
            agents: 2
        },
        "who is under it too"
    );
    assert!(
        unit("web").runtime_lead.is_some(),
        "a runtime that names another lead"
    );
    assert_eq!(
        member("dev-lead").heads.len(),
        2,
        "one that heads several units"
    );
    assert_eq!(member("dev-lead").kind, ChartMemberKind::Agent);
    assert!(
        member("alice").reports_to.is_none(),
        "the org's head reports to no one"
    );
    assert!(
        chart.members.iter().any(|one| one.unit.is_none()),
        "someone in no unit"
    );
    assert_eq!(member("carol").team, Some(id("web")), "a person in a team");
    assert_eq!(member("app-lead").team, Some(id("app")), "an agent in one");
    assert_eq!(member("alice").team, None, "a person in a department");
    assert_eq!(member("dev-lead").team, None, "an agent in a department");
    assert_eq!(member("erin").team, None, "someone in no unit");
    assert_eq!(
        chart.viewer,
        Some(id("bob")),
        "the member the reader is, who is not the org's head"
    );
}

#[test]
fn a_member_s_team_is_the_nearest_at_or_above_theirs_and_a_chart_that_says_otherwise_is_refused() {
    let broke = |edit: &dyn Fn(&mut OrgChart)| {
        let mut chart = sample();
        edit(&mut chart);
        chart.check().unwrap_err()
    };
    let set = |chart: &mut OrgChart, name: &str, team: Option<&str>| {
        let at = chart.members.iter().position(|one| one.id == id(name));
        chart.members[at.unwrap()].team = team.map(id);
    };
    assert!(
        broke(&|c| set(c, "carol", None)).contains("does not say it"),
        "a person in a team who is told in none"
    );
    assert!(
        broke(&|c| set(c, "carol", Some("labs"))).contains("is in team labs"),
        "a person told in another team"
    );
    assert!(
        broke(&|c| set(c, "alice", Some("app"))).contains("is in team app"),
        "a person in a department told in a team"
    );
    assert!(
        broke(&|c| set(c, "erin", Some("web"))).contains("is in team web"),
        "a person in no unit told in a team"
    );
}

#[test]
fn a_chart_with_no_viewer_says_none_and_never_a_null() {
    let mut chart = sample();
    chart.viewer = None;
    let served = serde_json::to_value(&chart).unwrap();
    assert!(served.get("viewer").is_none(), "{served}");
    assert_eq!(chart.check(), Ok(()), "a reader the node cannot place");
    let read: OrgChart = serde_json::from_value(served).unwrap();
    assert_eq!(read.viewer, None, "an older node's answer has none");
}

#[test]
fn a_viewer_that_is_no_person_on_the_chart_is_refused() {
    let broke = |viewer: &str| {
        let mut chart = sample();
        chart.viewer = Some(id(viewer));
        chart.check().unwrap_err()
    };
    assert!(broke("nobody").contains("no one on the chart"));
    assert!(broke("dev-lead").contains("not a person"), "an agent");
}

#[test]
fn the_org_s_head_reports_to_no_one_even_in_a_unit_another_person_heads() {
    // Bob sits in `studio`, under `product`, which alice heads: with bob the org's head he reports to no one, and
    // alice, who headed the org, reports to him.
    let mut chart = sample();
    chart.head = Some(id("bob"));
    let reports = |chart: &mut OrgChart, name: &str, to: Option<&str>| {
        let at = chart.members.iter().position(|one| one.id == id(name));
        chart.members[at.unwrap()].reports_to = to.map(id);
    };
    assert!(
        chart.check().unwrap_err().contains("reports to"),
        "a chart that still has alice at the top"
    );
    reports(&mut chart, "bob", None);
    reports(&mut chart, "alice", Some("bob"));
    reports(&mut chart, "erin", Some("bob"));
    assert_eq!(chart.check(), Ok(()), "{:?}", chart.check());
}

#[test]
fn a_chart_that_disagrees_with_itself_is_refused_naming_the_part() {
    let broke = |edit: &dyn Fn(&mut OrgChart)| {
        let mut chart = sample();
        edit(&mut chart);
        chart.check().unwrap_err()
    };
    let unit = |chart: &mut OrgChart, name: &str| {
        let at = chart.units.iter().position(|one| one.id == id(name));
        at.unwrap()
    };
    let member = |chart: &mut OrgChart, name: &str| {
        let at = chart.members.iter().position(|one| one.id == id(name));
        at.unwrap()
    };
    assert!(broke(&|c| c.shape = Some(3)).contains("neither 1 nor 2"));
    assert!(broke(&|c| c.shape = Some(0)).contains("neither 1 nor 2"));
    assert!(broke(&|c| c.units.swap(0, 1)).contains("before its parent"));
    assert!(broke(&|c| c.units.push(c.units[0].clone())).contains("listed twice"));
    assert!(broke(&|c| c.units[2].head = Some(id("nobody"))).contains("no one on the chart"));
    assert!(broke(&|c| {
        let at = member(c, "dev-lead");
        c.members[at].heads.clear();
    })
    .contains("heads"));
    assert!(broke(&|c| c.members[0].unit = Some(id("nowhere"))).contains("not listed"));
    // Who reports to whom is the heads' word, not a screen's or a node's guess.
    assert!(
        broke(&|c| {
            let at = member(c, "carol");
            c.members[at].reports_to = Some(id("bob"));
        })
        .contains("reports to"),
        "a boss who is not the unit's head"
    );
    assert!(
        broke(&|c| {
            let at = member(c, "alice");
            c.members[at].reports_to = Some(id("dev-lead"));
        })
        .contains("reports to"),
        "the org's head reports to no one"
    );
    assert!(
        broke(&|c| {
            let (dev, app) = (member(c, "dev-lead"), member(c, "app-lead"));
            c.members[dev].reports_to = Some(c.members[app].id.clone());
        })
        .contains("reports to"),
        "a loop of two"
    );
    assert!(
        broke(&|c| {
            let at = member(c, "dev-lead");
            c.members[at].reports_to = Some(id("dev-lead"));
        })
        .contains("themselves"),
        "no one reports to themselves"
    );
    assert!(
        broke(&|c| {
            let at = member(c, "bob");
            c.members[at].reports_to = None;
        })
        .contains("reports to"),
        "a unit with no head passes its people up"
    );
    assert!(
        broke(&|c| c.members[1].reports_to = Some(id("nobody"))).contains("no one on the chart")
    );
    // What the units hold and what waits in them are the totals of what is under them.
    assert!(
        broke(&|c| {
            let at = unit(c, "studio");
            c.units[at].waiting = Some(1);
        })
        .contains("waiting"),
        "a count where no team is"
    );
    assert!(
        broke(&|c| {
            let at = unit(c, "product");
            c.units[at].waiting = Some(9);
        })
        .contains("waiting"),
        "a count over a team not read"
    );
    assert!(
        broke(&|c| {
            let at = unit(c, "dev");
            c.units[at].waiting = Some(4);
        })
        .contains("waiting"),
        "a sum that is not the teams'"
    );
    assert!(
        broke(&|c| {
            // Only this unit is wrong: the unit above adds up what it says.
            let (app, dev) = (unit(c, "app"), unit(c, "dev"));
            c.units[app].waiting = Some(1);
            c.units[dev].waiting = Some(3);
        })
        .contains("unit app counts"),
        "a team that counts less than the teams under it"
    );
    assert!(
        broke(&|c| {
            let at = unit(c, "app");
            c.units[at].waiting = None;
        })
        .contains("waiting"),
        "a unit that counts over a team of its own that was read"
    );
    assert!(broke(&|c| {
        let at = unit(c, "dev");
        c.units[at].holds.agents = 9;
    })
    .contains("holds"));
}

fn seat(name: &str, unit: Option<&str>) -> ChartSeat {
    ChartSeat {
        id: id(name),
        label: name.into(),
        unit: unit.map(id),
    }
}

/// The sample with `seats` in place of its own.
fn seated(seats: Vec<ChartSeat>) -> OrgChart {
    let mut chart = sample();
    chart.seats = Some(seats);
    chart
}

#[test]
fn a_seat_is_in_a_unit_of_the_chart_or_in_none() {
    let placed = seated(vec![seat("new-one", Some("app")), seat("new-two", None)]);
    assert_eq!(placed.check(), Ok(()));
    assert!(
        seated(vec![seat("new-one", Some("nowhere"))])
            .check()
            .is_err(),
        "a unit the chart does not have"
    );
}

#[test]
fn a_seat_has_an_id_of_its_own() {
    let member = sample().members[0].id.to_string();
    assert!(
        seated(vec![seat(&member, None)]).check().is_err(),
        "a member's id"
    );
    assert!(
        seated(vec![seat("new-one", None), seat("new-one", Some("app"))])
            .check()
            .is_err(),
        "two seats of one id"
    );
}

#[test]
fn a_chart_that_gives_no_seats_is_told_apart_from_one_that_has_none() {
    let mut chart = sample();
    chart.seats = None;
    let not_given = serde_json::to_value(&chart).unwrap();
    assert_eq!(not_given.get("seats"), None);
    let none_there = serde_json::to_value(seated(vec![])).unwrap();
    assert_eq!(none_there.get("seats"), Some(&serde_json::json!([])));
}
