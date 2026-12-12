//! Builders of the vectors of canonical JSON and of P-256 device keys.
#![allow(dead_code)]
use super::*;

/// Canonical JSON edge cases another implementation must write byte for byte: text people type (non-ASCII,
/// astral emoji, quotes, backslashes, slashes, control characters, U+007F, U+2028, precomposed and
/// decomposed characters, which are never normalized), keys whose UTF-8 order
/// differs from their UTF-16 order, nulls, integers, and a mock part's page with quotes, `<`, `&`, tabs, newlines,
/// non-ASCII and a `data:` image, and an explanation's page with an inline script and a library of the list.
pub fn canonical_cases() -> serde_json::Value {
    let cases = [
        (
            "non-ASCII",
            serde_json::json!({ "text": "リリースは来週に 🚀 Ünïcødé" }),
        ),
        (
            "quotes, backslash, slash",
            serde_json::json!({ "text": "\"quoted\" back\\slash /slash </script>" }),
        ),
        (
            "control characters",
            serde_json::json!({ "text": "line\nnext\ttab\rreturn\u{8}\u{c}\u{0}\u{1f}" }),
        ),
        (
            "precomposed and decomposed, unnormalized",
            serde_json::json!({ "text": "caf\u{e9} cafe\u{301} \u{30ac} \u{30ab}\u{3099}" }),
        ),
        (
            "DEL and line separators",
            serde_json::json!({ "text": "\u{7f} \u{2028} \u{2029}" }),
        ),
        (
            "keys by UTF-8 bytes",
            serde_json::json!({ "😀": 1, "～": 2, "日本": 3, "Z": 4, "a": 5, "": 6 }),
        ),
        (
            "nulls",
            serde_json::json!({ "a": null, "b": [null, 1], "c": { "d": null } }),
        ),
        (
            "integers",
            serde_json::json!({ "zero": 0, "negative": -1, "max": 9_007_199_254_740_991_i64 }),
        ),
        (
            "a mock part (agency#1644)",
            serde_json::json!({
                "type": "mock",
                "title": "Layout B: \"passkey\" first",
                "html": "<!doctype html>\n<html><head><style>\n\tp { font: 14px \"Noto Sans\", sans-serif; }\n</style></head>\n<body><p class=\"a&amp;b\">ログイン &lt;Sign in&gt; é \u{1f510}</p><img src=\"data:image/png;base64,iVBORw0KGgo=\" alt=\"\"></body></html>\n",
                "fallback": "A card with a \"Continue\" button,\nthen the email field."
            }),
        ),
        (
            "an explanation's page (agency#4109)",
            serde_json::json!({
                "summary": "Pick the chart for the weekly report.",
                "background": { "about": "", "whyNow": "", "ifNobodyDecides": "" },
                "parts": [],
                "page": {
                    "html": "<!doctype html>\n<html><head><script src=\"https://cdn.jsdelivr.net/npm/chart.js@4.4.1/dist/chart.umd.js\"></script></head>\n<body><canvas id=\"c\"></canvas><script>\n\tnew Chart(document.getElementById(\"c\"), { type: \"bar\", data: { labels: [\"週 1\", \"週 2\"], datasets: [{ data: [3, 5] }] } });\n</script></body></html>\n",
                    "fallback": "A bar chart: week 1 at 3, week 2 at 5."
                }
            }),
        ),
    ];
    cases
        .into_iter()
        .map(|(name, value)| {
            let text = agency_proto::canonical::canonical(&value);
            serde_json::json!({ "name": name, "value": value, "canonical": text })
        })
        .collect()
}

/// A P-256 device key from a fixed private scalar, and its signature over the comment envelope's signed
/// text. ECDSA here follows RFC 6979, so the signature repeats; signatures from other signers differ and
/// must still verify.
pub fn p256_device(comment: &str) -> serde_json::Value {
    use base64::Engine;
    use p256::ecdsa::signature::Signer;
    let (key, public) = p256_key(0x0b);
    let message = Kind::Envelope.message(comment);
    let signature: p256::ecdsa::Signature =
        Signer::<p256::ecdsa::Signature>::sign(&key, &message).normalize_s();
    let signature = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
    assert!(public.verify(&message, &signature));
    serde_json::json!({
        "privateKey": "0b".repeat(32),
        "publicKey": public.encoded(),
        "fingerprint": public.fingerprint(),
        "pairingCode": public.pairing_code(),
        "deviceId": public.device_id(),
        "commentSignature": signature,
    })
}

