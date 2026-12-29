//! Moving an org to units with what its teams' runtimes report, and applying a list of changes, each as one version
//! (agency#821): the plan, the one version it makes, and a list with one refused change that writes nothing.
mod common;

use agency_core::org_chart::org_chart;
use agency_core::reorganize::{self, Reorganization};
use agency_core::{orgs, ErrorKind};
use agency_proto::org::{SignedOrg, TeamPlace};
use agency_proto::view::{PersonKind, PersonRole, PersonState, PersonStatus};
use common::{alice, id, joined_bob, Running};
use std::sync::{Arc, Mutex};

fn acme() -> agency_proto::Id {
    id("acme")
}

fn current(alice: &Running) -> SignedOrg {
    alice.node.store().load_org(&acme()).unwrap().unwrap()
}

fn one(raw: &str, label: &str, kind: PersonKind, role: PersonRole) -> PersonStatus {
    PersonStatus {
        id: raw.into(),
        label: label.into(),
        kind,
        role,
        state: PersonState::Idle,
        since: None,
        waiting_on: None,
        status: "idle".into(),
        holding: vec![],
        talk_with: None,
    }
}

/// alice's team `app` reports a lead and two more agents, and a human.
fn with_three_agents(memory: &Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>) {
    memory.lock().unwrap().people = vec![
        one("planner", "Planner", PersonKind::Agent, PersonRole::Lead),
        one("coder", "Coder", PersonKind::Agent, PersonRole::Member),
        one(
            "Review Bot",
            "Reviewer",
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one("pat", "Pat", PersonKind::Human, PersonRole::Member),
    ];
}

#[tokio::test]
async fn the_plan_of_a_team_with_three_agents_and_a_lead_is_an_agent_for_each_and_the_lead_as_head()
{
    let (alice, memory) = alice().await;
    with_three_agents(&memory);
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let agents: Vec<(String, String, Option<String>)> = plan
        .change
        .agents
        .iter()
        .map(|a| {
            (
                a.id.to_string(),
                a.label.clone().unwrap(),
                a.unit.clone().flatten().map(|u| u.to_string()),
            )
        })
        .collect();
    assert_eq!(
        agents,
        [
            ("planner".into(), "Planner".into(), Some("app".into())),
            ("coder".into(), "Coder".into(), Some("app".into())),
            ("review-bot".into(), "Reviewer".into(), Some("app".into())),
        ],
        "an id is made of a name that is not one; a human is no agent"
    );
    assert_eq!(plan.change.units.len(), 1);
    assert_eq!(plan.change.units[0].head, Some(Some(id("planner"))));
    assert!(plan
        .lines
        .iter()
        .any(|l| l.contains("3 agent(s)") && l.contains("head planner")));
    assert_eq!(current(&alice).body.version, 2, "planning writes nothing");
}

#[tokio::test]
async fn the_move_with_that_plan_is_one_version_and_the_chart_shows_the_agents_at_once() {
    let (alice, memory) = alice().await;
    with_three_agents(&memory);
    let before = current(&alice).body.version;
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let moved = reorganize::move_to_units(&alice.node, &acme(), &plan.change).unwrap();
    assert_eq!(moved.body.version, before + 1, "one version");
    assert_eq!(current(&alice).body.version, before + 1);
    assert!(moved.body.is_in_units());
    assert_eq!(moved.body.agents().len(), 3);
    let app = moved.body.units().find(|u| u.id == id("app")).unwrap();
    assert_eq!(app.head, Some(id("planner")));
    let chart = org_chart(&alice.node, &acme()).await.unwrap();
    assert_eq!(chart.units[0].holds.agents, 3);
    let planner = chart
        .members
        .iter()
        .find(|m| m.id == id("planner"))
        .unwrap();
    assert_eq!(planner.heads, [id("app")]);
    let said = reorganize::move_to_units(&alice.node, &acme(), &plan.change).unwrap_err();
    assert_eq!(said.kind, ErrorKind::Conflict);
    assert!(
        said.message.contains("in units already"),
        "{}",
        said.message
    );
}

#[tokio::test]
async fn a_human_lead_is_the_head_through_the_teams_people_map_and_otherwise_none() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![one("pat", "Pat", PersonKind::Human, PersonRole::Lead)];
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    assert!(plan.change.units.is_empty(), "pat is no one the org knows");
    assert!(plan.lines.iter().any(|l| l.contains("head none")));
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("pat".into(), id("alice"));
        })
        .unwrap();
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    assert_eq!(plan.change.units[0].head, Some(Some(id("alice"))));
}

