//! A team that a version of an agent's key places on this node (agency#4219, `served_teams::ADDED_BY_AN_AGENT`): one
//! it moves here from among the org's teams starts at once, and one it adds waits, named in `agency status`, until a
//! version a person signs has the team.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::served_teams::Why;
use agency_core::unit_delegations;
use agency_proto::clock::Duration;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::org_units::OrgUnit;
use agency_proto::Signed;
use common::agent_unit::{acme, agent_key, current};
use common::{body, id, post, put_org_in_units, Running};
use reqwest::StatusCode;
use std::collections::BTreeMap;

const TWO: &str = "https://two.example";
/// The origin alice's node is known by: an agent's key places teams on public origins only.
const HERE: &str = "https://alice.example";

fn read_as_this_release(alice: &Running, origin: &str) {
    let now = alice.node.now_text();
    let read = agency_core::peer_about::PeerAbout {
        about: Some(agency_proto::about::About::of_release("0.0.0")),
        read_at: Some(now.clone()),
        tried_at: now,
        ..Default::default()
    };
    let mut abouts = alice.node.store().peer_abouts(&acme()).unwrap();
    abouts.insert(origin.to_owned(), read);
    alice
        .node
        .store()
        .save_peer_abouts(&acme(), &abouts)
        .unwrap();
}

/// alice's org in units, `dev` delegated to `scout`'s key: below it `qa` on alice's node and `web` on `TWO`, each with
/// alice its owner; `config.json` runs every team with one `runtime`.
async fn delegated() -> Running {
    let (alice, _) = common::alice().await;
    alice
        .node
        .update_config(|config| config.url = HERE.into())
        .unwrap();
    put_org_in_units(
        &alice,
        serde_json::json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "alice" },
            { "id": "qa", "label": "QA", "parent": "dev", "team": { "node": HERE } },
            { "id": "web", "label": "Web", "parent": "dev", "team": { "node": TWO } },
        ]),
        serde_json::json!([{ "id": "scout", "label": "Scout", "unit": "dev" }]),
        &[("alice", "top")],
        "top",
    );
    read_as_this_release(&alice, TWO);
    for team in ["qa", "web"] {
        agency_core::team_parties::set(
            &alice.node,
            &acme(),
            &id(team),
            Some((id("alice"), BTreeMap::new())),
        )
        .unwrap();
    }
    alice
        .node
        .update_config(|config| {
            config.teams.clear();
            *config = config
                .clone()
                .with_runtime(RuntimeCommand::of(vec!["/srv/harness".into()]));
        })
        .unwrap();
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let until = agency_proto::clock::format(alice.node.now() + Duration::days(30));
    let (units, agents) = unit_delegations::whole_unit(&current(&alice).body, &id("dev"));
    let delegation = agency_proto::agent_unit_keys::AgentDelegation::new(
        id("dev"),
        id("scout"),
        agent_key().public(),
    )
    .with_until(Some(until))
    .with_reach(units, agents, vec![])
    .with_limits(5, 50, 50, 5);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), delegation).unwrap();
    alice
}

