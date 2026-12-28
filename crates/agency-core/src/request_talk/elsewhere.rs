//! The requests in talk on the team's turn of a team on another node, asked of that node when its view is read.
use super::{drop_closed, scope, with_talk};
use crate::error::Result;
use crate::node::Node;
use crate::peer_about;
use crate::read_auth::sign_team_read;
use crate::routes;
use crate::views::{check_view, Replica};
use agency_proto::about::Capability;
use agency_proto::org::TeamPlace;
use agency_proto::view::{Request, RequestTurn, TeamView};
use agency_proto::Id;

/// `next`, a replica just read, with the requests in talk on the team's turn that its node gives, and without the
/// records of what was seen of requests that the two reads no longer have. A node that does not list
/// `peerRequestTalk` gives none and drops no record, since a request on the team's turn is then not to be told from a
/// closed one. A read that fails leaves the last answer and drops nothing.
pub(crate) async fn refreshed(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    next: Replica,
) -> Result<Replica> {
    if !peer_about::lists(node, org, &place.node, Capability::PeerRequestTalk)? {
        return Ok(Replica {
            talk: Vec::new(),
            ..next
        });
    }
    let Some(view) = &next.view else {
        return Ok(next);
    };
    let talk = match fetch(node, org, place, view).await {
        Ok(talk) => talk,
        Err(why) => {
            let team = &place.id;
            node.journal().warn(
                "request-talk",
                &format!("the requests in talk of {org}/{team} were not read: {why}"),
            );
            return Ok(next);
        }
    };
    let (_, person) = crate::client::membership(node, org)?;
    let scope = scope(&person.id, org, &place.id);
    drop_closed(node, &scope, &with_talk(view.clone(), &talk))?;
    Ok(Replica { talk, ..next })
}

/// The team's node's answer, checked as its view is; the reason it was not taken, in this node's words.
async fn fetch(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    view: &TeamView,
) -> std::result::Result<Vec<Request>, String> {
    let path = routes::requests_in_talk(org, &place.id);
    let auth = sign_team_read(node, org, place, &path).map_err(|error| error.message)?;
    let answer = node
        .peers()
        .get_requests_in_talk(&place.node, &path, &auth)
        .await
        .map_err(|error| format!("{:?}", error.code()))?;
    let whole = TeamView {
        requests: answer.requests,
        ..view.clone()
    };
    let (checked, _) = check_view(whole, org, &place.id)?;
    let requests = checked.requests.into_iter();
    Ok(requests
        .filter(|one| one.waiting == Some(RequestTurn::Team))
        .collect())
}