#[tokio::test]
async fn an_agent_named_like_a_member_or_a_reserved_name_gets_its_teams_id_before_it_and_the_move_signs(
) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![
        one(
            "alice",
            "Alice, an agent",
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one("owner", "Owner bot", PersonKind::Agent, PersonRole::Member),
        one("!!!", "Nameless", PersonKind::Agent, PersonRole::Member),
        one(
            "hidden",
            "Pla\u{202e}nner",
            PersonKind::Agent,
            PersonRole::Member,
        ),
    ];
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let ids: Vec<String> = plan
        .change
        .agents
        .iter()
        .map(|a| a.id.to_string())
        .collect();
    assert_eq!(ids, ["app-alice", "app-owner", "hidden"]);
    assert!(
        plan.lines
            .iter()
            .any(|l| l.contains("\"!!!\"") && l.contains("Left out")),
        "{:?}",
        plan.lines
    );
    let labels: Vec<&str> = plan
        .change
        .agents
        .iter()
        .map(|a| a.label.as_deref().unwrap())
        .collect();
    assert_eq!(labels[2], "Pla?nner", "a label is made printable");
    reorganize::move_to_units(&alice.node, &acme(), &plan.change).unwrap();
}

#[tokio::test]
async fn a_team_on_another_node_is_not_read_and_says_so() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let web = TeamPlace::new(id("web"), "Web", bob.url());
    orgs::add_team(&alice.node, &acme(), web).unwrap();
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let line = plan
        .lines
        .iter()
        .find(|l| l.starts_with("Team web"))
        .unwrap();
    assert!(line.contains("not read here"), "{line}");
}

fn change(json: &str) -> Reorganization {
    serde_json::from_str(json).unwrap()
}

#[tokio::test]
async fn a_list_with_one_refused_change_writes_nothing_and_a_good_one_is_one_version() {
    let (alice, _) = alice().await;
    reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap();
    let before = current(&alice);
    let refused = change(
        r#"{ "units": [ {"id": "studio", "label": "Studio"}, {"id": "ops", "label": "Ops", "head": "nobody"} ],
             "agents": [ {"id": "planner", "label": "Planner", "unit": "studio"} ] }"#,
    );
    let error = reorganize::reorganize(&alice.node, &acme(), &refused).unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound);
    assert!(
        error.message.contains("unit ops") && error.message.contains("nobody"),
        "{}",
        error.message
    );
    assert_eq!(
        current(&alice).digest(),
        before.digest(),
        "nothing was written"
    );

    let good = change(
        r#"{ "units": [ {"id": "studio", "label": "Studio", "parent": null},
                        {"id": "design", "label": "Design", "parent": "studio", "head": "planner"} ],
             "agents": [ {"id": "planner", "label": "Planner", "unit": "design"} ],
             "head": "alice" }"#,
    );
    let doc = reorganize::reorganize(&alice.node, &acme(), &good).unwrap();
    assert_eq!(doc.body.version, before.body.version + 1);
    assert_eq!(doc.body.head(), Some(&id("alice")));
    let ids: Vec<String> = doc.body.units().map(|u| u.id.to_string()).collect();
    assert_eq!(
        ids,
        ["app", "studio", "design"],
        "listed parent first, so the order is the file's"
    );
}

