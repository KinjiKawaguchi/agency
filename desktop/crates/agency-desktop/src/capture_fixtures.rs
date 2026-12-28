//! The throwaway key of hosted captures. The capture build turns on the `capture-fixtures` feature and passes
//! `--development-signer` with `--development-node` and `--development-account`: the app then has a key made at
//! start, held in memory only, never written or logged, that signs what the person confirms, and the decision is
//! posted to the disposable node, which refuses it because the key is not one of the account's devices. The builds
//! that ship do not have the feature, so the flag is not in them: it is an unknown argument there.
use crate::inbox::confirm::{Deliver, Ready, Signing};
use crate::launch::{Mode, USAGE};
use agency_proto::{Envelope, Id, PublicKey, Signed};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_client::{ClientIdentity, DevelopmentTransport};
use desktop_decide::{Outcome, Provider, SendFailure, SignRequest, Signer};
use desktop_inbox::AccountKey;
use p256::ecdsa::signature::hazmat::PrehashSigner;
use p256::ecdsa::{Signature, SigningKey};
use std::ffi::OsString;
use std::sync::{Arc, Mutex};

pub const FLAG: &str = "--development-signer";

/// The arguments without the flag, and whether it was given. Given twice is a usage error, as any option is.
pub fn take_flag(
    args: impl IntoIterator<Item = OsString>,
) -> Result<(Vec<OsString>, bool), &'static str> {
    let (flags, rest): (Vec<_>, Vec<_>) = args.into_iter().partition(|arg| arg == FLAG);
    match flags.len() {
        0 => Ok((rest, false)),
        1 => Ok((rest, true)),
        _ => Err(USAGE),
    }
}

/// The key is for a development run that reads an account's inbox: without one there is nobody to sign for.
pub fn check(is_requested: bool, mode: &Mode) -> Result<(), &'static str> {
    match mode {
        Mode::Development {
            account: Some(_), ..
        } => Ok(()),
        _ if is_requested => Err(USAGE),
        _ => Ok(()),
    }
}

/// A key made from the system's randomness, which signs without asking anyone.
struct ThrowawayKey {
    key: SigningKey,
}

impl ThrowawayKey {
    fn generate() -> Option<Self> {
        loop {
            let mut bytes = [0_u8; 32];
            getrandom::fill(&mut bytes).ok()?;
            if let Ok(key) = SigningKey::from_slice(&bytes) {
                return Some(Self { key });
            }
        }
    }

    fn public(&self) -> Option<PublicKey> {
        let point = self.key.verifying_key().to_sec1_point(false);
        PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).ok()
    }
}

impl Provider for ThrowawayKey {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        match self.key.sign_prehash(&request.digest) {
            Ok(signature) => {
                let signature: Signature = signature;
                Outcome::Signed(signature.normalize_s().to_bytes().to_vec())
            }
            Err(_) => Outcome::Failed,
        }
    }
}

/// How a node's answer to a posted decision reads to the person: not reached, not accepted, or something else.
pub fn failure_of(status: Option<u16>) -> Option<SendFailure> {
    match status {
        None => Some(SendFailure::Unreachable),
        Some(200..=299) => None,
        Some(400..=499) => Some(SendFailure::Refused),
        Some(_) => Some(SendFailure::Other),
    }
}

fn deliver(address: String) -> Deliver {
    Arc::new(move |document: &Signed<Envelope>| {
        let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)
            .map_err(|_| SendFailure::Other)?;
        let transport = DevelopmentTransport::new(&address).map_err(|_| SendFailure::Other)?;
        let body = serde_json::to_vec(&serde_json::json!({ "envelope": document }))
            .map_err(|_| SendFailure::Other)?;
        let answer = transport.post_envelope(
            document.body.org.as_str(),
            document.body.team.as_str(),
            body,
            &identity,
        );
        match failure_of(answer.ok().map(|answer| answer.status)) {
            Some(failure) => Err(failure),
            None => Ok(()),
        }
    })
}

/// A new throwaway key as a device of `account`: who signs with it, and the key. It is in memory alone.
pub fn throwaway(account: &AccountKey) -> Option<(Signer, Arc<Mutex<dyn Provider + Send>>)> {
    let key = ThrowawayKey::generate()?;
    let public = key.public()?;
    let signer = Signer {
        account: Id::parse(account.id()).ok()?,
        device: public.device_id(),
        key: public,
    };
    let provider: Arc<Mutex<dyn Provider + Send>> = Arc::new(Mutex::new(key));
    Some((signer, provider))
}

