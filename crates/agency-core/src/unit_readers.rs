//! How a node reads versions a unit's key signed (agency#684): what `receive` checks of one before its locks, and
//! which version an invite's read answers.
use crate::node::Node;
use crate::Result;
use agency_proto::agent_unit_keys::delegation_of;
use agency_proto::org::SignedOrg;
use agency_proto::Id;

/// Whether a unit's key of `current` signed `doc`, a person's or an agent's, and the sequencer key of `current` marked it:
/// before the lock, so that a delegation's key alone, without the root's node, never makes this node wait for its write
/// lock. What the key may change is checked with the rest of the version.
pub(crate) fn is_by_unit_key(current: &SignedOrg, doc: &SignedOrg) -> bool {
    let Some(unit) = &doc.unit else {
        return false;
    };
    is_by_persons_key(current, doc, unit) || is_by_agents_key(current, doc, unit)
}

fn is_by_persons_key(current: &SignedOrg, doc: &SignedOrg, unit: &Id) -> bool {
    current
        .body
        .root
        .delegations
        .iter()
        .find(|one| &one.unit == unit)
        .is_some_and(|one| {
            doc.signer == one.account
                && doc.verify_unit(&one.public_key)
                && agency_proto::unit_keys::is_marked(&current.body, doc)
        })
}

fn is_by_agents_key(current: &SignedOrg, doc: &SignedOrg, unit: &Id) -> bool {
    delegation_of(&current.body, unit).is_some_and(|one| {
        doc.signer == one.agent
            && doc.verify_agent_unit(&one.public_key)
            && agency_proto::unit_keys::is_marked(&current.body, doc)
    })
}

/// For an invite: the newest version the root key signed, which the joiner checks against the link's fingerprint
/// before it says anything. A version a unit's key signed proves nothing about the root key, and the joiner takes
/// the versions after it once it is a member (agency#684).
pub(crate) fn last_by_root(node: &Node, latest: SignedOrg) -> Result<SignedOrg> {
    let org = latest.body.org.clone();
    let mut version = latest.body.version;
    let mut doc = latest.clone();
    while doc.unit.is_some() && version > 1 {
        version -= 1;
        match node.store().load_org_version(&org, version)? {
            Some(before) => doc = before,
            None => return Ok(latest),
        }
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::agent_unit_keys::AgentDelegation;
    use agency_proto::org::{OrgDefinition, Root};
    use agency_proto::signed::Kind;
    use agency_proto::unit_keys::mark;
    use agency_proto::{AccountKey, Signed};

    fn id(text: &str) -> Id {
        Id::try_from(text.to_owned()).unwrap()
    }

    fn key(seed: u8) -> AccountKey {
        AccountKey::from_seed([seed; 32])
    }

    /// An org whose unit `ops` is delegated to the agent `scout`'s key (seed 3), with the sequencer key of seed 2.
    fn current() -> SignedOrg {
        let mut root = Root::new(id("alice"), key(1).public());
        root.sequencer = Some(key(2).public());
        root.agent_delegations = vec![AgentDelegation::new(
            id("ops"),
            id("scout"),
            key(3).public(),
        )];
        let body = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-12-01T00:00:00Z".into(),
        );
        Signed::sign(Kind::Org, body, id("alice"), &key(1)).unwrap()
    }

    /// The next version, signed as `signer` with `signing_key` for `unit`, and marked by `sequencer` if it is given.
    fn next(
        signer: &str,
        signing_key: &AccountKey,
        unit: &str,
        sequencer: Option<&AccountKey>,
    ) -> SignedOrg {
        let body = OrgDefinition::successor_of(&current(), "2026-12-01T01:00:00Z".into());
        let doc = Signed::sign_agent_unit(body, id(unit), id(signer), None, signing_key).unwrap();
        sequencer.map_or(doc.clone(), |sequencer| mark(doc, sequencer))
    }

    #[test]
    fn a_version_of_an_agents_key_that_is_marked_is_read_before_the_lock() {
        assert!(is_by_unit_key(
            &current(),
            &next("scout", &key(3), "ops", Some(&key(2)))
        ));
    }

    #[test]
    fn a_version_that_is_not_the_delegations_signer_key_mark_or_unit_is_not() {
        let held = current();
        let by = |doc: SignedOrg| is_by_unit_key(&held, &doc);
        assert!(
            !by(next("mallory", &key(3), "ops", Some(&key(2)))),
            "another signer"
        );
        assert!(
            !by(next("scout", &key(4), "ops", Some(&key(2)))),
            "another key"
        );
        assert!(!by(next("scout", &key(3), "ops", None)), "no mark");
        assert!(
            !by(next("scout", &key(3), "ops", Some(&key(4)))),
            "another sequencer's mark"
        );
        assert!(
            !by(next("scout", &key(3), "dev", Some(&key(2)))),
            "a unit it does not hold"
        );
    }
}
