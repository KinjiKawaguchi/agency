//! The verdict vectors: `testdata/verdict.vectors.json` is what `agency_proto::verdict` makes of a fixed key and the cases
//! below, each with whether a checker must take it. The CLI (`agency agent-key verify-verdict`) and the merge machine's
//! daemon check the same file, so that they cannot disagree with this code. Write it again with `AGENCY_WRITE_VECTORS=1`.
use agency_proto::verdict::Verdict;
use agency_proto::{AccountKey, Kind};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::{json, Value};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER_HEAD: &str = "89abcdef0123456789abcdef0123456789abcdef";
/// The order of the Ed25519 group, little-endian: a signature whose `s` is not below it is not reduced.
const GROUP_ORDER: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
];

fn key() -> AccountKey {
    AccountKey::from_seed([7; 32])
}

fn verdict() -> Verdict {
    Verdict::pass("acme", "acme/app", 123, HEAD).unwrap()
}

/// The signature with `s + L` for its `s`: the same point equation holds, and only a strict check refuses it.
fn with_unreduced_s(signature: &str) -> String {
    let mut bytes = STANDARD.decode(signature).unwrap();
    let mut carry = 0u16;
    for (byte, order) in bytes[32..].iter_mut().zip(GROUP_ORDER) {
        let sum = u16::from(*byte) + u16::from(order) + carry;
        *byte = sum as u8;
        carry = sum >> 8;
    }
    assert_eq!(carry, 0);
    STANDARD.encode(bytes)
}

fn line(signature: &str) -> String {
    format!("PASS (AgencyRed) at {HEAD} sig:{signature}")
}

/// One case: what is checked (the key, the org, repository, number and head named on the command line, and the line)
/// and whether the check must pass.
fn case(
    name: &str,
    public: &str,
    checked: (&str, &str, u64, &str),
    line: &str,
    valid: bool,
) -> Value {
    let (org, repo, pr, head) = checked;
    json!({ "name": name, "publicKey": public, "org": org, "repo": repo, "pr": pr, "head": head, "line": line, "valid": valid })
}

fn cases() -> Vec<Value> {
    let public = key().public().encoded();
    let signature = verdict().sign(&key());
    let good = line(&signature);
    let named = ("acme", "acme/app", 123, HEAD);
    let json_of = agency_proto::canonical::canonical_of(&verdict()).unwrap();
    let signed_as = |verdict: &Verdict| line(&verdict.sign(&key()));
    let agent_call = key().sign(&Kind::AgentCall.message(&json_of));
    let fail = Verdict {
        verdict: "FAIL".into(),
        ..verdict()
    };
    let other_key = AccountKey::from_seed([8; 32]).public().encoded();
    let identity = STANDARD.encode([
        1u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0,
    ]);
    let forged = STANDARD.encode([&[1u8][..], &[0u8; 63][..]].concat());
    vec![
        case("a PASS signed for these five", &public, named, &good, true),
        case(
            "another org",
            &public,
            ("beta", "acme/app", 123, HEAD),
            &good,
            false,
        ),
        case(
            "another repository of the org",
            &public,
            ("acme", "acme/api", 123, HEAD),
            &good,
            false,
        ),
        case(
            "a fork of the same name, of another owner",
            &public,
            ("acme", "mallory/app", 123, HEAD),
            &good,
            false,
        ),
        case(
            "another pull request",
            &public,
            ("acme", "acme/app", 124, HEAD),
            &good,
            false,
        ),
        case(
            "another head named on the command line",
            &public,
            ("acme", "acme/app", 123, OTHER_HEAD),
            &good,
            false,
        ),
        case(
            "a line that names another head",
            &public,
            named,
            &good.replace(HEAD, OTHER_HEAD),
            false,
        ),
        case(
            "a signature over a FAIL, in a line that says PASS",
            &public,
            named,
            &signed_as(&fail),
            false,
        ),
        case(
            "a signature of another kind line",
            &public,
            named,
            &line(&agent_call),
            false,
        ),
        case("another key", &other_key, named, &good, false),
        case(
            "an s that is not reduced",
            &public,
            named,
            &line(&with_unreduced_s(&signature)),
            false,
        ),
        case(
            "a key of small order",
            &identity,
            named,
            &line(&forged),
            false,
        ),
        case(
            "a key text without its padding",
            public.trim_end_matches('='),
            named,
            &good,
            false,
        ),
        case(
            "a key text with a line feed",
            &format!("{public}\n"),
            named,
            &good,
            false,
        ),
        case(
            "a lowercase pass",
            &public,
            named,
            &good.replacen("PASS", "pass", 1),
            false,
        ),
        case(
            "a FAIL line",
            &public,
            named,
            &good.replacen("PASS", "FAIL", 1),
            false,
        ),
        case(
            "text after the line",
            &public,
            named,
            &format!("{good} thanks"),
            false,
        ),
        case(
            "text before the line",
            &public,
            named,
            &format!("ok {good}"),
            false,
        ),
        case(
            "a head of 8 characters",
            &public,
            named,
            &good.replacen(HEAD, &HEAD[..8], 1),
            false,
        ),
        case(
            "no signature",
            &public,
            named,
            &format!("PASS (AgencyRed) at {HEAD}"),
            false,
        ),
    ]
}

fn vectors() -> Value {
    json!({
        "seed": "0707070707070707070707070707070707070707070707070707070707070707",
        "publicKey": key().public().encoded(),
        "signedText": String::from_utf8(verdict().signed_text()).unwrap(),
        "cases": cases(),
    })
}

fn path() -> String {
    format!(
        "{}/../../testdata/verdict.vectors.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn the_vectors_are_what_the_code_makes() {
    let made = serde_json::to_string_pretty(&vectors()).unwrap() + "\n";
    if std::env::var_os("AGENCY_WRITE_VECTORS").is_some() {
        std::fs::write(path(), &made).unwrap();
    }
    let kept = std::fs::read_to_string(path())
        .expect("testdata/verdict.vectors.json (write it with AGENCY_WRITE_VECTORS=1)");
    assert_eq!(kept, made);
}

#[test]
fn the_checker_takes_the_valid_case_and_refuses_every_other() {
    for one in cases() {
        let text = |field: &str| one[field].as_str().unwrap().to_owned();
        let taken = agency_proto::PublicKey::try_from(text("publicKey"))
            .ok()
            .and_then(|key| {
                let checked = Verdict::pass(
                    &text("org"),
                    &text("repo"),
                    one["pr"].as_u64()?,
                    &text("head"),
                )
                .ok()?;
                checked.verify_line(&key, &text("line")).ok()
            })
            .is_some();
        assert_eq!(taken, one["valid"].as_bool().unwrap(), "{}", one["name"]);
    }
}
