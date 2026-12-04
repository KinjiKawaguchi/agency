//! A team view may be a replica, read from a peer's node: its times come out of the read printable like every
//! other string, whatever form they are in.
mod support;

use serde_json::json;
use support::*;

#[test]
fn a_time_the_screen_draws_as_written_comes_out_printable() {
    let written = "2026-01-02\u{202E}Z00:00:00T";
    let team = changed(LOCAL, |value| {
        let request = &mut value["view"]["requests"][0];
        request["createdAt"] = json!(written);
        request["thread"] = json!([{"from": "alice", "text": "ok", "at": written}]);
    });
    let inbox = FixtureTransport::new()
        .with(TEAM_PATH, 200, team)
        .client()
        .inbox()
        .unwrap();
    let request = &inbox.teams()[0].view.requests[0];
    assert!(
        !request.created_at.contains('\u{202E}'),
        "createdAt drawn raw: {:?}",
        request.created_at
    );
    let post = &request.thread.as_ref().unwrap()[0];
    assert!(
        !post.at.contains('\u{202E}'),
        "a post's at drawn raw: {:?}",
        post.at
    );
}
