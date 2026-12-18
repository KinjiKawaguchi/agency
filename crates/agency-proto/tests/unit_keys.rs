//! A unit's own key (agency#684): a version signed by the key of a unit's delegation, and marked by the org's
//! sequencer key, changes only what is below that unit; the delegations follow their own rules; and a finished
//! recovery clears them. Each test breaks one rule of `unit_keys` and expects the version refused.
mod common;

use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::keys::AccountKey;
use agency_proto::org::{verify_successor, OrgDefinition, PendingRoot, SignedOrg, Succession};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::signed::{Kind, Signed};
use agency_proto::unit_keys::{mark, Delegation};
use common::unit_key_vectors::{add_web, delegated, recovery, sequencer, unit_key, unit_signed};
use common::*;

/// A change to a version, named for the test's message.
type Edit = Box<dyn Fn(&mut OrgDefinition)>;

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn base() -> SignedOrg {
    delegated(&root(), &genesis(&root()))
}

fn refused(next: &SignedOrg) -> String {
    verify_successor(&base(), next).unwrap_err()
}

#[test]
fn the_key_of_a_delegated_unit_adds_a_unit_below_it_marked_by_the_sequencer() {
    let next = unit_signed(&base(), add_web);
    assert_eq!(
        verify_successor(&base(), &next),
        Ok(Succession::Unit { unit: id("dev") })
    );
}

#[test]
fn a_version_unmarked_or_marked_by_another_key_is_refused() {
    let signed = unit_signed(&base(), add_web);
    let unmarked = SignedOrg {
        sequence: None,
        note: None,
        ..signed.clone()
    };
    assert!(refused(&unmarked).contains("marked"));
    let by_another = mark(
        SignedOrg {
            sequence: None,
            note: None,
            ..signed
        },
        &AccountKey::from_seed([0x41; 32]),
    );
    assert!(refused(&by_another).contains("marked"));
}

#[test]
fn a_mark_moved_onto_another_version_of_the_same_number_is_refused() {
    let marked = unit_signed(&base(), add_web);
    let other = unit_signed(&base(), |body| {
        body.units_mut()
            .push(OrgUnit::new(id("api"), "API").with_parent(Some(id("dev"))));
    });
    assert_eq!(
        verify_successor(&base(), &other),
        Ok(Succession::Unit { unit: id("dev") }),
        "the other version, with its own mark"
    );
    let moved = SignedOrg {
        sequence: marked.sequence.clone(),
        ..other
    };
    assert!(refused(&moved).contains("marked"), "{}", refused(&moved));
}

#[test]
fn a_version_signed_by_another_key_or_another_account_is_refused() {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    add_web(&mut body);
    let other_key = Signed::sign_unit(
        body.clone(),
        id("dev"),
        id("alice"),
        &AccountKey::from_seed([0x42; 32]),
    )
    .unwrap();
    assert!(refused(&mark(other_key, &sequencer())).contains("not signed by the key"));
    let other_account = Signed::sign_unit(body.clone(), id("dev"), id("bob"), &unit_key()).unwrap();
    assert!(refused(&mark(other_account, &sequencer())).contains("not signed by the key"));
    let other_unit = Signed::sign_unit(body, id("app"), id("alice"), &unit_key()).unwrap();
    assert!(refused(&mark(other_unit, &sequencer())).contains("not delegated"));
}

#[test]
fn a_document_naming_a_unit_or_carrying_a_mark_is_no_root_version() {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    body.label = "Acme Inc".into();
    let by_root = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(&base(), &by_root), Ok(Succession::Root));
    let marked = mark(by_root.clone(), &sequencer());
    assert!(
        verify_successor(&base(), &marked).is_err(),
        "a root version with a mark"
    );
    let named = SignedOrg {
        unit: Some(id("dev")),
        ..by_root
    };
    assert!(
        verify_successor(&base(), &named).is_err(),
        "a root signature under a unit's name"
    );
}

