//! Builders of the vectors of org definitions: a root's rotation and recovery, a plan, seats, a hosted member and
//! what an org measures.
#![allow(dead_code)]
use super::*;

/// Test vectors: canonical JSON and signatures of fixed bodies with keys from fixed seeds: the account key (seed 7) signs
/// the org definition and the first device change, the device key (seed 9) signs the envelope and a comment, and a
/// P-256 device key signs the same comment and two device changes. Another implementation
/// must produce the same values.
/// An org moved to a new root key (seed `0d…`): version 2 names it and is signed by the old root, and
/// version 3 is signed by the new one.
pub fn root_rotation(old: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let new = AccountKey::from_seed([0x0d; 32]);
    let mut naming = OrgDefinition::successor_of(org, AT.into());
    naming.root.public_key = new.public();
    let naming = Signed::sign(Kind::Org, naming, id("alice"), old).unwrap();
    assert!(verify_successor(org, &naming).is_ok());
    let mut after = OrgDefinition::successor_of(&naming, AT.into());
    after.label = "Acme Inc".into();
    let after = Signed::sign(Kind::Org, after, id("alice"), &new).unwrap();
    assert!(verify_successor(&naming, &after).is_ok());
    let by_old = Signed::sign(Kind::Org, after.body.clone(), id("alice"), old).unwrap();
    assert!(
        verify_successor(&naming, &by_old).is_err(),
        "the old root signs no later version"
    );
    let signed = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "digest": doc.digest() });
    serde_json::json!({
        "newSeed": "0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d",
        "newPublicKey": new.public().encoded(),
        "namingTheNewRoot": signed(&naming),
        "signedByTheNewRoot": signed(&after),
    })
}

