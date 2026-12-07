//! A started recovery of `acme` on alice's node, and the note of when the node took its start.
use super::{id, Running};
use agency_core::{orgs, recovery};
use agency_proto::org::{PendingRoot, SignedOrg};
use agency_proto::{AccountKey, Kind, OrgDefinition, Signed};

/// Alice's org gets a recovery key, then someone with its words starts a recovery that alice's node takes. Gives the
/// recovery key and the start.
pub async fn started(alice: &Running) -> (AccountKey, SignedOrg) {
    let words = AccountKey::from_seed([0x31; 32]);
    recovery::add(&alice.node, &id("acme"), words.public()).unwrap();
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut body = OrgDefinition::successor_of(&current, alice.node.now_text());
    body.root.pending = Some(PendingRoot {
        public_key: Some(AccountKey::from_seed([0x32; 32]).public()),
        recovery: None,
        sequencer: None,
    });
    let start = Signed::sign(Kind::Org, body, id("alice"), &words).unwrap();
    orgs::receive(&alice.node, start.clone()).await.unwrap();
    (words, start)
}

/// The finish of `start`, signed with the recovery key.
pub fn finish(start: &SignedOrg, words: &AccountKey) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(start, start.body.at.clone());
    body.root.public_key = AccountKey::from_seed([0x32; 32]).public();
    body.root.pending = None;
    Signed::sign(Kind::Org, body, id("alice"), words).unwrap()
}

/// Makes the note of when the node took `start` one it cannot read, and gives where it is and what it holds.
pub fn break_note(alice: &Running, start: &SignedOrg) -> (std::path::PathBuf, &'static str) {
    let name = format!(
        "orgs/acme.history/{:06}.recovery-start.json",
        start.body.version
    );
    let path = alice.data_dir().join(name);
    let broken = "{ not a time";
    std::fs::write(&path, broken).unwrap();
    (path, broken)
}
