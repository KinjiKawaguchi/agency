//! The node's proof on a call of an op that changes a team's work (agency#5114; docs/protocol.md, "The node's proof on
//! a call that changes work"). A runtime cannot tell the node from another process of the same account, so with the
//! harness asking for it (`nodeProof` in `describe`'s `features`) each call of `prioritize`, `moveTicket`,
//! `createTicket`, `setStatus` and `assign` carries `proof: { at, id, sig }`: the node key's signature of the mark `agency-runtime-op/v1`, the
//! time, a once-only id and the SHA-256 of the canonical JSON of the whole body without its `proof`, one on each line.
//! The hash makes the signature name every member of the body, one the runtime does not read included.
use crate::agent_tools::MOVE_TICKET_OP;
use crate::canonical::canonical;
use crate::clock::{self, OffsetDateTime, UtcOffset};
use crate::create_ticket::CREATE_TICKET_OP;
use crate::digest::sha256_hex;
use crate::prioritize::PRIORITIZE_OP;
use crate::ticket_change::{ASSIGN_OP, SET_STATUS_OP};
use crate::{AccountKey, PublicKey};
use serde_json::{json, Map, Value};

/// What `describe` lists in `features` when the runtime asks for a proof.
pub const NODE_PROOF_FEATURE: &str = "nodeProof";

/// The first line of the signed text: what the signature is for. No kind line of a signed document starts like it
/// (`agency/`), so a signature made for anything else does not stand for a call, nor this one for anything else.
pub const PROOF_MARK: &str = "agency-runtime-op/v1";

/// The member of a call that holds the proof.
pub const PROOF_MEMBER: &str = "proof";

/// The ops whose call carries a proof: the ones that change a team's work.
pub const PROVED_OPS: [&str; 5] = [
    PRIORITIZE_OP,
    MOVE_TICKET_OP,
    CREATE_TICKET_OP,
    SET_STATUS_OP,
    ASSIGN_OP,
];

/// Whether a call of `op` carries a proof when the runtime asks for it.
pub fn is_proved_op(op: &str) -> bool {
    PROVED_OPS.contains(&op)
}

/// Why a call is not given a proof. Nothing is sent then: a call that cannot be named exactly is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The body is not a JSON object, or already has a `proof`.
    NotABody,
    /// A number of the body is not an integer, or is one beyond plus or minus 2^53 - 1: it has no canonical text that
    /// every reader writes alike.
    NotAnInteger,
    /// `at` is not `YYYY-MM-DDTHH:MM:SSZ` of a real time.
    BadTime,
    /// `id` is not 32 lower-case hexadecimal digits.
    BadId,
}

/// `now` as a proof's `at`: `YYYY-MM-DDTHH:MM:SSZ`, in UTC, to the second.
pub fn proof_time(now: OffsetDateTime) -> String {
    clock::format(now.to_offset(UtcOffset::UTC))
}

/// Whether `at` is exactly `YYYY-MM-DDTHH:MM:SSZ` and a real time.
pub fn is_proof_time(at: &str) -> bool {
    clock::parse(at).is_some_and(|time| clock::format(time) == at)
}

/// Whether `id` is 32 lower-case hexadecimal digits.
pub fn is_proof_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The largest whole number every reader of the call holds exactly: 2^53 - 1. A number beyond it, in either direction,
/// is not taken into a proof, because a reader that holds numbers as doubles would write another text for it.
const MAX_EXACT_INTEGER: u64 = (1 << 53) - 1;

/// Whether every number under `value` is an integer of at most `MAX_EXACT_INTEGER` in size.
fn is_integers_only(value: &Value) -> bool {
    match value {
        Value::Number(number) => number
            .as_i64()
            .is_some_and(|whole| whole.unsigned_abs() <= MAX_EXACT_INTEGER),
        Value::Array(items) => items.iter().all(is_integers_only),
        Value::Object(members) => members.values().all(is_integers_only),
        _ => true,
    }
}

/// The lower-case hexadecimal SHA-256 of the canonical JSON of `body` without its `proof` member.
pub fn body_hash(body: &Value) -> Result<String, Refused> {
    let Value::Object(members) = body else {
        return Err(Refused::NotABody);
    };
    let bare: Map<String, Value> = members
        .iter()
        .filter(|(name, _)| name.as_str() != PROOF_MEMBER)
        .map(|(name, one)| (name.clone(), one.clone()))
        .collect();
    let bare = Value::Object(bare);
    if !is_integers_only(&bare) {
        return Err(Refused::NotAnInteger);
    }
    Ok(sha256_hex(canonical(&bare).as_bytes()))
}

