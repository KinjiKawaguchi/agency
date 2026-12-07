//! The node's own writes (`node_ask`, `node_close`) and the descriptions they follow, as the memory runtime records and
//! answers them: a test scripts what each write comes to, and reads what the node sent, in what order, and under which
//! `writeId`. The runtime does not judge a call (a key sent to a runtime that does not list `writeId` is recorded as sent,
//! not refused): what the node may send is the node's to decide, and the test reads it from `calls`.
use agency_core::ports::NodeWriteError;
use agency_proto::agent_tools::{AgentClose, Ask};
use agency_proto::runtime::{Describe, RuntimeError, WriteId};
use std::collections::VecDeque;

/// What the node sent to one write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeWriteSent {
    Ask(Ask),
    Close(AgentClose),
}

/// One write the node made: who it was made from, the key it was sent under, and what it carried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeWriteCall {
    pub from: String,
    pub write_id: Option<WriteId>,
    pub sent: NodeWriteSent,
}

/// What the runtime says of itself, how each write came to, and what was made.
#[derive(Debug, Default)]
pub struct NodeWrites {
    /// What `describe` answers, kept or now; the failure of a runtime that cannot be described when `None`.
    pub description: Option<Result<Describe, RuntimeError>>,
    /// How many times it was described from what the node keeps, and how many times described now.
    pub described_kept: u32,
    pub described_now: u32,
    /// What each write comes to, taken in order, one for each write run: the id an `ask` files (a `close` ignores it), or
    /// the failure. With none left, a write is answered: an `ask` files `n-<its number>`.
    pub outcomes: VecDeque<Result<String, NodeWriteError>>,
    /// The writes run, in order, whatever each came to.
    pub calls: Vec<NodeWriteCall>,
}

impl NodeWrites {
    /// The description answered, for the failure of a runtime that cannot be described when none is set.
    pub(super) fn described(&mut self, now: bool) -> Result<Describe, RuntimeError> {
        if now {
            self.described_now += 1;
        } else {
            self.described_kept += 1;
        }
        self.description
            .clone()
            .unwrap_or_else(|| Err(agency_core::ports::not_offered("describe")))
    }

    /// Records the write and answers it as scripted.
    pub(super) fn run(&mut self, call: NodeWriteCall) -> Result<String, NodeWriteError> {
        self.calls.push(call);
        let number = self.calls.len();
        self.outcomes
            .pop_front()
            .unwrap_or_else(|| Ok(format!("n-{number}")))
    }
}