/// An org given a recovery key (seed `0e…`), then recovered to a new root key (seed `0f…`): the root adds
/// the recovery key, the recovery key starts the recovery and, after the wait, finishes it; the root may
/// instead cancel the start by signing any version. Then the recovery key replaces itself (seed `10…`)
/// the same way. The refused versions show what neither key may sign.
pub fn root_recovery(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let (recovery, new_root, new_recovery) = (
        AccountKey::from_seed([0x0e; 32]),
        AccountKey::from_seed([0x0f; 32]),
        AccountKey::from_seed([0x10; 32]),
    );
    let sign = |body: OrgDefinition, key: &AccountKey| {
        Signed::sign(Kind::Org, body, id("alice"), key).unwrap()
    };
    let next = |doc: &SignedOrg| OrgDefinition::successor_of(doc, AT.into());
    let is = |current: &SignedOrg, doc: &SignedOrg, succession: Succession| {
        assert_eq!(verify_successor(current, doc), Ok(succession));
    };

    let mut body = next(org);
    body.root.recovery = Some(recovery.public());
    let with_recovery = sign(body, root);
    is(org, &with_recovery, Succession::Root);

    let mut body = next(&with_recovery);
    body.root.pending = Some(PendingRoot::new().with_public_key(Some(new_root.public())));
    let start = sign(body, &recovery);
    is(&with_recovery, &start, Succession::RecoveryStart);

    let mut body = next(&start);
    body.root.pending = None;
    let cancel = sign(body, root);
    is(&start, &cancel, Succession::Root);

    let mut body = next(&start);
    body.root.public_key = new_root.public();
    body.root.pending = None;
    let finish = sign(body, &recovery);
    is(&start, &finish, Succession::RecoveryFinish);
    assert!(
        verify_root_successor(&start, &finish).is_err(),
        "an answer from the root's node is never a recovery"
    );
    assert!(verify_root_successor(&start, &cancel).is_ok());
    let mut body = next(&with_recovery);
    body.root.pending = Some(PendingRoot::new());
    let empty_start = sign(body, &recovery);
    for kept_on_a_node in [
        root.public(),
        org.body.people[0].public_key.clone().unwrap(),
    ] {
        let mut body = next(org);
        body.root.recovery = Some(kept_on_a_node);
        assert!(
            body.validate().unwrap_err().contains("recovery key"),
            "a recovery key a node keeps"
        );
    }
    let mut body = next(&with_recovery);
    body.root.pending = Some(PendingRoot::new().with_recovery(Some(root.public())));
    assert!(
        body.validate().is_err(),
        "a new recovery key that is the root key"
    );
    let mut body = next(&with_recovery);
    body.root.pending =
        Some(PendingRoot::new().with_public_key(org.body.people[0].public_key.clone()));
    assert!(
        body.validate().is_err(),
        "a new root key that is an account key"
    );
    assert!(verify_successor(&with_recovery, &empty_start)
        .unwrap_err()
        .contains("names no change"));

    let mut body = next(&finish);
    body.root.pending = Some(PendingRoot::new().with_recovery(Some(new_recovery.public())));
    let replace_start = sign(body, &recovery);
    is(&finish, &replace_start, Succession::RecoveryStart);
    let mut body = next(&replace_start);
    body.root.recovery = Some(new_recovery.public());
    body.root.pending = None;
    let replace_finish = sign(body, &recovery);
    is(&replace_start, &replace_finish, Succession::RecoveryFinish);

    let refused = |current: &SignedOrg, doc: SignedOrg, why: &str| {
        let error = verify_successor(current, &doc).unwrap_err();
        assert!(error.contains(why), "{error}");
        serde_json::json!({ "after": current.body.version, "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "why": error })
    };
    let mut body = next(&with_recovery);
    body.root.pending = Some(PendingRoot::new().with_public_key(Some(new_root.public())));
    body.label = "Taken".into();
    let start_changing_more = refused(
        &with_recovery,
        sign(body, &recovery),
        "changes nothing but the root",
    );
    let mut body = next(&with_recovery);
    body.root.public_key = new_root.public();
    let rotation_without_a_start =
        refused(&with_recovery, sign(body, &recovery), "names no change");
    let mut body = next(&with_recovery);
    body.root.pending = Some(PendingRoot::new().with_public_key(Some(new_root.public())));
    let start_by_root = refused(
        &with_recovery,
        sign(body, root),
        "does not start a recovery",
    );
    let mut body = next(&with_recovery);
    body.root.recovery = Some(new_recovery.public());
    let recovery_by_root = refused(&with_recovery, sign(body, root), "only the recovery key");

    let signed = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "digest": doc.digest() });
    serde_json::json!({
        "recoverySeed": "0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e0e",
        "newRootSeed": "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f",
        "newRecoverySeed": "1010101010101010101010101010101010101010101010101010101010101010",
        "addingTheRecoveryKey": signed(&with_recovery),
        "start": signed(&start),
        "cancel": signed(&cancel),
        "finish": signed(&finish),
        "replacingTheWordsStart": signed(&replace_start),
        "replacingTheWordsFinish": signed(&replace_finish),
        "refused": {
            "startChangingMore": start_changing_more,
            "rotationWithoutAStart": rotation_without_a_start,
            "startSignedByTheRoot": start_by_root,
            "recoveryChangedByTheRoot": recovery_by_root,
        },
    })
}

