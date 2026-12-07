use super::*;
use crate::agent_unit_keys::{is_outside_the_org, AgentDelegation, Arming, Verdict};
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
    stub(crate::unit_keys::check_unmarked, either_persons_answer),
);

// The rule of a person's key, over-approximated: it answers with a unit or a refusal, whichever the verifier picks. The
// versions the harnesses build name a unit that is delegated to an agent, so the production dispatch never sends them
// here; if it did (the dispatch turned off, or reading the delegation from the candidate), the answer is checked
// against the properties instead of being dropped. The rule itself reads the unit's subtree through hash sets, which the
// verifier cannot bound.
fn either_persons_answer(_: &SignedOrg, next: &SignedOrg) -> Result<Id, String> {
    if kani::any() {
        Ok(next.unit.clone().unwrap())
    } else {
        Err(String::new())
    }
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
#[kani::unwind(10)]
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
    kani::cover!(matches!(result, Ok(Succession::AgentUnit { .. })));
    kani::cover!(!tagged && result.is_err());
    assert_eq!(result.is_ok(), tagged);
    assert!(!matches!(result, Ok(Succession::Root)));
    if tagged {
        assert!(matches!(result, Ok(Succession::AgentUnit { .. })));
    }
    assert!(verify_root_successor(&current, &next).is_err());
}

#[kani::proof]
#[kani::unwind(10)]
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
    let result = verify_successor(&current, &next);
    kani::cover!(arms);
    kani::cover!(!arms && result.is_ok());
    assert_eq!(result.is_err(), arms);
}

// The origin of a node written as one letter: `a`, `b` and `c` are origins of their own, and anything else (`x`) is no origin.
// Normalizing an origin is `home_node_origin`'s, checked by its tests and vectors; here the rule reads only whether a node's
// origin is the origin of a team of the version before.
fn origin_of_letter(node: &str) -> Option<String> {
    match node {
        "a" | "b" | "c" => Some(node.to_owned()),
        _ => None,
    }
}

fn letter(choice: u8) -> &'static str {
    match choice {
        0 => "a",
        1 => "b",
        2 => "c",
        _ => "x",
    }
}

#[kani::proof]
#[kani::unwind(5)]
#[kani::stub(crate::client::home_node_origin, origin_of_letter)]
fn a_node_is_in_the_org_exactly_when_its_origin_is_the_origin_of_a_team_of_prev() {
    // The org's nodes are `a` and `b` (the origins of the teams of `prev`); the node is any of `a`, `b`, `c` (an origin no
    // team of `prev` has) and `x` (no origin).
    let node: u8 = kani::any();
    kani::assume(node < 4);
    let org = vec!["a".to_owned(), "b".to_owned()];
    let is_outside = is_outside_the_org(letter(node), &org);
    kani::cover!(is_outside && node == 2);
    kani::cover!(is_outside && node == 3);
    kani::cover!(!is_outside && node == 1);
    assert_eq!(is_outside, node >= 2);
}
