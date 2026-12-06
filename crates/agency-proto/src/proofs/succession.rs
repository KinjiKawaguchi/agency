use super::*;
use crate::org::{verify_root_successor, verify_successor, Succession};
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
