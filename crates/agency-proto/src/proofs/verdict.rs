//! A reader's verdict line is taken exactly when it names the head of the verdict, the key is an Ed25519 key, and the
//! signature is that key's over the verdict (`Verdict::accepts`, which `verify_line` runs on a line taken apart). A key
//! of another kind never takes a line, whatever its signature; a signature of another key never does.
use super::*;
use crate::verdict::{Verdict, VerdictLine};

// The first fixture key stands for an Ed25519 key, the second for a key of another kind: the fixtures are opaque, so the
// kind is read from which one it is.
fn is_first(key: &PublicKey) -> bool {
    key == &super::key(false)
}

// Each signature token verifies under exactly one opaque key identity, as for the other proofs.
fn verdict_body() -> Verdict {
    Verdict {
        head: "h".into(),
        org: "a".into(),
        pr: 1,
        repo: "a/b".into(),
        verdict: "PASS".into(),
    }
}

#[kani::proof]
#[kani::unwind(66)]
#[kani::stub(crate::canonical::canonical_of, canonical)]
#[kani::stub(PublicKey::verify, crypto)]
#[kani::stub(PublicKey::is_ed25519, is_first)]
fn a_verdict_line_is_taken_only_for_its_head_from_an_ed25519_key_that_signed_it() {
    let names_the_head: bool = kani::any();
    let first_key: bool = kani::any();
    let signed_by_first: bool = kani::any();
    let line = VerdictLine {
        reader: "x".into(),
        head: if names_the_head { "h" } else { "o" }.into(),
        signature: if signed_by_first { "r" } else { "u" }.into(),
    };
    let verifier = super::key(!first_key);
    let result = verdict_body().accepts(&verifier, &line);
    // `r` verifies under the first key only, `u` under the second only: a signature is valid for the key it names.
    assert_eq!(
        result.is_ok(),
        names_the_head && first_key && signed_by_first
    );
    kani::cover!(result.is_ok());
    kani::cover!(!names_the_head && first_key && signed_by_first);
    kani::cover!(names_the_head && !first_key && !signed_by_first);
}