/// The signing of a capture run: the throwaway key as the account's device, and the delivery to the disposable node.
pub fn signing(account: &AccountKey, address: &str) -> Option<Signing> {
    let (signer, provider) = throwaway(account)?;
    Some(Signing::Ready(Box::new(Ready {
        signer,
        provider,
        deliver: deliver(address.to_owned()),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use desktop_words::Words;

    const ADDRESS: &str = "http://127.0.0.1:4711";

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_flag_is_taken_out_once_and_twice_is_a_usage_error() {
        assert_eq!(
            take_flag(args(&["--development-node", ADDRESS])),
            Ok((args(&["--development-node", ADDRESS]), false))
        );
        assert_eq!(
            take_flag(args(&["--development-node", ADDRESS, FLAG])),
            Ok((args(&["--development-node", ADDRESS]), true))
        );
        assert_eq!(take_flag(args(&[FLAG, "--smoke", FLAG])), Err(USAGE));
    }

    #[test]
    fn the_flag_needs_a_development_node_with_an_account() {
        let account = AccountKey::new(ADDRESS, "alice").unwrap();
        let with_account = Mode::Development {
            address: ADDRESS.into(),
            words: Words::English,
            account: Some(account),
            is_dark: None,
        };
        let without_account = Mode::Development {
            address: ADDRESS.into(),
            words: Words::English,
            account: None,
            is_dark: None,
        };
        assert_eq!(check(true, &with_account), Ok(()));
        assert_eq!(check(true, &without_account), Err(USAGE));
        assert_eq!(check(true, &Mode::Normal), Err(USAGE));
        assert_eq!(check(true, &Mode::Smoke), Err(USAGE));
        assert_eq!(check(false, &Mode::Normal), Ok(()));
        let origin = desktop_client::NodeOrigin::new("https://home.example.com").unwrap();
        let node = Mode::Node {
            origin,
            words: Words::English,
            is_dark: None,
        };
        assert_eq!(check(true, &node), Err(USAGE));
    }

    #[test]
    fn each_start_has_a_key_of_its_own_that_signs_what_verifies() {
        let account = AccountKey::new(ADDRESS, "alice").unwrap();
        let first = signing(&account, ADDRESS).unwrap();
        let second = signing(&account, ADDRESS).unwrap();
        let (Signing::Ready(first), Signing::Ready(second)) = (first, second) else {
            panic!("a key was made");
        };
        assert_ne!(first.signer.device, second.signer.device);
        assert_ne!(first.signer.key, second.signer.key);
    }

    #[test]
    fn what_the_key_signs_verifies_against_its_public_key() {
        use p256::ecdsa::signature::hazmat::PrehashVerifier;
        let mut key = ThrowawayKey::generate().unwrap();
        let digest = [7_u8; 32];
        let request = SignRequest {
            key: key.public().unwrap(),
            digest,
            silent: false,
        };
        let Outcome::Signed(bytes) = key.sign(&request) else {
            panic!("the key signs");
        };
        let signature = Signature::from_slice(&bytes).unwrap();
        assert!(
            key.key
                .verifying_key()
                .verify_prehash(&digest, &signature)
                .is_ok()
        );
    }

    /// A node that knows no device of this key: it answers every post with a refusal, once.
    fn refusing_node() -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let listener = (4700..=4799)
            .find_map(|port| std::net::TcpListener::bind(("127.0.0.1", port)).ok())
            .expect("a disposable port is free");
        let address = format!("http://{}", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut seen = Vec::new();
            let mut chunk = [0_u8; 4096];
            while !String::from_utf8_lossy(&seen).contains("\r\n\r\n{") {
                let read = stream.read(&mut chunk).unwrap();
                seen.extend_from_slice(&chunk[..read]);
            }
            let body = br#"{"error":"the key is not a device of this account"}"#;
            let head = format!(
                "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
            String::from_utf8_lossy(&seen).into_owned()
        });
        (address, worker)
    }

    #[test]
    fn a_decision_signed_with_the_throwaway_key_is_refused_by_a_node_that_does_not_know_it() {
        let (address, node) = refusing_node();
        let account = AccountKey::new(&address, "alice").unwrap();
        let Some(Signing::Ready(ready)) = signing(&account, &address) else {
            panic!("a key was made");
        };
        let document: Signed<Envelope> = serde_json::from_value(serde_json::json!({
            "body": {
                "id": "00000000000000000000000000000000", "kind": "answer", "org": "acme", "team": "app",
                "target": "r-1", "payload": { "text": "", "choice": "a" }, "account": "alice",
                "at": "2026-01-01T00:00:00Z"
            },
            "signer": "alice",
            "signature": "AA"
        }))
        .unwrap();
        assert_eq!((ready.deliver)(&document), Err(SendFailure::Refused));
        let request = node.join().unwrap();
        assert!(request.starts_with("POST /api/orgs/acme/teams/app/envelopes "));
        assert!(request.contains("\"envelope\""));
    }

    #[test]
    fn a_node_that_refuses_the_decision_reads_as_not_accepted() {
        assert_eq!(failure_of(Some(200)), None);
        assert_eq!(failure_of(Some(403)), Some(SendFailure::Refused));
        assert_eq!(failure_of(Some(422)), Some(SendFailure::Refused));
        assert_eq!(failure_of(Some(503)), Some(SendFailure::Other));
        assert_eq!(failure_of(None), Some(SendFailure::Unreachable));
    }
}
