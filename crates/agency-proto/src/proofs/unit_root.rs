use super::*;
use crate::org::{verify_successor, PendingRoot, Succession};
use crate::signed::Sequence;
use crate::unit_keys::Delegation;

kani::stub_set!(
    unit_gates,
    stub(std::fmt::format, error_text),
    stub(crate::canonical::canonical_of, canonical),
    stub(Signed::digest, digest),
    stub(PublicKey::verify, crypto),
    stub(OrgDefinition::validate, valid_body),
    stub(crate::org_units::check_shape_change, valid_shape),
    stub(crate::unit_keys::is_marked, marked),
    stub(
        crate::unit_keys::check_subtree_change,
        either_subtree_answer
    ),
);

// The check of what changed below the unit, over-approximated: it takes or refuses, whichever the verifier picks. It
// reads the unit's subtree through hash sets whose keys the verifier takes as any value, and a run of it on one fixed
// version did not finish in ten minutes. A version that changes the root is refused before it, whatever it answers.
fn either_subtree_answer(
    _: &OrgDefinition,
    _: &OrgDefinition,
    _: &Id,
    _: &Delegation,
) -> Result<(), String> {
    if kani::any() {
        Ok(())
    } else {
        Err(String::new())
    }
}

fn marked(_: &OrgDefinition, _: &SignedOrg) -> bool {
    true
}

// The current version: the root holds key one and the sequencer key one, and unit `a` is delegated to account `a`
// under key two, the key that signs the candidate.
fn delegated_document(version: u64) -> SignedOrg {
    let mut current = document(version, "p", None);
    current.body.root.sequencer = Some(key(false));
    current.body.root.delegations = vec![Delegation {
        unit: id(),
        account: id(),
        public_key: key(true),
        units: 1,
        agents: 1,
    }];
    current
}

// A version signed by the key of a unit, through the production rule of a person's unit key (`check_unmarked`, with
// the check below the unit over-approximated), which changes any of the root's fields, each independently, is refused;
// one that changes none of them is refused only if the check below the unit refuses it, and is otherwise taken as
// `Unit`, never `Root`. Six fields of `Root` are each changed by one input: the account, the root key, the recovery
// key, a pending recovery, the sequencer key and the delegations. The agents' delegations are left out: comparing their
// lists of ids took the run past fifteen minutes, and `tests/unit_keys.rs` changes them through the same line.
#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(unit_gates)]
fn a_units_key_changes_no_field_of_the_root() {
    let current = delegated_document(u64::from(kani::any::<u8>()) + 1);
    let changes: [bool; 6] = kani::any();
    let mut body = current.body.clone();
    body.version += 1;
    body.prev = Some("p".into());
    let root = &mut body.root;
    if changes[0] {
        root.account = Id::parse("b").unwrap();
    }
    if changes[1] {
        root.public_key = key(true);
    }
    if changes[2] {
        root.recovery = Some(key(true));
    }
    if changes[3] {
        root.pending = Some(PendingRoot {
            public_key: Some(key(true)),
            recovery: None,
            sequencer: None,
        });
    }
    if changes[4] {
        root.sequencer = None;
    }
    if changes[5] {
        root.delegations = vec![];
    }
    let next = Signed {
        body,
        signer: id(),
        signature: "u".into(),
        unit: Some(id()),
        sequence: Some(Sequence {
            signature: "s".into(),
        }),
        note: None,
    };
    let is_changed = changes.iter().any(|change| *change);
    let result = verify_successor(&current, &next);
    kani::cover!(!is_changed && result.is_ok());
    kani::cover!(!is_changed && result.is_err());
    if is_changed {
        assert!(result.is_err());
    }
    if result.is_ok() {
        assert!(matches!(result, Ok(Succession::Unit { .. })));
    }
}
