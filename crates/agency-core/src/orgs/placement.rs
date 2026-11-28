//! What this node's own configuration says that the org's definition does not agree with: teams that run here while the
//! org places them elsewhere, and the people entries of a team that name no one who could answer.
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

/// The hosted teams whose place in their org is not this node's URL.
pub fn misplaced_teams(node: &Node) -> Vec<Misplaced> {
    let config = node.config();
    let misplaced = config.teams.iter().filter_map(|hosted| {
        let doc = node.store().load_org(&hosted.org);
        let place = doc
            .as_ref()
            .and_then(|doc| doc.body.team(&hosted.team))
            .map(|place| place.node.clone());
        (place.as_deref() != Some(config.url.as_str())).then(|| Misplaced {
            org: hosted.org.clone(),
            team: hosted.team.clone(),
            place,
        })
    });
    misplaced.collect()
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
/// be judged yet.
pub fn unknown_addressees(node: &Node) -> Vec<UnknownAddressee> {
    let config = node.config();
    let mut found = vec![];
    for hosted in &config.teams {
        let Some(doc) = node.store().load_org(&hosted.org) else {
            continue;
        };
        let body = &doc.body;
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
    found
}

/// The entries of the hosted teams' `people` maps that name an agent of the org or an account that only hosts teams.
/// Neither signs a decision, so a request addressed to the name goes to the team's owner (`views::answerers`),
/// which `agency status` says.
pub fn addressees_that_sign_nothing(node: &Node) -> Vec<UnknownAddressee> {
    let config = node.config();
    let mut found = vec![];
    for hosted in &config.teams {
        let Some(doc) = node.store().load_org(&hosted.org) else {
            continue;
        };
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
    found
}

/// The teams this node hosts whose owner is an account that only hosts teams: the requests that go to the owner are
/// then answered by no one, which `agency status` says.
pub fn teams_owned_by_node_accounts(node: &Node) -> Vec<(Id, Id, Id)> {
    let config = node.config();
    config
        .teams
        .iter()
        .filter(|hosted| {
            node.store().load_org(&hosted.org).is_some_and(|doc| {
                doc.body
                    .people
                    .iter()
                    .any(|one| one.id == hosted.owner && one.is_node())
            })
        })
        .map(|hosted| {
            (
                hosted.org.clone(),
                hosted.team.clone(),
                hosted.owner.clone(),
            )
        })
        .collect()
}
