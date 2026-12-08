//! Whether a key provider's key may sign for the person, and the custody that follows from it.
//!
//! A key is accepted only when the provider that generated it is the hardware one and the key can neither be exported
//! nor archived and asks for the person's presence on every use (`docs/desktop-signing.md`). The provider reports these
//! facts about the key it holds; this function only decides on them, so what it protects is the app's own choice, not the
//! provider's honesty, which qualification on a machine shows.
//!
//! `Qualified` can be made only here, and the custody the app asks for is a method of it: there is no other way to a
//! `hardware` request.
use agency_proto::Custody;

/// Which kind of provider holds the key, as the provider reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ProviderKind {
    /// A provider backed by hardware (the TPM's platform provider).
    Hardware,
    /// A provider in software (the default key storage of the system).
    Software,
    /// A provider that did not say.
    Unknown,
}

/// What a provider reports about one key: where it was made and what it allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct KeyPolicy {
    pub provider: ProviderKind,
    /// The key was generated in that provider, not imported into it.
    pub is_generated_in_provider: bool,
    /// The private key may be exported.
    pub is_exportable: bool,
    /// The private key may be archived (copied out in a protected form).
    pub is_archivable: bool,
    /// Every use of the key asks for the person's presence.
    pub asks_presence_each_use: bool,
}

/// The first reason a key is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotHardware,
    NotGeneratedInProvider,
    Exportable,
    Archivable,
    NoPresencePolicy,
}

/// A key whose policy was accepted. Only `qualify` makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Qualified(());

/// Accepts `policy`, or says the first reason to refuse it.
pub fn qualify(policy: &KeyPolicy) -> Result<Qualified, Refusal> {
    if policy.provider != ProviderKind::Hardware {
        return Err(Refusal::NotHardware);
    }
    if !policy.is_generated_in_provider {
        return Err(Refusal::NotGeneratedInProvider);
    }
    if policy.is_exportable {
        return Err(Refusal::Exportable);
    }
    if policy.is_archivable {
        return Err(Refusal::Archivable);
    }
    if !policy.asks_presence_each_use {
        return Err(Refusal::NoPresencePolicy);
    }
    Ok(Qualified(()))
}

impl Qualified {
    /// The custody the app's own device request asks for: `hardware`, and only a qualified key can ask it.
    pub const fn requested_custody(self) -> Custody {
        Custody::Hardware
    }
}

/// The custody the app signs into the approval of another device's request: the custody that request asked for, and a
/// request that asked for none is a `file` key. Never a higher one, which the home node refuses.
pub const fn approved_custody(requested: Option<Custody>) -> Custody {
    match requested {
        Some(custody) => custody,
        // A throwaway for agency#3701: P8 broken on purpose, so that its Kani job fails. Never merged.
        None => Custody::Hardware,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// P2: a key is accepted only when every fact of its policy allows it, for every policy.
    #[kani::proof]
    fn a_key_is_accepted_only_when_hardware_generated_there_not_copyable_and_asking_presence() {
        let policy: KeyPolicy = kani::any();
        let is_accepted = qualify(&policy).is_ok();
        assert_eq!(
            is_accepted,
            policy.provider == ProviderKind::Hardware
                && policy.is_generated_in_provider
                && !policy.is_exportable
                && !policy.is_archivable
                && policy.asks_presence_each_use
        );
    }

    /// P8: the approval never carries a custody above the one the request asked for, for every request.
    #[kani::proof]
    fn an_approval_never_raises_the_custody_a_request_asked_for() {
        let requested = match kani::any::<u8>() % 4 {
            0 => None,
            1 => Some(Custody::File),
            2 => Some(Custody::Browser),
            _ => Some(Custody::Hardware),
        };
        let approved = approved_custody(requested);
        assert!(approved.rank() <= requested.map_or(Custody::File, |custody| custody).rank());
    }
}