/// The text the key signs: the mark, `at`, `id` and the body's hash, each on a line of its own.
pub fn signed_text(at: &str, id: &str, hash: &str) -> String {
    [PROOF_MARK, "\n", at, "\n", id, "\n", hash].concat()
}

/// `body` with its proof: `key`'s signature of this one call at `at` under `id`. The body is the whole call, and has
/// none yet.
pub fn prove(body: &Value, key: &AccountKey, at: &str, id: &str) -> Result<Value, Refused> {
    let Value::Object(members) = body else {
        return Err(Refused::NotABody);
    };
    if members.contains_key(PROOF_MEMBER) {
        return Err(Refused::NotABody);
    }
    if !is_proof_time(at) {
        return Err(Refused::BadTime);
    }
    if !is_proof_id(id) {
        return Err(Refused::BadId);
    }
    let hash = body_hash(body)?;
    let sig = key.sign(signed_text(at, id, &hash).as_bytes());
    let mut proved = members.clone();
    proved.insert(
        PROOF_MEMBER.to_owned(),
        json!({ "at": at, "id": id, "sig": sig }),
    );
    Ok(Value::Object(proved))
}

/// Whether `call` carries a proof that `key` made of it as it stands: the proof has `at`, `id` and `sig` and no other
/// member, `at` and `id` are of their shapes, and the signature is the key's over the text of the call without its
/// proof. This is the harness's check without its window of time and its record of ids.
pub fn is_proved_by(call: &Value, key: &PublicKey) -> bool {
    let Some(Value::Object(proof)) = call.get(PROOF_MEMBER) else {
        return false;
    };
    let text = |name: &str| proof.get(name).and_then(Value::as_str);
    let (Some(at), Some(id), Some(sig)) = (text("at"), text("id"), text("sig")) else {
        return false;
    };
    is_taken(key, proof.len(), (at, id, sig), body_hash(call))
}

