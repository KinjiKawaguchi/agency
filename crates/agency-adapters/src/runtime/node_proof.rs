//! The node's proof on a call of an op that changes a team's work (agency#5114). A runtime that lists `nodeProof` in
//! `describe`'s `features` asks for it: the call's body then carries `proof: { at, id, sig }`, made with the node's
//! account key, so that the runtime can tell a call of the node from one of another process of the same account.
use agency_core::ports::{Clock, Random};
use agency_proto::runtime::RuntimeError;
use agency_proto::runtime_proof::{self, proof_time};
use agency_proto::{AccountKey, RuntimeRequest};
use std::sync::Arc;

/// What makes a proof: the node's key, its clock and its randomness.
pub struct NodeProver {
    key: AccountKey,
    clock: Arc<dyn Clock>,
    random: Arc<dyn Random>,
}

impl NodeProver {
    pub fn new(key: AccountKey, clock: Arc<dyn Clock>, random: Arc<dyn Random>) -> Self {
        Self { key, clock, random }
    }

    /// The bytes a call is sent as, with its proof: a new `at` and a new `id` each time. A call that cannot be
    /// proved is not sent.
    pub(super) fn input(&self, request: &RuntimeRequest) -> Result<Vec<u8>, RuntimeError> {
        let refused = |message: &str| RuntimeError {
            status: 503,
            message: message.to_owned(),
        };
        let body = serde_json::to_value(request)
            .map_err(|_| refused("the node could not write the call it was to prove"))?;
        let id: String = self
            .random
            .bytes16()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let proved = runtime_proof::prove(&body, &self.key, &proof_time(self.clock.now()), &id)
            .map_err(|_| refused("the node could not prove the call, so it sent none"))?;
        serde_json::to_vec(&proved).map_err(|_| refused("the node could not write the proved call"))
    }
}