async fn by_the_agent(alice: &Running, edit: impl FnOnce(&mut OrgDefinition)) {
    alice.clock.advance(Duration::minutes(1));
    let mut body_ = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    edit(&mut body_);
    let doc: SignedOrg =
        Signed::sign_agent_unit(body_, id("dev"), id("scout"), None, &agent_key()).unwrap();
    let path = "/fed/v1/orgs/acme/unit-versions";
    let (status, answer) = body(
        post(alice, path, &serde_json::to_value(&doc).unwrap())
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[tokio::test]
async fn a_team_an_agents_key_moves_here_from_among_the_orgs_teams_starts_at_once() {
    let alice = delegated().await;
    assert!(alice.node.hosted(&acme(), &id("web")).is_none());
    let here = HERE.to_owned();
    by_the_agent(&alice, |body| {
        for unit in body
            .units_mut()
            .iter_mut()
            .filter(|one| one.id == id("web"))
        {
            unit.team.as_mut().unwrap().node = here.clone();
        }
    })
    .await;
    let web = alice
        .node
        .hosted(&acme(), &id("web"))
        .expect("a person's version has web");
    assert_eq!(web.owner, id("alice"));
}

#[tokio::test]
async fn a_team_an_agents_key_adds_here_waits_for_a_version_a_person_signs() {
    let alice = delegated().await;
    let here = HERE.to_owned();
    by_the_agent(&alice, |body| {
        let unit = OrgUnit::new(id("ios"), "iOS")
            .with_parent(Some(id("dev")))
            .with_team(here.clone())
            .with_added_by(Some(id("scout")));
        body.units_mut().push(unit);
    })
    .await;
    assert!(alice.node.hosted(&acme(), &id("ios")).is_none());
    let unserved = alice.node.served_teams().unserved;
    let ios = unserved.iter().find(|one| one.team == id("ios")).unwrap();
    assert_eq!(ios.why, Why::AddedByAnAgent);
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&output.stdout).contains(&ios.line()));
    assert!(
        alice.node.hosted(&acme(), &id("qa")).is_some(),
        "the other teams are served still"
    );
    // A version the root signs has ios: it is no longer waiting on a person, and starts once it has an owner.
    alice.clock.advance(Duration::minutes(1));
    agency_core::team_parties::set(
        &alice.node,
        &acme(),
        &id("ios"),
        Some((id("alice"), BTreeMap::new())),
    )
    .unwrap();
    assert_eq!(
        alice.node.hosted(&acme(), &id("ios")).unwrap().owner,
        id("alice")
    );
}

#[tokio::test]
async fn a_node_missing_the_history_back_to_a_persons_version_holds_every_team_and_says_so() {
    let alice = delegated().await;
    let qa_runtime = RuntimeCommand::of(vec!["/srv/qa".into()]);
    alice
        .node
        .update_config(|config| {
            config.teams.push(HostedTeam::new(
                acme(),
                id("qa"),
                id("alice"),
                qa_runtime.clone(),
            ));
        })
        .unwrap();
    let here = HERE.to_owned();
    by_the_agent(&alice, |body| {
        let unit = OrgUnit::new(id("ios"), "iOS")
            .with_parent(Some(id("dev")))
            .with_team(here.clone())
            .with_added_by(Some(id("scout")));
        body.units_mut().push(unit);
    })
    .await;
    let version = current(&alice).body.version;
    let history = alice.data_dir().join("orgs/acme.history");
    let before = history.join(format!("{:06}.json", version - 1));
    let aside = alice.data_dir().join("aside.json");
    std::fs::rename(&before, &aside).unwrap();
    // The next version is read with the history as it is now: its walk back stops at the version set aside.
    by_the_agent(&alice, |body| {
        let unit = OrgUnit::new(id("android"), "Android")
            .with_parent(Some(id("dev")))
            .with_added_by(Some(id("scout")));
        body.units_mut().push(unit);
    })
    .await;

    let unserved = alice.node.served_teams().unserved;
    let ios = unserved
        .iter()
        .find(|one| one.team == id("ios"))
        .expect("ios waits");
    assert_eq!(
        ios.why,
        Why::HistoryNotKept,
        "whether an agent's key added it is not known"
    );
    assert!(
        unserved.iter().all(|one| one.why != Why::AddedByAnAgent),
        "{unserved:?}"
    );
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&output.stdout).contains(&ios.line()));
    let qa = unserved
        .iter()
        .find(|one| one.team == id("qa"))
        .expect("qa waits");
    assert_eq!(
        qa.why,
        Why::HistoryNotKept,
        "its own entry in config.json is no person's placement"
    );
    assert!(alice.node.hosted(&acme(), &id("qa")).is_none());
    assert!(alice.node.hosted(&acme(), &id("ios")).is_none());

    // The version is kept again: what it says decides at the next read, with no new version.
    std::fs::rename(&aside, &before).unwrap();
    let unserved = alice.node.served_teams().unserved;
    let ios = unserved.iter().find(|one| one.team == id("ios")).unwrap();
    assert_eq!(ios.why, Why::AddedByAnAgent);
    assert_eq!(
        alice.node.hosted(&acme(), &id("qa")).unwrap().runtime,
        qa_runtime
    );
}
