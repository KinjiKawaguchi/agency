//! What a read of the inbox does with the envelopes kept from before (`desktop_decide::KeptStore`).
use agency_proto::{Envelope, Signed, envelope::is_still_replayable};
use desktop_client::decision_log::DecisionLog;
use desktop_decide::KeptStore;
use time::OffsetDateTime;

/// The kept envelopes that still wait for an answer. One the log knows has reached the node, or was refused by it, and
/// one too old for any node to take is over: both are dropped.
pub fn unsettled(
    store: &dyn KeptStore,
    log: Option<&DecisionLog>,
    now_millis: i64,
) -> Vec<Signed<Envelope>> {
    // A clock no time can be made of says no envelope is too old.
    let now = OffsetDateTime::from_unix_timestamp(now_millis.div_euclid(1000))
        .unwrap_or(OffsetDateTime::UNIX_EPOCH);
    store
        .load()
        .into_iter()
        .filter(|document| {
            let envelope = &document.body;
            let is_known = log.is_some_and(|log| log.state_of(envelope.id.as_str()).is_some());
            let is_over = is_known || !is_still_replayable(&envelope.at, now);
            if is_over {
                let _ = store.forget(&envelope.id);
            }
            !is_over
        })
        .collect()
}
