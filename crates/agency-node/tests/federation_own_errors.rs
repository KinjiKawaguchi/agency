//! Every 5xx that a node answers a federation route with holds its own refusal (docs/protocol.md, "Refusals of a
//! federation route"), also when the route panics: the node that asked takes a 5xx without one for a proxy's, in front
//! of a node that did not answer, and would call a node that is there silent. The routes an agent calls with its key
//! are no such routes: a panic there stays a broken connection.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_core::views::{refresh, Replica};
use agency_node::mcp::{send_message, Agent, KeyedNode, Outcome};
use agency_proto::client::node_id;
use agency_proto::clock::Duration;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::reason::ReasonCode;
use agency_proto::runtime::RuntimeError;
use agency_proto::TeamView;
use common::agent_keys::{grant_in, key};
use common::talk::{agent, place_team_at};
use common::{alice_on, id, joined_bob, memory_runtime, node, Running};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

const READS: u8 = 0;
const FAILS: u8 = 1;
const PANICS: u8 = 2;

/// A runtime over the in-memory one whose view is read, fails, or panics, and which panics at every agent message.
struct Broken {
    inner: Arc<dyn TeamRuntime>,
    how: Arc<AtomicU8>,
}

#[async_trait::async_trait]
impl PartialRuntime for Broken {
    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        match self.how.load(Ordering::SeqCst) {
            READS => self.inner.view(team).await,
            FAILS => Err(RuntimeError {
                status: 503,
                message: "down".into(),
            }),
            _ => panic!("the runtime adapter is broken"),
        }
    }

    async fn agent_message(
        &self,
        _team: &HostedTeam,
        _message: agency_proto::agent_message::RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError> {
        panic!("the runtime adapter is broken")
    }

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_core::talk_check::TalkSetup, RuntimeError> {
        self.inner.talk_setup(team).await
    }

    async fn decide(
        &self,
        team: &HostedTeam,
        decision: agency_proto::RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        self.inner.decide(team, decision).await
    }

    async fn token_usage(
        &self,
        team: &HostedTeam,
        days: u32,
    ) -> Result<agency_proto::TokenUsage, RuntimeError> {
        self.inner.token_usage(team, days).await
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &agency_proto::Timestamp,
        limit: u32,
    ) -> Result<agency_proto::activity::Activity, RuntimeError> {
        self.inner.activity(team, since, limit).await
    }
}

/// Bob's replica of alice's team, after one more read of her node: after the wait that follows a failed one, and at a
/// time of its own, since a signed read is taken once.
async fn read_by(bob: &Running) -> Replica {
    bob.clock.advance(Duration::seconds(15));
    refresh(&bob.node).await.unwrap();
    bob.node
        .store()
        .load_replica(&id("acme"), &id("app"))
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn a_node_whose_route_fails_or_panics_has_answered() {
    let how = Arc::new(AtomicU8::new(READS));
    let (inner, memory) = memory_runtime();
    let runtime = Arc::new(Broken {
        inner,
        how: how.clone(),
    });
    let alice = alice_on(node("alice", runtime).await, &memory);
    let bob = joined_bob(&alice).await;
    assert_eq!(read_by(&bob).await.error_code, None);

    for (broken, status) in [(FAILS, "(503)"), (PANICS, "(500)")] {
        how.store(broken, Ordering::SeqCst);
        let replica = read_by(&bob).await;
        let said = replica.error.unwrap();
        assert_eq!(replica.error_code, Some(ReasonCode::Refused), "{said}");
        assert!(said.ends_with(status), "{said}");
        // The next case begins after a read that went well.
        how.store(READS, Ordering::SeqCst);
        assert_eq!(read_by(&bob).await.error_code, None);
    }
}

/// The node keeps an agent's message before it hands it to the runtime. When the route panics in between, the command
/// cannot know that, so it says it is unsure: told of a refusal, the agent would write the message a second time.
#[tokio::test]
async fn a_panic_after_an_agents_message_was_kept_leaves_the_command_unsure() {
    let (inner, memory) = memory_runtime();
    let how = Arc::new(AtomicU8::new(READS));
    let alice = alice_on(
        node("alice", Arc::new(Broken { inner, how })).await,
        &memory,
    );
    let web = HostedTeam::new(
        id("acme"),
        id("web"),
        id("alice"),
        RuntimeCommand::of(vec!["/nonexistent".into()]),
    );
    alice
        .node
        .update_config(|config| config.teams.push(web))
        .unwrap();
    place_team_at(&alice, "web", &alice.url());
    memory.lock().unwrap().people = vec![agent("author"), agent("reviewer")];
    // The command signs with this computer's clock.
    alice.clock.set(&clock::format(OffsetDateTime::now_utc()));
    grant_in(&alice, "web", 1, "reviewer");

    let audience = node_id(&alice.node.config().url).unwrap();
    let reviewer = Agent {
        org: id("acme"),
        team: id("web"),
        name: "reviewer".into(),
    };
    let called = KeyedNode::new(alice.url(), audience, key(1)).unwrap();
    let outcome = send_message(reviewer, called, "app", "author", None, "Hello.").await;

    assert!(matches!(outcome, Outcome::Unsure(_)), "{outcome:?}");
    let store = alice.node.store();
    let kept = store.agent_messages_taken(&id("acme"), &id("app")).unwrap();
    assert_eq!(kept.len(), 1, "the message is there all the same");
}
