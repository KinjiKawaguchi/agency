//! The Windows key provider of the desktop app: a P-256 key of the TPM-backed platform provider of CNG, asked for
//! the person's presence on every signature, behind the `KeyStore` port of `desktop-decide`: its keys are `RawKey`s, and the app signs only with a `DeviceKey` made of one.
//!
//! What the provider answers about the key (its implementation type, its export policy, its UI policy) is read from
//! the key, never assumed, so `desktop-decide` decides on facts. Whether CNG really asks for a fresh presence check
//! on each signature is not something the key can say: the qualification run on a physical machine asks the person.
#![cfg(windows)]

mod handle;
mod key;
mod qualification;
mod status;
mod store;

pub use key::{CngKey, NotCreated};
pub use qualification::{Operator, PROVIDER_NAME, Qualifying};
pub use store::CngStore;
