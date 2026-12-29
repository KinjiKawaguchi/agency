//! Deciding with the app's own device key: what is prepared from what the person reviewed, the one request the
//! platform's key provider gets for it, and the document made only from a signature that verifies.
//!
//! No platform code lives here. The key provider is a port (`Provider`): the Windows adapter answers it with the
//! person's presence check for each signature, and tests answer it with a recording fake. The order of the steps is
//! `Deciding`, whose states and steps are the TLA+ model's in `spec/desktop-deciding`.
//!
//! The signed text and the check of the signature are `agency-proto`'s (`Signed::signing_text` and
//! `Signed::completed`), so the bytes the key signs are the protocol's and never a copy of its rule.

mod complete;
mod deciding;
mod forget;
mod forget_run;
mod holds;
mod kept;
mod keys;
mod lifetime;
mod machine;
mod message;
mod old_key;
mod pairing;
mod prepare;
mod provider;
mod qualification;
mod qualify;
mod request;
mod start;
mod store_checks;

pub use complete::{NoDocument, complete, low_s};
pub use deciding::{Deciding, Notice, SendFailure, Stage};
pub use forget::{Forgetting, Kept, RecordStillKept, forget_pending_key, forget_retired_key};
pub use forget_run::{
    AccountOrgs, NotForgotten, forget_unheld_pending_key, forget_unheld_retired_key,
};
pub use holds::{Hold, Holds};
pub use kept::{KeptStore, NoKeptStore, NotWritten, post_kept};
pub use keys::{
    AlreadyKept, KeyBook, KeyRecord, KeyScope, NotABook, NotAnAccountId, NotTheKeyKept, StoredKey,
    StoredPair, is_device_reference,
};
pub use lifetime::{
    BookFailure, BookStore, DeviceKey, HeldKey, KeyStore, NotForThisSignIn, NotReplaced,
    ProviderFacts, StoreFailure, Unavailable, make_device_key, open_device_key, replace_device_key,
};
pub use machine::{
    NotQualified, QualifiedMachine, forget_machine_record, keep_machine_record,
    machine_record_path, read_machine_record,
};
pub use message::{
    MessageTarget, PreparedMessage, complete_message, message_body, prepare_message,
};
pub use old_key::open_old_key;
pub use pairing::{
    Approval, ApprovalOrg, AskedFor, Awaited, DeviceNode, ListedOrg, Listing, NodeFailure,
    NotPaired, Pairing, PairingStage, device_request,
};
pub use prepare::{NotPrepared, Prepared, prepare};
pub use provider::{Outcome, Provider, RawKey, SignRequest};
pub use qualification::{
    Check, Finding, KeyUnderTest, Record, Verdict, Versions, run as run_qualification, write_record,
};
pub use qualify::{KeyPolicy, ProviderKind, Qualified, Refusal, approved_custody, qualify};
pub use request::{Confirmation, Decidable, Draft, ExplanationKey, SendKind, Signer};
pub use start::{NotStarted, start_device_key};
pub use store_checks::run as run_store_checks;
