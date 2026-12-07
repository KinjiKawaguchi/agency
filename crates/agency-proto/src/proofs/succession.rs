use super::*;
use crate::org::{
    root_node_after, verify_root_successor, verify_successor, PendingRoot, Succession,
};
use crate::signed::Sequence;

kani::stub_set!(
    gates,
    stub(std::fmt::format, error_text),
    stub(crate::canonical::canonical_of, canonical),
    stub(Signed::digest, digest),
    stub(PublicKey::verify, crypto),
    stub(OrgDefinition::validate, valid_body),
    stub(crate::org_units::check_shape_change, valid_shape),
);

// Over-approximate delegation validation: even a permitted unit change cannot become Root.
fn permitted_unit(_: &SignedOrg, next: &SignedOrg) -> Result<Id, String> {
    Ok(next.unit.clone().unwrap())
}
fn marked(_: &OrgDefinition, _: &SignedOrg) -> bool {
    true
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
#[kani::stub(crate::unit_keys::check_unmarked, permitted_unit)]
#[kani::stub(crate::unit_keys::is_marked, marked)]
fn unit_authority_is_never_root() {
    let current = document(u64::from(kani::any::<u8>()) + 1, "p", None);
    let tagged: bool = kani::any();
    let next = Signed {
        unit: tagged.then(id),
        sequence: tagged.then(|| Sequence {
            signature: "s".into(),
        }),
        ..document(current.body.version + 1, "u", Some("p".into()))
    };
    let result = verify_successor(&current, &next);
    assert_eq!(result.is_ok(), tagged);
    assert!(!matches!(result, Ok(Succession::Root)));
    assert!(verify_root_successor(&current, &next).is_err());
}

// The chain proof is two harnesses, one for each value of whether the candidate's signer is the account of the current root, so that
// each half has less for the solver to do and they run in jobs of their own. Every other input is as free in each as it is in the whole.
fn check_chain(same_signer: bool) {
    let version: u8 = kani::any();
    let next_version: u16 = kani::any();
    let linked: bool = kani::any();
    let signed_by_current: bool = kani::any();
    let same_org: bool = kani::any();
    let second_candidate_key: bool = kani::any();
    let current = document(u64::from(version) + 1, "p", None);
    let mut next = document(
        u64::from(next_version),
        if signed_by_current { "r" } else { "u" },
        Some(if linked { "p" } else { "q" }.into()),
    );
    next.body.root.public_key = key(second_candidate_key);
    next.signer = Id::parse(if same_signer { "a" } else { "b" }).unwrap();
    next.body.org = Id::parse(if same_org { "a" } else { "b" }).unwrap();
    let result = verify_successor(&current, &next);
    if matches!(result, Ok(Succession::Root)) {
        // Independent of the candidate's proposed root key.
        assert!(signed_by_current);
        assert!(next.verify(crate::Kind::Org, &current.body.root.public_key));
        assert!(same_signer && same_org);
    }
    assert_eq!(
        matches!(result, Ok(Succession::Root)),
        u64::from(next_version) == current.body.version + 1
            && linked
            && signed_by_current
            && same_signer
            && same_org,
    );
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn chain_cannot_skip_a_version_or_signature_link_signed_by_the_account() {
    check_chain(true);
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn chain_cannot_skip_a_version_or_signature_link_signed_by_another() {
    check_chain(false);
}

// The node of the new root is taken from a finish and from nothing else. The current version has a recovery key (the second
// identity) and a start that waits, which names a node or none; the candidate is signed by one of three keys, follows the
// current version or not, has the change of a finish (the start's pending applied, and nothing else) or another, and
// carries a pending of its own naming another node or none. What comes out is the node the start named, exactly when
// `verify_successor` takes the candidate as a finish, and never a node of the candidate's own. The current version is
// fixed (the chain harnesses range over it), and the proof is divided by who signed the candidate, as they divide theirs
// by the signer: one run over all three did not finish in 25 minutes.
/// The inputs a harness pins, so that its run is short: a free one is `None`.
#[derive(Clone, Copy)]
struct Shape {
    is_finish_shaped: Option<bool>,
    carries_a_node_of_its_own: Option<bool>,
}

const FREE: Shape = Shape {
    is_finish_shaped: None,
    carries_a_node_of_its_own: None,
};

fn check_root_node(signature: &str, shape: Shape) {
    let named: bool = kani::any();
    let linked: bool = kani::any();
    let finish_shaped = shape.is_finish_shaped.unwrap_or_else(kani::any);
    let carries_a_node_of_its_own = shape.carries_a_node_of_its_own.unwrap_or_else(kani::any);
    let mut current = document(2, "p", None);
    current.body.root.recovery = Some(key(true));
    let start = PendingRoot::new().with_public_key(Some(key(true)));
    current.body.root.pending = Some(if named { start.with_node("n") } else { start });
    let mut next = document(3, signature, Some("p".into()));
    next.body = OrgDefinition::successor_of(&current, String::new());
    next.body.root.public_key = key(true);
    next.body.root.pending = carries_a_node_of_its_own.then(|| {
        PendingRoot::new()
            .with_public_key(Some(key(true)))
            .with_node("m")
    });
    if !linked {
        next.body.prev = Some("q".into());
    }
    if !finish_shaped {
        next.body.root.sequencer = Some(key(false));
    }
    let node = root_node_after(&current, &next);
    let is_finish = signature == "u" && linked && finish_shaped && !carries_a_node_of_its_own;
    assert_eq!(node.is_some(), named && is_finish);
    assert!(node.as_deref().is_none_or(|node| node == "n"));
    if node.is_some() {
        assert!(matches!(
            verify_successor(&current, &next),
            Ok(Succession::RecoveryFinish)
        ));
    }
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn the_root_node_is_taken_from_a_finish_the_recovery_key_signed_and_the_start_named_it_in() {
    let shape = Shape {
        is_finish_shaped: Some(true),
        carries_a_node_of_its_own: Some(false),
    };
    check_root_node("u", shape);
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn the_root_node_is_never_taken_from_a_version_the_recovery_key_signed_that_is_not_a_finish() {
    let shape = Shape {
        is_finish_shaped: Some(false),
        carries_a_node_of_its_own: Some(false),
    };
    check_root_node("u", shape);
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn the_root_node_is_never_taken_from_a_version_that_carries_a_node_of_its_own_and_is_not_a_finish()
{
    let shape = Shape {
        is_finish_shaped: Some(false),
        carries_a_node_of_its_own: Some(true),
    };
    check_root_node("u", shape);
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn the_root_node_is_never_taken_from_a_finish_that_carries_a_node_of_its_own() {
    let shape = Shape {
        is_finish_shaped: Some(true),
        carries_a_node_of_its_own: Some(true),
    };
    check_root_node("u", shape);
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn the_root_node_is_never_taken_from_a_version_the_root_key_signed() {
    check_root_node("r", FREE);
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn the_root_node_is_never_taken_from_a_finish_a_stranger_signed() {
    let shape = Shape {
        is_finish_shaped: Some(true),
        carries_a_node_of_its_own: Some(false),
    };
    check_root_node("x", shape);
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(gates)]
fn the_root_node_is_never_taken_from_a_version_no_current_key_signed() {
    check_root_node("x", FREE);
}
