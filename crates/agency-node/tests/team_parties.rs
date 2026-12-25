//! A team's owner and participants named in the org's definition (agency#4217, docs/protocol.md, "A team's owner and
//! participants"): a team the definition describes is served from it alone, so editing `config.json` changes neither
//! whom its unaddressed requests go to nor which participant is which, and `agency status` says where they are read
//! from.
mod common;

use agency_core::config::HostedTeam;
use agency_core::team_parties;
use agency_core::ErrorKind;
use agency_proto::Id;
use common::guests::with_guest_and_runtime;
use common::{id, put_org_in_units, Running};
use serde_json::json;
use std::collections::BTreeMap;

/// Alice's node with her team acme/app, written in units with the agent `lead`, whose `config.json` names alice its
/// owner and carol its `finance`.
async fn ready() -> Running {
    let (alice, _, _) = with_guest_and_runtime().await;
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
    ]);
    let agents = json!([{ "id": "lead", "label": "Lead", "unit": "app" }]);
    put_org_in_units(&alice, units, agents, &[], "product");
    alice
}

fn hosted(alice: &Running) -> HostedTeam {
    alice.node.hosted(&id("acme"), &id("app")).unwrap()
}

fn people(named: &[(&str, &str)]) -> BTreeMap<String, Id> {
    named
        .iter()
        .map(|(name, one)| ((*name).to_owned(), id(one)))
        .collect()
}

/// The definition names carol the owner, alice the `finance` and the agent `lead` as `lead`: the other way round from
/// `config.json`.
fn name_parties(alice: &Running) {
    let named = BTreeMap::from([(id("finance"), id("alice")), (id("lead"), id("lead"))]);
    team_parties::set(
        &alice.node,
        &id("acme"),
        &id("app"),
        Some((id("carol"), named)),
    )
    .unwrap();
}

fn status_of(alice: &Running) -> String {
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn party_lines(status: &str) -> Vec<&str> {
    status
        .lines()
        .filter(|line| line.contains("owner and participants") || line.contains("owner and people"))
        .collect()
}

#[tokio::test]
async fn a_team_the_definition_describes_is_served_from_it_alone() {
    let alice = ready().await;
    assert_eq!(
        hosted(&alice).owner,
        id("alice"),
        "the node's own, while the org names none"
    );
    name_parties(&alice);
    let team = hosted(&alice);
    assert_eq!(team.owner, id("carol"));
    assert_eq!(
        team.people,
        people(&[("finance", "alice"), ("lead", "lead")])
    );
    assert_eq!(team.addressee(None), &id("carol"));
    assert_eq!(team.addressee(Some("finance")), &id("alice"));
    alice
        .node
        .update_config(|config| {
            config.teams[0].owner = id("bob");
            config.teams[0].people = people(&[("finance", "bob")]);
        })
        .unwrap();
    let edited = hosted(&alice);
    assert_eq!(
        (edited.owner, edited.people),
        (team.owner, team.people),
        "editing config.json changes neither"
    );
    let directory = agency_core::directory::directory(&alice.node, &id("acme")).unwrap();
    let names_of = |member: &str| {
        let found = directory
            .members
            .iter()
            .find(|one| one.id == id(member))
            .unwrap();
        found
            .runtime_names
            .iter()
            .flat_map(|one| one.names.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names_of("carol"), ["owner"]);
    assert_eq!(names_of("alice"), ["finance"]);
}

#[tokio::test]
async fn status_says_where_the_owner_and_participants_are_read_from() {
    let alice = ready().await;
    assert_eq!(
        party_lines(&status_of(&alice)),
        ["  Its owner and participants are read from teams acme/app in config.json: the org's definition does not name them yet"]
    );
    name_parties(&alice);
    let status = status_of(&alice);
    assert!(
        status.contains("Team on this node: acme/app (owner carol)"),
        "{status}"
    );
    assert_eq!(
        party_lines(&status),
        ["  teams acme/app owner and people in config.json are not read: the org's definition names the owner carol and the participants finance=alice, lead=lead"]
    );
    alice
        .node
        .update_config(|config| {
            config.teams[0].owner = id("carol");
            config.teams[0].people = people(&[("finance", "alice"), ("lead", "lead")]);
        })
        .unwrap();
    assert_eq!(
        party_lines(&status_of(&alice)),
        Vec::<&str>::new(),
        "the two agree"
    );
}

#[tokio::test]
async fn taking_them_out_of_the_definition_gives_the_team_its_nodes_own_again() {
    let alice = ready().await;
    name_parties(&alice);
    team_parties::set(&alice.node, &id("acme"), &id("app"), None).unwrap();
    let team = hosted(&alice);
    assert_eq!(team.owner, id("alice"));
    assert_eq!(team.people, people(&[("finance", "carol")]));
}

#[tokio::test]
async fn parties_the_org_does_not_have_are_refused_and_nothing_is_signed() {
    let alice = ready().await;
    let before = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    let refused = [
        Some((id("lead"), BTreeMap::new())),
        Some((id("carol"), BTreeMap::from([(id("someone"), id("nobody"))]))),
        Some((id("carol"), BTreeMap::from([(id("owner"), id("lead"))]))),
    ];
    for parties in refused {
        let error =
            team_parties::set(&alice.node, &id("acme"), &id("app"), parties.clone()).unwrap_err();
        assert_eq!(error.kind, ErrorKind::BadRequest, "{parties:?}: {error}");
    }
    let after = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    assert_eq!(after, before);
}

#[tokio::test]
async fn which_participant_the_org_has_is_judged_by_the_definitions_names() {
    use agency_core::agent_keys::{mapping_here, Mapping};
    let alice = ready().await;
    let mapping = |name: &str| mapping_here(&alice.node, &id("acme"), &id("app"), name).unwrap();
    assert_eq!(
        mapping("lead"),
        Mapping::Unmapped,
        "config.json does not name it"
    );
    name_parties(&alice);
    assert_eq!(mapping("lead"), Mapping::Present(id("lead")));
    assert_eq!(mapping("finance"), Mapping::Present(id("alice")));
}
