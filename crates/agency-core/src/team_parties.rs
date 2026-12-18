//! A team's owner and participants in the org's definition (docs/protocol.md, "A team's owner and participants"):
//! `agency team-parties` signs them into the definition on the root's node, after which every node that runs the team
//! reads them from the version it holds and its own `teams[].owner` and `teams[].people` no longer count.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::amend;
use crate::units::require_units;
use agency_proto::org::SignedOrg;
use agency_proto::{Id, OrgDefinition};
use std::collections::BTreeMap;

/// What the root names for a team: its owner and each participant by name, or nothing, after which the team's nodes
/// read their own configuration again.
pub type Parties = Option<(Id, BTreeMap<Id, Id>)>;

/// `agency team-parties`: names `parties` for `team` of `org` in one version. A unit that is not a team, an org written
/// with departments and teams, and parties the team names already are refused; what the definition's own rules refuse
/// (an owner who is no member, a participant who is no agent or party of the org, a name the runtime keeps) is refused
/// with the rule's words, and nothing is signed.
pub fn set(node: &Node, org: &Id, team: &Id, parties: Parties) -> Result<SignedOrg> {
    amend(node, org, |body| put(body, team, parties))
}

fn put(body: &mut OrgDefinition, team: &Id, parties: Parties) -> Result<()> {
    require_units(body)?;
    let org = body.org.clone();
    let at = body
        .units_mut()
        .iter()
        .position(|one| &one.id == team && one.team.is_some())
        .ok_or_else(|| Error::not_found(format!("no team {team} in org {org}")))?;
    let unit = body.units_mut()[at].clone();
    let named = unit.clone().with_parties(parties);
    if named == unit {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("team {team} of org {org} names those parties already"),
        ));
    }
    body.units_mut()[at] = named;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::org::{Root, TeamPlace};
    use agency_proto::AccountKey;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn flat() -> OrgDefinition {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-11-24T12:00:00Z".into(),
        )
        .with_teams(vec![TeamPlace::new(
            id("app"),
            "App",
            "https://one.example.com",
        )])
    }

    fn in_units() -> OrgDefinition {
        let mut org = agency_proto::org_units::lift(&flat()).unwrap();
        org.units_mut()
            .push(agency_proto::org_units::OrgUnit::new(id("dev"), "Dev"));
        org
    }

    fn bob() -> Parties {
        Some((id("bob"), BTreeMap::from([(id("lead"), id("lead"))])))
    }

    #[test]
    fn a_team_is_given_its_parties_and_they_are_taken_out_again() {
        let mut org = in_units();
        put(&mut org, &id("app"), bob()).unwrap();
        let parties = org.team_parties(&id("app")).unwrap();
        assert_eq!(parties.owner, &id("bob"));
        put(&mut org, &id("app"), None).unwrap();
        assert_eq!(org.team_parties(&id("app")), None);
    }

    #[test]
    fn what_is_not_a_team_or_names_the_same_already_is_refused() {
        let mut org = in_units();
        let not_found = put(&mut org, &id("dev"), bob()).unwrap_err();
        assert_eq!(not_found.kind, ErrorKind::NotFound);
        assert_eq!(
            put(&mut org, &id("nowhere"), bob()).unwrap_err().kind,
            ErrorKind::NotFound
        );
        put(&mut org, &id("app"), bob()).unwrap();
        let again = put(&mut org, &id("app"), bob()).unwrap_err();
        assert_eq!(again.kind, ErrorKind::Conflict);
        assert_eq!(
            put(&mut in_units(), &id("app"), None).unwrap_err().kind,
            ErrorKind::Conflict,
            "taking out what is not there"
        );
        assert_eq!(
            put(&mut flat(), &id("app"), bob()).unwrap_err().kind,
            ErrorKind::Conflict,
            "an org with departments and teams has no place for them"
        );
    }
}
