//! A node serves the teams the org's definition places on it, without a command or a restart (agency#4219): the
//! definition is changed while the node runs, and the next read serves what the kept version says. A team placed here
//! with no entry in `config.json` runs with its `runtime`; a team moved away or removed stops being served, keeps what
//! it stored, and is served again when a version places it back; a new owner or participants apply at once.
mod common;

use agency_core::config::RuntimeCommand;
use agency_core::served_teams::Why;
use agency_core::{orgs, team_parties, teams};
use agency_proto::clock::Duration;
use agency_proto::org::TeamPlace;
use common::guests::with_guest_and_runtime;
use common::{get, id, put_org_in_units, Running};
use serde_json::json;
use std::collections::BTreeMap;

const ELSEWHERE: &str = "http://127.0.0.1:9";

/// Alice's node with her team acme/app, written in units, its definition naming carol the owner; `config.json` has an
/// entry for app and the default `runtime` for every other team.
async fn ready() -> Running {
    let (alice, _, _) = with_guest_and_runtime().await;
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
    ]);
    let agents = json!([{ "id": "lead", "label": "Lead", "unit": "app" }]);
    put_org_in_units(&alice, units, agents, &[], "product");
    name_owner(&alice, "app", "carol");
    alice
        .node
        .update_config(|config| {
            *config = config.clone().with_runtime(
                RuntimeCommand::of(vec!["/srv/harness".into(), "runtime".into()]).with_env(
                    BTreeMap::from([("STATE".to_owned(), "/srv/teams/{org}/{team}".to_owned())]),
                ),
            );
        })
        .unwrap();
    alice
}

fn name_owner(alice: &Running, team: &str, owner: &str) {
    alice.clock.advance(Duration::minutes(1));
    // The agent lead is app's: another team names no participant.
    let named = if team == "app" {
        BTreeMap::from([(id("lead"), id("lead"))])
    } else {
        BTreeMap::new()
    };
    team_parties::set(
        &alice.node,
        &id("acme"),
        &id(team),
        Some((id(owner), named)),
    )
    .unwrap();
}

fn place_ios(alice: &Running, node: &str) {
    alice.clock.advance(Duration::minutes(1));
    let place = TeamPlace::new(id("ios"), "iOS", node).with_department(Some(id("product")));
    orgs::add_team(&alice.node, &id("acme"), place).unwrap();
}

fn served(alice: &Running) -> Vec<String> {
    let served = alice.node.served_teams();
    served
        .teams
        .iter()
        .map(|team| team.team.to_string())
        .collect()
}

#[tokio::test]
async fn a_team_placed_here_with_no_entry_is_served_with_the_default_runtime_from_the_next_read() {
    let alice = ready().await;
    assert_eq!(served(&alice), ["app"]);
    let _ = alice.node.apply_served_teams();
    place_ios(&alice, &alice.url());
    let waiting = alice.node.served_teams().unserved;
    assert_eq!(waiting.len(), 1);
    assert_eq!(
        waiting[0].why,
        Why::NoOwner,
        "the definition names no owner for it yet"
    );
    name_owner(&alice, "ios", "carol");
    let ios = alice.node.hosted(&id("acme"), &id("ios")).unwrap();
    assert_eq!(ios.owner, id("carol"));
    assert_eq!(ios.runtime.command, ["/srv/harness", "runtime"]);
    assert_eq!(ios.runtime.env["STATE"], "/srv/teams/acme/ios");
    assert_eq!(
        alice.node.apply_served_teams(),
        ["team acme/ios is served on this node"],
        "the pass after the version says so once"
    );
    assert!(alice.node.apply_served_teams().is_empty());
    let view = get(&alice, "/api/orgs/acme/teams/ios/view")
        .send()
        .await
        .unwrap();
    assert_eq!(
        view.status(),
        200,
        "served over the Client API with no restart"
    );
}