#[test]
fn a_change_outside_the_units_subtree_is_refused() {
    let changes: [(&str, Edit); 9] = [
        (
            "a person moved out",
            Box::new(|body| {
                let owner = body
                    .people
                    .iter()
                    .position(|one| one.id == id("owner"))
                    .unwrap();
                body.people[owner] = body.person_in(body.people[owner].clone(), None);
            }),
        ),
        (
            "an agent moved out",
            Box::new(|body| {
                let agents = body
                    .agents()
                    .iter()
                    .cloned()
                    .map(|agent| Agent::new(agent.id, agent.label, None))
                    .collect();
                *body = body.clone().with_agents(agents);
            }),
        ),
        (
            "the org's label",
            Box::new(|body| body.label = "Acme Inc".into()),
        ),
        (
            "a unit at the top",
            Box::new(|body| body.units_mut().push(OrgUnit::new(id("ops"), "Ops"))),
        ),
        (
            "the unit itself",
            Box::new(|body| body.units_mut()[0].label = "Development".into()),
        ),
        (
            "a team's node",
            Box::new(|body| {
                let ios = body
                    .units_mut()
                    .iter_mut()
                    .find(|one| one.id == id("ios"))
                    .unwrap();
                *ios = ios.clone().with_team("https://elsewhere.example");
            }),
        ),
        (
            "who may write to a team's agents",
            Box::new(|body| {
                let ios = body
                    .units_mut()
                    .iter_mut()
                    .find(|one| one.id == id("ios"))
                    .unwrap();
                *ios = ios.clone().with_talk_custody(Some(vec![
                    agency_proto::Custody::Hardware,
                    agency_proto::Custody::Browser,
                ]));
            }),
        ),
        (
            "who answers for a team",
            Box::new(|body| {
                let ios = body
                    .units_mut()
                    .iter_mut()
                    .find(|one| one.id == id("ios"))
                    .unwrap();
                *ios = ios
                    .clone()
                    .with_parties(Some((id("owner"), Default::default())));
            }),
        ),
        (
            "a team removed",
            Box::new(|body| body.units_mut().retain(|one| one.id != id("ios"))),
        ),
    ];
    for (what, change) in changes {
        let next = unit_signed(&base(), |body| change(body));
        assert!(
            refused(&next).contains("changes only what is below"),
            "{what}: {}",
            refused(&next)
        );
    }
}

/// The root is the root key's alone: each of its fields changed by a unit's key is refused by the line that names the
/// root (`check_unmarked`), before what is below the unit is compared. The Kani harness `proofs/unit_root.rs` holds the
/// same line over every combination of these changes in its bounds.
#[test]
fn a_units_key_changes_nothing_of_the_root() {
    let other = || AccountKey::from_seed([0x48; 32]).public();
    let changes: [(&str, Edit); 8] = [
        (
            "the root's account",
            Box::new(|body| body.root.account = id("owner")),
        ),
        (
            "the root key",
            Box::new(move |body| body.root.public_key = other()),
        ),
        (
            "the recovery key",
            Box::new(move |body| body.root.recovery = Some(other())),
        ),
        (
            "a recovery that waits",
            Box::new(move |body| {
                body.root.pending = Some(PendingRoot::new().with_public_key(Some(other())))
            }),
        ),
        (
            "the sequencer key",
            Box::new(|body| body.root.sequencer = None),
        ),
        (
            "the delegation's quota",
            Box::new(|body| body.root.delegations[0].units = 50),
        ),
        (
            "a delegation taken away",
            Box::new(|body| body.root.delegations = vec![]),
        ),
        (
            "an agent's delegation",
            Box::new(move |body| {
                body.root.agent_delegations =
                    vec![AgentDelegation::new(id("ios"), id("helper"), other())]
            }),
        ),
    ];
    for (what, change) in changes {
        let next = unit_signed(&base(), |body| change(body));
        assert!(
            refused(&next).contains("changes nothing of the root"),
            "{what}: {}",
            refused(&next)
        );
    }
}

#[test]
fn a_team_unit_moves_within_the_subtree_and_not_out_of_it() {
    let within = unit_signed(&base(), |body| {
        add_web(body);
        let ios = body
            .units_mut()
            .iter_mut()
            .find(|one| one.id == id("ios"))
            .unwrap();
        ios.parent = Some(id("web"));
    });
    assert_eq!(
        verify_successor(&base(), &within),
        Ok(Succession::Unit { unit: id("dev") })
    );
    let out = unit_signed(&base(), |body| {
        let ios = body
            .units_mut()
            .iter_mut()
            .find(|one| one.id == id("ios"))
            .unwrap();
        ios.parent = None;
    });
    assert!(refused(&out).contains("changes only what is below"));
}

