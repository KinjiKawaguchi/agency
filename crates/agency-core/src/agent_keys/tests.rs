use super::*;
use crate::config::{Account, HostedTeam, RuntimeCommand};
use agency_proto::org::{Person, Root};
use agency_proto::org_units::Agent;
use agency_proto::AccountKey;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn now() -> OffsetDateTime {
    clock::parse("2026-12-03T10:00:00Z").unwrap()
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
    )
    .with_people([("reviewer".to_owned(), id("bob"))].into())];
    config
}

fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn new(seed: u8) -> NewGrant {
    NewGrant {
        org: id("acme"),
        team: id("app"),
        participant: "dev".into(),
        public_key: key(seed),
        days: DEFAULT_DAYS,
        callers: Vec::new(),
    }
}

#[test]
fn a_grant_names_one_participant_of_a_team_this_node_runs_until_its_days_end() {
    let (grants, grant) = add(&config(), None, &[], new(1), now()).unwrap();
    assert_eq!(grants, vec![grant.clone()]);
    assert_eq!(grant.added_at, "2026-12-03T10:00:00Z");
    assert_eq!(grant.expires_at, "2027-03-03T10:00:00Z", "90 days");
    assert_eq!(grant.fingerprint(), key(1).fingerprint());
    assert_eq!(grant.fingerprint().len(), 32);
    assert_eq!(grant.state(now()), GrantState::Active);
    let last_second = now() + Duration::days(90) - Duration::seconds(1);
    assert_eq!(grant.state(last_second), GrantState::Active);
    assert_eq!(grant.state(now() + Duration::days(90)), GrantState::Expired);
}

#[test]
fn a_grant_is_refused_for_another_team_a_reserved_name_a_bad_span_or_a_key_granted_already() {
    let refused = |new: NewGrant, grants: &[AgentKeyGrant]| {
        add(&config(), None, grants, new, now()).unwrap_err().kind
    };
    let other_team = NewGrant {
        team: id("web"),
        ..new(1)
    };
    assert_eq!(refused(other_team, &[]), ErrorKind::NotFound);
    let owner = NewGrant {
        participant: "owner".into(),
        ..new(1)
    };
    assert_eq!(refused(owner, &[]), ErrorKind::BadRequest);
    let member = NewGrant {
        participant: "reviewer".into(),
        ..new(1)
    };
    assert_eq!(
        refused(member, &[]),
        ErrorKind::BadRequest,
        "a member's name"
    );
    let empty = NewGrant {
        participant: String::new(),
        ..new(1)
    };
    assert_eq!(refused(empty, &[]), ErrorKind::BadRequest);
    for days in [0, MAX_DAYS + 1] {
        assert_eq!(
            refused(NewGrant { days, ..new(1) }, &[]),
            ErrorKind::BadRequest,
            "{days} days"
        );
    }
    let longest = add(
        &config(),
        None,
        &[],
        NewGrant {
            days: MAX_DAYS,
            ..new(1)
        },
        now(),
    );
    assert!(longest.is_ok(), "{MAX_DAYS} days is allowed");

    let (grants, _) = add(&config(), None, &[], new(1), now()).unwrap();
    let again = NewGrant {
        participant: "tester".into(),
        ..new(1)
    };
    assert_eq!(refused(again, &grants), ErrorKind::Conflict);
    let (revoked, _) = revoke(&grants, &key(1).fingerprint(), now()).unwrap();
    assert_eq!(
        refused(new(1), &revoked),
        ErrorKind::Conflict,
        "a revoked key is not granted again"
    );
    let (two, _) = add(&config(), None, &grants, new(2), now()).unwrap();
    assert_eq!(two.len(), 2, "one participant may hold more than one key");
}

#[test]
fn a_grant_keeps_the_addresses_it_takes_calls_from_as_written_back_and_refuses_one_that_does_not_parse(
) {
    let (_, grant) = add(
        &config(),
        None,
        &[],
        NewGrant {
            callers: vec![
                "203.0.113.9/24".into(),
                "203.0.113.0/24".into(),
                "2001:db8::1".into(),
            ],
            ..new(1)
        },
        now(),
    )
    .unwrap();
    assert_eq!(grant.callers, ["203.0.113.0/24", "2001:db8::1"]);
    let (_, anywhere) = add(&config(), None, &[], new(2), now()).unwrap();
    assert!(anywhere.callers.is_empty(), "no --from: from anywhere");
    for callers in [
        vec!["work.example".to_owned()],
        (1..=MAX_CALLERS + 1)
            .map(|n| format!("198.51.100.{n}"))
            .collect(),
    ] {
        let refused = add(&config(), None, &[], NewGrant { callers, ..new(1) }, now()).unwrap_err();
        assert_eq!(refused.kind, ErrorKind::BadRequest);
    }
}

