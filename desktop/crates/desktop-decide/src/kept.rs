//! The signed envelopes with no final answer, kept between runs so that a restart does not lose one: the node may have
//! it, and another one signed for its request would be a second decision. Only the signed envelope is kept: never a
//! key, and nothing the app could sign with.
use crate::SendFailure;
use agency_proto::{Envelope, EnvelopeId, Signed};
use std::io::Write;

/// An envelope could not be kept or dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotWritten;

/// Where the envelopes of one account on one node are kept.
pub trait KeptStore: Send + Sync {
    /// Every envelope kept. What cannot be read as one is left out.
    fn load(&self) -> Vec<Signed<Envelope>>;
    /// Keeps `document` under its envelope's id.
    fn keep(&self, document: &Signed<Envelope>) -> Result<(), NotWritten>;
    /// Drops the envelope of this id; one that is not kept is no failure.
    fn forget(&self, id: &EnvelopeId) -> Result<(), NotWritten>;
}

/// Keeps nothing: what an app with nowhere to write does, holding its envelopes in memory only.
pub struct NoKeptStore;

impl KeptStore for NoKeptStore {
    fn load(&self) -> Vec<Signed<Envelope>> {
        Vec::new()
    }

    fn keep(&self, _: &Signed<Envelope>) -> Result<(), NotWritten> {
        Err(NotWritten)
    }

    fn forget(&self, _: &EnvelopeId) -> Result<(), NotWritten> {
        Ok(())
    }
}

const NOT_KEPT: &str =
    "a signed decision was not written to disk: a restart before the node's answer forgets it";

/// Posts `document` with `post`, kept from before it goes until the node's answer is final: taken or refused. A store
/// that cannot be written does not hold the decision back: it is then held in memory only, and a line on standard error
/// says so.
pub fn post_kept(
    store: &dyn KeptStore,
    document: &Signed<Envelope>,
    post: impl FnOnce(&Signed<Envelope>) -> Result<(), SendFailure>,
) -> Result<(), SendFailure> {
    if store.keep(document).is_err() {
        // A standard error that cannot be written does not hold the decision back either.
        let _ = writeln!(std::io::stderr(), "agency-desktop: {NOT_KEPT}");
    }
    let result = post(document);
    if matches!(result, Ok(()) | Err(SendFailure::Refused)) {
        let _ = store.forget(&document.body.id);
    }
    result
}