#[tokio::test]
async fn a_change_in_a_list_sees_what_the_others_do_so_a_head_moves_before_its_agent_goes() {
    let (alice, _) = alice().await;
    reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap();
    let setup = change(
        r#"{ "agents": [ {"id": "planner", "label": "Planner", "unit": "app"} ],
             "units": [ {"id": "app", "head": "planner"} ] }"#,
    );
    reorganize::reorganize(&alice.node, &acme(), &setup).unwrap();
    let alone = change(r#"{ "remove": { "agents": ["planner"] } }"#);
    let error = reorganize::reorganize(&alice.node, &acme(), &alone).unwrap_err();
    assert!(
        error.message.contains("heads unit app"),
        "{}",
        error.message
    );
    let together = change(
        r#"{ "units": [ {"id": "app", "head": null} ], "remove": { "agents": ["planner"] } }"#,
    );
    let doc = reorganize::reorganize(&alice.node, &acme(), &together).unwrap();
    assert!(doc.body.agents().is_empty());
}

#[test]
fn the_file_says_set_by_a_value_clear_by_null_and_leave_alone_by_nothing_and_refuses_what_it_does_not_know(
) {
    let parsed = change(
        r#"{ "units": [ {"id": "a", "label": "A", "parent": null, "head": "alice"}, {"id": "b"} ] }"#,
    );
    assert_eq!(parsed.units[0].parent, Some(None));
    assert_eq!(parsed.units[0].head, Some(Some(id("alice"))));
    assert_eq!(parsed.units[1].parent, None, "not said: left alone");
    assert!(serde_json::from_str::<Reorganization>(r#"{ "unit": [] }"#).is_err());
    assert!(
        serde_json::from_str::<Reorganization>(r#"{ "units": [ {"id": "a", "colour": 1} ] }"#)
            .is_err()
    );
}

#[tokio::test]
async fn a_list_that_names_an_id_twice_or_gives_a_new_unit_no_label_is_refused_whole() {
    let (alice, _) = alice().await;
    reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap();
    let twice = change(r#"{ "units": [ {"id": "x", "label": "X"}, {"id": "x", "label": "Y"} ] }"#);
    let said = reorganize::reorganize(&alice.node, &acme(), &twice).unwrap_err();
    assert!(
        said.message.contains("unit x is listed twice"),
        "{}",
        said.message
    );
    let bare = change(r#"{ "agents": [ {"id": "z"} ] }"#);
    let said = reorganize::reorganize(&alice.node, &acme(), &bare).unwrap_err();
    assert!(said.message.contains("needs its label"), "{}", said.message);
}

#[tokio::test]
async fn the_plan_lists_each_agent_with_its_runtime_name_team_and_label_side_by_side() {
    let (alice, memory) = alice().await;
    with_three_agents(&memory);
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    assert!(
        plan.lines.iter().any(|l| l.contains(
            "Agent review-bot: runtime name \"Review Bot\", team app, label \"Reviewer\""
        )),
        "{:?}",
        plan.lines
    );
}

#[tokio::test]
async fn an_agent_whose_label_is_a_members_seats_or_external_partys_is_left_out_of_the_plan() {
    let (alice, memory) = alice().await;
    let member_label = current(&alice).body.people[0].label.clone();
    orgs::amend(&alice.node, &acme(), |body| {
        body.seats
            .push(agency_proto::seat::Seat::new(id("dan"), "Dan Seat"));
        body.externals.push(agency_proto::seat::External {
            id: id("counsel"),
            label: "Outside Counsel".into(),
            ask_about: vec![],
            relays: vec![id("alice")],
            added_by: None,
        });
        Ok(())
    })
    .unwrap();
    memory.lock().unwrap().people = vec![
        one(
            "a1",
            &format!("  {}  ", member_label.to_uppercase()),
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one("a2", "dan  seat", PersonKind::Agent, PersonRole::Member),
        one(
            "a3",
            "OUTSIDE COUNSEL",
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one("a4", "Plain Agent", PersonKind::Agent, PersonRole::Member),
    ];
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let ids: Vec<String> = plan
        .change
        .agents
        .iter()
        .map(|a| a.id.to_string())
        .collect();
    assert_eq!(ids, ["a4"], "{:?}", plan.lines);
    for (name, whose) in [
        ("a1", "member alice"),
        ("a2", "seat dan"),
        ("a3", "external party counsel"),
    ] {
        let line = plan
            .lines
            .iter()
            .find(|l| l.contains(&format!("\"{name}\"")))
            .unwrap();
        assert!(
            line.contains("Left out") && line.contains(&format!("the label of {whose}")),
            "{line}"
        );
    }
}

#[tokio::test]
async fn an_agent_whose_runtime_name_the_people_map_gives_to_a_member_is_left_out_of_the_plan() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![
        one(
            "reviewer",
            "Reviewer",
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one("coder", "Coder", PersonKind::Agent, PersonRole::Member),
    ];
    alice
        .node
        .update_config(|config| {
            config.teams[0]
                .people
                .insert("reviewer".into(), id("alice"));
        })
        .unwrap();
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let ids: Vec<String> = plan
        .change
        .agents
        .iter()
        .map(|a| a.id.to_string())
        .collect();
    assert_eq!(ids, ["coder"]);
    let line = plan
        .lines
        .iter()
        .find(|l| l.contains("\"reviewer\""))
        .unwrap();
    assert!(
        line.contains("people map gives its name to alice"),
        "{line}"
    );
}

#[tokio::test]
async fn a_list_that_gives_an_agent_a_members_label_is_refused_whole() {
    let (alice, _) = alice().await;
    reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap();
    let label = current(&alice).body.people[0].label.clone();
    let before = current(&alice).digest();
    let file = change(&format!(
        r#"{{ "units": [ {{"id": "studio", "label": "Studio"}} ],
              "agents": [ {{"id": "planner", "label": "{label}", "unit": "studio"}} ] }}"#
    ));
    let error = reorganize::reorganize(&alice.node, &acme(), &file).unwrap_err();
    assert!(
        error.message.contains("the label of member alice"),
        "{}",
        error.message
    );
    assert_eq!(current(&alice).digest(), before, "nothing was written");
}

#[tokio::test]
async fn a_quote_or_a_backslash_in_a_name_or_a_label_cannot_end_its_column_in_the_plan() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![
        one(
            "x\", team evil, label \"y",
            "L\", team evil",
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one("a\\b", "Back\\slash", PersonKind::Agent, PersonRole::Member),
    ];
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let line = plan
        .lines
        .iter()
        .find(|l| l.starts_with("  Agent x-"))
        .unwrap();
    assert!(
        line.contains(
            r#"runtime name "x\", team evil, label \"y", team app, label "L\", team evil""#
        ),
        "{line}"
    );
    let other = plan
        .lines
        .iter()
        .find(|l| l.starts_with("  Agent a-b"))
        .unwrap();
    assert!(
        other.contains(r#"runtime name "a\\b", team app, label "Back\\slash""#),
        "{other}"
    );
    let kept = {
        memory.lock().unwrap().people = vec![one(
            "alice",
            "Lee\"x",
            PersonKind::Agent,
            PersonRole::Member,
        )];
        let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
        plan.lines
            .into_iter()
            .find(|l| l.starts_with("  Agent"))
            .unwrap_or_default()
    };
    assert!(kept.contains(r#"label "Lee\"x""#), "{kept}");
}

#[tokio::test]
async fn a_label_that_reads_as_a_members_gives_a_warning_and_the_agent_is_still_planned() {
    let (alice, memory) = alice().await;
    let member = current(&alice).body.people[0].label.clone();
    // The first letter of the member's label is a Cyrillic one that looks the same.
    let cyrillic = |label: &str| -> String {
        let mut chars = label.chars();
        let first = chars.next().unwrap();
        let swapped = match first.to_ascii_lowercase() {
            'a' => 'а',
            'c' => 'с',
            'e' => 'е',
            'o' => 'о',
            'p' => 'р',
            _ => panic!("the test needs a member label that starts with a letter that has a lookalike: {label}"),
        };
        format!("{swapped}{}", chars.as_str())
    };
    memory.lock().unwrap().people = vec![
        one(
            "a1",
            &cyrillic(&member),
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one(
            "a2",
            &format!("Owner ({member})"),
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one("a3", "Plаnner", PersonKind::Agent, PersonRole::Member),
        one("a4", "Plain Agent", PersonKind::Agent, PersonRole::Member),
    ];
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let ids: Vec<String> = plan
        .change
        .agents
        .iter()
        .map(|a| a.id.to_string())
        .collect();
    assert_eq!(ids, ["a1", "a2", "a3", "a4"], "a warning is not a refusal");
    let warning = |id: &str| -> Vec<&String> {
        plan.lines
            .iter()
            .filter(|l| l.starts_with(&format!("  Warning: agent {id}:")))
            .collect()
    };
    assert!(
        warning("a1")[0].contains("looks like the label of member alice"),
        "{:?}",
        warning("a1")
    );
    assert!(
        warning("a2")[0].contains("holds the label of member alice"),
        "{:?}",
        warning("a2")
    );
    assert!(
        warning("a3")[0].contains("mixes Latin letters"),
        "{:?}",
        warning("a3")
    );
    assert!(warning("a4").is_empty(), "a plain label has none");
    let last = plan.lines.last().unwrap();
    assert!(last.contains("0 left out, 4 warning(s)"), "{last}");
}

#[tokio::test]
async fn the_plan_ends_with_a_line_that_counts_what_it_does() {
    let (alice, memory) = alice().await;
    with_three_agents(&memory);
    memory.lock().unwrap().people.push(one(
        "!!!",
        "Nameless",
        PersonKind::Agent,
        PersonRole::Member,
    ));
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    assert_eq!(
        plan.lines.last().unwrap(),
        "Summary: 1 unit(s), 3 agent(s) added, 1 head(s) set, 1 left out, 0 warning(s)."
    );
}

#[tokio::test]
async fn a_file_of_changes_is_shown_with_its_labels_escaped_a_warning_and_a_count() {
    let (alice, _) = alice().await;
    reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap();
    let body = current(&alice).body;
    let member = body.people[0].label.clone();
    let file = change(&format!(
        r#"{{ "units": [ {{"id": "studio", "label": "St\"udio"}} ],
              "agents": [ {{"id": "planner", "label": "Owner ({member})", "unit": "studio"}} ],
              "head": "alice", "remove": {{ "units": [], "agents": ["old"] }} }}"#
    ));
    let lines = agency_core::change_plan::describe(&file, Some(&body));
    assert!(
        lines
            .iter()
            .any(|l| l == r#"Unit studio: add or change, label "St\"udio""#),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l
            .starts_with("  Warning: agent planner: its label holds the label of member alice")),
        "{lines:?}"
    );
    assert_eq!(
        lines.last().unwrap(),
        "Summary: 1 unit(s) and 1 agent(s) added or changed, the org's head set, 1 removed, 1 warning(s)."
    );
}

#[tokio::test]
async fn a_member_label_too_short_to_mean_anything_is_not_looked_for_inside_another() {
    let (alice, memory) = alice().await;
    orgs::amend(&alice.node, &acme(), |body| {
        body.seats
            .push(agency_proto::seat::Seat::new(id("jo"), "Jo"));
        Ok(())
    })
    .unwrap();
    memory.lock().unwrap().people = vec![one(
        "a1",
        "Jolene the planner",
        PersonKind::Agent,
        PersonRole::Member,
    )];
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    assert_eq!(plan.change.agents.len(), 1);
    assert!(
        !plan.lines.iter().any(|l| l.contains("Warning")),
        "{:?}",
        plan.lines
    );
}

fn people_of_app(alice: &Running) -> std::collections::BTreeMap<String, agency_proto::Id> {
    alice.node.config().teams[0].people.clone()
}

#[tokio::test]
async fn after_the_move_no_team_shows_its_runtimes_lead_as_another_than_its_head() {
    let (alice, memory) = alice().await;
    with_three_agents(&memory);
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    assert!(
        plan.lines
            .iter()
            .any(|l| l.starts_with("People in this node's config.json")),
        "the plan says it writes them: {:?}",
        plan.lines
    );
    // The move alone leaves the disagreement the chart marks: the lead is the head, but the node cannot tell.
    reorganize::move_to_units(&alice.node, &acme(), &plan.change).unwrap();
    let chart = org_chart(&alice.node, &acme()).await.unwrap();
    let app = chart.units.iter().find(|u| u.id == id("app")).unwrap();
    assert_eq!(app.head, Some(id("planner")));
    assert!(app.runtime_lead.is_some(), "without the map entry: {app:?}");

    // With the entries, the same lead is the head and nothing is marked.
    let (alice, memory) = common::alice().await;
    with_three_agents(&memory);
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    reorganize::move_and_name_agents(&alice.node, &acme(), &plan).unwrap();
    let chart = org_chart(&alice.node, &acme()).await.unwrap();
    for unit in &chart.units {
        assert!(unit.runtime_lead.is_none(), "{unit:?}");
    }
    let people = people_of_app(&alice);
    assert_eq!(people.get("planner"), Some(&id("planner")));
    assert_eq!(
        people.get("Review Bot"),
        Some(&id("review-bot")),
        "by the runtime's own name"
    );
    assert!(!people.contains_key("pat"), "a human is no agent");
}

#[tokio::test]
async fn a_name_the_map_already_has_keeps_its_entry_and_a_refused_move_writes_none() {
    let (alice, memory) = alice().await;
    with_three_agents(&memory);
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("coder".into(), id("ghost"));
        })
        .unwrap();
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    assert!(plan.people.iter().all(|one| one.runtime_name != "coder"));
    reorganize::move_and_name_agents(&alice.node, &acme(), &plan).unwrap();
    assert_eq!(
        people_of_app(&alice).get("coder"),
        Some(&id("ghost")),
        "kept as it was"
    );

    // A second move is refused, and writes no entry.
    alice
        .node
        .update_config(|config| config.teams[0].people.clear())
        .unwrap();
    assert!(reorganize::move_and_name_agents(&alice.node, &acme(), &plan).is_err());
    assert!(
        people_of_app(&alice).is_empty(),
        "{:?}",
        people_of_app(&alice)
    );
}

#[tokio::test]
async fn the_plans_line_of_people_entries_quotes_each_runtime_name_so_that_one_cannot_read_as_two()
{
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![
        one(
            "x\" -> evil, app \"y",
            "Quoted",
            PersonKind::Agent,
            PersonRole::Member,
        ),
        one(
            "back\\slash",
            "Slash",
            PersonKind::Agent,
            PersonRole::Member,
        ),
    ];
    let plan = reorganize::plan_move(&alice.node, &acme()).await.unwrap();
    let line = plan
        .lines
        .iter()
        .find(|l| l.starts_with("People in this node's config.json"))
        .unwrap();
    assert!(
        line.contains(r#"app "x\" -> evil, app \"y" -> x-----evil--app--y"#),
        "{line}"
    );
    assert!(
        line.contains(r#"app "back\\slash" -> back-slash"#),
        "{line}"
    );
}

fn seats_and_units(alice: &Running) -> Vec<(String, Option<String>)> {
    let body = current(alice).body;
    body.seats
        .iter()
        .map(|seat| {
            let unit = body.seat_unit(seat).map(|unit| unit.to_string());
            (seat.id.to_string(), unit)
        })
        .collect()
}

#[tokio::test]
async fn a_list_places_and_moves_seats_in_units_as_one_version() {
    let (alice, _) = alice().await;
    reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap();
    let before = current(&alice).body.version;
    let added = change(
        r#"{ "units": [ {"id": "board", "label": "Board"} ],
             "seats": [ {"id": "carol", "label": "Carol", "unit": "board"},
                        {"id": "dana", "label": "Dana"} ] }"#,
    );
    let doc = reorganize::reorganize(&alice.node, &acme(), &added).unwrap();
    assert_eq!(doc.body.version, before + 1);
    let placed = |id: &str, unit: Option<&str>| (id.to_owned(), unit.map(str::to_owned));
    assert_eq!(
        seats_and_units(&alice),
        [placed("carol", Some("board")), placed("dana", None)]
    );
    let moved =
        change(r#"{ "seats": [ {"id": "carol", "unit": null}, {"id": "dana", "unit": "app"} ] }"#);
    reorganize::reorganize(&alice.node, &acme(), &moved).unwrap();
    assert_eq!(
        seats_and_units(&alice),
        [placed("carol", None), placed("dana", Some("app"))]
    );
    let renamed = change(r#"{ "seats": [ {"id": "dana", "label": "Dana F."} ] }"#);
    let doc = reorganize::reorganize(&alice.node, &acme(), &renamed).unwrap();
    assert_eq!(doc.body.seats[1].label, "Dana F.");
    assert_eq!(
        seats_and_units(&alice),
        [placed("carol", None), placed("dana", Some("app"))],
        "a change with no unit leaves the seat where it is"
    );
}

#[tokio::test]
async fn a_list_with_a_seat_the_org_cannot_hold_writes_nothing() {
    let (alice, _) = alice().await;
    reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap();
    let setup = change(r#"{ "units": [ {"id": "board", "label": "Board"} ] }"#);
    reorganize::reorganize(&alice.node, &acme(), &setup).unwrap();
    let before = current(&alice).digest();
    let cases = [
        (
            r#"{ "seats": [ {"id": "carol", "label": "Carol", "unit": "nowhere"} ] }"#,
            ["seat carol", "nowhere"],
        ),
        (
            r#"{ "seats": [ {"id": "carol", "unit": "board"} ] }"#,
            ["seat carol", "label"],
        ),
        (
            r#"{ "seats": [ {"id": "alice", "label": "Alice", "unit": "board"} ] }"#,
            ["seat alice", "already"],
        ),
        (
            r#"{ "seats": [ {"id": "carol", "label": "Carol"}, {"id": "carol", "label": "Carol"} ] }"#,
            ["seat carol", "twice"],
        ),
        (
            r#"{ "seats": [ {"id": "carol", "label": "Carol", "unit": "board"} ],
                 "remove": { "units": ["board"] } }"#,
            ["unit board", "seat carol"],
        ),
    ];
    for (file, told) in cases {
        let error = reorganize::reorganize(&alice.node, &acme(), &change(file)).unwrap_err();
        assert!(
            told.iter().all(|one| error.message.contains(one)),
            "{file}: {}",
            error.message
        );
        assert_eq!(current(&alice).digest(), before, "{file}");
    }
}

#[test]
fn a_file_of_seats_is_shown_with_where_each_goes_and_counted() {
    let file = change(
        r#"{ "seats": [ {"id": "carol", "label": "Carol", "unit": "board"},
                        {"id": "dana", "unit": null}, {"id": "erin", "label": "Erin"} ] }"#,
    );
    assert_eq!(
        agency_core::change_plan::describe(&file, None),
        [
            r#"Seat carol: add or change, label "Carol", in unit board"#,
            "Seat dana: add or change, in no unit",
            r#"Seat erin: add or change, label "Erin""#,
            "Summary: 0 unit(s), 0 agent(s) and 3 seat(s) added or changed, the org's head left alone, 0 removed, 0 warning(s).",
        ]
    );
}

/// What the root's node refuses to publish leaves the newest version as it was.
#[tokio::test]
async fn a_refused_version_leaves_nothing_behind() {
    let (alice, _) = alice().await;
    let (_, before) = common::recovery::started(&alice).await;
    let error =
        reorganize::move_to_units(&alice.node, &acme(), &Reorganization::default()).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
    assert_eq!(current(&alice), before);
}