/// What `unit-set --node` and `org-apply` can write (agency#1168) reaches a unit's key only as far as this rule: the
/// key makes no unit a team and takes no team away, for a unit below it or for itself.
#[test]
fn a_units_key_makes_no_unit_a_team_and_takes_no_team_away() {
    let place = |body: &mut OrgDefinition, unit: &str, node: Option<&str>| {
        let at = body.units().position(|one| one.id == id(unit)).unwrap();
        let one = body.units_mut()[at].clone();
        body.units_mut()[at] = match node {
            Some(node) => one.with_team(node.to_owned()),
            None => one.without_team(),
        };
    };
    let new_team = unit_signed(&base(), |body| {
        add_web(body);
        place(body, "web", Some("https://web.example"));
    });
    assert!(refused(&new_team).contains("changes only what is below"));

    let with_web = unit_signed(&base(), add_web);
    assert_eq!(
        verify_successor(&base(), &with_web),
        Ok(Succession::Unit { unit: id("dev") })
    );
    let given = unit_signed(&with_web, |body| {
        place(body, "web", Some("https://web.example"))
    });
    let error = verify_successor(&with_web, &given).unwrap_err();
    assert!(error.contains("changes only what is below"), "{error}");

    let taken = unit_signed(&base(), |body| place(body, "ios", None));
    assert!(refused(&taken).contains("changes only what is below"));

    let own = unit_signed(&base(), |body| {
        place(body, "dev", Some("https://dev.example"))
    });
    assert!(refused(&own).contains("changes only what is below"));
}

#[test]
fn a_unit_below_is_headed_from_within_the_subtree_and_the_quotas_hold() {
    let outsider = unit_signed(&base(), |body| {
        add_web(body);
        body.units_mut().last_mut().unwrap().head = Some(id("host"));
    });
    assert!(refused(&outsider).contains("headed by someone outside"));
    let over = unit_signed(&base(), |body| {
        for n in 0..4 {
            body.units_mut()
                .push(OrgUnit::new(id(&format!("u{n}")), "U").with_parent(Some(id("dev"))));
        }
    });
    assert!(refused(&over).contains("quotas"), "{}", refused(&over));
    let agents = unit_signed(&base(), |body| {
        let mut all = body.agents().to_vec();
        for n in 0..5 {
            all.push(Agent::new(id(&format!("a{n}")), "A", Some(id("dev"))));
        }
        *body = body.clone().with_agents(all);
    });
    assert!(refused(&agents).contains("quotas"), "{}", refused(&agents));
}

#[test]
fn no_unit_signed_version_is_taken_while_a_recovery_waits() {
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    body.root.pending =
        Some(PendingRoot::new().with_public_key(Some(AccountKey::from_seed([0x43; 32]).public())));
    let start = Signed::sign(Kind::Org, body, id("alice"), &recovery()).unwrap();
    assert_eq!(
        verify_successor(&base(), &start),
        Ok(Succession::RecoveryStart)
    );
    let next = unit_signed(&start, add_web);
    let error = verify_successor(&start, &next).unwrap_err();
    assert!(error.contains("while a recovery waits"), "{error}");
}

#[test]
fn a_finished_recovery_clears_the_delegations_and_moves_the_sequencer_key() {
    let new_sequencer = AccountKey::from_seed([0x44; 32]).public();
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    body.root.pending = Some(PendingRoot::new().with_sequencer(Some(new_sequencer.clone())));
    let start = Signed::sign(Kind::Org, body, id("alice"), &recovery()).unwrap();
    let finish = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut body = OrgDefinition::successor_of(&start, AT.into());
        body.root.pending = None;
        body.root.sequencer = Some(new_sequencer.clone());
        body.root.delegations = vec![];
        edit(&mut body);
        Signed::sign(Kind::Org, body, id("alice"), &recovery()).unwrap()
    };
    assert_eq!(
        verify_successor(&start, &finish(&|_| {})),
        Ok(Succession::RecoveryFinish)
    );
    let keeping = finish(&|body| body.root.delegations = base().body.root.delegations.clone());
    assert!(
        verify_successor(&start, &keeping).is_err(),
        "a finish that keeps a delegation"
    );
}

