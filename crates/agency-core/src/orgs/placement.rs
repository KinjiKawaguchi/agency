//! What this node's own configuration says that the org's definition does not agree with: teams that run here while the
//! org places them elsewhere, and the people entries of a team that name no one who could answer (a team's owner and
//! people as the node reads them: the definition's when it names them, `HostedTeam::as_defined`).
use crate::error::Result;
use crate::node::Node;
use agency_proto::Id;

/// A team that runs on this node, while its org places it elsewhere (or not at all). It still runs and
/// is served here, but other nodes look for it at `place`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Misplaced {
    pub org: Id,
    pub team: Id,
    pub place: Option<String>,
}

/// The hosted teams whose place in their org is not this node's URL, or an error naming the definition that cannot be
/// read.
pub fn misplaced_teams(node: &Node) -> Result<Vec<Misplaced>> {
    let config = node.config();
    let mut misplaced = vec![];
    for hosted in &config.teams {
        let doc = node.store().load_org(&hosted.org)?;
        let place = doc
            .as_ref()
            .and_then(|doc| doc.body.team(&hosted.team))
            .map(|place| place.node.clone());
        if place.as_deref() != Some(config.url.as_str()) {
            misplaced.push(Misplaced {
                org: hosted.org.clone(),
                team: hosted.team.clone(),
                place,
            });
        }
    }
    Ok(misplaced)
}

/// An entry of a hosted team's `people` map that names an id the org has no member, seat, or external party
/// for: a request addressed to that name is answered by no one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownAddressee {
    pub org: Id,
    pub team: Id,
    /// The runtime name, the entry's key.
    pub name: String,
    /// The id the name maps to.
    pub id: Id,
}

/// The entries of the hosted teams' `people` maps that name no member, seat, or external party of the org
/// as this node has it. A team of an org this node has no definition of is left out: what it names cannot
/// be judged yet. A definition that cannot be read is an error.
pub fn unknown_addressees(node: &Node) -> Result<Vec<UnknownAddressee>> {
    let config = node.config();
    let mut found = vec![];
    for hosted in &config.teams {
        let Some(doc) = node.store().load_org(&hosted.org)? else {
            continue;
        };
        let body = &doc.body;
        let hosted = hosted.clone().as_defined(Some(body));
        for (name, id) in &hosted.people {
            let is_known = body
                .people
                .iter()
                .any(|one| &one.id == id || one.formerly.contains(id))
                || body.agents().iter().any(|one| &one.id == id)
                || body.seats.iter().any(|one| &one.id == id)
                || body.externals.iter().any(|one| &one.id == id);
            if !is_known {
                found.push(UnknownAddressee {
                    org: hosted.org.clone(),
                    team: hosted.team.clone(),
                    name: name.clone(),
                    id: id.clone(),
                });
            }
        }
    }
    Ok(found)
}

/// The entries of the hosted teams' `people` maps that name an agent of the org or an account that only hosts teams.
/// Neither signs a decision, so a request addressed to the name goes to the team's owner (`views::answerers`),
/// which `agency status` says. A definition that cannot be read is an error.
pub fn addressees_that_sign_nothing(node: &Node) -> Result<Vec<UnknownAddressee>> {
    let config = node.config();
    let mut found = vec![];
    for hosted in &config.teams {
        let Some(doc) = node.store().load_org(&hosted.org)? else {
            continue;
        };
        let hosted = hosted.clone().as_defined(Some(&doc.body));
        for (name, id) in &hosted.people {
            if doc.body.signs_no_decision(id) {
                found.push(UnknownAddressee {
                    org: hosted.org.clone(),
                    team: hosted.team.clone(),
                    name: name.clone(),
                    id: id.clone(),
                });
            }
        }
    }
    Ok(found)
}

/// The teams this node hosts whose owner is an account that only hosts teams: the requests that go to the owner are
/// then answered by no one, which `agency status` says. A definition that cannot be read is an error.
pub fn teams_owned_by_node_accounts(node: &Node) -> Result<Vec<(Id, Id, Id)>> {
    let config = node.config();
    let mut found = vec![];
    for hosted in &config.teams {
        let doc = node.store().load_org(&hosted.org)?;
        let hosted = hosted.clone().as_defined(doc.as_ref().map(|doc| &doc.body));
        let is_node_owned = doc.is_some_and(|doc| {
            doc.body
                .people
                .iter()
                .any(|one| one.id == hosted.owner && one.is_node())
        });
        if is_node_owned {
            found.push((
                hosted.org.clone(),
                hosted.team.clone(),
                hosted.owner.clone(),
            ));
        }
    }
    Ok(found)
}
