//! Accounts that only host teams (docs/protocol.md, "Written in units"): the root marks a member of an org written in
//! units as `kind: node`, an account that signs reads and runs harnesses and is no one on the org's chart. Such a
//! member keeps its account key; the definition's own rules refuse it a device, a unit, a seat it took, a seat or an
//! external party it answers for, and the root's account.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::amend;
use agency_proto::org::SignedOrg;
use agency_proto::org_units::MemberKind;
use agency_proto::Id;

/// A team this node hosts whose owner is `member` would have its owner's requests go to someone who signs nothing,
/// so an owner of a team here is not made a node account. The teams on other nodes are their own nodes' to say
/// (`agency status` there warns of it); a team the definition names the owner of is refused by the definition's own
/// rules, which this node's teams then read too (`Node::hosted_teams`).
fn refuse_an_owner(node: &Node, org: &Id, member: &Id) -> Result<()> {
    let owned = node
        .hosted_teams()
        .into_iter()
        .find(|hosted| &hosted.org == org && &hosted.owner == member);
    match owned {
        Some(hosted) => Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "{member} owns team {org}/{} on this node, and a node account answers nothing: give the team another owner first",
                hosted.team
            ),
        )),
        None => Ok(()),
    }
}

/// On the root key's node: signs the version in which `member` is an account that only hosts teams (`is_node`), or a
/// person again. Refused for an org written with departments and teams, which has no such accounts; for a member the
/// org does not have; and when the member already is what is asked. Whatever the definition's rules refuse for a
/// node account (a device, a unit, a seat it took, being named to answer for a seat, being the root's account) is
/// refused with the rule's words.
pub fn set_node(node: &Node, org: &Id, member: &Id, is_node: bool) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if !body.is_in_units() {
            return Err(Error::bad_request(format!(
                "org {org} is written with departments and teams, which have no node accounts; move it to units first"
            )));
        }
        let person = body
            .people
            .iter_mut()
            .find(|one| &one.id == member)
            .ok_or_else(|| Error::not_found(format!("no member {member} in org {org}")))?;
        if person.is_node() == is_node {
            let what = if is_node {
                "a node account"
            } else {
                "a person"
            };
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("{member} is already {what}"),
            ));
        }
        person.kind = is_node.then_some(MemberKind::Node);
        if is_node {
            refuse_an_owner(node, org, member)?;
        }
        Ok(())
    })
}
