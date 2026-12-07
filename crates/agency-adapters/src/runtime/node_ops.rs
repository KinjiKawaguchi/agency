//! The node's own writes to a team's runtime (agency#3449): a broken rule's `ask` and its `close`. Unlike an agent's write
//! (`agent_ops`), each is one run of the command, with no look at the view and no second run: the node keeps the attempt
//! in its record of broken rules and decides any next call itself. So the answer says what the run came to as the node
//! needs it to settle the attempt: the runtime's own error, a run that was not made, or no answer, after which the write
//! may have been done.
use super::{request, run_once, CommandRuntime, RunFailed};
use agency_core::config::HostedTeam;
use agency_core::ports::{not_offered, NodeWriteError};
use agency_proto::runtime::{Describe, RuntimeError, RuntimeResponse, WriteId};
use agency_proto::RuntimeCall;
use serde::de::DeserializeOwned;
use std::time::Instant;

/// The 409 of a call that sends a `writeId` to a runtime that no longer lists it: the command is not run, so that a write
/// is never sent without the key it was claimed with.
fn write_id_not_listed() -> RuntimeError {
    RuntimeError {
        status: 409,
        message: "the team runtime no longer lists writeId".into(),
    }
}

/// Whether a description lets the node make the call: it lists `op`, and `writeId` when the call sends one.
fn listing_for(op: &str, sends_key: bool) -> impl Fn(&Describe) -> bool + '_ {
    move |description| description.supports(op) && (!sends_key || description.takes_write_id())
}

/// What the runtime said, without the `writeId` it was sent: the key is a secret of the node, and a runtime may say it back in
/// an error, which the node logs and gives its caller. The runtime's own words are kept otherwise.
fn without_key(error: RuntimeError, key: Option<&str>) -> RuntimeError {
    match key {
        Some(key) => RuntimeError {
            message: error.message.replace(key, "[writeId]"),
            ..error
        },
        None => error,
    }
}

impl CommandRuntime {
    /// One run of the node's own write `op`, under `write_id` as given.
    pub(super) async fn node_write<T: DeserializeOwned>(
        &self,
        team: &HostedTeam,
        op: &str,
        call_with: RuntimeCall,
        write_id: Option<WriteId>,
    ) -> Result<T, NodeWriteError> {
        let started = Instant::now();
        let sends_key = write_id.is_some();
        let described = self
            .inner
            .described(team, listing_for(op, sends_key))
            .await
            .map_err(NodeWriteError::NotRun)?;
        if !described.supports(op) {
            return Err(NodeWriteError::NotListed(not_offered(op)));
        }
        if sends_key && !described.takes_write_id() {
            return Err(NodeWriteError::NotListed(write_id_not_listed()));
        }
        let sent_key = write_id.as_ref().map(|id| id.as_str().to_owned());
        let call_with = match write_id {
            Some(id) => call_with.with_write_id(id.as_str().to_owned()),
            None => call_with,
        };
        // The first run's wait of an agent's write: 20 seconds unless a test sets it.
        let within = self.inner.stall.first;
        let ran = run_once::<T>(&team.runtime, &request(team, call_with), within)
            .await
            .map(|response| match response {
                RuntimeResponse::Error(error) => {
                    RuntimeResponse::Error(without_key(error, sent_key.as_deref()))
                }
                result => result,
            });
        let observed: Result<(), RuntimeError> = match &ran {
            Ok(RuntimeResponse::Result(_)) => Ok(()),
            Ok(RuntimeResponse::Error(error))
            | Err(RunFailed::BeforeSpawn(error) | RunFailed::AfterSpawn(error)) => {
                Err(error.clone())
            }
        };
        self.inner.observe(team, &observed);
        self.inner
            .record_call(&format!("runtime node {op}"), started, &observed);
        self.inner
            .views
            .invalidate_and_refresh(team, super::view_run(&self.inner, team));
        match ran {
            Ok(RuntimeResponse::Result(result)) => Ok(result),
            Ok(RuntimeResponse::Error(error)) => Err(NodeWriteError::Answered(error)),
            Err(RunFailed::BeforeSpawn(error)) => Err(NodeWriteError::NotRun(error)),
            Err(RunFailed::AfterSpawn(_)) => Err(NodeWriteError::NoAnswer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn described(ops: &[&str], features: &[&str]) -> Describe {
        serde_json::from_value(serde_json::json!({
            "runtimes": ["agency-runtime/1"],
            "ops": ops,
            "label": "App",
            "features": features,
        }))
        .expect("a description")
    }

    proptest::proptest! {
        /// Whatever a runtime says around the key, and however often it says it, nothing of what the node keeps of the
        /// message holds the key, and the words around it are kept.
        #[test]
        fn a_message_loses_every_copy_of_the_key_and_keeps_the_words_around_it(
            bytes in proptest::array::uniform16(proptest::num::u8::ANY),
            parts in proptest::collection::vec("[ -~]{0,12}", 1..6),
        ) {
            let key = WriteId::from_bytes(bytes);
            let message = parts.join(key.as_str());
            let error = RuntimeError { status: 503, message: message.clone() };
            let kept = without_key(error, Some(key.as_str()));
            proptest::prop_assert!(!kept.message.contains(key.as_str()));
            proptest::prop_assert_eq!(kept.status, 503);
            proptest::prop_assert_eq!(kept.message, parts.join("[writeId]"));
        }
    }

    #[test]
    fn a_call_is_made_only_when_the_op_is_listed_and_write_id_too_when_it_sends_one() {
        let both = described(&["describe", "ask"], &["writeId"]);
        let no_key = described(&["describe", "ask"], &[]);
        let no_op = described(&["describe"], &["writeId"]);
        assert!(listing_for("ask", true)(&both) && listing_for("ask", false)(&both));
        assert!(listing_for("ask", false)(&no_key) && !listing_for("ask", true)(&no_key));
        assert!(!listing_for("ask", false)(&no_op) && !listing_for("ask", true)(&no_op));
    }
}
