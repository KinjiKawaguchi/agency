//! Sending the changes of an agent's timeline (docs/protocol.md, "Timeline") to the node that runs its team.
use super::node_calls::{path_segment, NodeCalls};
use agency_proto::Id;
use serde_json::Value;

/// Sends one batch for the agent `name`. What a refusal says is the node's own words, never what was sent.
pub async fn send_timeline<N: NodeCalls>(
    node: &N,
    org: &Id,
    team: &Id,
    name: &str,
    batch: Value,
) -> Result<(), String> {
    let path = format!(
        "/api/orgs/{org}/teams/{team}/agents/{}/timeline",
        path_segment(name)
    );
    let answer = node.post(&path, batch).await?;
    if (200..300).contains(&answer.status) {
        return Ok(());
    }
    let reason = answer.body["error"].as_str().unwrap_or("no reason given");
    Err(format!(
        "the node did not take the changes ({}): {reason}",
        answer.status
    ))
}
