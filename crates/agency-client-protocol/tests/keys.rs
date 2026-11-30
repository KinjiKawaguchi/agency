mod common;

use agency_client_protocol::{public_key_details, ProtocolError};
use base64::{engine::general_purpose::STANDARD, Engine};
use common::{text, vectors};

#[test]
fn public_identities_match_the_shared_vectors() {
    let vectors = vectors();
    let account = public_key_details(text(&vectors, "publicKey")).unwrap();
    assert_eq!(account.fingerprint, text(&vectors, "fingerprint"));
    assert!(account.is_ed25519);
    let vector = &vectors["p256Device"];
    let device = public_key_details(text(vector, "publicKey")).unwrap();
    assert_eq!(device.public_key, text(vector, "publicKey"));
    assert_eq!(device.fingerprint, text(vector, "fingerprint"));
    assert_eq!(device.pairing_code, text(vector, "pairingCode"));
    assert_eq!(device.device_id, text(vector, "deviceId"));
    assert!(!device.is_ed25519);
}

#[test]
fn malformed_small_order_and_noncanonical_keys_are_refused() {
    let vectors = vectors();
    let weak = vectors["weakKeys"].as_object().unwrap().values();
    let invalid = [String::new(), "p256:AA==".into(), "x".repeat(129)]
        .into_iter()
        .chain(weak.flat_map(|group| {
            group
                .as_array()
                .unwrap()
                .iter()
                .map(|key| text(key, "publicKey"))
        }));
    for key in invalid {
        assert_eq!(
            public_key_details(key).unwrap_err(),
            ProtocolError::InvalidPublicKey
        );
    }
}

#[test]
fn compressed_off_curve_wrong_prefix_and_unpadded_keys_are_refused() {
    let vectors = vectors();
    let public_key = text(&vectors["p256Device"], "publicKey");
    let point = STANDARD
        .decode(public_key.strip_prefix("p256:").unwrap())
        .unwrap();
    let compressed = [vec![0x02], point[1..33].to_vec()].concat();
    let off_curve: Vec<_> = point
        .iter()
        .enumerate()
        .map(|(index, &byte)| if index == 64 { byte ^ 1 } else { byte })
        .collect();
    let wrong_prefix = [vec![0x05], point[1..].to_vec()].concat();
    let invalid =
        [compressed, off_curve, wrong_prefix].map(|raw| format!("p256:{}", STANDARD.encode(raw)));
    for key in invalid.into_iter().chain([
        public_key.trim_end_matches('=').to_owned(),
        text(&vectors, "publicKey").trim_end_matches('=').to_owned(),
    ]) {
        let error = public_key_details(key).unwrap_err();
        assert_eq!(error, ProtocolError::InvalidPublicKey);
        assert_eq!(error.to_string(), "Invalid public key");
    }
}
