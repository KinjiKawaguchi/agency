//! `agency agent-key send-message` (agency#4360): an agent message written with an agent key makes the call the tool
//! `message_agent` makes, and says what the tool says. The command exits 0 when the node took or queued the message, 1
//! when it was refused or the text or key cannot be used (nothing is sent), and 2 when the node was not reached. The key
//! is in no output.
mod common;

use agency_node::mcp::{checked_text, send_message, Agent, Answer, NodeCalls, Outcome};
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::AccountKey;
use common::agent_keys::{grant_in, key, send as signed_call, sign};
use common::talk::{two_teams, Memory};
use common::{agency_in, id, Running};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const SECRET: &str = "Push with ghp_0123456789abcdefghijABCDEFGHIJ012345 for now.";

/// bob's node runs `web`, whose agent `reviewer` holds the key of seed 1. The key file of `seed` is written for it.
/// alice's node, which runs `app`, is returned too: the addressee's node is gone when it is dropped.
async fn reviewer(seed: u8) -> (Running, Running, Memory, PathBuf) {
    let (alice, app, bob, _) = two_teams().await;
    grant_in(&bob, "web", 1, "reviewer");
    let dir = bob.data_dir().with_file_name("keys");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let file = dir.join(format!("reviewer-{seed}.key"));
    std::fs::write(&file, key(seed).encoded() + "\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    (alice, bob, app, file)
}

/// The agent's calls, signed with the test node's own clock: the command signs with this machine's, which the clock of a test node is not.
struct OnNodeClock<'a> {
    node: &'a Running,
    key: AccountKey,
}

impl NodeCalls for OnNodeClock<'_> {
    async fn get(&self, _path: &str) -> Result<Answer, String> {
        Err("no read is made".into())
    }

    async fn post(&self, path: &str, body: Value) -> Result<Answer, String> {
        let rest = path
            .strip_prefix("/api/orgs/")
            .ok_or("not an agent route")?;
        let target = format!("/fed/v1/teams/{}", rest.replacen("/teams/", "/", 1));
        let bytes = serde_json::to_vec(&body).unwrap();
        let signed = sign(self.node, &self.key, "POST", &target, &bytes);
        let (status, body) = signed_call(self.node, "POST", &target, &bytes, &signed).await;
        Ok(Answer {
            status: status.as_u16(),
            body,
        })
    }
}

fn web_reviewer() -> Agent {
    Agent {
        org: id("acme"),
        team: id("web"),
        name: "reviewer".into(),
    }
}

#[tokio::test]
async fn a_message_is_taken_and_the_tool_s_sentence_is_what_is_said() {
    let (_alice, bob, app, _) = reviewer(1).await;
    let node = OnNodeClock {
        node: &bob,
        key: key(1),
    };
    let text = checked_text("Please look at the finding.\n").unwrap();
    let outcome = send_message(web_reviewer(), node, "app", "author", None, &text).await;
    let Outcome::Said(said) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(said.contains("was taken by the node of team app"), "{said}");
    assert!(
        said.contains("author will read it in their session"),
        "{said}"
    );
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1);
    assert!(!said.contains(&key(1).encoded()));
}

#[tokio::test]
async fn an_answer_to_a_message_names_the_one_it_answers() {
    let (_alice, bob, app, _) = reviewer(1).await;
    let first = send_message(
        web_reviewer(),
        OnNodeClock {
            node: &bob,
            key: key(1),
        },
        "app",
        "author",
        None,
        "Question?",
    )
    .await;
    assert!(matches!(first, Outcome::Said(_)), "{first:?}");
    let reply = send_message(
        web_reviewer(),
        OnNodeClock {
            node: &bob,
            key: key(1),
        },
        "app",
        "author",
        Some(&"a".repeat(32)),
        "Answer.",
    )
    .await;
    assert!(matches!(reply, Outcome::Said(_)), "{reply:?}");
    let kept = app.lock().unwrap().agent_messages.clone();
    assert_eq!(kept.len(), 2);
    assert!(kept
        .iter()
        .any(|runtime| runtime.message.in_reply_to.is_some()));
}

