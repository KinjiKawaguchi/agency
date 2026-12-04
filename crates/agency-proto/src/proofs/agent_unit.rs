use super::*;
use crate::agent_unit_keys::{AgentDelegation, Arming, Verdict};
use crate::org::{verify_root_successor, verify_successor, Succession};
use crate::signed::Sequence;

kani::stub_set!(
    agent_gates,
    stub(std::fmt::format, error_text),
    stub(crate::canonical::canonical_of, canonical),
    stub(Signed::digest, digest),
    stub(PublicKey::verify, crypto),
    stub(OrgDefinition::validate, valid_body),
    stub(crate::org_units::check_shape_change, valid_shape),
    stub(crate::unit_keys::check_unmarked, not_a_persons_unit),
);

// Every version the harnesses build names a unit that is delegated to an agent, so the rule of a person's key never
// takes it. The path is cut instead of being explored: it reads the subtree of the unit through hash sets, which the
// verifier cannot bound.
fn not_a_persons_unit(_: &SignedOrg, _: &SignedOrg) -> Result<Id, String> {
    kani::assume(false);
    unreachable!()
}

// Over-approximate the check of the difference: even a version it permits cannot become Root.
fn permitted_agent_unit(_: &SignedOrg, next: &SignedOrg) -> Result<Id, String> {
    Ok(next.unit.clone().unwrap())
}
fn marked(_: &OrgDefinition, _: &SignedOrg) -> bool {
    true
}
// The check's answer, whichever it is: the version arms (it adds a person, a device or a delegation) or it does
// not. The answer follows a field of the version (its note, which the harness leaves out or sets), so that every call
// gives the same answer for the same version and the gate is shown to follow it both ways.
fn either_verdict(_: &SignedOrg, next: &SignedOrg) -> Result<(Id, Verdict), String> {
    let mut verdict = Verdict::default();
    if next.note.is_some() {
        verdict.arming.push(Arming::PersonAdded(id()));
    }
    Ok((next.unit.clone().unwrap(), verdict))
}

fn delegated_document(version: u64) -> SignedOrg {
    let mut current = document(version, "p", None);
    current.body.root.agent_delegations = vec![AgentDelegation::new(id(), id(), key(true))];
    current
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(agent_gates)]
#[kani::stub(crate::agent_unit_keys::check_unmarked, permitted_agent_unit)]
#[kani::stub(crate::unit_keys::is_marked, marked)]
fn agent_unit_authority_is_never_root() {
    let current = delegated_document(u64::from(kani::any::<u8>()) + 1);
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
    if tagged {
        assert!(matches!(result, Ok(Succession::AgentUnit { .. })));
    }
    assert!(verify_root_successor(&current, &next).is_err());
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::use_stub_set(agent_gates)]
#[kani::stub(crate::agent_unit_keys::verdict, either_verdict)]
#[kani::stub(crate::unit_keys::is_marked, marked)]
fn a_version_of_an_agents_key_is_taken_exactly_when_it_does_not_arm() {
    let current = delegated_document(u64::from(kani::any::<u8>()) + 1);
    let arms: bool = kani::any();
    let next = Signed {
        unit: Some(id()),
        sequence: Some(Sequence {
            signature: "s".into(),
        }),
        note: arms.then(|| "n".into()),
        ..document(current.body.version + 1, "u", Some("p".into()))
    };
    assert_eq!(
        crate::agent_unit_keys::check_unmarked(&current, &next).is_err(),
        arms
    );
    assert_eq!(verify_successor(&current, &next).is_err(), arms);
}
