//! A team's node tells its owner's home node, in the view's answer, that the owner may write to its agents and which key
//! custodies it takes messages from (`talk.custody`), so that a client says before anyone writes whether a device can
//! (RED-77). A wrong setting takes none, and a reader who is not the owner is told neither.
mod common;

use agency_adapters::peers::read_headers;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::outbox::deliver_due;
use agency_core::read_auth::sign_read;
use agency_core::views::refresh;
use agency_proto::view::FederatedView;
use agency_proto::Custody;
use common::{alice, id, joined, joined_bob, memory_runtime, node, Running};
use reqwest::Client;

/// Alice's node, and bob's, which runs `web` for her with `custody` as its `talk.custody` (none: the default).
async fn web_on_bob(custody: Option<Vec<Custody>>) -> (Running, Running) {
    let (alice, _) = alice().await;
    let (runtime, _) = memory_runtime();
    let bob = joined(&alice, node("bob", runtime).await).await;
    bob.node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            let team = HostedTeam::new(id("acme"), id("web"), id("alice"), command);
            config.teams.push(match custody {
                Some(custody) => team.with_talk_custody(custody),
                None => team,
            })
        })
        .unwrap();
    let web = agency_proto::org::TeamPlace::new(id("web"), "Web", bob.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), web).unwrap();
    deliver_due(&alice.node).await.unwrap();
    (alice, bob)
}

async fn kept(alice: &Running) -> agency_core::views::Replica {
    refresh(&alice.node).await.unwrap();
    alice
        .node
        .store()
        .load_replica(&id("acme"), &id("web"))
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn the_owners_home_node_learns_that_the_team_takes_hardware_keys_only_by_default() {
    let (alice, _bob) = web_on_bob(None).await;
    let replica = kept(&alice).await;
    assert!(replica.error.is_none(), "{replica:?}");
    assert!(replica.may_message);
    assert_eq!(replica.takes_custody, [Custody::Hardware]);
}

/// A team's node says what the definition lets write, never its own `talk` (agency#2824): one that lets browsers write,
/// or a wrong one, says the default.
#[tokio::test]
async fn a_teams_own_talk_setting_is_not_what_it_says_it_takes() {
    for own in [
        vec![Custody::Hardware, Custody::Browser],
        vec![Custody::File],
    ] {
        let (alice, _bob) = web_on_bob(Some(own.clone())).await;
        let replica = kept(&alice).await;
        assert!(replica.may_message, "{own:?}");
        assert_eq!(replica.takes_custody, [Custody::Hardware], "{own:?}");
    }
}

#[tokio::test]
async fn a_reader_who_is_not_the_owner_is_told_neither() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let path = "/fed/v1/teams/acme/app/view";
    let auth = sign_read(bob.node.key(), &id("bob"), "GET", path, bob.node.now());
    let mut request = Client::new().get(format!("{}{path}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let answer: FederatedView = request.send().await.unwrap().json().await.unwrap();
    assert!(!answer.may_message);
    assert!(answer.takes_custody.is_empty());
}

/// The org's setting is what the team's node says it takes, whatever its own `talk` says (agency#2736): bob's node,
/// which says nothing, tells alice's that browsers may write once the org lets them.
#[tokio::test]
async fn the_team_says_the_custodies_the_orgs_definition_sets() {
    let (alice, bob) = web_on_bob(None).await;
    // The move to units and the setting each need every node of the org read: bob's is read here, not left to timing.
    agency_core::peer_about::read_origin(&alice.node, &id("acme"), &bob.url())
        .await
        .unwrap();
    agency_core::units::org_shape(&alice.node, &id("acme")).unwrap();
    alice.root_keys.ask_presence(true);
    let change = agency_core::talk_custody_changes::TalkCustodyChange {
        team: id("web"),
        custody: vec![Custody::Hardware, Custody::Browser],
    };
    agency_core::talk_custody_changes::request(&alice.node, &id("acme"), change).unwrap();
    let held: Vec<String> = agency_core::pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &held)
        .await
        .unwrap();
    deliver_due(&alice.node).await.unwrap();
    let doc = bob.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(
        doc.body.talk_custody(&id("web")),
        Some(vec![Custody::Hardware, Custody::Browser]),
        "bob's node holds the version"
    );
    assert_eq!(
        kept(&alice).await.takes_custody,
        [Custody::Hardware, Custody::Browser]
    );
}