#[test]
fn a_recovery_that_names_no_sequencer_key_leaves_the_org_with_none() {
    let new_root = AccountKey::from_seed([0x47; 32]).public();
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    body.root.pending = Some(PendingRoot::new().with_public_key(Some(new_root.clone())));
    let start = Signed::sign(Kind::Org, body, id("alice"), &recovery()).unwrap();
    let finish = |sequencer: Option<agency_proto::keys::PublicKey>| {
        let mut body = OrgDefinition::successor_of(&start, AT.into());
        body.root.public_key = new_root.clone();
        body.root.pending = None;
        body.root.sequencer = sequencer;
        body.root.delegations = vec![];
        Signed::sign(Kind::Org, body, id("alice"), &recovery()).unwrap()
    };
    assert_eq!(
        verify_successor(&start, &finish(None)),
        Ok(Succession::RecoveryFinish)
    );
    let keeping = finish(Some(sequencer().public()));
    assert!(
        verify_successor(&start, &keeping).is_err(),
        "the old sequencer key stays on the node that was lost with the old root"
    );
}

#[test]
fn the_delegations_keep_their_own_rules() {
    let with = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut body = base().body.clone();
        edit(&mut body);
        body.validate()
    };
    assert_eq!(with(&|_| {}), Ok(()));
    let delegation = |unit: &str, seed: u8| Delegation {
        unit: id(unit),
        account: id("alice"),
        public_key: AccountKey::from_seed([seed; 32]).public(),
        units: 5,
        agents: 5,
    };
    let p256 = {
        use base64::Engine;
        use p256::ecdsa::SigningKey;
        let key = SigningKey::from_slice(&[0x48; 32]).unwrap();
        let point = key.verifying_key().to_sec1_point(false).as_bytes().to_vec();
        agency_proto::keys::PublicKey::try_from(format!(
            "p256:{}",
            base64::engine::general_purpose::STANDARD.encode(point)
        ))
        .unwrap()
    };
    let refusals: [(&str, Edit, &str); 11] = [
        (
            "a P-256 delegation key",
            Box::new(move |body| body.root.delegations[0].public_key = p256.clone()),
            "already",
        ),
        (
            "the sequencer is the root key",
            Box::new(|body| body.root.sequencer = Some(body.root.public_key.clone())),
            "sequencer key is another",
        ),
        (
            "the sequencer is the recovery key",
            Box::new(|body| body.root.sequencer = body.root.recovery.clone()),
            "sequencer key is another",
        ),
        (
            "the sequencer is an account key",
            Box::new(|body| body.root.sequencer = body.people[0].public_key.clone()),
            "sequencer key is another",
        ),
        (
            "the sequencer is a delegation's key",
            Box::new(|body| {
                body.root.sequencer = Some(body.root.delegations[0].public_key.clone())
            }),
            "sequencer key is another",
        ),
        (
            "no sequencer",
            Box::new(|body| body.root.sequencer = None),
            "sequencer",
        ),
        (
            "a unit the org lacks",
            Box::new(move |body| body.root.delegations.push(delegation("ops", 0x45))),
            "no unit",
        ),
        (
            "nested",
            Box::new(move |body| body.root.delegations.push(delegation("app", 0x46))),
            "inside",
        ),
        (
            "a node account",
            Box::new(|body| body.root.delegations[0].account = id("host")),
            "no person",
        ),
        (
            "the root's key",
            Box::new(|body| body.root.delegations[0].public_key = body.root.public_key.clone()),
            "already",
        ),
        (
            "above the org's limits",
            Box::new(|body| body.root.delegations[0].units = 10_000),
            "limits",
        ),
    ];
    for (what, edit, words) in refusals {
        let error = with(&|body| edit(body)).unwrap_err();
        assert!(error.contains(words), "{what}: {error}");
    }
}

