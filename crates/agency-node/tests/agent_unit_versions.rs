//! An agent's unit key (agency#2024), on the root's node: it marks a version the key signed that only changes what is in
//! its reach, without the root key, and refuses what a person's key would be refused, and what only the owner signs.
mod common;

use agency_core::{claims, orgs, pending_root, unit_delegations};
use agency_proto::clock::Duration;
use agency_proto::org::{OrgDefinition, Person, SignedOrg};
use agency_proto::org_units::Agent;
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Signed};
use common::agent_keys::{call, grant_in};
use common::agent_unit::{
    acme, agent_key, current, delegated, delegated_with, delegated_without_limits,
};
use common::{body, get, id, post, put_org_in_units, Running};
use reqwest::StatusCode;
use serde_json::json;

/// The next version of alice's org, signed by `key` for `dev` as `scout`, with `edit` made.
fn signed_by(
    alice: &Running,
    key: &AccountKey,
    edit: impl FnOnce(&mut OrgDefinition),
) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    edit(&mut body);
    Signed::sign_agent_unit(body, id("dev"), id("scout"), Some("staffing".into()), key).unwrap()
}

fn set_agents(body: &mut OrgDefinition, edit: impl FnOnce(&mut Vec<Agent>)) {
    let mut agents = body.agents().to_vec();
    edit(&mut agents);
    *body = body.clone().with_agents(agents);
}

fn add_worker(body: &mut OrgDefinition) {
    set_agents(body, |agents| {
        agents.push(
            Agent::new(id("worker"), "Worker", Some(id("dev"))).with_added_by(Some(id("scout"))),
        )
    });
}

async fn send(alice: &Running, doc: &SignedOrg) -> (StatusCode, serde_json::Value) {
    let path = "/fed/v1/orgs/acme/unit-versions";
    body(
        post(alice, path, &serde_json::to_value(doc).unwrap())
            .send()
            .await
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn the_roots_node_marks_a_version_an_agents_key_signed_without_the_root_key() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    alice.root_keys.refuse(true);
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let kept = current(&alice);
    assert_eq!(kept.body.version, before + 1);
    assert!(kept.sequence.is_some(), "marked");
    assert_eq!(kept.note.as_deref(), Some("staffing"), "the note stays");
    assert_eq!(alice.sequencer_keys.signed(), 1);
}

#[tokio::test]
async fn a_version_no_delegation_of_the_unit_signed_is_refused_as_an_unknown_org_is() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    let other = AccountKey::from_seed([0x72; 32]);
    let (status, _) = send(&alice, &signed_by(&alice, &other, add_worker)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "another key");
    let as_a_person = {
        let mut body = OrgDefinition::successor_of(&current(&alice), alice.node.now_text());
        add_worker(&mut body);
        Signed::sign_unit(body, id("dev"), id("scout"), &agent_key()).unwrap()
    };
    let (status, _) = send(&alice, &as_a_person).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "the key's signature as a person's"
    );
    assert_eq!(current(&alice).body.version, before);
}

fn add_carol(body: &mut OrgDefinition) {
    let carol = Person::new(
        id("carol"),
        "Carol",
        id("carol"),
        AccountKey::from_seed([0x73; 32]).public(),
    );
    let one = body.person_in(carol, Some(id("dev")));
    body.people.push(one);
}

fn remove_worker(body: &mut OrgDefinition) {
    set_agents(body, |agents| agents.retain(|one| one.id != id("worker")));
    let mut retired = body.retired_agents().to_vec();
    retired.push(id("worker"));
    *body = body.clone().with_retired_agents(retired);
}

#[tokio::test]
async fn what_the_rules_refuse_is_refused_with_their_words() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), |body| body.root.sequencer = None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert_eq!(current(&alice).body.version, before);
}

#[tokio::test]
async fn a_version_that_arms_is_held_for_the_owner_and_marks_nothing() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_carol)).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
    assert!(answer["pending"].is_string(), "{answer}");
    assert_eq!(current(&alice).body.version, before, "no version is made");
    assert_eq!(alice.sequencer_keys.signed(), 0, "nothing is marked");
    let held = pending_root::waiting(&alice.node).unwrap();
    assert_eq!(held.len(), 1);
    let desk = held[0].as_ref_for_desk();
    assert_eq!(
        desk.kind,
        agency_proto::root_change::RootChangeKind::UnitChange
    );
    assert_eq!(desk.member, id("scout"));
    assert_eq!(desk.unit, Some(id("dev")));
    assert_eq!(desk.after, Some(before));
    assert!(
        desk.changes.iter().any(|line| line.contains("carol")),
        "{:?}",
        desk.changes
    );
}