/// A recovery that names the node of the new root key (agency#3022), on the chain `root_recovery` has: the recovery key
/// (seed `0e…`) is added, a start names the new root key (seed `0f…`) and the node `https://new.example`, and its finish
/// hands that node over, and only that one, to the org's other nodes. A start that names none, a version that is not a
/// finish, and a finish signed by a key of no one hand none over.
pub fn root_recovery_node(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let (recovery, new_root, new_recovery) = (
        AccountKey::from_seed([0x0e; 32]),
        AccountKey::from_seed([0x0f; 32]),
        AccountKey::from_seed([0x10; 32]),
    );
    let sign = |body: OrgDefinition, key: &AccountKey| {
        Signed::sign(Kind::Org, body, id("alice"), key).unwrap()
    };
    let next = |doc: &SignedOrg| OrgDefinition::successor_of(doc, AT.into());
    let is = |current: &SignedOrg, doc: &SignedOrg, succession: Succession| {
        assert_eq!(verify_successor(current, doc), Ok(succession));
    };
    let mut body = next(org);
    body.root.recovery = Some(recovery.public());
    let with_recovery = sign(body, root);
    let naming = |body: &mut OrgDefinition, pending: PendingRoot| {
        body.root.pending = Some(pending.with_node("https://new.example"));
    };

    let mut body = next(&with_recovery);
    naming(
        &mut body,
        PendingRoot::new().with_public_key(Some(new_root.public())),
    );
    let start = sign(body, &recovery);
    is(&with_recovery, &start, Succession::RecoveryStart);
    let mut body = next(&start);
    body.root.public_key = new_root.public();
    body.root.pending = None;
    let finish = sign(body, &recovery);
    is(&start, &finish, Succession::RecoveryFinish);
    let mut body = next(&start);
    body.root.pending = None;
    let cancel = sign(body, root);
    assert_eq!(
        root_node_after(&start, &finish),
        Some("https://new.example".to_owned())
    );
    assert_eq!(root_node_after(&start, &cancel), None);

    let refused = |current: &SignedOrg, doc: SignedOrg, why: &str| {
        let error = verify_successor(current, &doc).unwrap_err();
        assert!(error.contains(why), "{error}");
        serde_json::json!({ "after": current.body.version, "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "why": error })
    };
    let mut body = next(&start);
    body.root.public_key = new_root.public();
    body.root.pending = None;
    let finish_by_a_stranger = refused(
        &start,
        sign(body, &AccountKey::from_seed([0x11; 32])),
        "not signed by the current root key",
    );
    let mut body = next(&with_recovery);
    naming(
        &mut body,
        PendingRoot::new().with_recovery(Some(new_recovery.public())),
    );
    let node_without_a_new_root = refused(&with_recovery, sign(body, &recovery), "no new root key");
    let mut body = next(&with_recovery);
    body.root.pending = Some(
        PendingRoot::new()
            .with_public_key(Some(new_root.public()))
            .with_node("https://new.example/path"),
    );
    let node_that_is_not_an_origin =
        refused(&with_recovery, sign(body, &recovery), "is not an origin");

    let signed = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "digest": doc.digest() });
    serde_json::json!({
        "addingTheRecoveryKey": signed(&with_recovery),
        "start": signed(&start),
        "finish": signed(&finish),
        "cancel": signed(&cancel),
        "refused": {
            "finishSignedByAStranger": finish_by_a_stranger,
            "nodeWithoutANewRoot": node_without_a_new_root,
            "nodeThatIsNotAnOrigin": node_that_is_not_an_origin,
        },
    })
}

