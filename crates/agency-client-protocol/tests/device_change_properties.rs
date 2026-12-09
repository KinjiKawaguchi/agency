use agency_client_protocol::{prepare_device_removal, ProtocolError};
use agency_proto::{
    canonical::canonical_of, AccountKey, DeviceChange, DeviceOp, Id, Kind, Signed, Timestamp,
};
use proptest::prelude::*;

fn ids() -> impl Strategy<Value = String> {
    "[a-z0-9][a-z0-9-]{0,39}"
}

fn times() -> impl Strategy<Value = String> {
    (
        2000u32..2100,
        1u32..=12,
        1u32..=28,
        0u32..24,
        0u32..60,
        0u32..60,
    )
        .prop_map(|(year, month, day, hour, minute, second)| {
            format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
        })
}

/// What every field of a removal is, generated.
fn removals() -> impl Strategy<Value = (String, String, String, String, String, u8)> {
    (ids(), ids(), ids(), times(), ids(), 1u8..=255)
}

fn key_of(seed: u8) -> AccountKey {
    AccountKey::from_seed([seed; 32])
}

proptest! {
    #[test]
    fn the_text_is_the_kind_line_and_the_removal_asked_and_nothing_else(
        (org, account, device, at, signer, seed) in removals()
    ) {
        let key = key_of(seed);
        let prepared = prepare_device_removal(
            org.clone(), account.clone(), device.clone(), at.clone(), signer.clone(), key.public().encoded(),
        ).unwrap();
        // Written by hand, with members in order: an oracle that shares no code with the library.
        let expected = format!(
            "agency/v1/device\n{{\"account\":\"{account}\",\"at\":\"{at}\",\"device\":\"{device}\",\"op\":\"remove\",\"org\":\"{org}\"}}"
        );
        prop_assert_eq!(prepared.signing_text(), expected.as_bytes());

        let signature = key.sign(&prepared.signing_text());
        let document = prepared.completed(signature.clone()).unwrap();
        let signed: Signed<DeviceChange> = serde_json::from_str(&document).unwrap();
        prop_assert_eq!(signed.signer.as_str(), signer.as_str());
        prop_assert_eq!(&signed.signature, &signature);
        prop_assert_eq!(signed.body.org.as_str(), org.as_str());
        prop_assert_eq!(signed.body.account.as_str(), account.as_str());
        prop_assert_eq!(signed.body.at.as_str(), at.as_str());
        match &signed.body.op {
            DeviceOp::Remove { device: removed } => prop_assert_eq!(removed.as_str(), device.as_str()),
            other => prop_assert!(false, "not a removal: {:?}", other),
        }
        prop_assert!(signed.verify(Kind::Device, &key.public()));
        prop_assert_eq!(document, canonical_of(&signed).unwrap());
    }

    #[test]
    fn a_signature_for_anything_else_never_completes(
        (org, account, device, at, signer, seed) in removals(),
        (other_org, other_device, other_at) in (ids(), ids(), times()),
    ) {
        let key = key_of(seed);
        let prepared = prepare_device_removal(
            org.clone(), account.clone(), device.clone(), at.clone(), signer.clone(), key.public().encoded(),
        ).unwrap();
        let body = |org: &str, device: &str, at: &str| DeviceChange {
            org: Id::parse(org).unwrap(),
            account: Id::parse(&account).unwrap(),
            op: DeviceOp::Remove { device: Id::parse(device).unwrap() },
            at: Timestamp::parse(at).unwrap(),
        };
        let signer_id = Id::parse(&signer).unwrap();
        let by = |kind: Kind, body: DeviceChange, key: &AccountKey| {
            Signed::sign(kind, body, signer_id.clone(), key).unwrap().signature
        };
        let asked = body(&org, &device, &at);
        let mut foreign = vec![
            by(Kind::Envelope, asked.clone(), &key),
            by(Kind::Message, asked.clone(), &key),
            by(Kind::Device, asked.clone(), &key_of(if seed == 1 { 2 } else { 1 })),
        ];
        for (changed_org, changed_device, changed_at) in [
            (&other_org, &device, &at), (&org, &other_device, &at), (&org, &device, &other_at),
        ] {
            let changed = body(changed_org, changed_device, changed_at);
            if changed != asked {
                foreign.push(by(Kind::Device, changed, &key));
            }
        }
        for signature in foreign {
            prop_assert_eq!(prepared.completed(signature), Err(ProtocolError::InvalidSignature));
        }
    }

    #[test]
    fn an_error_holds_none_of_what_was_given(junk in "[!-~]{8,40}", place in 0usize..6) {
        // The marker is in no error's fixed text, so finding it would mean the input was echoed.
        let junk = format!("~{junk}");
        let key = key_of(9).public().encoded();
        let mut fields = [
            "acme".to_owned(), "alice".to_owned(), "d-71857d1d2d3d".to_owned(),
            "2026-11-24T12:00:00Z".to_owned(), "laptop".to_owned(), key,
        ];
        fields[place] = junk.clone();
        let [org, account, device, at, signer, key] = fields;
        let error = prepare_device_removal(org, account, device, at, signer, key).err().unwrap();
        let (shown, debugged) = (error.to_string(), format!("{:?}", error));
        prop_assert!(!shown.contains(&junk));
        prop_assert!(!debugged.contains(&junk));
    }
}
