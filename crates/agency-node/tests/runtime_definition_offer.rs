//! A read of a team's view offers the runtime the org's definition this node holds (agency#2834): the latest one, for
//! the team's own org, at every read.
mod common;

use agency_core::config::HostedTeam;
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_proto::org::SignedOrg;
use agency_proto::runtime::RuntimeError;
use async_trait::async_trait;
use common::{alice_on, body, get, memory_runtime, node, TOKEN};
use std::sync::{Arc, Mutex};

/// A runtime that records the definitions it is offered, over the in-memory one.
struct Spy {
    inner: Arc<dyn TeamRuntime>,
    offered: Mutex<Vec<Arc<SignedOrg>>>,
}

#[async_trait]
impl PartialRuntime for Spy {
    fn offer_definition(&self, definition: Arc<SignedOrg>) {
        self.offered.lock().unwrap().push(definition);
    }

    async fn view(&self, team: &HostedTeam) -> Result<agency_proto::TeamView, RuntimeError> {
        self.inner.view(team).await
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

#[tokio::test]
async fn every_read_of_the_view_offers_the_runtime_the_orgs_definition_the_node_holds() {
    let (inner, memory) = memory_runtime();
    let spy = Arc::new(Spy {
        inner,
        offered: Mutex::new(vec![]),
    });
    let alice = alice_on(node("alice", spy.clone()).await, &memory);
    assert!(
        spy.offered.lock().unwrap().is_empty(),
        "nothing before a read"
    );
    for read in 1..=2 {
        let (status, _) = body(
            get(&alice, "/api/orgs/acme/teams/app/view")
                .header("x-agency-token", TOKEN)
                .send()
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(status, reqwest::StatusCode::OK);
        let offered = spy.offered.lock().unwrap();
        assert_eq!(offered.len(), read, "one offer for each read");
        let held = alice
            .node
            .store()
            .load_org(&agency_proto::Id::parse("acme").unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(
            *offered[read - 1],
            held,
            "the definition the node holds now"
        );
        assert_eq!(offered[read - 1].body.org.as_str(), "acme");
    }
}
