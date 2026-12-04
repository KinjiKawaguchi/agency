//! The properties of agent-key admission (agency#2013, proof 3; docs/protocol.md, "Agent keys"), checked on the
//! production `agent_keys::admit` of a running node over generated inputs:
//!
//! 1. **Audience.** A call is admitted only when the audience it was signed for and the one it was sent with are both
//!    this node's own id. A call signed for another node, even one whose id differs by a letter's case, a slash or a
//!    port, is refused, and so is one signed for this node but sent as another's, or the reverse.
//! 2. **Time.** A call signed `d` milliseconds from the node's clock is admitted exactly when
//!    `-SKEW_SECONDS * 1000 <= d <= AHEAD_SECONDS * 1000`, the bounds themselves included.
//! 3. **Replay.** A signature is admitted at most once. After it is, no sending of it again, whenever it comes and
//!    however its base64 is spelled (no padding, the URL-safe alphabet, white space, other trailing bits, a letter's
//!    case), is admitted. The record is keyed on the signature and not on the key or the time: another call the same
//!    key signs at the same millisecond is admitted.
//!
//! What is assumed and not proved here: Ed25519 itself (`verify_strict` and the base64 decoding are the production
//! ones, run, not modelled), the node's clock (a test clock), a restart (`agent_key_calls.rs` covers the start bound),
//! the rate and a full record (`calls.rs` and `admission.rs` cover them), and concurrent calls (the record is taken
//! under one lock). The inputs are drawn from a fixed seed, so a run is the same on every machine; the bounds of the
//! window are always among the times drawn.
mod common;

use agency_core::agent_keys::{admit, Call, CallAuth, AHEAD_SECONDS};
use agency_core::read_auth::SKEW_SECONDS;
use agency_proto::agent_call::AgentCall;
use agency_proto::clock::{self, Duration};
use common::agent_keys::{audience, grant_in, key};
use common::{alice, id, Running};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

const TARGET: &str = "/fed/v1/teams/acme/app/agents/backend/requests";
const OTHER_TARGET: &str = "/fed/v1/teams/acme/app/agents/backend/directory";

/// alice's node with the key of seed 1 granted to `backend` of acme/app, and its clock well past its start, so that the
/// start bound refuses no call signed within the window.
async fn granted() -> Running {
    let (alice, _) = alice().await;
    grant_in(&alice, "app", 1, "backend");
    alice
        .clock
        .advance(Duration::seconds(SKEW_SECONDS + AHEAD_SECONDS));
    alice
}

fn runner() -> TestRunner {
    let config = Config {
        cases: 192,
        failure_persistence: None,
        ..Config::default()
    };
    TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha))
}

/// Past the last minute's calls and the window of every signature taken before, so that each case starts afresh.
fn next_case(alice: &Running) {
    alice.clock.advance(Duration::seconds(SKEW_SECONDS + 61));
}

/// The headers of a call to `target`, signed by the granted key at `date` for `signed_for`, sent as for `sent_as`.
fn auth(target: &str, date: &str, signed_for: &str, sent_as: &str) -> CallAuth {
    CallAuth {
        key: String::from(key(1).public()),
        date: date.to_owned(),
        audience: sent_as.to_owned(),
        signature: AgentCall::new("GET", target, b"", date, signed_for).sign(&key(1)),
    }
}

fn admits(alice: &Running, target: &str, auth: &CallAuth) -> bool {
    let call = Call {
        method: "GET",
        target,
        body: b"",
        org: &id("acme"),
        team: &id("app"),
        name: "backend",
        caller: None,
    };
    admit(&alice.node, auth, &call).is_ok()
}

/// This node's id, other nodes' ids that differ from it by little, and any short text.
fn audiences(own: String) -> impl Strategy<Value = String> {
    let near = [
        own.to_uppercase(),
        format!("{own}/"),
        format!("{own}:443"),
        own.replace("127.0.0.1", "localhost"),
        own.trim_end_matches(char::is_numeric).to_owned(),
        format!("{own}0"),
        String::new(),
    ];
    prop_oneof![
        2 => Just(own),
        2 => proptest::sample::select(near.to_vec()),
        1 => "[a-zA-Z0-9:/._-]{0,40}",
    ]
}

#[tokio::test]
async fn a_call_is_admitted_only_when_it_was_signed_for_this_node_and_sent_as_for_it() {
    let alice = granted().await;
    let own = audience(&alice);
    // A call signed for the audience it is sent as is the one only the audience check refuses, so half the pairs are.
    let pairs = prop_oneof![
        audiences(own.clone()).prop_map(|audience| (audience.clone(), audience)),
        (audiences(own.clone()), audiences(own.clone())),
    ];
    runner()
        .run(&pairs, |(signed_for, sent_as)| {
            next_case(&alice);
            let date = clock::format_millis(alice.node.now());
            let is_admitted = admits(&alice, TARGET, &auth(TARGET, &date, &signed_for, &sent_as));
            prop_assert_eq!(
                is_admitted,
                signed_for == own && sent_as == own,
                "signed for {:?}, sent as {:?}",
                signed_for,
                sent_as
            );
            Ok(())
        })
        .unwrap();
}

