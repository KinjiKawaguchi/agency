//! The requests in talk on the team's turn, answered to the node of a person who reads this team from elsewhere.
use super::{talk_of, WholeView};
use crate::error::Result;
use crate::node::Node;
use crate::read_auth::{verify_team_read_once, ReadAuth};
use crate::unseen;
use crate::views::runtime_view_with_team_turn;
use agency_proto::request_talk::RequestsInTalk;
use agency_proto::view::RequestTurn;
use agency_proto::Id;

/// The requests on the team's turn that are the reader's to decide and that the reader is in talk about, for a signed
/// read by a member of the org, or by someone who answers requests addressed to them. `path` is the path the request
/// was made to, which the signature covers. A reader the view would refuse is refused alike.
pub async fn hosted_talk(
    node: &Node,
    org: &Id,
    team: &Id,
    auth: &ReadAuth,
    path: &str,
) -> Result<RequestsInTalk> {
    let hosted = node.hosted(org, team);
    let doc = unseen::stored_definition(node, org);
    let definition = doc.as_deref().map(|doc| &doc.body);
    let reader = verify_team_read_once(node, definition, hosted.is_some(), auth, "GET", path)?;
    let (Some(hosted), Some(definition)) = (hosted, definition) else {
        return Err(unseen::refused("a read of a team that does not run here"));
    };
    let view = runtime_view_with_team_turn(node, &hosted).await?;
    let whole = WholeView::here(definition.clone(), hosted, reader.id.clone(), view);
    let requests = whole
        .own()
        .filter(|one| one.waiting == Some(RequestTurn::Team))
        .filter(|one| talk_of(one, &whole.member, None).is_some())
        .cloned()
        .collect();
    Ok(RequestsInTalk { requests })
}
