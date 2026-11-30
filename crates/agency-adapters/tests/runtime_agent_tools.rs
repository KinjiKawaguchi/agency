//! The command runtime's `ask`, `reply` and `talkReply` ops (agency#1167): each asked only of a runtime that lists it,
//! run once and never retried, with the agent's name as `from`, a refusal of the runtime passed on, and a new read of
//! the team's view afterwards.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::agent_tools::{AgentReply, AgentTalkReply, Ask, AskKind};
use agency_proto::EnvelopeId;
use common::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn listing_agent_ops() -> Fake {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","ask","reply","talkReply"],"label":"App"}}"#,
        0,
    );
    fake.answer("ask", r#"{"result":{"id":"r-9"}}"#, 0);
    fake.answer("reply", r#"{"result":{}}"#, 0);
    fake.answer("talkReply", r#"{"result":{"held":true}}"#, 0);
    fake
}

fn question() -> Ask {
    serde_json::from_value(
        json!({ "kind": "question", "title": "May I merge?", "context": "CI is green." }),
    )
    .unwrap()
}

fn agent_reply() -> AgentReply {
    AgentReply {
        request: "r-1".into(),
        text: "Done.".into(),
    }
}

fn talk_reply() -> AgentTalkReply {
    AgentTalkReply {
        in_reply_to: EnvelopeId::from_bytes([7; 16]),
        text: "On it.".into(),
    }
}

#[tokio::test]
async fn a_runtime_that_does_not_list_an_agent_op_is_not_run_for_it() {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","ask"],"label":"App"}}"#,
        0,
    );
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    let reply = runtime
        .reply(&team, "backend", agent_reply())
        .await
        .unwrap_err();
    assert_eq!(reply.status, 404);
    assert!(reply.message.contains("reply"), "{}", reply.message);
    let talk = runtime
        .talk_reply(&team, "backend", talk_reply())
        .await
        .unwrap_err();
    assert_eq!(talk.status, 404);
    assert!(talk.message.contains("talkReply"), "{}", talk.message);
    assert_eq!(fake.read("calls"), "describe\n", "only describe was run");
}

#[tokio::test]
async fn asks_the_runtime_with_who_asks_and_what_is_asked() {
    let fake = listing_agent_ops();
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    let asked = runtime.ask(&team, "backend", question()).await.unwrap();
    assert_eq!(asked.id, "r-9");
    let sent: Value = serde_json::from_str(&fake.read("last-ask.json")).unwrap();
    assert_eq!(
        sent,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "ask",
                "from": "backend", "kind": "question", "title": "May I merge?",
                "context": "CI is green.", "options": [] })
    );

    runtime
        .reply(&team, "backend", agent_reply())
        .await
        .unwrap();
    let sent: Value = serde_json::from_str(&fake.read("last-reply.json")).unwrap();
    assert_eq!(
        sent,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "reply",
                "request": "r-1", "from": "backend", "text": "Done." })
    );

    let answered = runtime
        .talk_reply(&team, "backend", talk_reply())
        .await
        .unwrap();
    assert!(answered.held);
    let sent: Value = serde_json::from_str(&fake.read("last-talkReply.json")).unwrap();
    assert_eq!(
        sent,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "talkReply",
                "inReplyTo": EnvelopeId::from_bytes([7; 16]).as_str(), "from": "backend", "text": "On it." })
    );
}

#[tokio::test]
async fn an_explanation_goes_to_the_command_flat_beside_the_other_members_and_is_left_out_when_there_is_none(
) {
    let fake = listing_agent_ops();
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    let explanation = json!({
        "summary": "May I merge?",
        "background": { "about": "a", "whyNow": "b", "ifNobodyDecides": "c" },
        "parts": [{ "type": "caution", "text": "Mind it." }]
    });
    let ask: Ask = serde_json::from_value(json!({
        "kind": "question", "title": "May I merge?", "context": "May I merge?",
        "explanation": explanation
    }))
    .unwrap();
    runtime.ask(&team, "backend", ask).await.unwrap();
    let sent: Value = serde_json::from_str(&fake.read("last-ask.json")).unwrap();
    assert_eq!(sent["explanation"], explanation);
    assert_eq!(sent["title"], "May I merge?", "beside the other members");

    runtime.ask(&team, "backend", question()).await.unwrap();
    let sent: Value = serde_json::from_str(&fake.read("last-ask.json")).unwrap();
    assert!(sent.get("explanation").is_none(), "{sent}");
}

