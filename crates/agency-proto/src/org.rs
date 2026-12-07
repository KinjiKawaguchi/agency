//! Org definitions. Only the org's root key signs them; versions grow by one and link to the previous version's fingerprint (one writer).
//!
//! The types and rules are in the modules below, by concern; everything public is re-exported here, so a path is
//! `agency_proto::org::X` whichever module holds `X`.
mod definition;
mod people;
mod root;
mod succession;
mod teams;
mod text;
mod validate;

pub use definition::{OrgDefinition, SignedOrg, Versions};
pub use people::{Custody, Department, Device, HostedBy, Person, Role};
pub use root::{PendingRoot, Root, RECOVERY_WAIT_SECONDS};
pub use succession::{
    root_node_after, verify_genesis, verify_root_successor, verify_successor, Succession,
};
pub use teams::{Allocation, TeamPlace, TeamPlan, MAX_WEEKLY_BUDGET_USD};
pub(crate) use text::unique;
use text::unique_keys;
pub use text::{
    has_hidden, hidden_in, is_hidden_char, is_node_origin, label_ok, label_ok_to_write, printable,
    printable_text,
};