/// The next version of `org`, with a plan for its team: how a plan is signed.
pub fn org_with_plan(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(org, AT.into());
    body.teams_mut()[0].plan = Some(TeamPlan {
        aims: vec![],
        allocation: Allocation {
            new_feature: 40,
            improvement: 20,
            maintenance: 20,
            debt: 15,
            incident: 5,
        },
        weekly_budget_usd: 500,
    });
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// The next version of `org`, with a seat and an external party: how they are signed. The seat has no account,
/// key or device; both are answered for by the member `owner`.
pub fn org_with_seats(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(org, AT.into());
    let carol = Seat::new(id("carol"), "Carol (finance)")
        .with_ask_about(vec!["invoices".into(), "budget approval".into()])
        .with_relays(vec![id("owner")]);
    let carol = body.seat_in(carol, Some(id("dev")));
    body.seats.push(carol);
    body.externals.push(External {
        id: id("erin"),
        label: "Erin (outside counsel)".into(),
        ask_about: vec!["contract review".into(), "legal checks".into()],
        relays: vec![id("owner")],
        added_by: None,
    });
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// The next version of `org`, with a member hosted by the root's node: no account key (`publicKey` left out),
/// `hostedBy` "root", its member id as its account, and one device, a P-256 key from a browser.
pub fn org_with_hosted_member(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(org, AT.into());
    let browser = AccountKey::from_seed([0x61; 32]).public();
    let device = Device::new(
        browser.device_id(),
        "Carol's laptop".into(),
        browser,
        Timestamp::parse(AT).unwrap(),
    );
    body.people
        .push(Person::hosted(id("carol"), "Carol", vec![device]));
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    assert!(!canonical_of(&signed.body)
        .unwrap()
        .contains("\"publicKey\":null"));
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// The next version of `org`, in which dan has taken the seat carol: the seat is gone from `seats`, and dan has
/// its id as `formerly` and what to ask about it as `askAbout`.
pub fn org_with_a_claimed_seat(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(org, AT.into());
    let dan = Person::new(
        id("dan"),
        "Dan",
        id("dan"),
        AccountKey::from_seed([4; 32]).public(),
    )
    .with_formerly(vec![id("carol")])
    .with_ask_about(vec!["invoices".into(), "budget approval".into()]);
    let dan = body.person_in(dan, Some(id("dev")));
    body.people.push(dan);
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

pub fn allocation() -> Allocation {
    Allocation {
        new_feature: 40,
        improvement: 20,
        maintenance: 20,
        debt: 15,
        incident: 5,
    }
}

pub fn kpi(raw: &str, label: &str, unit: KpiUnit) -> Kpi {
    Kpi {
        id: id(raw),
        label: label.into(),
        kind: KpiKind::Business,
        unit,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }
}

pub fn aim(epic: &str, kpi: &str) -> Aim {
    Aim {
        epic: epic.into(),
        kpi: id(kpi),
    }
}

/// The next version of `org`, with KPIs and a team plan that aims at one: how what an org measures is signed.
pub fn org_with_outcomes(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(org, AT.into());
    let yen = KpiUnit::Money {
        currency: Currency::parse("JPY").unwrap(),
    };
    let mut activation = kpi("activation", "Activation", KpiUnit::Percent);
    activation.kind = KpiKind::Product;
    let mut lead_time = kpi("lead-time", "Lead time of a feature", KpiUnit::Seconds);
    lead_time.kind = KpiKind::Product;
    lead_time.good_when = GoodWhen::Lower;
    body.kpis = vec![kpi("revenue", "Revenue", yen), activation, lead_time];
    let plan = TeamPlan::new(allocation(), 500).with_aims(vec![aim("app#10", "activation")]);
    body.teams_mut()[0].plan = Some(plan);
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// `org_with_outcomes` with the KPI `activation` marked as shown to the teams whose plans aim at it (`shownToTeams`), and
/// `revenue` left unmarked, which leaves the field out.
pub fn org_with_shared_kpi(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(org, AT.into());
    let yen = KpiUnit::Money {
        currency: Currency::parse("JPY").unwrap(),
    };
    let mut activation = kpi("activation", "Activation", KpiUnit::Percent);
    activation.kind = KpiKind::Product;
    activation.shown_to_teams = true;
    body.kpis = vec![kpi("revenue", "Revenue", yen), activation];
    let plan = TeamPlan::new(allocation(), 500).with_aims(vec![aim("app#10", "activation")]);
    body.teams_mut()[0].plan = Some(plan);
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// The version that moves `org` (version 1: a department, a member in it, and a team in it) to units: exactly the
/// lift of version 1, with the next version, link and time, signed by the root. Its canonical JSON pins the lift's
/// order: the departments, then the teams, each in its order.
pub fn org_moved_to_units(root: &AccountKey, org: &SignedOrg) -> SignedOrg {
    let mut body = agency_proto::org_units::lift(&org.body).unwrap();
    body.version = org.body.version + 1;
    body.prev = Some(org.digest());
    body.at = AT.into();
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    signed
}

/// The move with the agents and the heads it may carry: an agent in the team `app`, which heads it and the org.
pub fn org_moved_with_agents(root: &AccountKey, org: &SignedOrg) -> SignedOrg {
    use agency_proto::org_units::Agent;
    let mut body = agency_proto::org_units::lift(&org.body).unwrap();
    body.version = org.body.version + 1;
    body.prev = Some(org.digest());
    body.at = AT.into();
    body.units_mut()[1].head = Some(id("lead"));
    body = body
        .with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("app")))])
        .with_head(Some(id("lead")));
    body.validate().unwrap();
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    signed
}

/// The version after the move, using every part of a definition in units: a team under a team with a plan, an
/// agent that heads the team and the org, a seat in a unit, and an account that only hosts teams.
pub fn org_in_units(root: &AccountKey, moved: &SignedOrg) -> SignedOrg {
    use agency_proto::org_units::{Agent, MemberKind, OrgUnit};
    let mut body = OrgDefinition::successor_of(moved, AT.into());
    body.units_mut()[1].head = Some(id("lead"));
    body.units_mut().push(
        OrgUnit::new(id("ios"), "iOS")
            .with_parent(Some(id("app")))
            .with_team("https://host.example")
            .with_plan(Some(TeamPlan {
                aims: vec![],
                allocation: allocation(),
                weekly_budget_usd: 200,
            })),
    );
    let host_key = AccountKey::from_seed([0x0b; 32]);
    let mut host = Person::new(id("host"), "Host", id("host"), host_key.public());
    host.kind = Some(MemberKind::Node);
    body.people.push(host);
    let designer = agency_proto::seat::Seat::new(id("designer"), "Designer");
    let designer = body.seat_in(designer, Some(id("app")));
    body.seats.push(designer);
    let body = body
        .with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("dev")))])
        .with_head(Some(id("lead")));
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(moved, &signed).is_ok());
    signed
}

