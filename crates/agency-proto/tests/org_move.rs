//! Moving an org to units (#674): the version that does it is exactly the lift of the one before, and changes
//! nothing else; it is the root's to sign; a definition in units is followed only by one in units; and a
//! department and a team that share an id are refused, never renamed.
mod common;

use agency_proto::keys::AccountKey;
use agency_proto::org::{
    verify_genesis, verify_successor, Department, PendingRoot, Root, SignedOrg, Succession,
    TeamPlace,
};
use agency_proto::org_units::{lift, Agent, OrgUnit};
use agency_proto::signed::{Kind, Signed};
use agency_proto::OrgDefinition;
use common::org_vectors::{org_in_units, org_moved_to_units, org_moved_with_agents, rich_org};
use common::*;

/// A change made to a move, and what it is.
type Change = (&'static str, Box<dyn FnOnce(&mut OrgDefinition)>);

fn root() -> AccountKey {
    AccountKey::from_seed([7u8; 32])
}

/// The move of `org` with `edit` made to it, signed by `key`.
fn move_with(
    org: &SignedOrg,
    key: &AccountKey,
    edit: impl FnOnce(&mut OrgDefinition),
) -> SignedOrg {
    let mut body = lift(&org.body).unwrap();
    body.version = org.body.version + 1;
    body.prev = Some(org.digest());
    body.at = AT.into();
    edit(&mut body);
    Signed::sign(Kind::Org, body, id("alice"), key).unwrap()
}

#[test]
fn the_move_is_the_lift_of_the_version_before_signed_by_the_root() {
    let org = genesis(&root());
    let moved = org_moved_to_units(&root(), &org);
    assert_eq!(verify_successor(&org, &moved), Ok(Succession::Root));
    let units: Vec<_> = moved.body.units().map(|unit| unit.id.to_string()).collect();
    assert_eq!(units, ["dev", "app"], "the departments, then the teams");
    assert_eq!(
        moved.body.team(&id("app")).unwrap().department,
        Some(id("dev"))
    );
}

#[test]
fn a_move_may_add_agents_and_heads_and_only_those() {
    let org = genesis(&root());
    let moved = org_moved_with_agents(&root(), &org);
    assert_eq!(verify_successor(&org, &moved), Ok(Succession::Root));
    assert_eq!(moved.body.agents().len(), 1);
    assert_eq!(moved.body.head(), Some(&id("lead")));
    let heads: Vec<_> = moved.body.units().filter_map(|unit| unit.head).collect();
    assert_eq!(
        heads,
        [id("owner"), id("lead")],
        "the department keeps its head and the team app is headed by its agent"
    );
    // Whatever else the version carries is the lift's, so a unit that is not the lift's is still refused.
    let extra = move_with(&org, &root(), |body| {
        body.units_mut().push(OrgUnit::new(id("ops"), "Ops"));
        *body = body
            .clone()
            .with_agents(vec![Agent::new(id("lead"), "Lead", None)]);
    });
    assert!(verify_successor(&org, &extra).is_err());
    // A head that is no one of the org is refused by the definition itself, as in any version.
    let mut nobody = lift(&org.body).unwrap();
    nobody.units_mut()[0].head = Some(id("nobody"));
    assert!(nobody.validate().is_err());
}

#[test]
fn a_move_that_changes_anything_else_is_refused() {
    let org = genesis(&root());
    let changes: [Change; 4] = [
        ("a label", Box::new(|body| body.label = "Acme Inc".into())),
        (
            "an agent and a label",
            Box::new(|body| {
                body.label = "Acme Inc".into();
                *body = body
                    .clone()
                    .with_agents(vec![Agent::new(id("lead"), "Lead", None)])
            }),
        ),
        (
            "a revoked key",
            Box::new(|body| body.revoked.push(AccountKey::from_seed([3; 32]).public())),
        ),
        (
            "a unit",
            Box::new(|body| body.units_mut().push(OrgUnit::new(id("ops"), "Ops"))),
        ),
    ];
    for (what, edit) in changes {
        let moved = move_with(&org, &root(), edit);
        let error = verify_successor(&org, &moved).unwrap_err();
        assert!(error.contains("changes nothing else"), "{what}: {error}");
    }
}

#[test]
fn a_department_and_a_team_that_share_an_id_are_refused_not_renamed() {
    let body = genesis(&root()).body.with_teams(vec![TeamPlace::new(
        id("dev"),
        "Dev",
        "https://alice.example",
    )
    .with_department(Some(id("dev")))]);
    let org = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert!(lift(&org.body).unwrap_err().contains("share an id"));
    let mut forced = OrgDefinition::successor_of(&org, AT.into());
    forced.teams_mut()[0].id = id("dev-team");
    let renamed = Signed::sign(Kind::Org, lift(&forced).unwrap(), id("alice"), &root()).unwrap();
    assert!(
        verify_successor(&org, &renamed).is_err(),
        "a lift of another version is no move"
    );
}

#[test]
fn the_recovery_key_does_not_move_an_org() {
    let recovery = AccountKey::from_seed([0x0e; 32]);
    let mut body = genesis(&root()).body;
    body.root = Root::new(id("alice"), root().public()).with_recovery(recovery.public());
    let org = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    let by_recovery = move_with(&org, &recovery, |_| {});
    assert!(verify_successor(&org, &by_recovery).is_err());
    let by_root = move_with(&org, &root(), |_| {});
    assert_eq!(verify_successor(&org, &by_root), Ok(Succession::Root));
}

#[test]
fn a_definition_in_units_is_followed_only_by_one_in_units() {
    let org = genesis(&root());
    let moved = org_moved_to_units(&root(), &org);
    let in_units = org_in_units(&root(), &moved);
    assert_eq!(verify_successor(&moved, &in_units), Ok(Succession::Root));
    let mut back = OrgDefinition::successor_of(&in_units, AT.into());
    let plain = OrgDefinition::new(
        back.org.clone(),
        back.label.clone(),
        back.root.clone(),
        AT.into(),
    );
    let people = back
        .people
        .iter()
        .filter(|p| p.id != id("host"))
        .map(|p| {
            let mut p = plain.person_in(p.clone(), None);
            p.kind = None;
            p
        })
        .collect();
    back = plain.with_people(people).with_departments(vec![Department {
        id: id("dev"),
        label: "開発".into(),
        parent: None,
        head: None,
    }]);
    back.version = in_units.body.version + 1;
    back.prev = Some(in_units.digest());
    let back = Signed::sign(Kind::Org, back, id("alice"), &root()).unwrap();
    let error = verify_successor(&in_units, &back).unwrap_err();
    assert!(error.contains("followed only by one in units"), "{error}");
}

#[test]
fn the_lift_of_a_rich_org_says_what_it_said() {
    let org = rich_org(&root(), &genesis(&root()));
    let moved = org_moved_to_units(&root(), &org);
    let (before, after) = (&org.body, &moved.body);
    assert_eq!(
        after.teams().collect::<Vec<_>>(),
        before.teams().collect::<Vec<_>>(),
        "every team with its node, its unit and its plan"
    );
    assert_eq!(
        after.groups().collect::<Vec<_>>(),
        before.groups().collect::<Vec<_>>(),
        "every department with its parent and its head"
    );
    for (old, new) in before.people.iter().zip(&after.people) {
        assert_eq!(after.unit_of(new), before.unit_of(old), "{}", old.id);
    }
    for (old, new) in before.seats.iter().zip(&after.seats) {
        assert_eq!(after.seat_unit(new), before.seat_unit(old), "{}", old.id);
        let written = serde_json::to_value(new).unwrap();
        assert!(written.get("department").is_none(), "{}", old.id);
    }
    assert_eq!(after.kpis, before.kpis);
    assert_eq!(after.externals, before.externals);
    assert_eq!(after.revoked, before.revoked);
    assert_eq!(after.root, before.root);
    assert_eq!(after.team(&id("app")).unwrap().plan.unwrap().aims.len(), 1);
}

#[test]
fn a_move_that_changes_the_root_or_what_the_org_measures_or_who_it_asks_is_refused() {
    let org = rich_org(&root(), &genesis(&root()));
    let other = AccountKey::from_seed([0x11; 32]).public();
    let changes: [Change; 6] = [
        (
            "a recovery key added",
            Box::new({
                let other = other.clone();
                move |body| body.root.recovery = Some(other)
            }),
        ),
        (
            "the root key moved",
            Box::new({
                let other = other.clone();
                move |body| body.root.public_key = other
            }),
        ),
        (
            "a recovery started",
            Box::new(move |body| {
                body.root.pending = Some(PendingRoot {
                    public_key: Some(other),
                    recovery: None,
                    sequencer: None,
                })
            }),
        ),
        (
            "a KPI renamed",
            Box::new(|body| body.kpis[0].label = "Use".into()),
        ),
        (
            "a seat renamed",
            Box::new(|body| body.seats[0].label = "Artist".into()),
        ),
        (
            "an external party dropped",
            Box::new(|body| body.externals.clear()),
        ),
    ];
    for (what, edit) in changes {
        let moved = move_with(&org, &root(), edit);
        assert!(verify_successor(&org, &moved).is_err(), "{what}");
    }
}

#[test]
fn an_org_starts_with_departments_and_teams_and_moves_to_units_later() {
    let org = genesis(&root());
    let mut first = org_moved_to_units(&root(), &org).body;
    first.version = 1;
    first.prev = None;
    let first = Signed::sign(Kind::Org, first, id("alice"), &root()).unwrap();
    let error = verify_genesis(&first).unwrap_err();
    assert!(
        error.contains("starts with departments and teams"),
        "{error}"
    );
}