/// The comment envelope's signature by the P-256 device (scalar `0b`) with its low `s`, which every node takes,
/// and the same signature with its high `s` (`n - s`), which no node takes: a P-256 signature is taken with the
/// low `s` only, so that a document has one valid signature for each key.
pub fn p256_high_s(comment: &str) -> serde_json::Value {
    use base64::Engine;
    use p256::ecdsa::signature::Signer;
    let (key, public) = p256_key(0x0b);
    let message = Kind::Envelope.message(comment);
    let low: p256::ecdsa::Signature = key.sign(&message);
    let low = low.normalize_s();
    let high = p256::ecdsa::Signature::from_scalars(low.r(), -*low.s()).unwrap();
    let encode = |signature: p256::ecdsa::Signature| {
        base64::engine::general_purpose::STANDARD.encode(signature.to_bytes())
    };
    assert!(public.verify(&message, &encode(low)));
    assert!(!public.verify(&message, &encode(high)));
    serde_json::json!({
        "publicKey": public.encoded(),
        "signedText": String::from_utf8(message).unwrap(),
        "lowS": encode(low),
        "highS": encode(high),
    })
}

/// A P-256 key from a fixed private scalar.
pub fn p256_key(byte: u8) -> (p256::ecdsa::SigningKey, agency_proto::PublicKey) {
    use base64::Engine;
    let key = p256::ecdsa::SigningKey::from_slice(&[byte; 32]).unwrap();
    let point = key.verifying_key().to_sec1_point(false);
    let encoded = base64::engine::general_purpose::STANDARD.encode(point.as_bytes());
    let public = agency_proto::PublicKey::try_from(format!("p256:{encoded}")).unwrap();
    (key, public)
}

/// A device change signed by the P-256 device (scalar `0b`), as the iPhone app signs one: the canonical
/// JSON, the signed text, the signer's device id, and the signature.
pub fn p256_signed_change(change: &DeviceChange) -> serde_json::Value {
    use base64::Engine;
    use p256::ecdsa::signature::Signer;
    let (key, public) = p256_key(0x0b);
    let canonical = canonical_of(change).unwrap();
    let message = Kind::Device.message(&canonical);
    let signature: p256::ecdsa::Signature =
        Signer::<p256::ecdsa::Signature>::sign(&key, &message).normalize_s();
    let signature = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
    assert!(public.verify(&message, &signature));
    serde_json::json!({
        "canonical": canonical,
        "signedText": String::from_utf8(message).unwrap(),
        "signer": public.device_id(),
        "signature": signature,
    })
}

/// Device changes signed by a P-256 device: it adds a second P-256 device (a nested `device`) and removes
/// it again (a bare device id).
pub fn device_change_p256() -> serde_json::Value {
    let (_, tablet) = p256_key(0x0c);
    let at = Timestamp::parse(AT).unwrap();
    let add = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(Device::new(
                id("tablet"),
                "Tablet".into(),
                tablet,
                at.clone(),
            )),
        },
        at: at.clone(),
    };
    let remove = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Remove {
            device: id("tablet"),
        },
        at,
    };
    serde_json::json!({
        "signerKey": p256_key(0x0b).1.encoded(),
        "add": p256_signed_change(&add),
        "remove": p256_signed_change(&remove),
    })
}