#[tokio::test]
async fn a_node_that_refuses_the_key_is_a_refusal_not_an_unreached_node() {
    let (_alice, bob, app, _) = reviewer(1).await;
    let node = OnNodeClock {
        node: &bob,
        key: key(9),
    };
    let outcome = send_message(web_reviewer(), node, "app", "author", None, "Hello.").await;
    assert!(matches!(outcome, Outcome::Refused(_)), "{outcome:?}");
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

/// A node whose every call fails with `why`, as `LoopbackNode` and `KeyedNode` word a call that got no answer.
struct Failing(&'static str);

impl NodeCalls for Failing {
    async fn get(&self, _path: &str) -> Result<Answer, String> {
        Err(self.0.into())
    }

    async fn post(&self, _path: &str, _body: Value) -> Result<Answer, String> {
        Err(self.0.into())
    }
}

#[tokio::test]
async fn a_call_that_may_have_been_taken_is_not_one_that_never_left() {
    let send = |why| {
        send_message(
            web_reviewer(),
            Failing(why),
            "app",
            "author",
            None,
            "Hello.",
        )
    };
    let never_left =
        "cannot reach the node at http://127.0.0.1:1: is it running? (connection refused)";
    assert!(matches!(send(never_left).await, Outcome::Unreached(_)));
    for may_be_there in [
        "the node at http://127.0.0.1:1 took the call but did not answer within 45 seconds; it is running",
        "the node did not answer: error sending request",
        "the node's answer was cut: connection closed",
    ] {
        let outcome = send(may_be_there).await;
        assert!(matches!(outcome, Outcome::Unsure(_)), "{outcome:?}");
    }
}

#[test]
fn a_text_that_is_empty_too_long_or_looks_secret_is_refused_and_not_repeated() {
    assert!(checked_text("").is_err());
    assert!(checked_text(&"word ".repeat(801)).is_err());
    assert!(checked_text(&"word ".repeat(799)).is_ok());
    assert!(checked_text(&format!("{}x", "word ".repeat(800))).is_err());
    let said = checked_text(SECRET).unwrap_err();
    assert!(said.contains("holds a secret"), "{said}");
    assert!(!said.contains("ghp_"), "{said}");
}

/// `agency agent-key send-message ...` with the sender web/reviewer on bob's data directory: its exit code, what it printed and what it said.
async fn command(
    bob: &Running,
    key_file: &Path,
    node: &str,
    more: &[&str],
) -> (i32, String, String) {
    let mut command = agency_in(&bob.data_dir());
    command
        .args([
            "agent-key",
            "send-message",
            "--org",
            "acme",
            "--team",
            "web",
            "--as",
            "reviewer",
            "--key",
        ])
        .arg(key_file)
        .args(["--node", node, "--to-team", "app", "--to", "author"])
        .args(more);
    let output = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[tokio::test]
async fn the_command_exits_1_when_the_node_refuses_the_key_and_says_nothing_of_it() {
    let (_alice, bob, app, file) = reviewer(9).await;
    bob.clock.set(&clock::format(OffsetDateTime::now_utc()));
    let (code, said, wrong) = command(&bob, &file, &bob.url(), &["--text", "Hello."]).await;
    assert_eq!(code, 1, "{said} {wrong}");
    assert!(said.is_empty(), "{said}");
    assert!(!wrong.is_empty());
    assert!(app.lock().unwrap().agent_messages.is_empty());
    assert!(!wrong.contains(&key(9).encoded()));
}

#[tokio::test]
async fn the_command_exits_1_for_a_text_that_cannot_be_sent_before_any_call() {
    let (_alice, bob, app, file) = reviewer(1).await;
    // The node named is not running: the text is refused before any call, so the code is 1 and not 2.
    for text in [SECRET.to_owned(), "word ".repeat(801), String::new()] {
        let (code, said, wrong) =
            command(&bob, &file, "http://127.0.0.1:1", &["--text", &text]).await;
        assert_eq!(code, 1, "{said} {wrong}");
        assert!(!wrong.contains("ghp_"), "{wrong}");
    }
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

#[tokio::test]
async fn the_command_does_not_use_a_key_file_others_can_read() {
    let (_alice, bob, app, file) = reviewer(1).await;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    bob.clock.set(&clock::format(OffsetDateTime::now_utc()));
    let (code, said, wrong) = command(&bob, &file, &bob.url(), &["--text", "Hello."]).await;
    assert_eq!(code, 1, "{said} {wrong}");
    assert!(app.lock().unwrap().agent_messages.is_empty());
    assert!(!wrong.contains(&key(1).encoded()));
}

#[tokio::test]
async fn the_command_exits_2_when_the_node_is_not_reached() {
    let (_alice, bob, _app, file) = reviewer(1).await;
    let (code, said, wrong) =
        command(&bob, &file, "http://127.0.0.1:1", &["--text", "Hello."]).await;
    assert_eq!(code, 2, "{said} {wrong}");
    assert!(wrong.contains("cannot reach the node"), "{wrong}");
}
