//! Where a team's node may be: at an address on the public internet. A version that places a team at an origin that
//! spells a local place is refused when the node writes it and when it takes it, unless the node's configuration
//! allows local origins (`federation.allowLocalOrigins`), and always when an agent's unit key signed it.
mod common;

use agency_core::orgs::{add_team, amend, move_team};
use agency_core::unit_delegations;
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::clock::Duration;
use agency_proto::org::OrgDefinition;
use agency_proto::org::TeamPlace;
use agency_proto::Signed;
use common::agent_unit::{acme, agent_key, current};
use common::{alice, body as body_of, id, joined_bob, post, Running};
use proptest::prelude::*;
use reqwest::StatusCode;

const PUBLIC: &str = "https://qa.example.com";

/// `running`'s node refuses local origins from now on (the test nodes are made allowing them).
fn refuse_local_origins(running: &Running) {
    running
        .node
        .update_config(|config| config.federation.allow_local_origins = false)
        .unwrap();
}

fn place(team: &str, node: &str) -> TeamPlace {
    TeamPlace::new(id(team), team, node.to_owned())
}

const LOCAL: [&str; 9] = [
    "http://127.0.0.1:7",
    "http://[::1]:7",
    "https://10.0.0.5",
    "https://192.168.1.20:8443",
    "https://169.254.169.254",
    "https://0.0.0.0",
    "https://localhost",
    "https://2130706433",
    "https://[fd00::1]",
];

#[tokio::test]
async fn a_node_writes_no_team_at_a_local_origin_unless_its_configuration_allows_it() {
    let (alice, _) = alice().await;
    refuse_local_origins(&alice);
    let before = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    for origin in LOCAL {
        let refused = add_team(&alice.node, &id("acme"), place("qa", origin)).unwrap_err();
        assert!(
            refused
                .message
                .contains("not an address on the public internet"),
            "{origin}: {}",
            refused.message
        );
    }
    let kept = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body;
    assert_eq!(kept.version, before, "nothing was written");
    add_team(&alice.node, &id("acme"), place("qa", PUBLIC)).unwrap();

    alice
        .node
        .update_config(|config| config.federation.allow_local_origins = true)
        .unwrap();
    for (index, origin) in LOCAL.iter().enumerate() {
        add_team(
            &alice.node,
            &id("acme"),
            place(&format!("l{index}"), origin),
        )
        .unwrap();
    }
}

#[tokio::test]
async fn a_team_left_at_an_origin_it_already_had_does_not_stop_the_org_being_changed() {
    let (alice, _) = alice().await;
    add_team(&alice.node, &id("acme"), place("qa", "http://127.0.0.1:7")).unwrap();
    refuse_local_origins(&alice);
    amend(&alice.node, &id("acme"), |body| {
        body.label = "Acme Inc".into();
        Ok(())
    })
    .unwrap();
    let moved = move_team(
        &alice.node,
        &id("acme"),
        &id("qa"),
        "http://127.0.0.1:8".into(),
    );
    assert!(
        moved.is_err(),
        "a team moved to another local origin is a new one"
    );
    move_team(&alice.node, &id("acme"), &id("qa"), PUBLIC.into()).unwrap();
}

#[tokio::test]
async fn a_node_takes_no_version_that_places_a_team_at_a_local_origin_unless_its_configuration_allows_it(
) {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    refuse_local_origins(&bob);
    let taken = bob
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    add_team(&alice.node, &id("acme"), place("qa", "http://10.1.2.3")).unwrap();
    let version = |running: &Running| {
        running
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version
    };
    assert!(version(&alice) > taken);
    let posted = alice.node.store().load_org(&id("acme")).unwrap().unwrap();

    let refused = agency_core::orgs::receive(&bob.node, posted.clone())
        .await
        .unwrap_err();
    assert!(
        refused
            .message
            .contains("not an address on the public internet"),
        "{}",
        refused.message
    );
    assert_eq!(version(&bob), taken, "bob stayed on the version before");

    bob.node
        .update_config(|config| config.federation.allow_local_origins = true)
        .unwrap();
    agency_core::orgs::receive(&bob.node, posted).await.unwrap();
    assert_eq!(version(&bob), version(&alice));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_team_is_written_exactly_when_its_origin_is_public_or_local_origins_are_allowed(
        address in any::<[u8; 4]>(),
        is_allowed in any::<bool>(),
    ) {
        let origin = format!("https://{}.{}.{}.{}", address[0], address[1], address[2], address[3]);
        let is_public = agency_proto::public_address::is_public(std::net::IpAddr::from(address));
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let written = runtime.block_on(async {
            let (alice, _) = alice().await;
            alice
                .node
                .update_config(|config| config.federation.allow_local_origins = is_allowed)
                .unwrap();
            add_team(&alice.node, &id("acme"), place("qa", &origin)).is_ok()
        });
        prop_assert_eq!(written, is_public || is_allowed, "{}", origin);
    }
}