/// `/api/me` gives the lines of a held version with their fields while the org is as it was when the version came, and
/// the node's sentences alone once it moved on.
#[tokio::test]
async fn the_owner_reads_the_lines_of_a_held_version_as_fields_too() {
    let alice = delegated(5).await;
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_carol)).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
    let read = || async {
        let (status, me) = body(get(&alice, "/api/me").send().await.unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{me}");
        me["rootChanges"][0].clone()
    };
    let held = read().await;
    assert_eq!(
        held["changes"],
        json!(["add member carol (\"Carol\") to unit dev"])
    );
    assert_eq!(
        held["changeDetails"],
        json!([{ "kind": "added", "about": "member", "id": "carol", "name": "Carol", "place": "Dev",
            "unit": "dev", "saysAll": true }])
    );

    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let moved = read().await;
    assert_eq!(moved["changes"], held["changes"]);
    assert!(moved.get("changeDetails").is_none(), "{moved}");
}

#[tokio::test]
async fn removals_past_the_delegations_limits_are_held() {
    let alice = delegated(5).await;
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), remove_worker)).await;
    assert_eq!(
        status,
        StatusCode::ACCEPTED,
        "no removal is allowed by a delegation of 0: {answer}"
    );
}

#[tokio::test]
async fn the_owner_signs_the_holders_body_as_the_roots_version() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    let doc = signed_by(&alice, &agent_key(), add_carol);
    let (status, _) = send(&alice, &doc).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let ids: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    let run = pending_root::sign_held(&alice.node, &acme(), &ids)
        .await
        .unwrap();
    assert_eq!(run.signed.len(), 1, "{:?}", run.dropped);
    let kept = current(&alice);
    assert_eq!(kept.body.version, before + 1);
    assert_eq!(kept.body, doc.body, "the holder's body, as it was signed");
    assert_eq!(
        kept.signer,
        id("alice"),
        "signed by the root, not by the agent"
    );
    assert!(kept.sequence.is_none() && kept.unit.is_none());
}

#[tokio::test]
async fn a_held_version_is_dropped_once_the_head_moved() {
    let alice = delegated(5).await;
    let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_carol)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let ids: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    let run = pending_root::sign_held(&alice.node, &acme(), &ids)
        .await
        .unwrap();
    assert!(run.signed.is_empty());
    assert_eq!(run.dropped.len(), 1);
    assert!(
        run.dropped[0].1.contains("moved on"),
        "{}",
        run.dropped[0].1
    );
}

#[tokio::test]
async fn the_delegations_own_hourly_limit_is_the_rate() {
    let alice = delegated(1).await;
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (status, _) = send(
        &alice,
        &signed_by(&alice, &agent_key(), |body| {
            set_agents(body, |agents| {
                agents.push(
                    Agent::new(id("worker2"), "Worker 2", Some(id("dev")))
                        .with_added_by(Some(id("scout"))),
                )
            });
        }),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_suspended_agent_key_is_not_marked() {
    let alice = delegated(5).await;
    unit_delegations::suspend(&alice.node, &acme(), &id("dev"), true).unwrap();
    let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

fn add_named(name: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| {
        set_agents(body, |agents| {
            agents
                .push(Agent::new(id(name), name, Some(id("dev"))).with_added_by(Some(id("scout"))))
        })
    }
}

fn remove_named(names: &'static [&'static str]) -> impl FnOnce(&mut OrgDefinition) {
    move |body| {
        set_agents(body, |agents| {
            agents.retain(|one| !names.iter().any(|name| one.id == id(name)))
        });
        let mut retired = body.retired_agents().to_vec();
        retired.extend(names.iter().map(|name| id(name)));
        *body = body.clone().with_retired_agents(retired);
    }
}

#[tokio::test]
async fn a_removal_within_the_limits_is_marked_and_the_hours_count_holds_the_next() {
    let alice = delegated_with(10, 2, 3).await;
    for name in ["w1", "w2", "w3", "w4"] {
        let (status, answer) =
            send(&alice, &signed_by(&alice, &agent_key(), add_named(name))).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), remove_named(&["w1", "w2"])),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "two removals are the version's limit: {answer}"
    );
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), remove_named(&["w3"])),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "three in the hour are its limit: {answer}"
    );
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), remove_named(&["w4"])),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::ACCEPTED,
        "a fourth in the hour is held: {answer}"
    );
}

