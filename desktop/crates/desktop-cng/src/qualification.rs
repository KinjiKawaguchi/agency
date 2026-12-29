//! The key under qualification on a physical machine: `CngKey` as a `KeyUnderTest`, with a person at the keyboard for
//! the steps and the observations CNG cannot make for itself.
//!
//! CNG does not say whether it asked for presence, so the person says it: after a signature that returned, the
//! operator is asked whether Windows asked them to confirm it, and only a yes counts as an ask. A cancellation is
//! the person's own: they are told to cancel the next prompt.
use crate::key::{CngKey, NotCreated};
use agency_proto::PublicKey;
use desktop_decide::{
    KeyPolicy, KeyUnderTest, Outcome, Provider, SignRequest, Versions, is_device_reference,
};

/// The provider's name in the record: the app reads the record for this one.
pub const PROVIDER_NAME: &str = "Microsoft Platform Crypto Provider";

/// The person who runs the qualification: told what to do, and asked what they saw.
pub trait Operator {
    fn instruct(&mut self, text: &str);
    fn confirm(&mut self, question: &str) -> bool;
}

/// A key being qualified, with the operator and the count of presence checks the operator confirmed.
pub struct Qualifying<O: Operator> {
    key: CngKey,
    operator: O,
    asks: u32,
}

impl<O: Operator> Qualifying<O> {
    /// Makes the key `name` in the platform provider, replacing one of that name. A name of the form a device key's
    /// reference has is refused with no status, because the key under it may be a person's.
    pub fn create(name: &str, operator: O) -> Result<Self, NotCreated> {
        if is_device_reference(name) {
            return Err(NotCreated {
                step: "refuse a name that a device key may have",
                status: 0,
            });
        }
        Ok(Self {
            key: CngKey::create(name)?,
            operator,
            asks: 0,
        })
    }
}

impl<O: Operator> Provider for Qualifying<O> {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        let outcome = self.key.sign(request);
        let was_asked = match &outcome {
            Outcome::Signed(_) if !request.silent => self
                .operator
                .confirm("Did Windows ask you to confirm that signature?"),
            Outcome::Cancelled => true,
            _ => false,
        };
        if was_asked {
            self.asks += 1;
        }
        outcome
    }
}

impl<O: Operator> KeyUnderTest for Qualifying<O> {
    fn versions(&self) -> Versions {
        Versions {
            os: windows_version(),
            provider: PROVIDER_NAME.into(),
        }
    }

    fn policy(&self) -> KeyPolicy {
        self.key.policy()
    }

    fn public_key(&self) -> PublicKey {
        self.key.public_key()
    }

    fn presence_asks(&self) -> u32 {
        self.asks
    }

    fn refuses_private_export(&mut self) -> bool {
        self.key.refuses_private_export()
    }

    fn reopen(&mut self) -> bool {
        self.key.reopen()
    }

    fn cancel_next(&mut self) {
        self.operator.instruct("Cancel the next Windows prompt.");
    }

    fn lose_key(&mut self) {
        self.key.delete();
    }
}

/// The version line of Windows, as `ver` prints it.
fn windows_version() -> String {
    std::process::Command::new("cmd")
        .args(["/C", "ver"])
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map_or_else(|| "unknown".to_owned(), |text| text.trim().to_owned())
}