/// The root's node checks a unit-signed version for the capabilities it uses (`check_before_signing`), which can
/// refuse nothing while no change a unit's key may make uses a capability the version before did not: every one of
/// them is `unitShape`. A field the allowlist lets through later with a capability of its own fails this, and is then
/// to be checked at the mark.
#[test]
fn no_change_a_units_key_may_make_uses_a_capability_the_version_before_did_not() {
    use agency_proto::about::Capability;
    let before = Capability::used_by(&base().body);
    let changes: [(&str, Edit); 5] = [
        ("a unit added and headed by an agent", Box::new(add_web)),
        (
            "a unit relabelled and given a person as head",
            Box::new(|body| {
                add_web(body);
                let web = body.units_mut().last_mut().unwrap();
                web.label = "Web app".into();
                web.head = None;
            }),
        ),
        (
            "a team unit moved within the subtree",
            Box::new(|body| {
                add_web(body);
                let ios = body
                    .units_mut()
                    .iter_mut()
                    .find(|one| one.id == id("ios"))
                    .unwrap();
                ios.parent = Some(id("web"));
            }),
        ),
        (
            "an agent added and one relabelled",
            Box::new(|body| {
                let mut all = body.agents().to_vec();
                all[0].label = "Lead agent".into();
                all.push(Agent::new(id("helper"), "Helper", Some(id("dev"))));
                *body = body.clone().with_agents(all);
            }),
        ),
        (
            "a unit below removed again",
            Box::new(|body| {
                add_web(body);
                body.units_mut().retain(|one| one.id != id("web"));
            }),
        ),
    ];
    for (name, edit) in changes {
        let next = unit_signed(&base(), edit);
        assert_eq!(
            verify_successor(&base(), &next),
            Ok(Succession::Unit { unit: id("dev") }),
            "{name}: a change the key may make"
        );
        assert_eq!(Capability::used_by(&next.body), before, "{name}");
    }
}

/// A version the root key signs after `prev`, as the root's node would write it.
fn root_signed(prev: &SignedOrg, edit: impl FnOnce(&mut OrgDefinition)) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(prev, "2026-12-02T00:00:00Z".into());
    edit(&mut body);
    Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap()
}

/// A weekly budget is the root's to give: a unit's key adds, changes and takes away none below its unit, whatever
/// field it writes, while the units it adds, moves and removes without one stay as the list says.
#[test]
fn a_units_key_gives_no_weekly_budget_below_its_unit() {
    let budget = |body: &mut OrgDefinition, unit: &str, usd: Option<u32>| {
        let at = body.units().position(|one| one.id == id(unit)).unwrap();
        let one = body.units_mut()[at].clone();
        body.units_mut()[at] = one.with_weekly_budget_usd(usd);
    };
    // The root gives dev its own budget and web, a unit below it, one.
    let with_web = unit_signed(&base(), add_web);
    let given = root_signed(&with_web, |body| {
        budget(body, "dev", Some(500));
        budget(body, "web", Some(300));
    });
    assert_eq!(
        verify_successor(&with_web, &given),
        Ok(Succession::Root),
        "the root gives budgets anywhere: the key's refusals below are what is under test"
    );
    let signed_by_key = |edit: &dyn Fn(&mut OrgDefinition)| {
        let next = unit_signed(&given, |body| edit(body));
        verify_successor(&given, &next)
    };

    let added = signed_by_key(&|body| {
        body.units_mut().push(
            OrgUnit::new(id("api"), "Api")
                .with_parent(Some(id("dev")))
                .with_weekly_budget_usd(Some(900)),
        )
    });
    assert!(
        added.unwrap_err().contains("weekly budget below"),
        "a unit added with a budget"
    );
    let changed = signed_by_key(&|body| budget(body, "web", Some(1000)));
    assert!(
        changed.unwrap_err().contains("weekly budget below"),
        "a budget changed"
    );
    let taken = signed_by_key(&|body| budget(body, "web", None));
    assert!(
        taken.unwrap_err().contains("weekly budget below"),
        "a budget taken away"
    );
    let own = signed_by_key(&|body| budget(body, "dev", Some(900)));
    assert!(
        own.unwrap_err().contains("changes only what is below"),
        "its own unit's, held with the rest"
    );

    // Removing a unit that has a budget takes it away too; a unit that has none is removed as before.
    let removed = signed_by_key(&|body| body.units_mut().retain(|one| one.id != id("web")));
    assert!(
        removed.unwrap_err().contains("weekly budget below"),
        "a unit with a budget removed"
    );
    let without = root_signed(&with_web, |body| budget(body, "dev", Some(500)));
    let next = unit_signed(&without, |body| {
        body.units_mut().retain(|one| one.id != id("web"))
    });
    assert_eq!(
        verify_successor(&without, &next),
        Ok(Succession::Unit { unit: id("dev") }),
        "a unit with none removed"
    );

    // What it may still do: add a unit with none, and relabel one that has a budget.
    for (name, edit) in [
        (
            "a unit added with no budget",
            Box::new(|body: &mut OrgDefinition| {
                body.units_mut()
                    .push(OrgUnit::new(id("api"), "Api").with_parent(Some(id("dev"))))
            }) as Edit,
        ),
        (
            "a unit with a budget relabelled",
            Box::new(|body: &mut OrgDefinition| {
                let at = body.units().position(|one| one.id == id("web")).unwrap();
                body.units_mut()[at].label = "Web app".into();
            }),
        ),
    ] {
        let next = unit_signed(&given, |body| edit(body));
        assert_eq!(
            verify_successor(&given, &next),
            Ok(Succession::Unit { unit: id("dev") }),
            "{name}"
        );
    }
}