#[tokio::test]
async fn a_removal_counts_for_the_hour_it_was_marked_in_to_its_last_second() {
    let alice = delegated_with(10, 1, 1).await;
    for name in ["w1", "w2"] {
        let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_named(name))).await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, _) = send(
        &alice,
        &signed_by(&alice, &agent_key(), remove_named(&["w1"])),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    alice.clock.advance(Duration::seconds(60 * 60));
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), remove_named(&["w2"])),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::ACCEPTED,
        "an hour to the second still counts: {answer}"
    );
    alice.clock.advance(Duration::seconds(1));
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), remove_named(&["w2"])),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "an hour and a second does not: {answer}"
    );
}

#[tokio::test]
async fn a_delegation_with_no_limits_is_marked_past_any_rate_and_its_removals_are_never_held() {
    let alice = delegated_without_limits().await;
    let names: Vec<String> = (0..40).map(|n| format!("w{n}")).collect();
    for name in &names {
        let added = |body: &mut OrgDefinition| {
            set_agents(body, |agents| {
                agents.push(
                    Agent::new(id(name), name, Some(id("dev"))).with_added_by(Some(id("scout"))),
                )
            })
        };
        let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), added)).await;
        assert_eq!(status, StatusCode::OK, "{name}: {answer}");
    }
    let removed = |body: &mut OrgDefinition| {
        set_agents(body, |agents| {
            agents.retain(|one| !names.iter().any(|name| one.id == id(name)))
        });
        let mut retired = body.retired_agents().to_vec();
        retired.extend(names.iter().map(|name| id(name)));
        *body = body.clone().with_retired_agents(retired);
    };
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), removed)).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "40 removals in one version, in the hour of 40 versions: {answer}"
    );
    assert!(
        pending_root::waiting(&alice.node).unwrap().is_empty(),
        "nothing is held"
    );
}

#[tokio::test]
async fn a_version_with_more_removals_than_the_delegation_allows_at_once_is_held() {
    let alice = delegated_with(10, 1, 10).await;
    for name in ["w1", "w2"] {
        let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_named(name))).await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), remove_named(&["w1", "w2"])),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
}

#[tokio::test]
async fn the_history_names_the_agent_its_key_and_what_it_was_asked() {
    let alice = delegated(5).await;
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let page = agency_core::audit::org_history_page(
        &alice.node,
        &acme(),
        &agency_core::audit::HistoryQuery::all(None),
    )
    .unwrap();
    let last = page.entries.last().unwrap();
    assert_eq!(
        last.signature,
        Some(agency_core::audit::SignatureCheck::Valid)
    );
    let by = last.signed_by.clone().unwrap();
    assert!(by.contains("agent scout"), "{by}");
    assert!(by.contains("of unit dev"), "{by}");
    assert!(by.contains("asked as \"staffing\""), "{by}");
    assert_eq!(
        last.unit.as_ref().map(ToString::to_string).as_deref(),
        Some("dev")
    );
    assert_eq!(
        last.agent.as_ref().map(ToString::to_string).as_deref(),
        Some("scout")
    );
    assert_eq!(last.note.as_deref(), Some("staffing"));
    assert_eq!(
        last.signer,
        Some(agency_proto::history::HistorySigner {
            key: agency_proto::history::SignerKey::Agent,
            member: None,
            name: Some("Scout".into()),
        })
    );
    let first = &page.entries[0];
    assert!(first.unit.is_none() && first.agent.is_none() && first.note.is_none());
    assert!(
        last.changes.iter().any(|line| line.contains("worker")),
        "{:?}",
        last.changes
    );
}

