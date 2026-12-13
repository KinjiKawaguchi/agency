//! **A key once revoked is never granted again** (agency#2149, part of #2013), over generated sequences of the owner's
//! adds and revokes and of time passing, run on the production `add`, `revoke`, `kept` and `holding`.
//!
//! After every step, for every key a `revoke` has revoked:
//! - the grants still keep its grant, marked revoked, whatever time has passed, its expiry included (`kept`
//!   never prunes it);
//! - it is held by no grant (`holding`), so no call it signs is admitted;
//! - an `add` of it is refused, and the refusal says it was revoked (not only that it is granted already, which an
//!   expiry would end).
//!
//! At the end of each sequence, each revoked key is added once more, past the longest life a grant can have: refused
//! as revoked. Every sequence starts with a key added and revoked, so no case holds for want of a revoke. A key whose
//! grant expired without a revoke may be granted again, and the sequences do so (the same few keys are drawn).
//!
//! Bounds and assumptions: one team, one participant, four keys, up to 24 steps, a step of time up to 400 days. The
//! node's clock is the `now` each function is given; the store, its lock and the stamp of a key's last use
//! (`admission.rs`, which rewrites the grants it is given and drops none) are not run.
use super::*;
use crate::config::{Account, HostedTeam, RuntimeCommand};
use agency_proto::AccountKey;
use proptest::prelude::*;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn config() -> NodeConfig {
    let mut config = NodeConfig::new(
        "https://alice.example",
        "127.0.0.1:4400",
        Account {
            id: id("alice"),
            label: "Alice".into(),
        },
        "scrum",
    );
    config.teams = vec![HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        RuntimeCommand::of(vec!["scrum".into()]),
    )];
    config
}

fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn new(seed: u8, days: u32) -> NewGrant {
    NewGrant {
        org: id("acme"),
        team: id("app"),
        participant: "dev".into(),
        public_key: key(seed),
        days,
        callers: Vec::new(),
    }
}

#[derive(Clone, Debug)]
enum Step {
    Add { seed: u8, days: u32 },
    Revoke { seed: u8 },
    Pass { hours: u32 },
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (1..=4u8, 1..=MAX_DAYS).prop_map(|(seed, days)| Step::Add { seed, days }),
        (1..=4u8).prop_map(|seed| Step::Revoke { seed }),
        (0..=400 * 24u32).prop_map(|hours| Step::Pass { hours }),
    ]
}

/// A sequence that starts with key 1 added and revoked, then any steps.
fn sequence() -> impl Strategy<Value = Vec<Step>> {
    (1..=MAX_DAYS, prop::collection::vec(step(), 0..24)).prop_map(|(days, rest)| {
        [Step::Add { seed: 1, days }, Step::Revoke { seed: 1 }]
            .into_iter()
            .chain(rest)
            .collect()
    })
}

fn is_refused_as_revoked(refused: &Error) -> bool {
    refused.kind == ErrorKind::Conflict && refused.message.contains("never granted again")
}

/// What the property asks of the grants at `now`, for the keys revoked so far.
fn check(
    grants: &[AgentKeyGrant],
    revoked: &BTreeSet<u8>,
    now: OffsetDateTime,
) -> std::result::Result<(), TestCaseError> {
    let still = kept(grants, now);
    for seed in revoked {
        let fingerprint = key(*seed).fingerprint();
        prop_assert!(
            still
                .iter()
                .any(|grant| grant.public_key == key(*seed) && grant.revoked_at.is_some()),
            "the revoked grant of key {seed} is no longer kept"
        );
        prop_assert!(
            !holding(grants, now).contains(&fingerprint),
            "key {seed} is held after its revoke"
        );
        prop_assert!(
            !holding(&still, now).contains(&fingerprint),
            "key {seed} is held after its revoke"
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn a_revoked_key_is_never_granted_again_whatever_comes_after(steps in sequence()) {
        let config = config();
        let mut now = clock::parse("2026-12-03T10:00:00Z").unwrap();
        let mut grants: Vec<AgentKeyGrant> = Vec::new();
        let mut revoked = BTreeSet::new();
        for step in steps {
            match step {
                Step::Add { seed, days } => match add(&config, None, &grants, new(seed, days), now) {
                    Ok((next, _)) => {
                        prop_assert!(!revoked.contains(&seed), "key {seed} was granted again after its revoke");
                        grants = next;
                    }
                    Err(refused) if revoked.contains(&seed) => {
                        prop_assert!(is_refused_as_revoked(&refused), "key {seed}: {}", refused.message);
                    }
                    Err(_) => {}
                },
                Step::Revoke { seed } => {
                    if let Ok((next, grant)) = revoke(&grants, &key(seed).fingerprint(), now) {
                        prop_assert!(grant.revoked_at.is_some(), "a revoke left key {seed} unrevoked");
                        revoked.insert(seed);
                        grants = next;
                    }
                }
                Step::Pass { hours } => now += Duration::hours(i64::from(hours)),
            }
            check(&grants, &revoked, now)?;
        }
        prop_assert!(revoked.contains(&1));
        let past_every_life = now + Duration::days(i64::from(MAX_DAYS) + 1);
        check(&grants, &revoked, past_every_life)?;
        for seed in &revoked {
            let refused = add(&config, None, &grants, new(*seed, 1), past_every_life).unwrap_err();
            prop_assert!(is_refused_as_revoked(&refused), "key {seed}: {}", refused.message);
        }
    }
}