/// What `Node::hosted_teams` lists: app, which `config.json` has an entry for and the definition places here too, once,
/// and ios, which only the definition places here, after it.
#[tokio::test]
async fn a_team_with_an_entry_is_hosted_once_and_one_only_the_definition_places_here_after_it() {
    let alice = ready().await;
    place_ios(&alice, &alice.url());
    name_owner(&alice, "ios", "carol");
    let hosted: Vec<String> = alice
        .node
        .hosted_teams()
        .iter()
        .map(|team| format!("{}/{}", team.org, team.team))
        .collect();
    assert_eq!(hosted, ["acme/app", "acme/ios"]);
}

#[tokio::test]
async fn a_team_with_no_runtime_to_run_it_is_not_served_and_status_says_why() {
    let alice = ready().await;
    alice
        .node
        .update_config(|config| config.runtime = None)
        .unwrap();
    place_ios(&alice, &alice.url());
    name_owner(&alice, "ios", "carol");
    assert_eq!(served(&alice), ["app"], "app has an entry of its own");
    let unserved = alice.node.served_teams().unserved;
    assert_eq!(unserved[0].why, Why::NoRuntime);
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    let status = String::from_utf8_lossy(&output.stdout);
    assert!(status.contains(&unserved[0].line()), "{status}");
}

#[tokio::test]
async fn moving_a_team_away_stops_serving_it_keeps_what_it_stored_and_moving_it_back_serves_it() {
    let alice = ready().await;
    let _ = alice.node.apply_served_teams();
    let kept = alice.data_dir();
    let before = stored(&kept);
    alice.clock.advance(Duration::minutes(1));
    orgs::move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    assert!(alice.node.hosted(&id("acme"), &id("app")).is_none());
    assert_eq!(
        alice.node.apply_served_teams(),
        ["team acme/app is no longer served on this node"]
    );
    assert_eq!(
        alice
            .node
            .team_moved_to(&id("acme"), &id("app"))
            .unwrap()
            .as_deref(),
        Some(ELSEWHERE),
        "its decisions are refused with where it went"
    );
    assert_eq!(stored(&kept), before, "nothing the team stored is deleted");
    alice.clock.advance(Duration::minutes(1));
    orgs::move_team(&alice.node, &id("acme"), &id("app"), alice.url()).unwrap();
    assert!(alice.node.hosted(&id("acme"), &id("app")).is_some());
    assert_eq!(
        alice.node.apply_served_teams(),
        ["team acme/app is served on this node"]
    );
}

#[tokio::test]
async fn removing_a_team_the_definition_alone_placed_stops_serving_it() {
    let alice = ready().await;
    place_ios(&alice, &alice.url());
    name_owner(&alice, "ios", "carol");
    assert!(alice.node.hosted(&id("acme"), &id("ios")).is_some());
    alice.clock.advance(Duration::minutes(1));
    teams::remove(&alice.node, &id("acme"), &id("ios")).unwrap();
    assert!(alice.node.hosted(&id("acme"), &id("ios")).is_none());
    assert_eq!(served(&alice), ["app"]);
}

#[tokio::test]
async fn a_new_owner_applies_at_the_next_read_and_config_json_changes_none_of_it() {
    let alice = ready().await;
    let _ = alice.node.apply_served_teams();
    name_owner(&alice, "app", "alice");
    assert_eq!(
        alice.node.hosted(&id("acme"), &id("app")).unwrap().owner,
        id("alice")
    );
    assert_eq!(
        alice.node.apply_served_teams(),
        ["team acme/app is served with the settings of the org's definition it holds now"]
    );
    alice
        .node
        .update_config(|config| config.teams[0].owner = id("bob"))
        .unwrap();
    assert_eq!(
        alice.node.hosted(&id("acme"), &id("app")).unwrap().owner,
        id("alice")
    );
}

/// What the node keeps of the teams it runs (docs/data.md): their decision record, conversations and applied ids.
fn stored(data: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found: Vec<_> = ["audit", "conversations", "applied.json"]
        .iter()
        .flat_map(|name| {
            let path = data.join(name);
            let below = walk(&path);
            path.exists().then_some(path).into_iter().chain(below)
        })
        .collect();
    found.sort();
    found
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            let below = walk(&path);
            std::iter::once(path).chain(below)
        })
        .collect()
}