/// The version after `org_in_units` with two KPIs and targets: `app` (a team) aims activation at 41.5 percent by the
/// end of March 2027, and `dev` (no team) aims revenue at 1200000 yen by the end of 2027. A value is a decimal text,
/// so the canonical JSON has one form of it.
pub fn org_with_targets(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    use agency_proto::target::{Target, TargetValue};
    use agency_proto::timestamp::Date;
    let target = |kpi: &str, value: &str, by: &str| {
        Target::new(
            id(kpi),
            TargetValue::parse(value).unwrap(),
            Date::parse(by).unwrap(),
        )
    };
    let mut body = OrgDefinition::successor_of(in_units, AT.into());
    let yen = KpiUnit::Money {
        currency: Currency::parse("JPY").unwrap(),
    };
    let mut activation = kpi("activation", "Activation", KpiUnit::Percent);
    activation.kind = KpiKind::Product;
    body.kpis = vec![kpi("revenue", "Revenue", yen), activation];
    for unit in body.units_mut() {
        if unit.id == id("app") {
            unit.targets = vec![target("activation", "41.5", "2027-03-31")];
        }
        if unit.id == id("dev") {
            unit.targets = vec![target("revenue", "1200000", "2027-12-31")];
        }
    }
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// Both, as vectors.
pub fn org_units_vectors(
    root: &AccountKey,
    org: &SignedOrg,
) -> (serde_json::Value, serde_json::Value) {
    let as_vector = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "digest": doc.digest() });
    let moved = org_moved_to_units(root, org);
    let in_units = org_in_units(root, &moved);
    (as_vector(&moved), as_vector(&in_units))
}

/// Version 2 of `org` with everything a definition with departments can hold: a department under another with a
/// head, a team plan that aims at a KPI, a seat and an external party, and a revoked key. What a move must keep.
pub fn rich_org(root: &AccountKey, org: &SignedOrg) -> SignedOrg {
    use agency_proto::seat::External;
    let mut body = OrgDefinition::successor_of(org, AT.into());
    body.departments_mut().push(Department {
        id: id("mobile"),
        label: "Mobile".into(),
        parent: Some(id("dev")),
        head: Some(id("owner")),
    });
    body.teams_mut()[0].department = Some(id("mobile"));
    body.teams_mut()[0].plan = Some(TeamPlan {
        aims: vec![aim("app#10", "activation")],
        allocation: allocation(),
        weekly_budget_usd: 500,
    });
    body.kpis = vec![kpi("activation", "Activation", KpiUnit::Percent)];
    let designer = agency_proto::seat::Seat::new(id("designer"), "Designer")
        .with_ask_about(vec!["screens".into()])
        .with_relays(vec![id("owner")]);
    let designer = body.seat_in(designer, Some(id("mobile")));
    body.seats.push(designer);
    body.externals.push(External {
        id: id("counsel"),
        label: "Counsel".into(),
        ask_about: vec![],
        relays: vec![id("owner")],
        added_by: None,
    });
    body.revoked
        .push(AccountKey::from_seed([0x0c; 32]).public());
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    signed
}

/// The move of `rich_org`, as a vector: the lift's bytes with a nested department, a plan, a seat, an external
/// party and a revoked key.
pub fn rich_org_moved_to_units(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let rich = rich_org(root, org);
    let moved = org_moved_to_units(root, &rich);
    serde_json::json!({ "before": { "canonical": canonical_of(&rich.body).unwrap(), "signature": rich.signature, "digest": rich.digest() },
                        "moved": { "canonical": canonical_of(&moved.body).unwrap(), "signature": moved.signature, "digest": moved.digest() } })
}

