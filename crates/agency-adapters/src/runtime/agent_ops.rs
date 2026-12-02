//! The ops through which an agent writes (agency#1167): `ask`, `reply`, `close` and `talkReply`. Each runs the command once
//! and is never retried, since a second `ask` would file the request twice; a runtime that does not list the op is
//! not run. The team's kept view is dropped afterwards, as after `decide`, so the request or the reply shows at once.
use super::{call, request, view_run, CommandRuntime};
use agency_core::config::HostedTeam;
use agency_core::ports::not_offered;
use agency_proto::runtime::RuntimeError;
use agency_proto::RuntimeCall;
use serde::de::DeserializeOwned;
use std::time::Instant;

impl CommandRuntime {
    pub(super) async fn agent_write<T: DeserializeOwned>(
        &self,
        team: &HostedTeam,
        op: &str,
        call_with: RuntimeCall,
    ) -> Result<T, RuntimeError> {
        let started = Instant::now();
        let result = async {
            if !self.inner.described(team).await?.supports(op) {
                return Err(not_offered(op));
            }
            call::<T>(&team.runtime, &request(team, call_with)).await
        }
        .await;
        self.inner
            .views
            .invalidate_and_refresh(team, view_run(&self.inner, team));
        self.inner.observe(team, &result);
        self.inner
            .record_call(&format!("runtime {op}"), started, &result);
        result
    }
}