#[tokio::test]
async fn a_proposal_is_sent_with_its_options_and_nothing_is_added() {
    let fake = listing_agent_ops();
    let proposal: Ask = serde_json::from_value(json!({
        "kind": "proposal", "title": "Which store?", "to": "alice",
        "options": [{ "key": "a", "text": "SQLite", "isRecommended": true }, { "key": "b", "text": "Files" }],
        "issue": "agency#1167", "blocks": ["frontend"]
    }))
    .unwrap();
    assert_eq!(proposal.kind, AskKind::Proposal);
    CommandRuntime::default()
        .ask(&fake.team("app"), "backend", proposal)
        .await
        .unwrap();
    let sent: Value = serde_json::from_str(&fake.read("last-ask.json")).unwrap();
    assert_eq!(sent["to"], "alice");
    assert_eq!(sent["from"], "backend");
    assert_eq!(sent["issue"], "agency#1167");
    assert_eq!(sent["blocks"], json!(["frontend"]));
    assert_eq!(
        sent["options"][0],
        json!({ "key": "a", "text": "SQLite", "isRecommended": true })
    );
    assert_eq!(sent["options"][1], json!({ "key": "b", "text": "Files" }));
}

#[tokio::test]
async fn the_runtimes_refusal_is_passed_on_and_the_op_is_run_once() {
    let fake = listing_agent_ops();
    fake.answer(
        "ask",
        r#"{"error":{"status":409,"message":"already asked"}}"#,
        1,
    );
    let error = CommandRuntime::default()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert_eq!(
        (error.status, error.message.as_str()),
        (409, "already asked")
    );
    assert_eq!(
        fake.read("calls"),
        "describe\nask\n",
        "a second ask would file twice"
    );
}

#[tokio::test]
async fn an_op_that_fails_without_an_answer_is_not_run_again() {
    let fake = listing_agent_ops();
    fake.answer("reply", "not json", 3);
    let error = CommandRuntime::default()
        .reply(&fake.team("app"), "backend", agent_reply())
        .await
        .unwrap_err();
    assert!(error.status >= 500, "{}", error.status);
    assert_eq!(fake.read("calls"), "describe\nreply\n");
}

/// A view with a different label, to tell a refreshed answer from the one it replaced.
fn view_labeled(label: &str) -> String {
    let mut view: Value = serde_json::from_str(SAMPLE).unwrap();
    view["label"] = json!(label);
    format!(r#"{{"result":{view}}}"#)
}

/// Polls until `done`, for at most `seconds`.
async fn until(seconds: u64, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !done() {
        assert!(Instant::now() < end, "it did not happen in time");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn the_view_kept_for_the_team_is_read_again_after_an_agent_writes() {
    let fake = listing_agent_ops();
    fake.answer("view", &view_labeled("before"), 0);
    // The answer in memory stays fresh for a minute, so only the write can make the runtime be asked again.
    let runtime =
        CommandRuntime::default().keeping(Duration::from_secs(60), Duration::from_secs(60));
    let team = fake.team("app");
    assert_eq!(runtime.view(&team).await.unwrap().label, "before");
    assert_eq!(runtime.view(&team).await.unwrap().label, "before");
    assert_eq!(fake.read("calls").matches("view").count(), 1);

    fake.answer("view", &view_labeled("after"), 0);
    runtime.ask(&team, "backend", question()).await.unwrap();
    until(5, || fake.read("calls").matches("view").count() == 2).await;
    assert_eq!(runtime.view(&team).await.unwrap().label, "after");
}

#[tokio::test]
async fn the_view_is_asked_with_the_teams_turn_and_only_the_agents_tools_read_it() {
    let fake = listing_agent_ops();
    let mut view: Value = serde_json::from_str(SAMPLE).unwrap();
    view["requests"][0]["waiting"] = json!("team");
    view["requests"][1]["waiting"] = json!("owner");
    fake.answer("view", &format!(r#"{{"result":{view}}}"#), 0);
    let runtime = CommandRuntime::default();
    let team = fake.team("app");

    let all = runtime.view_with_team_turn(&team).await.unwrap();
    let asked: Value = serde_json::from_str(&fake.read("last-view.json")).unwrap();
    assert_eq!(asked["teamTurn"], true, "{asked}");
    assert_eq!(all.requests.len(), 3);

    let owners = runtime.view(&team).await.unwrap();
    let ids: Vec<&str> = owners.requests.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(
        ids,
        [all.requests[1].id.as_str(), all.requests[2].id.as_str()],
        "the request on the team's turn is left out, and one without `waiting` is the addressee's"
    );
}

#[tokio::test]
async fn closes_with_who_closes_and_the_note_and_not_when_the_op_is_not_listed() {
    use agency_proto::agent_tools::AgentClose;
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","close"],"label":"App"}}"#,
        0,
    );
    fake.answer("close", r#"{"result":{}}"#, 0);
    let runtime = CommandRuntime::default();
    let team = fake.team("app");
    let closing = AgentClose {
        request: "r-1".into(),
        note: Some("Merged.".into()),
    };
    runtime.close(&team, "backend", closing).await.unwrap();
    let sent: Value = serde_json::from_str(&fake.read("last-close.json")).unwrap();
    assert_eq!(
        sent,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "close",
                "request": "r-1", "from": "backend", "note": "Merged." })
    );

    let other = listing_agent_ops();
    let refused = CommandRuntime::default()
        .close(
            &other.team("app"),
            "backend",
            AgentClose {
                request: "r-1".into(),
                note: None,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(refused.status, 404);
    assert!(!other.read("calls").contains("close"));
}
