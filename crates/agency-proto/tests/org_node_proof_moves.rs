//! What a team takes as its node's proof stays the root's when the team is moved (agency#5153). A runtime reads it from the
//! entry of `nodes[]` that its team's `units[].team.node` names, and an agent's unit key may move a team in its reach to a
//! node that runs a team of the org. Such a version waits for the root's signature when the team would be asked for
//! another proof, or for none; a move between nodes that ask for the same one is taken at once.
mod common;

use agency_proto::client::home_node_origin;
use agency_proto::keys::{AccountKey, PublicKey};
use agency_proto::org::{verify_successor, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_nodes::{NodeProof, NodeProofMode, OrgNode};
use agency_proto::signed::{Kind, Signed};
use common::agent_unit_key_vectors::*;
use common::*;

/// The node of the base's team `ios`.
const HOST: &str = "https://host.example";
const NIGHT: &str = "https://night.example";

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn require(seed: u8) -> Option<NodeProof> {
    Some(NodeProof::new(NodeProofMode::Require, vec![key(seed)]))
}

/// The root's version in which `night` is a team on `NIGHT`, whose teams ask for a proof by key 0xa1, and `HOST`'s teams
/// ask for `host`.
fn rooted(host: Option<NodeProof>) -> SignedOrg {
    rooted_with(require(0xa1), host)
}

/// The root's version in which `night` is a team on `NIGHT`, whose teams ask for `night`, and `HOST`'s teams ask for
/// `host`.
fn rooted_with(night_proof: Option<NodeProof>, host: Option<NodeProof>) -> SignedOrg {
    let base = agent_delegated(&root(), &genesis(&root()));
    let mut body = OrgDefinition::successor_of(&base, AT.into());
    let night = body
        .units_mut()
        .iter_mut()
        .find(|one| one.id == id("night"))
        .unwrap();
    *night = night.clone().with_team(NIGHT);
    let body = body.with_nodes(vec![
        OrgNode::new(NIGHT, "Night").with_proof(night_proof),
        OrgNode::new(HOST, "Host").with_proof(host),
    ]);
    let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(&base, &signed), Ok(Succession::Root));
    signed
}

/// What the runtime of team `team` asks for, as docs/protocol.md says it is read ("Where a runtime takes the proof's
/// setting from").
fn asked(definition: &OrgDefinition, team: &str) -> Option<NodeProof> {
    let placed = definition.teams().find(|one| one.id == id(team))?;
    let origin = home_node_origin(&placed.node)?;
    definition.node(&origin)?.proof.clone()
}

/// The version `scout`'s key signs after `before`, in which `night` runs on `node`.
fn moved(before: &SignedOrg, node: &str) -> SignedOrg {
    agent_signed(before, None, |body| {
        let units = body.units_mut();
        let night = units.iter_mut().find(|one| one.id == id("night")).unwrap();
        night.team.as_mut().unwrap().node = node.into();
    })
}

#[test]
fn an_agents_key_does_not_turn_the_proof_off_by_moving_the_team() {
    let before = rooted(None);
    let next = moved(&before, HOST);
    assert_eq!(asked(&before.body, "night"), require(0xa1));
    assert_eq!(
        asked(&next.body, "night"),
        None,
        "the move takes the proof away"
    );
    let taken = verify_successor(&before, &next);
    assert!(
        taken.is_err(),
        "taken without the root's signature: {taken:?}"
    );
}

#[test]
fn an_agents_key_does_not_change_the_proofs_key_by_moving_the_team() {
    let before = rooted(require(0xa2));
    let next = moved(&before, HOST);
    assert_eq!(asked(&before.body, "night"), require(0xa1));
    assert_eq!(
        asked(&next.body, "night"),
        require(0xa2),
        "the move takes another key"
    );
    let taken = verify_successor(&before, &next);
    assert!(
        taken.is_err(),
        "taken without the root's signature: {taken:?}"
    );
}

#[test]
fn a_move_to_a_node_of_the_same_proof_is_taken() {
    let before = rooted(require(0xa1));
    let next = moved(&before, HOST);
    assert!(verify_successor(&before, &next).is_ok());
}

/// Every pair of proofs on the two nodes, and every place `night` goes: the node it had, the same node written
/// differently, the other node, or no node. The version an agent's key signs is taken at once exactly when the team is
/// asked afterwards what it was asked before, or was asked nothing.
#[test]
fn an_agents_version_is_taken_at_once_exactly_when_the_teams_proof_is_kept() {
    let proofs = [
        None,
        require(0xa1),
        require(0xa2),
        Some(NodeProof::new(NodeProofMode::Warn, vec![key(0xa1)])),
    ];
    let places = [
        Some(NIGHT),
        Some("https://NIGHT.example:443"),
        Some(HOST),
        None,
    ];
    for night in &proofs {
        for host in &proofs {
            let before = rooted_with(night.clone(), host.clone());
            for place in places {
                let next = match place {
                    Some(node) => moved(&before, node),
                    None => agent_signed(&before, None, |body| {
                        let units = body.units_mut();
                        let team = units.iter_mut().find(|one| one.id == id("night")).unwrap();
                        team.team = None;
                    }),
                };
                let was = asked(&before.body, "night");
                let is_kept = was.is_none() || asked(&next.body, "night") == was;
                let taken = verify_successor(&before, &next);
                assert_eq!(
                    taken.is_ok(),
                    is_kept,
                    "night {night:?}, host {host:?}, to {place:?}: {taken:?}"
                );
            }
        }
    }
}