/// The decision on a proof taken apart: it has three members (`at`, `id` and `sig`), `at` and `id` are of their shapes,
/// the call has a hash (`hash`), and `sig` is the key's over the text of `at`, `id` and that hash.
pub fn is_taken(
    key: &PublicKey,
    members: usize,
    (at, id, sig): (&str, &str, &str),
    hash: Result<String, Refused>,
) -> bool {
    if members != 3 || !is_proof_time(at) || !is_proof_id(id) {
        return false;
    }
    hash.is_ok_and(|hash| key.verify(signed_text(at, id, &hash).as_bytes(), sig))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;
    use proptest::prelude::*;

    const AT: &str = "2026-12-19T18:00:00Z";
    const ID: &str = "00112233445566778899aabbccddeeff";

    fn call() -> Value {
        json!({
            "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "prioritize", "target": "app#12",
            "priority": "high", "by": "alice", "byParticipant": null, "note": "caf\u{e9} \u{65e5}\u{672c}",
            "extra": { "b": 1, "a": [1, 2] }
        })
    }

    #[test]
    fn a_proof_is_made_and_checked_by_the_key_and_by_no_other() {
        let key = AccountKey::from_seed([7; 32]);
        let proved = prove(&call(), &key, AT, ID).unwrap();
        assert!(is_proved_by(&proved, &key.public()));
        assert!(!is_proved_by(
            &proved,
            &AccountKey::from_seed([8; 32]).public()
        ));
        let proof = &proved["proof"];
        assert_eq!(proof["at"], AT);
        assert_eq!(proof["id"], ID);
        assert_eq!(proof.as_object().unwrap().len(), 3);
        assert_eq!(
            proved.as_object().unwrap().len(),
            call().as_object().unwrap().len() + 1
        );
    }

    #[test]
    fn a_change_to_any_member_of_the_body_to_at_or_to_id_fails_the_check() {
        let key = AccountKey::from_seed([7; 32]);
        let proved = prove(&call(), &key, AT, ID).unwrap();
        let fails = |edit: &dyn Fn(&mut Value)| {
            let mut changed = proved.clone();
            edit(&mut changed);
            !is_proved_by(&changed, &key.public())
        };
        for name in call().as_object().unwrap().keys() {
            assert!(
                fails(&|call| call[name.as_str()] = json!("other")),
                "{name}"
            );
            if !call()[name.as_str()].is_null() {
                assert!(
                    fails(&|call| {
                        call.as_object_mut().unwrap().remove(name.as_str());
                    }),
                    "{name} taken out"
                );
            }
        }
        assert!(fails(&|call| call["extra"] = json!({ "b": 1, "a": [1, 3] })));
        assert!(
            fails(&|call| call["unread"] = json!(1)),
            "a member the runtime does not read"
        );
        assert!(fails(
            &|call| call["proof"]["at"] = json!("2026-12-19T18:00:01Z")
        ));
        assert!(fails(
            &|call| call["proof"]["id"] = json!("00112233445566778899aabbccddeef0")
        ));
        assert!(fails(&|call| {
            call["proof"].as_object_mut().unwrap().remove("sig");
        }));
        assert!(
            fails(&|call| call["proof"]["more"] = json!(1)),
            "a proof of another shape"
        );
        assert!(
            !is_proved_by(&call(), &key.public()),
            "a call with no proof"
        );
    }

    #[test]
    fn a_null_member_is_not_in_the_text_so_it_may_be_left_out_or_given() {
        let key = AccountKey::from_seed([7; 32]);
        let proved = prove(&call(), &key, AT, ID).unwrap();
        let mut without = proved.clone();
        without.as_object_mut().unwrap().remove("byParticipant");
        assert!(is_proved_by(&without, &key.public()));
    }

    #[test]
    fn the_signed_text_is_the_mark_the_time_the_id_and_the_hash_on_a_line_each() {
        assert_eq!(
            signed_text(AT, ID, "ab"),
            "agency-runtime-op/v1\n2026-12-19T18:00:00Z\n00112233445566778899aabbccddeeff\nab"
        );
    }

    #[test]
    fn the_shared_example_of_the_harness_is_reproduced_byte_for_byte() {
        let body = call();
        assert_eq!(
            canonical(&body),
            "{\"by\":\"alice\",\"extra\":{\"a\":[1,2],\"b\":1},\"note\":\"caf\u{e9} \u{65e5}\u{672c}\",\"op\":\"prioritize\",\"org\":\"acme\",\"priority\":\"high\",\"runtime\":\"agency-runtime/1\",\"target\":\"app#12\",\"team\":\"app\"}"
        );
        let hash = body_hash(&body).unwrap();
        assert_eq!(
            hash,
            "46932fb845c6fe071591c57b023d89a8d113b5eec5fa375b0f03d9649dd64f6c"
        );
        let text = signed_text(AT, ID, &hash);
        assert_eq!(
            text,
            "agency-runtime-op/v1\n2026-12-19T18:00:00Z\n00112233445566778899aabbccddeeff\n46932fb845c6fe071591c57b023d89a8d113b5eec5fa375b0f03d9649dd64f6c"
        );
        let key =
            PublicKey::try_from("ZFj/TDvJm2JGH0aF8snybAUhRzXWFmLxBe1gsnG76nM=".to_owned()).unwrap();
        assert!(key.is_ed25519());
        assert!(key.verify(
            text.as_bytes(),
            "qPo7nQJhYRbK6tlWPfpSbw0trV8zTGo0Okm9vARajTfS7XaMLiq64wzQsWuW3jUQew0/BbbtafMMKB9alCJECA=="
        ));
        let mut proved = body;
        proved["proof"] = json!({
            "at": AT, "id": ID,
            "sig": "qPo7nQJhYRbK6tlWPfpSbw0trV8zTGo0Okm9vARajTfS7XaMLiq64wzQsWuW3jUQew0/BbbtafMMKB9alCJECA=="
        });
        assert!(
            is_proved_by(&proved, &key),
            "the call of the example, as the harness takes it"
        );
    }

    /// A `view` that carries figures, as the node sends it to a runtime that lists `nodeProof` and `figures`.
    fn view_with_figures() -> Value {
        json!({
            "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "view", "teamTurn": true,
            "asOf": "2026-12-19T12:00:00Z",
            "figures": [
                { "kpi": "activation", "value": "41.5", "at": "2026-12-18T00:00:00Z", "source": "manual" },
                { "kpi": "revenue", "withheld": true },
                { "kpi": "latency" }
            ]
        })
    }

    #[test]
    fn the_shared_example_of_a_view_with_figures_is_reproduced_byte_for_byte() {
        let body = view_with_figures();
        assert_eq!(
            canonical(&body),
            "{\"asOf\":\"2026-12-19T12:00:00Z\",\"figures\":[{\"at\":\"2026-12-18T00:00:00Z\",\"kpi\":\"activation\",\"source\":\"manual\",\"value\":\"41.5\"},{\"kpi\":\"revenue\",\"withheld\":true},{\"kpi\":\"latency\"}],\"op\":\"view\",\"org\":\"acme\",\"runtime\":\"agency-runtime/1\",\"team\":\"app\",\"teamTurn\":true}"
        );
        let hash = body_hash(&body).unwrap();
        assert_eq!(
            hash,
            "e8f4eb5fb5a61f4a3f797a5b72c91e65ef76648cd8381aad824e6309fe6353ef"
        );
        let key =
            PublicKey::try_from("6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=".to_owned()).unwrap();
        assert!(key.is_ed25519());
        let sig = "8XgXBnNBy5nSJ52gtpGOfPIs5+Z4mpDRB7Uq1kcY4WkC++z8sK5VQJ72bllpx+kRisaJhnvlLzXOq2UAwnxOCg==";
        assert!(key.verify(signed_text(AT, ID, &hash).as_bytes(), sig));
        let mut proved = body;
        proved["proof"] = json!({ "at": AT, "id": ID, "sig": sig });
        assert!(
            is_proved_by(&proved, &key),
            "the view of the example, as the harness takes it"
        );
        proved["figures"][0]["value"] = json!("99");
        assert!(!is_proved_by(&proved, &key), "a figure changed");
    }

    /// The view of the example above with the org's signed definition the node hands with it: a label with letters that are not
    /// ASCII, and a `prev` that is null.
    fn view_with_a_definition() -> Value {
        use crate::org::{OrgDefinition, Root};
        use crate::{Id, Kind, Signed};
        let root = AccountKey::from_seed([9; 32]);
        let id = |text: &str| Id::parse(text).unwrap();
        let body = OrgDefinition::new(
            id("acme"),
            "Caf\u{e9} \u{65e5}\u{672c}".into(),
            Root::new(id("alice"), root.public()),
            "2026-11-24T12:00:00Z".into(),
        );
        let definition = Signed::sign(Kind::Org, body, id("alice"), &root).unwrap();
        let mut view = view_with_figures();
        view["definition"] = serde_json::to_value(definition).unwrap();
        view
    }

    #[test]
    fn the_shared_example_of_a_view_with_a_definition_is_reproduced_byte_for_byte() {
        let body = view_with_a_definition();
        assert_eq!(
            canonical(&body),
            "{\"asOf\":\"2026-12-19T12:00:00Z\",\"definition\":{\"body\":{\"at\":\"2026-11-24T12:00:00Z\",\"departments\":[],\"label\":\"Caf\u{e9} \u{65e5}\u{672c}\",\"org\":\"acme\",\"people\":[],\"revoked\":[],\"root\":{\"account\":\"alice\",\"publicKey\":\"/RckOFqgx1tk+3jNYC+h2ZH96/drE8WO1wLqyDXp9hg=\"},\"teams\":[],\"version\":1},\"signature\":\"nKIFhw3lK5n5XqATw1/vECCfO+7jD49IheFHS9LLyaIDMRsELhWFzuRJEY4qlYjabYOUwsGh189tiGq9XRBHDg==\",\"signer\":\"alice\"},\"figures\":[{\"at\":\"2026-12-18T00:00:00Z\",\"kpi\":\"activation\",\"source\":\"manual\",\"value\":\"41.5\"},{\"kpi\":\"revenue\",\"withheld\":true},{\"kpi\":\"latency\"}],\"op\":\"view\",\"org\":\"acme\",\"runtime\":\"agency-runtime/1\",\"team\":\"app\",\"teamTurn\":true}"
        );
        assert!(body["definition"]["body"]["prev"].is_null());
        let hash = body_hash(&body).unwrap();
        assert_eq!(
            hash,
            "fe60975eadade4944516fea60c0ce0e4947273f11b07df42a33ccbc855e98c3c"
        );
        let key =
            PublicKey::try_from("6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=".to_owned()).unwrap();
        let sig = "CoIDn/I+GctT4bIYYn/Kgnb2bWW+3153A8OSme3xkHg6F13iBov5RlH/cKMJfWuWdhSRgHKANblmyRXJ0M3rBA==";
        assert!(key.verify(signed_text(AT, ID, &hash).as_bytes(), sig));
        let mut proved = body;
        proved["proof"] = json!({ "at": AT, "id": ID, "sig": sig });
        assert!(is_proved_by(&proved, &key));
        proved["definition"]["body"]["label"] = json!("Cafe");
        assert!(!is_proved_by(&proved, &key), "the definition changed");
    }

    #[test]
    fn a_time_is_exactly_the_shape_and_a_real_date() {
        assert!(is_proof_time(AT));
        for bad in [
            "2026-12-19T18:00:00.000Z",
            "2026-12-19T18:00:00+00:00",
            "2026-12-19 18:00:00Z",
            "2026-12-19T18:00:00",
            "2026-12-19T18:00:00z",
            "2026-02-30T18:00:00Z",
            "2026-13-01T18:00:00Z",
            "2026-12-19T24:00:00Z",
            "2026-12-19T18:60:00Z",
            "",
        ] {
            assert!(!is_proof_time(bad), "{bad:?}");
        }
        assert_eq!(
            proof_time(clock::parse("2026-12-19T18:00:00.987+09:00").unwrap()),
            "2026-12-19T09:00:00Z"
        );
    }

    #[test]
    fn a_proof_taken_apart_is_taken_only_with_three_members_a_hash_and_the_keys_signature() {
        let key = AccountKey::from_seed([7; 32]);
        let hash = body_hash(&call()).unwrap();
        let sig = key.sign(signed_text(AT, ID, &hash).as_bytes());
        let taken = |members: usize, hash: Result<String, Refused>, sig: &str| {
            is_taken(&key.public(), members, (AT, ID, sig), hash)
        };
        assert!(taken(3, Ok(hash.clone()), &sig));
        for members in [0, 1, 2, 4, usize::MAX] {
            assert!(!taken(members, Ok(hash.clone()), &sig), "{members}");
        }
        let signed_for =
            |at: &str, id: &str, hash: &str| key.sign(signed_text(at, id, hash).as_bytes());
        // What the key signed for a call that has no hash, or for a time or an id of another shape, is not taken.
        let no_hash = signed_for(AT, ID, "");
        assert!(!taken(3, Err(Refused::NotAnInteger), &no_hash));
        assert!(!taken(3, Ok("0".repeat(64)), &sig));
        let late = "2026-12-19T18:00:00.5Z";
        assert!(!is_taken(
            &key.public(),
            3,
            (late, ID, &signed_for(late, ID, &hash)),
            Ok(hash.clone())
        ));
        assert!(!is_taken(
            &key.public(),
            3,
            (AT, "00", &signed_for(AT, "00", &hash)),
            Ok(hash)
        ));
    }

    #[test]
    fn an_id_is_32_lower_case_hexadecimal_digits() {
        assert!(is_proof_id(ID));
        for bad in [
            "",
            &ID[1..],
            &format!("{ID}0"),
            "00112233445566778899AABBCCDDEEFF",
            "0011223344556677889g00112233445",
        ] {
            assert!(!is_proof_id(bad), "{bad:?}");
        }
    }

    #[test]
    fn a_call_that_cannot_be_named_exactly_is_not_given_a_proof() {
        let key = AccountKey::from_seed([7; 32]);
        assert_eq!(prove(&json!([1]), &key, AT, ID), Err(Refused::NotABody));
        assert_eq!(
            prove(&json!({"proof": {}}), &key, AT, ID),
            Err(Refused::NotABody)
        );
        assert_eq!(
            prove(&json!({"points": 1.5}), &key, AT, ID),
            Err(Refused::NotAnInteger)
        );
        assert_eq!(
            prove(&json!({"a": [{"b": 0.0}]}), &key, AT, ID),
            Err(Refused::NotAnInteger)
        );
        assert!(prove(&json!({"points": 3, "n": -2}), &key, AT, ID).is_ok());
        let largest = 9_007_199_254_740_991_i64;
        assert!(prove(
            &json!({"up": largest, "down": -largest, "list": [largest]}),
            &key,
            AT,
            ID
        )
        .is_ok());
        for beyond in [largest + 1, -largest - 1, i64::MAX, i64::MIN] {
            assert_eq!(
                prove(&json!({ "n": beyond }), &key, AT, ID),
                Err(Refused::NotAnInteger),
                "{beyond}"
            );
            assert_eq!(
                prove(&json!({ "a": [{ "n": beyond }] }), &key, AT, ID),
                Err(Refused::NotAnInteger),
                "{beyond}"
            );
        }
        assert_eq!(
            prove(&json!({"big": u64::MAX}), &key, AT, ID),
            Err(Refused::NotAnInteger)
        );
        assert_eq!(
            prove(&call(), &key, "2026-12-19T18:00:00.5Z", ID),
            Err(Refused::BadTime)
        );
        assert_eq!(prove(&call(), &key, AT, "00"), Err(Refused::BadId));
    }

    #[test]
    fn the_ops_that_change_work_are_the_five_and_no_other() {
        for op in [
            "prioritize",
            "moveTicket",
            "createTicket",
            "setStatus",
            "assign",
        ] {
            assert!(is_proved_op(op), "{op}");
        }
        for op in [
            "describe",
            "view",
            "decide",
            "tickets",
            "ask",
            "reply",
            "close",
            "message",
            "applySettings",
            "",
        ] {
            assert!(!is_proved_op(op), "{op}");
        }
    }

    /// Every kind of signed document, listed through a match that fails to compile when a kind is added without a line
    /// here.
    fn every_kind() -> Vec<Kind> {
        let kinds = vec![
            Kind::Envelope,
            Kind::Org,
            Kind::Join,
            Kind::Read,
            Kind::ReadFor,
            Kind::Device,
            Kind::Message,
            Kind::OrgUnit,
            Kind::OrgAgentUnit,
            Kind::OrgSequence,
            Kind::AgentCall,
            Kind::RootApproval,
            Kind::HeldApproval,
            Kind::Verdict,
            Kind::ClaimRedeem,
        ];
        for kind in &kinds {
            match kind {
                Kind::Envelope
                | Kind::Org
                | Kind::Join
                | Kind::Read
                | Kind::ReadFor
                | Kind::Device
                | Kind::Message
                | Kind::OrgUnit
                | Kind::OrgAgentUnit
                | Kind::OrgSequence
                | Kind::AgentCall
                | Kind::RootApproval
                | Kind::HeldApproval
                | Kind::Verdict
                | Kind::ClaimRedeem => {}
            }
        }
        kinds
    }

    #[test]
    fn no_signed_document_starts_like_a_proof_so_neither_stands_for_the_other() {
        assert!(!PROOF_MARK.starts_with("agency/"));
        for kind in every_kind() {
            let text = kind.message("{}");
            assert!(text.starts_with(b"agency/"), "{kind:?}");
            assert!(!text.starts_with(PROOF_MARK.as_bytes()), "{kind:?}");
        }
    }

    fn value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            (-9_007_199_254_740_991_i64..=9_007_199_254_740_991).prop_map(Value::from),
            "[a-z\u{e9}\u{65e5} ]{0,6}".prop_map(Value::from),
        ];
        leaf.prop_recursive(3, 24, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(Value::from),
                prop::collection::btree_map("[a-d]{1,3}", inner, 0..4)
                    .prop_map(|members| Value::Object(members.into_iter().collect())),
            ]
        })
    }

    proptest! {
        #[test]
        fn a_proof_holds_for_its_call_and_for_no_other_text_of_it(
            members in prop::collection::btree_map("[a-d]{1,3}", value(), 1..5),
            edited in "[a-d]{1,3}",
            at in 0u32..86_400,
        ) {
            let key = AccountKey::from_seed([9; 32]);
            let body = Value::Object(members.into_iter().collect());
            let time = proof_time(clock::parse("2026-12-19T00:00:00Z").unwrap() + clock::Duration::seconds(i64::from(at)));
            let proved = prove(&body, &key, &time, ID).unwrap();
            prop_assert!(is_proved_by(&proved, &key.public()));
            let mut changed = proved.clone();
            changed.as_object_mut().unwrap().insert(edited.clone(), json!("changed by the test"));
            prop_assume!(changed != proved);
            prop_assert!(!is_proved_by(&changed, &key.public()));
        }
    }
}
