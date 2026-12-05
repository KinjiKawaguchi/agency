//! The replay record keys on the signature as text. That equals keying on its bytes only if one signature has one
//! accepted spelling: every other base64 spelling of the same 64 bytes (trailing bits, missing padding, a line break,
//! URL-safe letters, spaces) must fail the check.
use agency_proto::agent_call::AgentCall;
use agency_proto::AccountKey;

#[test]
fn a_signature_has_one_accepted_spelling() {
    let key = AccountKey::from_seed([7; 32]);
    let mut accepted_spellings = 0;
    for seed in 0u8..64 {
        let call = AgentCall::new(
            "GET",
            &format!("/x?{seed}"),
            b"",
            "2026-12-03T12:00:00Z",
            "aud",
        );
        let signature = call.sign(&key);
        assert!(call.is_signed_by(&key.public(), &signature));
        let body = signature.trim_end_matches('=');
        let last = body.chars().last().unwrap();
        let alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let index = alphabet.find(last).unwrap();
        let mut spellings: Vec<String> = (0..16)
            .map(|bits| alphabet.as_bytes()[(index & !15) | bits] as char)
            .filter(|other| *other != last)
            .map(|other| format!("{}{}==", &body[..body.len() - 1], other))
            .collect();
        spellings.push(body.to_owned());
        spellings.push(format!("{signature}\n"));
        spellings.push(format!(" {signature}"));
        spellings.push(signature.replace('+', "-").replace('/', "_"));
        for spelling in spellings.iter().filter(|spelling| **spelling != signature) {
            if call.is_signed_by(&key.public(), spelling) {
                accepted_spellings += 1;
                eprintln!("also accepted: {spelling:?} for {signature:?}");
            }
        }
    }
    assert_eq!(accepted_spellings, 0);
}
