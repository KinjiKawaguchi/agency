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
/// closed one. Nothing here fails the read of the view: what goes wrong is logged, and the last answer stays.
pub(crate) async fn refreshed(node: &Node, org: &Id, place: &TeamPlace, next: Replica) -> Replica {
    let Some(view) = &next.view else {
        return next;
    };
    let given = match given(node, org, place, view).await {
        Ok(given) => given,
        Err(why) => {
            warn(node, org, &place.id, &format!("were not read: {why}"));
            return next;
        }
    };
    let Some(talk) = given else {
        return Replica {
            talk: Vec::new(),
            ..next
        };
    };
    if let Err(why) = forget_closed(node, org, &place.id, view, &talk) {
        let why = format!("were read, and no record was dropped: {}", why.message);
        warn(node, org, &place.id, &why);
    }
    Replica { talk, ..next }
}

/// What the team's node gives of its turn now, or `None` from one that does not list `peerRequestTalk`; or why it was
/// not taken, in this node's words.
async fn given(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    view: &TeamView,
) -> std::result::Result<Option<Vec<Request>>, String> {
    let is_listed = peer_about::lists(node, org, &place.node, Capability::PeerRequestTalk)
        .map_err(|error| error.message)?;
    if !is_listed {
        return Ok(None);
    }
    let path = routes::requests_in_talk(org, &place.id);
    let auth = sign_team_read(node, org, place, &path).map_err(|error| error.message)?;
    let answer = node
        .peers()
        .get_requests_in_talk(&place.node, &path, &auth)
        .await
        .map_err(|error| format!("{:?}", error.code()))?;
    taken(view, answer.requests, org, &place.id).map(Some)
}

/// What is taken of the team's node's answer: checked as its view is, and only the requests on the team's turn, since
/// the others are the view's to give.
pub(super) fn taken(
    view: &TeamView,
    answer: Vec<Request>,
    org: &Id,
    team: &Id,
) -> std::result::Result<Vec<Request>, String> {
    let whole = TeamView {
        requests: answer,
        ..view.clone()
    };
    let (checked, _) = check_view(whole, org, team)?;
    let requests = checked.requests.into_iter();
    Ok(requests
        .filter(|one| one.waiting == Some(RequestTurn::Team))
        .collect())
}

/// Drops the records of what was seen of the requests that neither the view nor the answer has.
fn forget_closed(
    node: &Node,
    org: &Id,
    team: &Id,
    view: &TeamView,
    talk: &[Request],
) -> Result<()> {
    let (_, person) = crate::client::membership(node, org)?;
    let scope = scope(&person.id, org, team);
    drop_closed(node, &scope, &with_talk(view.clone(), talk))
}

fn warn(node: &Node, org: &Id, team: &Id, what: &str) {
    let line = format!("the requests in talk of {org}/{team} {what}");
    node.journal().warn("request-talk", &line);
}