/// A rename of a device (an op `rename` with the device's id and its new label), signed by an Ed25519 device
/// (seed `09`, the laptop) and by the P-256 device (scalar `0b`), as a browser and the iPhone app sign one.
pub fn device_change_rename() -> serde_json::Value {
    let at = Timestamp::parse(AT).unwrap();
    let rename = |device: &str, label: &str| DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Rename {
            device: id(device),
            label: label.into(),
        },
        at: at.clone(),
    };
    let laptop_key = AccountKey::from_seed([9u8; 32]);
    let by_laptop = rename("laptop", "Work laptop");
    let signed = Signed::sign(Kind::Device, by_laptop.clone(), id("laptop"), &laptop_key).unwrap();
    serde_json::json!({
        "ed25519": {
            "canonical": canonical_of(&by_laptop).unwrap(),
            "signer": "laptop",
            "signature": signed.signature,
        },
        "p256": p256_signed_change(&rename("tablet", "Work tablet 日本語")),
    })
}

/// Removals of a device that is listed under a pairing-code id, as the Android app prepares them: signed by an
/// Ed25519 device and by the P-256 device (scalar `0b`), each with the public key the library reads.
pub fn device_change_remove() -> serde_json::Value {
    let remove = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Remove {
            device: id("d-71857d1d2d3d"),
        },
        at: Timestamp::parse(AT).unwrap(),
    };
    let laptop_key = AccountKey::from_seed([9u8; 32]);
    let signed = Signed::sign(Kind::Device, remove.clone(), id("laptop"), &laptop_key).unwrap();
    let mut p256 = p256_signed_change(&remove);
    p256["publicKey"] = serde_json::json!(p256_key(0x0b).1.encoded());
    serde_json::json!({
        "ed25519": {
            "canonical": canonical_of(&remove).unwrap(),
            "signedText": String::from_utf8(Kind::Device.message(&canonical_of(&remove).unwrap())).unwrap(),
            "signer": "laptop",
            "signature": signed.signature,
        },
        "p256": p256,
    })
}

/// A member's message signed by the P-256 device (scalar `0b`), as the iPhone app and a browser sign one: the
/// canonical JSON, the signer's device id, its public key, and the signature over `agency/v1/message`.
pub fn message_p256(message: &agency_proto::Message) -> serde_json::Value {
    use base64::Engine;
    use p256::ecdsa::signature::Signer;
    let (key, public) = p256_key(0x0b);
    let canonical = agency_proto::canonical::canonical_of(message).unwrap();
    let text = Kind::Message.message(&canonical);
    let signature: p256::ecdsa::Signature =
        Signer::<p256::ecdsa::Signature>::sign(&key, &text).normalize_s();
    let signature = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
    let signed = agency_proto::Signed {
        body: message.clone(),
        signer: public.device_id(),
        signature: signature.clone(),
        unit: None,
        sequence: None,
        note: None,
    };
    assert!(signed.verify(Kind::Message, &public));
    assert!(!signed.verify(Kind::Envelope, &public));
    serde_json::json!({
        "canonical": canonical,
        "signer": public.device_id(),
        "publicKey": public.encoded(),
        "signature": signature,
    })
}

/// A device change that adds a device stating `custody`, signed by the laptop device (seed 9), as an approving client
/// signs one: the custody inside `device`, so its canonical keys run `addedAt`, `custody`, `id`, `label`, `publicKey`.
pub fn device_change_with_custody(custody: agency_proto::Custody) -> serde_json::Value {
    let laptop = agency_proto::AccountKey::from_seed([9u8; 32]);
    let tablet = agency_proto::AccountKey::from_seed([0x74; 32]).public();
    let device = Device::new(
        tablet.device_id(),
        "Tablet".into(),
        tablet,
        agency_proto::Timestamp::parse(AT).unwrap(),
    )
    .with_custody(custody);
    let change = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(device),
        },
        at: agency_proto::Timestamp::parse(AT).unwrap(),
    };
    let signed = Signed::sign(Kind::Device, change.clone(), id("laptop"), &laptop).unwrap();
    let canonical = agency_proto::canonical::canonical_of(&change).unwrap();
    assert!(
        canonical.contains("\"addedAt\":\"2026-11-24T12:00:00Z\",\"custody\":"),
        "{canonical}"
    );
    serde_json::json!({ "canonical": canonical, "signer": "laptop", "signature": signed.signature })
}