/// Signs a version of acme whose entry for alice's node names the runtime `name`, and makes acme alice's home org.
fn name_runtime(alice: &Running, name: &str) {
    alice.clock.advance(Duration::minutes(1));
    let origin = agency_proto::client::home_node_origin(&alice.node.config().url).unwrap();
    let entry = agency_proto::org_nodes::OrgNode::new(origin, "Alice's")
        .with_runtime(Some(name.to_owned()));
    orgs::amend(&alice.node, &id("acme"), |body| {
        *body = body.clone().with_nodes(vec![entry]);
        Ok(())
    })
    .unwrap();
    alice
        .node
        .update_config(|config| config.home_org = Some(id("acme")))
        .unwrap();
}

#[tokio::test]
async fn a_team_placed_here_with_no_entry_runs_with_the_runtime_its_home_org_names() {
    let alice = ready().await;
    place_ios(&alice, &alice.url());
    name_owner(&alice, "ios", "carol");
    alice
        .node
        .update_config(|config| {
            config.runtimes = BTreeMap::from([(
                "scrum-harness".to_owned(),
                RuntimeCommand::of(vec!["/srv/scrum".into(), "{org}/{team}".into()]),
            )])
        })
        .unwrap();
    name_runtime(&alice, "scrum-harness");
    let ios = alice.node.hosted(&id("acme"), &id("ios")).unwrap();
    assert_eq!(
        ios.runtime.command,
        ["/srv/scrum", "acme/ios"],
        "the named runtime, not the default"
    );

    name_runtime(&alice, "codex-runner");
    assert!(
        alice.node.hosted(&id("acme"), &id("ios")).is_none(),
        "no command for the name: not run with another"
    );
    let unserved = alice.node.served_teams().unserved;
    assert_eq!(
        unserved[0].why,
        Why::NamedRuntimeMissing("codex-runner".into())
    );
    assert_eq!(served(&alice), ["app"], "app keeps its own entry's command");
}

#[tokio::test]
async fn a_home_org_that_cannot_be_read_runs_no_team_with_the_default_runtime() {
    let alice = ready().await;
    place_ios(&alice, &alice.url());
    name_owner(&alice, "ios", "carol");
    alice
        .node
        .update_config(|config| {
            config.runtimes = BTreeMap::from([(
                "scrum-harness".to_owned(),
                RuntimeCommand::of(vec!["/srv/scrum".into(), "{org}/{team}".into()]),
            )])
        })
        .unwrap();
    // The home org is another org than the team's, so the team's own org stays readable.
    orgs::create(&alice.node, id("base"), "Base".into()).unwrap();
    let origin = agency_proto::client::home_node_origin(&alice.node.config().url).unwrap();
    let entry = agency_proto::org_nodes::OrgNode::new(origin, "Alice's")
        .with_runtime(Some("scrum-harness".to_owned()));
    orgs::amend(&alice.node, &id("base"), |body| {
        *body = agency_proto::org_units::lift(body)
            .map_err(agency_core::Error::bad_request)?
            .with_nodes(vec![entry]);
        Ok(())
    })
    .unwrap();
    alice
        .node
        .update_config(|config| config.home_org = Some(id("base")))
        .unwrap();
    let ios = alice.node.hosted(&id("acme"), &id("ios")).unwrap();
    assert_eq!(
        ios.runtime.command,
        ["/srv/scrum", "acme/ios"],
        "the control: the home org's runtime"
    );

    std::fs::write(
        alice.data_dir().join("orgs").join("base.json"),
        b"{ not a definition",
    )
    .unwrap();
    assert!(
        alice.node.hosted(&id("acme"), &id("ios")).is_none(),
        "not served while what the home org names is not known"
    );
    let unserved = alice.node.served_teams().unserved;
    let ios = unserved.iter().find(|one| one.team == id("ios")).unwrap();
    assert_eq!(ios.why, Why::HomeNotRead);
    let runs = alice.node.served_teams().teams;
    assert!(
        runs.iter()
            .all(|team| team.runtime.command != ["/srv/harness", "runtime"]),
        "no team runs with the default command in its place: {runs:?}"
    );
    assert_eq!(served(&alice), ["app"], "app keeps its own entry's command");
}
