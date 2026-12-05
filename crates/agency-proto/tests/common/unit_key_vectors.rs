//! A unit's own key (agency#684), for the vectors and the tests: the org in units of `org_vectors`, with the unit
//! `dev` delegated to alice's key, and the versions that key signs.
use super::org_vectors::{org_in_units, org_moved_to_units};
use super::*;
use agency_proto::org::{PendingRoot, Succession};
use agency_proto::unit_keys::{mark, Delegation};

/// The org's sequencer key, the key of unit `dev`'s delegation, and the org's recovery key.
pub fn sequencer() -> AccountKey {
    AccountKey::from_seed([0x31; 32])
}

pub fn unit_key() -> AccountKey {
    AccountKey::from_seed([0x32; 32])
}

pub fn recovery() -> AccountKey {
    AccountKey::from_seed([0x33; 32])
}

/// The org in units (units `dev`, the team `app` in it and the team `ios` in `app`, the agent `lead` in `dev`) with a
/// recovery key, the sequencer key and `dev` delegated to alice, at most 5 units and 5 agents below it.
pub fn delegated(root: &AccountKey, org: &SignedOrg) -> SignedOrg {
    let moved = org_moved_to_units(root, org);
    let in_units = org_in_units(root, &moved);
    let mut body = OrgDefinition::successor_of(&in_units, AT.into());
    body.root.recovery = Some(recovery().public());
    body.root.sequencer = Some(sequencer().public());
    body.root.delegations = vec![Delegation {
        unit: id("dev"),
        account: id("alice"),
        public_key: unit_key().public(),
        units: 5,
        agents: 5,
    }];
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert_eq!(verify_successor(&in_units, &signed), Ok(Succession::Root));
    signed
}

/// The version after `delegated` that `edit` makes, signed by `dev`'s key and marked by the sequencer key.
pub fn unit_signed(delegated: &SignedOrg, edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(delegated, AT.into());
    edit(&mut body);
    let signed = Signed::sign_unit(body, id("dev"), id("alice"), &unit_key()).unwrap();
    mark(signed, &sequencer())
}

/// A unit `web` added under `dev`, headed by the agent `lead`: what `dev`'s key may sign.
pub fn add_web(body: &mut OrgDefinition) {
    use agency_proto::org_units::OrgUnit;
    body.units_mut().push(
        OrgUnit::new(id("web"), "Web")
            .with_parent(Some(id("dev")))
            .with_head(Some(id("lead"))),
    );
}

/// The vectors: the delegated version, the version `dev`'s key signed and the sequencer marked, the same version
/// unmarked (refused), and a recovery start that names a new sequencer key.
pub fn unit_keys_vectors(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let as_vector = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signer": doc.signer, "signature": doc.signature, "unit": doc.unit, "sequence": doc.sequence, "digest": doc.digest() });
    let delegated = delegated(root, org);
    let signed = unit_signed(&delegated, add_web);
    assert_eq!(
        verify_successor(&delegated, &signed),
        Ok(Succession::Unit { unit: id("dev") })
    );
    let unmarked = SignedOrg {
        sequence: None,
        note: None,
        ..signed.clone()
    };
    assert!(verify_successor(&delegated, &unmarked).is_err());
    let mut body = OrgDefinition::successor_of(&delegated, AT.into());
    body.root.pending = Some(PendingRoot {
        public_key: None,
        recovery: None,
        sequencer: Some(AccountKey::from_seed([0x34; 32]).public()),
    });
    let start = Signed::sign(Kind::Org, body, id("alice"), &recovery()).unwrap();
    assert_eq!(
        verify_successor(&delegated, &start),
        Ok(Succession::RecoveryStart)
    );
    let mut body = OrgDefinition::successor_of(&start, AT.into());
    body.root.pending = None;
    body.root.sequencer = Some(AccountKey::from_seed([0x34; 32]).public());
    body.root.delegations = vec![];
    let finish = Signed::sign(Kind::Org, body, id("alice"), &recovery()).unwrap();
    assert_eq!(
        verify_successor(&start, &finish),
        Ok(Succession::RecoveryFinish)
    );
    serde_json::json!({
        "sequencerPublicKey": sequencer().public().encoded(),
        "unitPublicKey": unit_key().public().encoded(),
        "delegated": as_vector(&delegated),
        "unitSigned": as_vector(&signed),
        "unmarkedRefused": as_vector(&unmarked),
        "recoveryMovesTheSequencer": as_vector(&start),
        "recoveryFinishedClearsTheDelegations": as_vector(&finish),
    })
}