#[tokio::test]
async fn the_history_lists_only_the_versions_an_agents_key_signed_when_asked() {
    let alice = delegated(5).await;
    for name in ["w1", "w2"] {
        let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_named(name))).await;
        assert_eq!(status, StatusCode::OK);
    }
    let read = |after: u64, limit: usize| {
        let query = agency_core::audit::HistoryQuery {
            after,
            limit,
            is_agents_only: true,
            ..agency_core::audit::HistoryQuery::all(None)
        };
        agency_core::audit::org_history_page(&alice.node, &acme(), &query).unwrap()
    };
    let all = agency_core::audit::org_history(&alice.node, &acme(), None).unwrap();
    let agents = read(0, 100);
    assert_eq!(agents.entries.len(), 2, "{:?}", agents.entries);
    assert!(agents.entries.iter().all(|entry| entry.agent.is_some()));
    assert!(
        all.len() > agents.entries.len(),
        "the owner's versions are left out"
    );
    assert!(!agents.is_cut);
    let first = agents.entries[0].version;
    let cut = read(0, 1);
    assert_eq!((cut.entries.len(), cut.is_cut), (1, true));
    let rest = read(first, 100);
    assert_eq!(rest.entries.len(), 1);
    assert!(rest.entries[0].version > first);
    assert!(read(rest.entries[0].version, 100).entries.is_empty());
}

const ORG_VERSION: &str = "/fed/v1/teams/acme/app/agents/scout/org-version";

#[tokio::test]
async fn the_agent_that_holds_a_delegation_reads_the_newest_version_from_its_own_node() {
    let alice = delegated(5).await;
    grant_in(&alice, "app", 1, "scout");
    let (status, answer) = call(&alice, 1, "GET", ORG_VERSION, &serde_json::Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let served: SignedOrg = serde_json::from_value(answer).unwrap();
    assert_eq!(served, current(&alice));
    let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;
    assert_eq!(status, StatusCode::OK);
    let (_, answer) = call(&alice, 1, "GET", ORG_VERSION, &serde_json::Value::Null).await;
    let served: SignedOrg = serde_json::from_value(answer).unwrap();
    assert_eq!(served.body.version, current(&alice).body.version);
}

#[tokio::test]
async fn an_agent_with_no_delegation_or_no_name_is_not_found() {
    let alice = delegated(5).await;
    grant_in(&alice, "app", 2, "backend");
    let (status, _) = call(
        &alice,
        2,
        "GET",
        "/fed/v1/teams/acme/app/agents/backend/org-version",
        &serde_json::Value::Null,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "an agent holding no delegation"
    );
    let node = &alice.node;
    for name in ["no/such", "nobody"] {
        let result = agency_core::agent_tools::org_version(node, &acme(), name);
        assert!(result.is_err(), "{name}");
    }
    let held = agency_core::agent_tools::org_version(node, &acme(), "scout");
    assert_eq!(held.unwrap(), current(&alice));
}

/// alice's org in units with `dev` and, below it, `qa`, a team on another node that the key of `scout` of `dev` reaches.
async fn with_a_team_below(alice: &Running, node_of_qa: &str) {
    put_org_in_units(
        alice,
        serde_json::json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "alice" },
            { "id": "qa", "label": "QA", "parent": "dev", "team": { "node": node_of_qa } },
        ]),
        serde_json::json!([{ "id": "scout", "label": "Scout", "unit": "dev" }]),
        &[("alice", "top")],
        "top",
    );

    // The root's node signs a version with unit keys only when it has read the nodes of the org's teams (their releases).
    agency_core::peer_about::read_origin(&alice.node, &acme(), node_of_qa)
        .await
        .unwrap();
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let until = agency_proto::clock::format(alice.node.now() + Duration::days(30));
    let (units, agents) = unit_delegations::whole_unit(&current(alice).body, &id("dev"));
    let delegation = agency_proto::agent_unit_keys::AgentDelegation::new(
        id("dev"),
        id("scout"),
        agent_key().public(),
    )
    .with_until(Some(until))
    .with_reach(units, agents, vec![])
    .with_limits(5, 50, 50, 5);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), delegation).unwrap();
}

