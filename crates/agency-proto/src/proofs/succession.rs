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
#[kani::unwind(65)]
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

#[kani::proof]
#[kani::unwind(65)]
#[kani::use_stub_set(gates)]
fn chain_cannot_skip_a_version_or_signature_link() {
    let version: u8 = kani::any();
    let next_version: u16 = kani::any();
    let linked: bool = kani::any();
    let signed: bool = kani::any();
    let current = document(u64::from(version) + 1, "p", None);
    let next = document(
        u64::from(next_version),
        if signed { "r" } else { "u" },
        Some(if linked { "p" } else { "q" }.into()),
    );
    assert_eq!(
        verify_successor(&current, &next).is_ok(),
        u64::from(next_version) == current.body.version + 1 && linked && signed,
    );
}