/// The move that carries an agent and the heads: `before` and `moved`, each with its signature, as for the others.
pub fn moved_with_agents_vector(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let moved = org_moved_with_agents(root, org);
    serde_json::json!({ "before": { "canonical": canonical_of(&org.body).unwrap(), "signature": org.signature, "digest": org.digest() },
                        "moved": { "canonical": canonical_of(&moved.body).unwrap(), "signature": moved.signature, "digest": moved.digest() } })
}

/// Two versions every node refuses after the one before them, each with that one: a move to units that also changes
/// the org's label (a move is exactly the lift of the version before), and a version with departments and teams after
/// one in units (an org in units stays in units). Both are signed by the root key, so only the rule of the shapes
/// refuses them.
pub fn refused_shape_changes(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let as_vector = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "digest": doc.digest() });
    let mut renamed = agency_proto::org_units::lift(&org.body).unwrap();
    renamed.version = org.body.version + 1;
    renamed.prev = Some(org.digest());
    renamed.at = AT.into();
    renamed.label = "Acme Inc".into();
    let renamed = Signed::sign(Kind::Org, renamed, id("alice"), root).unwrap();
    assert!(verify_successor(org, &renamed).is_err());

    let moved = org_moved_to_units(root, org);
    let plain = OrgDefinition::new(
        moved.body.org.clone(),
        moved.body.label.clone(),
        moved.body.root.clone(),
        AT.into(),
    );
    let people = moved
        .body
        .people
        .iter()
        .map(|person| plain.person_in(person.clone(), moved.body.unit_of(person)))
        .collect();
    let teams = moved.body.teams().collect();
    let departments = moved.body.groups().collect();
    let mut back = plain
        .with_people(people)
        .with_departments(departments)
        .with_teams(teams);
    back.version = moved.body.version + 1;
    back.prev = Some(moved.digest());
    back.validate().unwrap();
    let back = Signed::sign(Kind::Org, back, id("alice"), root).unwrap();
    assert!(verify_successor(&moved, &back).is_err());

    serde_json::json!({
        "moveThatChangesMore": { "before": as_vector(org), "refused": as_vector(&renamed) },
        "backToDepartments": { "before": as_vector(&moved), "refused": as_vector(&back) },
    })
}

/// The next version of `org`, in which the owner has a phone whose key the hardware keeps, a browser key and a CLI
/// key in a file, each with its custody.
pub fn org_with_device_custody(root: &AccountKey, org: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(org, AT.into());
    let at = || Timestamp::parse(AT).unwrap();
    let devices = [
        (0x71, "Phone", agency_proto::Custody::Hardware),
        (0x72, "Browser", agency_proto::Custody::Browser),
        (0x73, "CLI", agency_proto::Custody::File),
    ]
    .map(|(seed, label, custody)| {
        let key = AccountKey::from_seed([seed; 32]).public();
        Device::new(key.device_id(), label.into(), key, at()).with_custody(custody)
    });
    body.people[0].devices = devices.to_vec();
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(org, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// The version after `in_units`, with a weekly budget for a unit that has no plan: the department `dev` and the team
/// `app` (the team `ios` has its plan's). How a unit's budget is signed.
pub fn org_with_unit_budgets(root: &AccountKey, in_units: &SignedOrg) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(in_units, AT.into());
    body.units_mut()[0].weekly_budget_usd = Some(500);
    body.units_mut()[1].weekly_budget_usd = Some(300);
    body.validate().unwrap();
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    signed
}

/// `org_with_unit_budgets` as a vector, and the version that is refused: the team `ios` has a plan and a budget of its
/// own, so one unit would have two.
pub fn unit_budget_vectors(
    root: &AccountKey,
    in_units: &SignedOrg,
) -> (serde_json::Value, serde_json::Value) {
    let as_vector = |doc: &SignedOrg| serde_json::json!({ "canonical": canonical_of(&doc.body).unwrap(), "signature": doc.signature, "digest": doc.digest() });
    let with_budgets = org_with_unit_budgets(root, in_units);
    let mut two = OrgDefinition::successor_of(in_units, AT.into());
    two.units_mut()[2].weekly_budget_usd = Some(100);
    assert!(
        two.validate().is_err(),
        "a unit with a plan and a budget of its own is invalid"
    );
    let refused = Signed::sign(Kind::Org, two, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &refused).is_err());
    (as_vector(&with_budgets), as_vector(&refused))
}

