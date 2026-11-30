//! `agency mcp` calls its node over loopback with the write token, and must never send that through a proxy of the
//! environment (`HTTP_PROXY`), which would get the token and what the agent wrote. This is its own test file, so that
//! the environment variable it sets is read by no other test.
mod common;

use agency_node::mcp::{Agent, LoopbackNode, Server};
use serde_json::json;

#[tokio::test]
async fn a_proxy_of_the_environment_is_not_used_to_reach_the_node_over_loopback() {
    let (running, _) = common::access::behind_access_with_runtime(None).await;
    // A proxy that is not there: a call that goes through it fails.
    std::env::set_var("HTTP_PROXY", "http://127.0.0.1:9");
    std::env::set_var("http_proxy", "http://127.0.0.1:9");
    std::env::remove_var("NO_PROXY");
    std::env::remove_var("no_proxy");
    let agent = Agent {
        org: common::id("acme"),
        team: common::id("app"),
        name: "backend".into(),
    };
    let server = Server::new(agent, LoopbackNode::new(running.url()).unwrap());
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "directory", "arguments": {} } });
    let answer = server.handle(call).await.unwrap();
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("");
    assert!(
        !text.contains("did not answer"),
        "the call went to the proxy and not to the node: {answer}"
    );
    assert!(
        text.contains("runs no team"),
        "the node's own answer, for a team it does not run: {answer}"
    );
}