#[test]
fn a_p256_key_is_refused() {
    // The curve's generator, a valid point.
    let p256 = PublicKey::try_from(
        "p256:BGsX0fLhLEJH+Lzm5WOkQPJ3A32BLeszoPShOUXYmMKWT+NC4v4af5uO5+tKfA+eFivOM1drMV7Oy7ZAaDe/UfU="
            .to_owned(),
    )
    .unwrap();
    let refused = add(
        &config(),
        None,
        &[],
        NewGrant {
            public_key: p256,
            ..new(1)
        },
        now(),
    );
    assert_eq!(refused.unwrap_err().kind, ErrorKind::BadRequest);
}

#[test]
fn a_grant_is_named_by_a_unique_prefix_of_its_fingerprint() {
    let (one, _) = add(&config(), None, &[], new(1), now()).unwrap();
    let (grants, _) = add(&config(), None, &one, new(2), now()).unwrap();
    let full = key(2).fingerprint();
    assert_eq!(find(&grants, &full).unwrap().public_key, key(2));
    assert_eq!(
        find(&grants, &full[..MIN_PREFIX].to_ascii_uppercase())
            .unwrap()
            .public_key,
        key(2),
        "a prefix, in any case"
    );
    assert_eq!(
        find(&grants, &full[..MIN_PREFIX - 1]).unwrap_err().kind,
        ErrorKind::BadRequest,
        "too short"
    );
    assert_eq!(
        find(&grants, "zzzzzzzz").unwrap_err().kind,
        ErrorKind::BadRequest
    );
    assert_eq!(
        find(&grants, "00000000000000000000000000000000")
            .unwrap_err()
            .kind,
        ErrorKind::NotFound
    );
    let twin = AgentKeyGrant {
        participant: "reviewer".into(),
        ..grants[1].clone()
    };
    let ambiguous = [grants[1].clone(), twin];
    assert_eq!(
        find(&ambiguous, &full[..MIN_PREFIX]).unwrap_err().kind,
        ErrorKind::BadRequest,
        "two grants under one prefix"
    );
}

#[test]
fn a_revoked_grant_stays_past_its_expiry_without_its_last_address_and_its_key_is_never_granted_again(
) {
    let (one, _) = add(&config(), None, &[], new(1), now()).unwrap();
    let (grants, _) = add(&config(), None, &one, new(2), now()).unwrap();
    let used = AgentKeyGrant {
        last_used_at: Some("2026-12-03T10:30:00Z".into()),
        last_caller: Some("203.0.113.7".into()),
        ..grants[0].clone()
    };
    let grants = vec![used, grants[1].clone()];
    let later = now() + Duration::hours(1);
    let (grants, revoked) = revoke(&grants, &key(1).fingerprint(), later).unwrap();
    assert_eq!(revoked.revoked_at.as_deref(), Some("2026-12-03T11:00:00Z"));
    assert_eq!(revoked.state(later), GrantState::Revoked);
    assert_eq!(
        grants[1].state(later),
        GrantState::Active,
        "only the grant named is revoked"
    );
    let (again, same) = revoke(&grants, &key(1).fingerprint(), later + Duration::hours(1)).unwrap();
    assert_eq!(same, revoked, "revoking twice keeps the first time");
    assert_eq!(again, grants);

    let expiry = now() + Duration::days(i64::from(DEFAULT_DAYS));
    assert_eq!(kept(&grants, expiry - Duration::seconds(1)), grants);
    let past = kept(&grants, expiry);
    assert_eq!(
        past.len(),
        1,
        "the expired grant that was never revoked is pruned"
    );
    assert_eq!(
        past[0].fingerprint(),
        key(1).fingerprint(),
        "the revoked one stays"
    );
    assert_eq!(past[0].revoked_at, revoked.revoked_at);
    assert_eq!(
        (
            past[0].last_used_at.as_deref(),
            past[0].last_caller.as_deref()
        ),
        (None, None),
        "past its expiry a revoked grant keeps no address"
    );

    let refused = add(
        &config(),
        None,
        &grants,
        new(1),
        expiry + Duration::days(400),
    )
    .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused.message.contains("never granted again"),
        "{}",
        refused.message
    );
    let (after, _) = add(&config(), None, &grants, new(3), expiry).unwrap();
    assert_eq!(
        after.len(),
        2,
        "a change of the grants prunes the expired one"
    );
}

