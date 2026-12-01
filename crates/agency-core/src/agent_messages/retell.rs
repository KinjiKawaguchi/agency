//! The pass that tells the addressee's team's node again of what is still queued: the node could not be reached, or
//! its runtime could not take it now, or the addressee had taken its share of the hour from this team. A message is
//! told until it is taken, refused or an hour old; then it is `expired`, and never told again.
use super::send::{deliver, set_state, settle};
use super::{Sent, SentState};
use crate::error::{Error, Result};
use crate::node::Node;
use agency_proto::Id;
use std::collections::BTreeSet;

/// What one pass did: how many were taken, still queued, refused and expired.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Retold {
    pub taken: usize,
    pub queued: usize,
    pub refused: usize,
    pub expired: usize,
}

/// Tells again every queued agent message of every org this node runs a team of, oldest first.
pub async fn retell_due(node: &Node) -> Result<Retold> {
    let orgs: BTreeSet<Id> = node
        .config()
        .teams
        .into_iter()
        .map(|team| team.org)
        .collect();
    let mut retold = Retold::default();
    for org in orgs {
        let queued: Vec<_> = node
            .store()
            .agent_messages_sent(&org)
            .into_iter()
            .filter(|record| record.state == SentState::Queued)
            .map(|record| record.message)
            .collect();
        for message in queued {
            if message.is_expired(node.now()) {
                set_state(node, &message, SentState::Expired, None).await?;
                retold.expired += 1;
                continue;
            }
            let place = node
                .store()
                .load_org(&org)
                .and_then(|doc| doc.body.team(&message.team));
            let answer = match place {
                Some(place) => deliver(node, &place.node, &message).await,
                None => Err(Error::not_found(format!(
                    "{org} has no team {}",
                    message.team
                ))),
            };
            match settle(node, &message, answer).await {
                Ok(Sent::Taken(_)) => retold.taken += 1,
                Ok(Sent::Queued(_)) => retold.queued += 1,
                Err(_) => retold.refused += 1,
            }
        }
    }
    Ok(retold)
}