/// `base()` with a KPI, a target on `dev` itself, a unit `web` under `dev` that is no team and has a target, and a target
/// on the team `app`: signed by the root key, which alone sets targets.
fn with_targets() -> SignedOrg {
    use agency_proto::outcome::KpiUnit;
    use agency_proto::target::{Target, TargetValue};
    use agency_proto::timestamp::Date;
    let target = |value: &str| {
        Target::new(
            id("activation"),
            TargetValue::parse(value).unwrap(),
            Date::parse("2027-03-31").unwrap(),
        )
    };
    let mut body = OrgDefinition::successor_of(&base(), AT.into());
    body.kpis = vec![common::org_vectors::kpi(
        "activation",
        "Activation",
        KpiUnit::Percent,
    )];
    body.units_mut().push(
        OrgUnit::new(id("web"), "Web")
            .with_parent(Some(id("dev")))
            .with_targets(vec![target("40")]),
    );
    let app = body
        .units_mut()
        .iter()
        .position(|one| one.id == id("app"))
        .unwrap();
    body.units_mut()[app].targets = vec![target("41.5")];
    let dev = body
        .units_mut()
        .iter()
        .position(|one| one.id == id("dev"))
        .unwrap();
    body.units_mut()[dev].targets = vec![target("30")];
    let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(&base(), &signed), Ok(Succession::Root));
    signed
}

#[test]
fn a_units_key_changes_no_target_and_removes_no_unit_that_has_one() {
    let before = with_targets();
    let at =
        |body: &OrgDefinition, unit: &str| body.units().position(|one| one.id == id(unit)).unwrap();
    let changes: [(&str, Edit); 6] = [
        (
            "a target's value on a unit that is no team",
            Box::new(move |body| {
                let web = at(body, "web");
                body.units_mut()[web].targets[0].value =
                    agency_proto::target::TargetValue::parse("45").unwrap();
            }),
        ),
        (
            "a unit that has a target removed",
            Box::new(move |body| body.units_mut().retain(|one| one.id != id("web"))),
        ),
        (
            "a target added to a unit below",
            Box::new(move |body| {
                let web = at(body, "web");
                let targets = body.units_mut()[web].targets.clone();
                body.units_mut().push(
                    OrgUnit::new(id("ops"), "Ops")
                        .with_parent(Some(id("dev")))
                        .with_targets(targets),
                );
            }),
        ),
        (
            "a team's target taken out",
            Box::new(move |body| {
                let app = at(body, "app");
                body.units_mut()[app].targets.clear();
            }),
        ),
        (
            "its own unit's target changed",
            Box::new(move |body| {
                let dev = at(body, "dev");
                body.units_mut()[dev].targets[0].value =
                    agency_proto::target::TargetValue::parse("90").unwrap();
            }),
        ),
        (
            "its own unit's target taken out",
            Box::new(move |body| {
                let dev = at(body, "dev");
                body.units_mut()[dev].targets.clear();
            }),
        ),
    ];
    // Its own unit and a team unit below are kept whole by the residual already, as a budget of its own is; the others
    // are the targets' own rule.
    for (what, change) in changes {
        let next = unit_signed(&before, |body| change(body));
        let refusal = verify_successor(&before, &next).unwrap_err();
        let expected = if what.starts_with("a team's") || what.starts_with("its own") {
            "changes only what is below"
        } else {
            "changes no target"
        };
        assert!(refusal.contains(expected), "{what}: {refusal}");
    }
    let relabeled = unit_signed(&before, |body| {
        let web = at(body, "web");
        body.units_mut()[web].label = "Web front".into();
    });
    assert_eq!(
        verify_successor(&before, &relabeled),
        Ok(Succession::Unit { unit: id("dev") }),
        "a unit that has targets is still relabeled by the key, its targets as they were"
    );
}
