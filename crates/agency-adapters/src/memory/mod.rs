//! In-memory test doubles, one file per port they fake: a clock that moves only when told to and counting randomness, a delivery
//! source, a team runtime, a journal and notifiers, and root and sequencer keys.
mod clock;
mod delivery;
mod keys;
mod node_writes;
mod notifier;
mod runtime;
mod task_changes;

pub use clock::{CountingRandom, ManualClock};
pub use delivery::{MemoryDelivery, MemoryDeliveryState};
pub use keys::{MemoryRootKeys, MemorySequencerKeys};
pub use node_writes::{NodeWriteCall, NodeWriteSent, NodeWrites};
pub use notifier::{MemoryNotifier, MemoryNotifierState, NoJournal, NoNotifier};
pub use runtime::{AgentMessageGate, MemoryRuntime, MemoryRuntimeState};