#[tokio::test]
async fn a_version_an_agents_key_signed_that_takes_a_team_away_is_queued_for_the_node_it_left() {
    let (alice, _) = common::alice().await;
    let bob = common::joined_bob(&alice).await;
    let former = bob.url();
    with_a_team_below(&alice, &former).await;
    for parcel in agency_core::outbox::pending(&alice.node).unwrap() {
        alice.node.store().remove_parcel(&parcel.id).unwrap();
    }
    let before = current(&alice).body.version;
    let (status, answer) = send(
        &alice,
        &signed_by(&alice, &agent_key(), |body| {
            for unit in body.units_mut().iter_mut().filter(|one| one.id == id("qa")) {
                unit.team = None;
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(current(&alice).body.version, before + 1);
    let to: Vec<String> = agency_core::outbox::pending(&alice.node)
        .unwrap()
        .into_iter()
        .map(|parcel| parcel.to)
        .collect();
    assert_eq!(to, vec![former], "the node the team left is told");
}

/// A seat in the agent's unit that its key takes out of the definition has no link left to redeem (`seat_links`): the
/// links end before the version is marked, as they do when the root key removes the seat.
#[tokio::test]
async fn an_agents_key_that_takes_a_seat_out_ends_the_links_made_for_it() {
    let alice = delegated_with(10, 2, 3).await;
    orgs::amend(&alice.node, &acme(), |body| {
        let seat = body.seat_in(Seat::new(id("carol"), "Carol"), Some(id("dev")));
        body.seats.push(seat);
        Ok(())
    })
    .unwrap();
    claims::seat_invite(&alice.node, &acme(), id("carol"), "carol@example.com").unwrap();
    assert_eq!(alice.node.store().claims().unwrap().len(), 1);

    let removal = signed_by(&alice, &agent_key(), |body| {
        body.seats.retain(|one| one.id != id("carol"));
    });
    let (status, answer) = send(&alice, &removal).await;

    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(current(&alice).body.seats.is_empty(), "the seat is out");
    assert!(
        alice.node.store().claims().unwrap().is_empty(),
        "the link made for the seat ended with it"
    );
}

fn break_file(alice: &Running, file: &str) {
    let path = alice.data_dir().join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "{ not a record").unwrap();
}

const SUSPENDED: &str = "suspended-unit-keys.json";
const MARKS: &str = "orgs/acme.unit-marks.json";

#[tokio::test]
async fn a_version_is_not_marked_while_the_suspended_keys_cannot_be_read() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    break_file(&alice, SUSPENDED);

    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;

    assert!(status.is_server_error(), "{status}: {answer}");
    assert_eq!(current(&alice).body.version, before);
    assert_eq!(alice.sequencer_keys.signed(), 0, "nothing is marked");
}

#[tokio::test]
async fn a_version_is_not_marked_while_the_marks_that_count_its_rates_cannot_be_read() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    break_file(&alice, MARKS);

    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_worker)).await;

    assert!(status.is_server_error(), "{status}: {answer}");
    assert_eq!(current(&alice).body.version, before);
    assert_eq!(alice.sequencer_keys.signed(), 0, "nothing is marked");
}

#[tokio::test]
async fn a_version_for_the_owner_is_not_held_while_the_marks_that_count_the_hours_removals_cannot_be_read(
) {
    let alice = delegated(5).await;
    break_file(&alice, MARKS);

    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), add_carol)).await;

    assert!(status.is_server_error(), "{status}: {answer}");
    assert!(
        pending_root::waiting(&alice.node).unwrap().is_empty(),
        "nothing is held"
    );
}

#[tokio::test]
async fn the_owner_signs_no_held_version_of_a_key_suspended_since() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_carol)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let held = pending_root::waiting(&alice.node).unwrap();
    let ids: Vec<String> = held.into_iter().map(|one| one.id).collect();
    unit_delegations::suspend(&alice.node, &acme(), &id("dev"), true).unwrap();

    let run = pending_root::sign_held(&alice.node, &acme(), &ids)
        .await
        .unwrap();

    assert!(run.signed.is_empty());
    let dropped = format!("{:?}", run.dropped);
    assert!(
        dropped.contains("the key of unit dev is suspended"),
        "{dropped}"
    );
    assert_eq!(current(&alice).body.version, before);
}

#[tokio::test]
async fn the_owner_signs_no_held_version_while_the_suspended_keys_cannot_be_read() {
    let alice = delegated(5).await;
    let before = current(&alice).body.version;
    let (status, _) = send(&alice, &signed_by(&alice, &agent_key(), add_carol)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let ids: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    break_file(&alice, SUSPENDED);

    let run = pending_root::sign_held(&alice.node, &acme(), &ids).await;

    assert!(
        run.map_or(true, |run| run.signed.is_empty()),
        "nothing was signed"
    );
    assert_eq!(current(&alice).body.version, before);
}