/// The org of alice's in units, with the team `qa` below the unit `dev` that the agent `scout` holds a key for.
async fn with_a_team_below(alice: &Running, node_of_qa: &str) {
    common::put_org_in_units(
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
    agency_core::peer_about::read_origin(&alice.node, &acme(), node_of_qa)
        .await
        .unwrap();
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let until = agency_proto::clock::format(alice.node.now() + Duration::days(30));
    let (units, agents) = unit_delegations::whole_unit(&current(alice).body, &id("dev"));
    let delegation = AgentDelegation::new(id("dev"), id("scout"), agent_key().public())
        .with_until(Some(until))
        .with_reach(units, agents, vec![])
        .with_limits(5, 50, 50, 5);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), delegation).unwrap();
}

#[tokio::test]
async fn an_agents_key_places_no_team_at_a_local_origin_even_where_local_origins_are_allowed() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    with_a_team_below(&alice, &bob.url()).await;
    assert!(alice.node.config().federation.allow_local_origins);
    let before = current(&alice).body.version;
    let mut body = OrgDefinition::successor_of(&current(&alice), alice.node.now_text());
    for unit in body.units_mut().iter_mut().filter(|one| one.id == id("qa")) {
        if let Some(team) = unit.team.as_mut() {
            team.node = "http://127.0.0.1:9".into();
        }
    }
    let doc = Signed::sign_agent_unit(
        body,
        id("dev"),
        id("scout"),
        Some("staffing".into()),
        &agent_key(),
    )
    .unwrap();
    let (status, answer) = body_of(
        post(
            &alice,
            "/fed/v1/orgs/acme/unit-versions",
            &serde_json::to_value(&doc).unwrap(),
        )
        .send()
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("not an address on the public internet"),
        "{answer}"
    );
    assert_eq!(current(&alice).body.version, before, "nothing was marked");
}

#[tokio::test]
async fn a_node_on_the_public_internet_does_not_connect_to_the_node_that_invited_it() {
    let (alice, _) = alice().await;
    let carol = common::node_on_the_public_internet("carol", common::memory_runtime().0).await;
    let link =
        agency_core::invites::invite(&alice.node, &id("acme"), None, agency_proto::Role::Member)
            .unwrap();

    let refused = agency_core::invites::join(&carol.node, &link, |_| true).await;

    // The invite names alice's node at a loopback address: nothing is read from it.
    let said = format!("{:?}", refused.expect_err("the join is refused"));
    assert!(
        said.contains("not an address on the public internet"),
        "{said}"
    );
}

#[tokio::test]
async fn the_first_version_a_node_takes_of_an_org_places_no_team_at_a_local_origin_either() {
    let (alice, _) = alice().await;
    add_team(&alice.node, &id("acme"), place("qa", "http://10.1.2.3")).unwrap();
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let dave = common::node_on_the_public_internet("dave", common::memory_runtime().0).await;
    dave.node
        .update_config(|config| config.trust(id("acme"), doc.body.root.public_key.fingerprint()))
        .unwrap();

    let refused = agency_core::orgs::receive(&dave.node, doc)
        .await
        .unwrap_err();

    assert!(
        refused
            .message
            .contains("not an address on the public internet"),
        "{}",
        refused.message
    );
    assert!(dave.node.store().load_org(&id("acme")).unwrap().is_none());
}