/// Two versions after `orgInUnits`, each refused: one that adds an agent with the id of an agent it has, and one
/// that adds an agent with the id of a person (`validate`: an id names one person or agent, agency#3945).
pub fn org_with_repeated_party_id(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    use agency_proto::org_units::Agent;
    let refused = |extra: Agent| {
        let reason = format!("{} is the id of more than one", extra.id);
        let mut body = OrgDefinition::successor_of(in_units, AT.into());
        let mut agents = body.agents().to_vec();
        agents.push(extra);
        body = body.with_agents(agents);
        let why = body.validate().unwrap_err();
        assert!(why.starts_with(&reason), "refused for another cause: {why}");
        let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
        let why = verify_successor(in_units, &signed).unwrap_err();
        assert!(why.contains(&reason), "refused for another cause: {why}");
        serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
    };
    serde_json::json!({
        "agentIdRepeated": refused(Agent::new(id("lead"), "Lead again", Some(id("app")))),
        "agentIdIsAPerson": refused(Agent::new(id("owner"), "Owner", Some(id("app")))),
    })
}

/// `orgInUnits` with its team `ios` letting browsers write to its agents (`units[].team.talk`, agency#2736).
pub fn org_with_team_talk(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    use agency_proto::Custody;
    let mut body = OrgDefinition::successor_of(in_units, AT.into());
    for unit in body.units_mut() {
        if unit.id == id("ios") {
            *unit = unit
                .clone()
                .with_talk_custody(Some(vec![Custody::Hardware, Custody::Browser]));
        }
    }
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// `orgInUnits` with its team `ios` naming its owner and its participants (`units[].team.owner` and
/// `units[].team.participants`, agency#4217): the agent `lead` and the member `owner`, by the names its harness knows.
pub fn org_with_team_participants(root: &AccountKey, in_units: &SignedOrg) -> serde_json::Value {
    let mut body = OrgDefinition::successor_of(in_units, AT.into());
    let participants =
        std::collections::BTreeMap::from([(id("lead"), id("lead")), (id("alice"), id("owner"))]);
    for unit in body.units_mut() {
        if unit.id == id("ios") {
            *unit = unit
                .clone()
                .with_parties(Some((id("owner"), participants.clone())));
        }
    }
    let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
    assert!(verify_successor(in_units, &signed).is_ok());
    serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
}

/// Two versions after `orgInUnits`, each signed by the root key, that every node refuses for a team's participants
/// (agency#4217): `ios` names the agent `lead` under two names, and `ios` names `reviewer`, an agent of the team `app`
/// above it, which is that team's and not `ios`'s.
pub fn org_with_refused_team_participants(
    root: &AccountKey,
    in_units: &SignedOrg,
) -> serde_json::Value {
    use agency_proto::org_units::Agent;
    let refused = |participants: &[(&str, &str)], agents: &[Agent], reason: &str| {
        let named: std::collections::BTreeMap<_, _> = participants
            .iter()
            .map(|(name, one)| (id(name), id(one)))
            .collect();
        let mut body = OrgDefinition::successor_of(in_units, AT.into());
        let mut all = body.agents().to_vec();
        all.extend_from_slice(agents);
        body = body.with_agents(all);
        for unit in body.units_mut() {
            if unit.id == id("ios") {
                *unit = unit
                    .clone()
                    .with_parties(Some((id("owner"), named.clone())));
            }
        }
        let why = body.validate().unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        let signed = Signed::sign(Kind::Org, body, id("alice"), root).unwrap();
        let why = verify_successor(in_units, &signed).unwrap_err();
        assert!(why.contains(reason), "refused for another cause: {why}");
        serde_json::json!({ "canonical": canonical_of(&signed.body).unwrap(), "signature": signed.signature, "digest": signed.digest() })
    };
    serde_json::json!({
        "idUnderTwoNames": refused(
            &[("lead", "lead"), ("chief", "lead")],
            &[],
            "it names lead under two participant names",
        ),
        "agentOfAnotherTeam": refused(
            &[("reviewer", "reviewer")],
            &[Agent::new(id("reviewer"), "Reviewer", Some(id("app")))],
            "its participant reviewer is reviewer, which is no party of the org nor an agent within the team's reach",
        ),
    })
}
