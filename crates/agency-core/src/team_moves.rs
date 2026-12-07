//! Since when a team has been where it is (docs/protocol.md, "Decision envelopes"). The node a team ran on
//! before received every envelope for it, and the node it runs on now keeps only what it applied itself, so an
//! envelope made before the team came to its node was made for another node, and is not taken here.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::client::home_node_origin;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::envelope::MAX_AGE_SECONDS;
use agency_proto::org::SignedOrg;
use agency_proto::refusal::RefusalCode;
use agency_proto::Id;

/// When the team was placed on the node `current` names for it: the time of the oldest version, going back from
/// `current`, of the unbroken run that names that same node for it (the same origin as the node writes one, or
/// any two of the origins this node has been configured with: it was reached by another one when an earlier version
/// was made, and a rename of its own origin is no move). `None` when the run reaches back further
/// than an envelope can be old (every envelope still fresh was made after it), or when a version of the run is
/// not kept here (nothing can be said, so nothing is refused for it). A version this node kept and cannot read is an
/// error: that is not the same as one it did not keep.
pub(crate) fn placed_at(
    node: &Node,
    current: &SignedOrg,
    team: &Id,
    now: OffsetDateTime,
) -> Result<Option<OffsetDateTime>> {
    let org = &current.body.org;
    let Some(place) = current.body.team(team).map(|one| one.node.clone()) else {
        return Ok(None);
    };
    let own = node.own_origins();
    let is_own =
        |origin: &str| home_node_origin(origin).is_some_and(|origin| own.contains(&origin));
    let mut earliest = current.clone();
    loop {
        let Some(at) = clock::parse(&earliest.body.at) else {
            return Ok(None);
        };
        if (now - at).whole_seconds() > MAX_AGE_SECONDS {
            return Ok(None);
        }
        if earliest.body.version <= 1 {
            return Ok(Some(at));
        }
        let Some(before) = node
            .store()
            .load_org_version(org, earliest.body.version - 1)?
        else {
            return Ok(None);
        };
        let is_same_place = before.body.team(team).is_some_and(|one| {
            is_same_origin(&one.node, &place) || (is_own(&one.node) && is_own(&place))
        });
        if !is_same_place {
            return Ok(Some(at));
        }
        earliest = before;
    }
}

/// Whether two places name the same origin as the node writes one (`home_node_origin`: the host lowercased, the
/// scheme's default port left out), so that a version that only spells the place another way is no move. Places
/// that are no such origin are compared as written.
pub(crate) fn is_same_origin(one: &str, other: &str) -> bool {
    match (home_node_origin(one), home_node_origin(other)) {
        (Some(one), Some(other)) => one == other,
        _ => one == other,
    }
}

/// The origin a team moved to, when it moved away from this node: `current` is where the latest version places it, and
/// `earlier` the places the versions before it gave it, newest first, each `None` once the team is not in a version
/// (or the version is not kept here), which ends the look. The team moved away when it is placed on none of the node's
/// own origins now but was on one of them in an earlier version. A team never placed on an own origin (the definition
/// lags behind the node's own setup), and one whose past cannot be shown, did not move away: nothing is refused for it.
pub(crate) fn moved_to(
    current: &str,
    earlier: impl IntoIterator<Item = Option<String>>,
    is_own: impl Fn(&str) -> bool,
) -> Option<&str> {
    if is_own(current) {
        return None;
    }
    earlier
        .into_iter()
        .map_while(|place| place)
        .any(|place| is_own(&place))
        .then_some(current)
}

/// Where `doc`'s version of the org places `team`, when the team moved away from this node (see `moved_to`). A version
/// this node kept and cannot read is an error, never the end of the look: it would say the team did not move.
pub(crate) fn moved_away_to(node: &Node, doc: &SignedOrg, team: &Id) -> Result<Option<String>> {
    let Some(place) = doc.body.team(team) else {
        return Ok(None);
    };
    let current = place.node.as_str();
    let org = &doc.body.org;
    let own = node.own_origins();
    let is_own =
        |origin: &str| home_node_origin(origin).is_some_and(|origin| own.contains(&origin));
    let unreadable = std::cell::RefCell::new(None);
    let earlier = (1..doc.body.version).rev().map(|version| {
        match node.store().load_org_version(org, version) {
            Ok(before) => Some(before?.body.team(team)?.node.clone()),
            Err(error) => {
                unreadable.borrow_mut().get_or_insert(error);
                None
            }
        }
    });
    let moved = moved_to(current, earlier, is_own).map(str::to_owned);
    match unreadable.into_inner() {
        Some(error) => Err(error),
        None => Ok(moved),
    }
}

/// The refusal for a team that moved away from this node, with the origin it moved to in its sentence; said once in
/// the node's log for each move. `Ok` for any other team, and for an org this node has no definition of.
pub(crate) fn refuse_if_moved_away(node: &Node, org: &Id, team: &Id) -> Result<()> {
    let Some(doc) = node.store().load_org(org)? else {
        return Ok(());
    };
    let Some(origin) = moved_away_to(node, &doc, team)? else {
        return Ok(());
    };
    if node.is_first_said_moved(org, team, &origin) {
        node.journal().warn(
            "placement",
            &format!("team {org}/{team} moved to {origin}: this node takes no decision, message or agent-message notice for it any more"),
        );
    }
    Err(Error::new(
        ErrorKind::Conflict,
        format!("the team moved to {origin}; what was made for this node (a decision, a message) must be made again"),
    )
    .with_code(RefusalCode::TeamMovedAway))
}

impl Node {
    /// Where a team of this node's configuration went, when its org's latest version places it on another node than
    /// this one after it was placed here: this node refuses its decisions, messages and notices (`agency status`).
    /// An error when a version of the org's history is kept and cannot be read.
    pub fn team_moved_to(&self, org: &Id, team: &Id) -> Result<Option<String>> {
        let Some(doc) = self.store().load_org(org)? else {
            return Ok(None);
        };
        moved_away_to(self, &doc, team)
    }
}

#[cfg(test)]
mod tests;