/// Milliseconds from the node's clock: the bounds of the window and a millisecond on each side of them, and any
/// time from well before the window to well after it.
fn offsets() -> impl Strategy<Value = i64> {
    let (behind, ahead) = (SKEW_SECONDS * 1000, AHEAD_SECONDS * 1000);
    let edges = vec![
        -behind - 1,
        -behind,
        -behind + 1,
        0,
        ahead - 1,
        ahead,
        ahead + 1,
    ];
    prop_oneof![
        1 => proptest::sample::select(edges),
        3 => (-behind - 20_000)..=(ahead + 20_000),
    ]
}

#[tokio::test]
async fn a_call_is_admitted_exactly_when_its_time_is_within_the_window() {
    let alice = granted().await;
    let own = audience(&alice);
    runner()
        .run(&offsets(), |offset| {
            next_case(&alice);
            let date = clock::format_millis(alice.node.now() + Duration::milliseconds(offset));
            let is_admitted = admits(&alice, TARGET, &auth(TARGET, &date, &own, &own));
            let is_within = (-SKEW_SECONDS * 1000..=AHEAD_SECONDS * 1000).contains(&offset);
            prop_assert_eq!(
                is_admitted,
                is_within,
                "signed {} ms from the clock",
                offset
            );
            Ok(())
        })
        .unwrap();
}

/// How a signature is sent again: as it was, or spelled another way.
#[derive(Clone, Debug)]
enum Spelling {
    Same,
    Unpadded,
    UrlSafe,
    Spaced(&'static str, bool),
    TrailingBits(u8),
    OtherCase(usize),
}

impl Spelling {
    fn of(&self, signature: &str) -> String {
        match self {
            Self::Same => signature.to_owned(),
            Self::Unpadded => signature.trim_end_matches('=').to_owned(),
            Self::UrlSafe => signature.replace('+', "-").replace('/', "_"),
            Self::Spaced(space, true) => format!("{space}{signature}"),
            Self::Spaced(space, false) => format!("{signature}{space}"),
            Self::TrailingBits(bits) => {
                let data = signature.trim_end_matches('=');
                let (head, last) = data.split_at(data.len() - 1);
                let index = ALPHABET.find(last).unwrap();
                let changed = (index & !0b1111) | usize::from(*bits & 0b1111);
                let padding = &signature[data.len()..];
                format!("{head}{}{padding}", &ALPHABET[changed..=changed])
            }
            Self::OtherCase(at) => {
                let at = at % signature.len();
                let changed: String = signature[at..=at]
                    .chars()
                    .map(|char| match char.is_ascii_uppercase() {
                        true => char.to_ascii_lowercase(),
                        false => char.to_ascii_uppercase(),
                    })
                    .collect();
                format!("{}{changed}{}", &signature[..at], &signature[at + 1..])
            }
        }
    }
}

const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn spellings() -> impl Strategy<Value = Spelling> {
    prop_oneof![
        3 => Just(Spelling::Same),
        1 => Just(Spelling::Unpadded),
        1 => Just(Spelling::UrlSafe),
        1 => (proptest::sample::select(vec![" ", "\n", "\t", "\r\n"]), any::<bool>())
            .prop_map(|(space, is_before)| Spelling::Spaced(space, is_before)),
        1 => (0u8..16).prop_map(Spelling::TrailingBits),
        1 => (0usize..88).prop_map(Spelling::OtherCase),
    ]
}

/// Each sending again: how it is spelled, and how many milliseconds pass before it, up to past the window.
fn sendings_again() -> impl Strategy<Value = Vec<(Spelling, i64)>> {
    proptest::collection::vec((spellings(), 0i64..=120_000), 1..8)
}

#[tokio::test]
async fn a_signature_is_admitted_at_most_once_however_it_is_spelled_and_whenever_it_comes_again() {
    let alice = granted().await;
    let own = audience(&alice);
    runner()
        .run(&sendings_again(), |again| {
            next_case(&alice);
            let date = clock::format_millis(alice.node.now());
            let first = auth(TARGET, &date, &own, &own);
            prop_assert!(admits(&alice, TARGET, &first), "the first sending");
            let other = auth(OTHER_TARGET, &date, &own, &own);
            prop_assert!(
                admits(&alice, OTHER_TARGET, &other),
                "another call of the same key at the same millisecond"
            );
            for (spelling, wait) in again {
                alice.clock.advance(Duration::milliseconds(wait));
                let copy = CallAuth {
                    signature: spelling.of(&first.signature),
                    ..first.clone()
                };
                prop_assert!(
                    !admits(&alice, TARGET, &copy),
                    "sent again as {:?}: {:?}",
                    spelling,
                    copy.signature
                );
            }
            Ok(())
        })
        .unwrap();
}