#[test]
fn a_key_whose_grant_expired_without_a_revoke_may_be_granted_again() {
    let (grants, _) = add(&config(), None, &[], new(1), now()).unwrap();
    let expiry = now() + Duration::days(i64::from(DEFAULT_DAYS));
    let refused = add(
        &config(),
        None,
        &grants,
        new(1),
        expiry - Duration::seconds(1),
    )
    .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "still held");
    let (grants, again) = add(&config(), None, &grants, new(1), expiry).unwrap();
    assert_eq!(grants, vec![again.clone()]);
    assert_eq!(again.state(expiry), GrantState::Active);
}

#[test]
fn a_grant_whose_expiry_does_not_parse_counts_as_expired() {
    let (grants, grant) = add(&config(), None, &[], new(1), now()).unwrap();
    let edited = AgentKeyGrant {
        expires_at: "next year".into(),
        ..grant
    };
    assert_eq!(edited.state(now()), GrantState::Expired);
    assert!(kept(&[edited], now()).is_empty());
    assert_eq!(kept(&grants, now()).len(), 1);
}

#[test]
fn a_name_the_people_map_gives_an_agent_of_the_org_is_granted_a_key_and_a_member_s_or_a_lost_id_is_not(
) {
    let account = key(9);
    let mut definition = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), account.clone()),
        "2026-12-01T00:00:00Z".into(),
    )
    .with_agents(vec![Agent::new(id("planner"), "Planner", None)]);
    definition.people = vec![Person::new(id("bob"), "Bob", id("bob"), account)];
    let mut config = config();
    config.teams = vec![HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        RuntimeCommand::of(vec!["scrum".into()]),
    )
    .with_people(
        [
            ("planner".to_owned(), id("planner")),
            ("reviewer".to_owned(), id("bob")),
            ("ghost".to_owned(), id("ghost")),
        ]
        .into(),
    )];
    let named = |name: &str| NewGrant {
        participant: name.into(),
        ..new(1)
    };
    let (_, grant) = add(&config, Some(&definition), &[], named("planner"), now()).unwrap();
    assert_eq!(
        grant.participant, "planner",
        "an agent of the org, written to by the owner"
    );
    for (name, why) in [
        ("reviewer", "a member of the org"),
        ("ghost", "an id the org lacks"),
    ] {
        let refused = add(&config, Some(&definition), &[], named(name), now()).unwrap_err();
        assert_eq!(refused.kind, ErrorKind::BadRequest, "{why}");
    }
    let unsaid = add(&config, None, &[], named("planner"), now()).unwrap_err();
    assert_eq!(
        unsaid.kind,
        ErrorKind::BadRequest,
        "no definition to say it is an agent"
    );
}

/// A team the org's definition describes takes its names from it: a name the definition gives a member is refused
/// though this node's `people` give it to an agent, and one it gives an agent is granted though this node's do not.
#[test]
fn a_team_the_definition_describes_is_granted_by_the_definitions_names_alone() {
    use agency_proto::org::TeamPlace;
    let account = key(9);
    let flat = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), account.clone()),
        "2026-12-01T00:00:00Z".into(),
    )
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "App",
        "https://alice.example",
    )]);
    let mut definition = agency_proto::org_units::lift(&flat)
        .unwrap()
        .with_agents(vec![Agent::new(id("planner"), "Planner", None)]);
    definition.people = vec![Person::new(id("bob"), "Bob", id("bob"), account)];
    let named = [(id("builder"), id("planner")), (id("planner"), id("bob"))].into();
    let at = definition
        .units()
        .position(|unit| unit.id == id("app"))
        .unwrap();
    definition.units_mut()[at] = definition.units_mut()[at]
        .clone()
        .with_parties(Some((id("bob"), named)));
    let mut config = config();
    config.teams = vec![HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        RuntimeCommand::of(vec!["scrum".into()]),
    )
    .with_people([("planner".to_owned(), id("planner"))].into())];
    let named = |name: &str| NewGrant {
        participant: name.into(),
        ..new(1)
    };
    let refused = add(&config, Some(&definition), &[], named("planner"), now()).unwrap_err();
    assert_eq!(
        refused.kind,
        ErrorKind::BadRequest,
        "the definition gives it to bob"
    );
    let (_, grant) = add(&config, Some(&definition), &[], named("builder"), now()).unwrap();
    assert_eq!(grant.participant, "builder");
}
